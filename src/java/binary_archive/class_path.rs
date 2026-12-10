use std::{
    collections::HashSet,
    fs,
    io::{Cursor, Read, Seek},
    path::{self, Path},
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
        if self.kind != Kind::Jar || self.manifest_class_path.is_empty() {
            return Ok(());
        }
        ensure!(
            self.units.len() == 1 && self.named_modules.is_empty(),
            "the archive's class or module path is already resolved"
        );
        let application =
            path::absolute(application).context("resolving the application JAR path")?;
        let root_directory = application
            .parent()
            .context("expected an application JAR file")?;
        let root = Url::from_file_path(&application)
            .map_err(|()| anyhow!("cannot represent {} as a file URL", application.display()))?;
        let mut pending = Vec::new();
        extend(&mut pending, &root, &self.units[0].manifest);
        let mut seen = HashSet::from([root]);
        while let Some(url) = pending.pop() {
            if !seen.insert(url.clone()) {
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
            let (entries, manifest, dependency) = if directory {
                if !path.is_dir() {
                    continue;
                }
                if origin.is_empty() {
                    origin.push('.');
                }
                if !origin.ends_with('/') {
                    origin.push('/');
                }
                (
                    index_directory(&path),
                    Manifest::default(),
                    Dependency::Directory(path),
                )
            } else {
                if !path.is_file() {
                    continue;
                }
                let Ok(bytes) = fs::read(&path) else {
                    continue;
                };
                let Ok(archive) = BinaryArchive::open_class_path(Cursor::new(bytes), target) else {
                    continue;
                };
                let unit = archive
                    .units
                    .into_iter()
                    .next()
                    .expect("class-path JAR unit");
                // A JAR's dependencies precede the next sibling in the manifest.
                extend(&mut pending, &url, &unit.manifest);
                (
                    unit.entries,
                    unit.manifest,
                    Dependency::Jar(archive.root.expect("root archive")),
                )
            };
            self.units.push(Unit {
                path: origin,
                scope: Scope::Dependency,
                entries,
                library: Some(self.dependencies.len()),
                manifest,
            });
            self.dependencies.push(dependency);
        }
        Ok(())
    }
}

pub(super) fn entries(manifest: &Manifest) -> impl DoubleEndedIterator<Item = &str> {
    manifest
        .get("Class-Path")
        .unwrap_or_default()
        .split_ascii_whitespace()
}

fn extend(pending: &mut Vec<Url>, base: &Url, manifest: &Manifest) {
    pending.extend(entries(manifest).rev().filter_map(|entry| {
        let mut url = base.join(entry).ok()?;
        if url.scheme() != "file" || url.has_host() || url.query().is_some() {
            return None;
        }
        url.set_fragment(None);
        Some(url)
    }));
}

fn index_directory(root: &Path) -> Vec<Entry> {
    let mut pending = vec![(root.to_owned(), String::new())];
    let mut names = Vec::new();
    while let Some((directory, prefix)) = pending.pop() {
        let Ok(children) = fs::read_dir(directory) else {
            continue;
        };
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
            }
        }
    }
    names.sort_unstable();
    names
        .into_iter()
        .enumerate()
        .map(|(index, name)| Entry {
            archive_name: name.clone(),
            name,
            release: None,
            index,
        })
        .collect()
}
