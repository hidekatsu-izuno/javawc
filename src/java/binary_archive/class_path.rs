use std::{
    collections::HashSet,
    fs,
    io::{Cursor, Read, Seek},
    path::{self, Path, PathBuf},
};

use anyhow::{Context, Result, anyhow, ensure};
use url::Url;

use super::{BinaryArchive, Dependency, Entry, JavaVersion, Kind, Manifest, Scope, Unit};

impl<R: Read + Seek> BinaryArchive<R> {
    /// Add local JARs and directories from the manifest in application loader order.
    pub fn resolve_manifest_class_path(
        &mut self,
        application: &Path,
        target: JavaVersion,
    ) -> Result<()> {
        self.resolve_boot_path(target)?;
        if self.manifest_class_path.is_empty() {
            return Ok(());
        }
        // The JVM starts Boot's launcher from the outer archive. Manifest
        // dependencies belong to its system loader, ahead of the nested path.
        let scope = match self.kind {
            Kind::SpringBootJar | Kind::SpringBootWar => Scope::Launcher,
            Kind::Jar => Scope::Dependency,
            Kind::War => return Ok(()),
        };
        ensure!(
            self.named_modules.is_empty()
                && !self
                    .units
                    .iter()
                    .any(|unit| unit.scope == scope && unit.library.is_some()),
            "the archive's class or module path is already resolved"
        );
        // The system loader canonicalizes the launch path before converting
        // it to a URL. Manifest dependencies keep their own URL as the base,
        // even if a dependency is itself a symbolic link. In-memory callers
        // can supply a nominal application path that does not exist on disk.
        let application = fs::canonicalize(application)
            .or_else(|_| path::absolute(application))
            .context("resolving the application JAR path")?;
        let root_directory = application
            .parent()
            .context("expected an application JAR file")?;
        let root = Url::from_file_path(&application)
            .map_err(|()| anyhow!("cannot represent {} as a file URL", application.display()))?;
        let mut pending = Vec::new();
        extend(&mut pending, &root, &self.units[0].manifest);
        let mut seen = HashSet::from([root]);
        while let Some(mut url) = pending.pop() {
            let jar_fragment = take_jar_fragment(&mut url);
            if !seen.insert(url.clone()) || (jar_fragment && target.release() < 17) {
                continue;
            }
            let Ok(path) = url.to_file_path() else {
                continue;
            };
            let directory = url.path().ends_with('/');
            let mut origin = path
                .strip_prefix(root_directory)
                .unwrap_or(&path)
                .to_string_lossy()
                .into_owned();
            let Some((mut unit, dependency)) = open_local(path, directory, target, None) else {
                continue;
            };
            if directory {
                if origin.is_empty() {
                    origin.push('.');
                }
                if !origin.ends_with('/') {
                    origin.push('/');
                }
            }
            // A JAR's dependencies precede the next sibling in the manifest.
            extend(&mut pending, &url, &unit.manifest);
            unit.jar_fragment = jar_fragment;
            unit.path = origin;
            unit.scope = scope;
            unit.library = Some(self.dependencies.len());
            // Library i is always unit i + 1. Keep the outer launcher last.
            self.units.insert(self.dependencies.len() + 1, unit);
            self.dependencies.push(dependency);
        }
        Ok(())
    }
}

// Both the system and Boot child loaders ignore missing or unusable URLs.
// Reuse a directory scan when Boot already enumerated its nested libraries.
pub(super) fn open_local(
    path: PathBuf,
    directory: bool,
    target: JavaVersion,
    scanned: Option<(Vec<Entry>, Directory)>,
) -> Option<(Unit, Dependency)> {
    if directory {
        if !path.is_dir() {
            return None;
        }
        let (entries, directory) = scanned.unwrap_or_else(|| index_directory(path));
        return Some((
            Unit {
                path: String::new(),
                scope: Scope::Dependency,
                entries,
                version_resources: Vec::new(),
                library: None,
                jar_fragment: false,
                manifest: Manifest::default(),
            },
            Dependency::Directory(directory),
        ));
    }
    if !path.is_file() {
        return None;
    }
    let archive = BinaryArchive::open_class_path(Cursor::new(fs::read(path).ok()?), target).ok()?;
    let mut unit = archive.units.into_iter().next()?;
    unit.scope = Scope::Dependency;
    Some((unit, Dependency::Jar(archive.root?)))
}

pub(super) fn entries(manifest: &Manifest) -> impl DoubleEndedIterator<Item = &str> {
    manifest
        .get("Class-Path")
        .unwrap_or_default()
        .split_ascii_whitespace()
}

pub(super) fn extend(pending: &mut Vec<Url>, base: &Url, manifest: &Manifest) {
    pending.extend(entries(manifest).rev().filter_map(|entry| {
        let url = base.join(entry).ok()?;
        if url.scheme() != "file" || url.has_host() || url.query().is_some() {
            return None;
        }
        Some(url)
    }));
}

// Loader identity ignores fragments, including when the first lookup
// failed on Java 8/11. A directory does not construct a jar: URL.
pub(super) fn take_jar_fragment(url: &mut Url) -> bool {
    let jar_fragment = url.fragment().is_some() && !url.path().ends_with('/');
    url.set_fragment(None);
    jar_fragment
}

pub(super) struct Directory {
    pub root: PathBuf,
    // Directory resources follow the regular file indices. They are not
    // physical files and must not enter the class or module index.
    pub listings: Vec<Listing>,
}

pub(super) struct Listing {
    pub path: String,
    children: Vec<String>,
}

impl Listing {
    pub fn encoded_names(&self) -> Vec<u8> {
        // File names may contain newlines. Use NUL until the stream opens
        // and the runtime knows which locale to use for sorting.
        let mut bytes = Vec::new();
        for name in &self.children {
            bytes.extend_from_slice(name.as_bytes());
            bytes.push(0);
        }
        bytes
    }
}

pub(super) fn index_directory(root: PathBuf) -> (Vec<Entry>, Directory) {
    let mut listings = Vec::new();
    let mut pending = vec![(root.clone(), String::new())];
    let mut names = Vec::new();
    while let Some((directory, prefix)) = pending.pop() {
        let Ok(children) = fs::read_dir(directory) else {
            continue;
        };
        let mut listing = Vec::new();
        for child in children.flatten() {
            let file_name = child.file_name();
            let Some(file_name) = file_name.to_str() else {
                continue;
            };
            let name = if prefix.is_empty() {
                file_name.to_owned()
            } else {
                format!("{prefix}/{file_name}")
            };
            // Eager indexing needs a finite directory tree, even when a child links to an ancestor.
            let Ok(kind) = child.file_type() else {
                continue;
            };
            if kind.is_dir() {
                pending.push((child.path(), name));
            } else if kind.is_file() {
                names.push(name);
            } else {
                continue;
            }
            listing.push(file_name.to_owned());
        }
        listing.sort_unstable();
        listings.push(Listing {
            path: if prefix.is_empty() {
                prefix
            } else {
                format!("{prefix}/")
            },
            children: listing,
        });
    }
    listings.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    names.sort_unstable();
    let files = names
        .into_iter()
        .enumerate()
        .map(|(index, name)| Entry {
            archive_name: name.clone(),
            name,
            release: None,
            index,
        })
        .collect();
    (files, Directory { root, listings })
}
