use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Cursor, Read, Seek},
    path::{self, Path, PathBuf},
};

use anyhow::{Context, Result, anyhow, ensure};
use url::Url;

use super::{
    BinaryArchive, Bytes, Dependency, Entry, JavaVersion, Kind, Library, Manifest, Scope, Unit,
};

impl<R: Read + Seek> BinaryArchive<R> {
    /// Add local JARs and directories from the manifest in application loader order.
    pub fn resolve_manifest_class_path(
        &mut self,
        application: &Path,
        target: JavaVersion,
    ) -> Result<()> {
        let mut archives = Archives::default();
        self.resolve_boot_path(target, &mut archives)?;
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
        let entries =
            archives.manifest_entries(application, target, &self.units[0].manifest, scope)?;
        self.append_manifest_entries(entries);
        Ok(())
    }

    pub(super) fn append_manifest_entries(&mut self, entries: Vec<(Unit, Dependency)>) {
        for (mut unit, dependency) in entries {
            // Library i is always unit i + 1. Keep the outer launcher last.
            unit.library = Some(self.dependencies.len());
            self.units.insert(self.dependencies.len() + 1, unit);
            self.dependencies.push(dependency);
        }
    }
}

impl Archives {
    pub(super) fn manifest_entries(
        &mut self,
        application: &Path,
        target: JavaVersion,
        manifest: &Manifest,
        scope: Scope,
    ) -> Result<Vec<(Unit, Dependency)>> {
        let mut entries = Vec::new();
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
        extend(&mut pending, &root, manifest);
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
            let Some((mut unit, dependency)) = self.open_local(path, directory, target, None)
            else {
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
            entries.push((unit, dependency));
        }
        Ok(entries)
    }
}

// The parent and child loaders have separate URL order and class identity,
// but a physical file needs just one snapshot during deployment analysis.
#[derive(Default)]
pub(super) struct Archives {
    paths: HashMap<PathBuf, Library>,
    // Sorted by content within each length. Bytes shares the cursor's
    // allocation, so this index does not keep a second copy of a JAR.
    contents: HashMap<u64, Vec<(Bytes, Library)>>,
}

enum Snapshot {
    Shared(Library),
    Fresh(Bytes),
}

impl Archives {
    pub(super) fn library(&mut self, path: &Path) -> Result<Option<Library>> {
        if !path.is_file() {
            return Ok(None);
        }
        let key = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        if let Some(archive) = self.paths.get(&key) {
            return Ok(Some(archive.clone()));
        }
        let mut file =
            fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
        let size = file.metadata()?.len();
        let snapshot = self
            .read_snapshot(&mut file, size)
            .with_context(|| format!("reading {}", path.display()))?;
        // A filesystem read failure is an error. An unreadable ZIP, including
        // a truncated central directory, is skipped by the class loader.
        let Ok(archive) = self.open_snapshot(snapshot) else {
            return Ok(None);
        };
        self.paths.insert(key, archive.clone());
        Ok(Some(archive))
    }

    pub(super) fn open_bytes(&mut self, data: Bytes) -> zip::result::ZipResult<Library> {
        let bucket = self.contents.entry(data.len() as u64).or_default();
        match bucket.binary_search_by(|(bytes, _)| bytes.cmp(&data)) {
            Ok(i) => Ok(bucket[i].1.clone()),
            Err(i) => {
                let library = Library::new(Cursor::new(data.clone()))?;
                bucket.insert(i, (data, library.clone()));
                Ok(library)
            }
        }
    }

    pub(super) fn open_reader(
        &mut self,
        reader: &mut impl Read,
        size: u64,
    ) -> zip::result::ZipResult<Library> {
        let snapshot = self.read_snapshot(reader, size)?;
        self.open_snapshot(snapshot)
    }

    fn open_snapshot(&mut self, snapshot: Snapshot) -> zip::result::ZipResult<Library> {
        match snapshot {
            Snapshot::Shared(library) => Ok(library),
            Snapshot::Fresh(data) => self.open_bytes(data),
        }
    }

    // Compare through EOF, including the ZIP reader's final integrity check.
    // The candidates share the prefix already read, so their next chunks are
    // sorted as well. A mismatch needs just one copy of the shared prefix.
    fn read_snapshot(&self, reader: &mut impl Read, size: u64) -> std::io::Result<Snapshot> {
        let mut bytes = Vec::new();
        if let Some(mut candidates) = self
            .contents
            .get(&size)
            .map(Vec::as_slice)
            .filter(|b| !b.is_empty())
        {
            let mut offset = 0;
            let mut buffer = [0; 16384];
            loop {
                let n = match reader.read(&mut buffer) {
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    result => result?,
                };
                let (first, archive) = &candidates[0];
                if n == 0 && offset == first.len() {
                    return Ok(Snapshot::Shared(archive.clone()));
                }
                let chunk = &buffer[..n];
                if n != 0 && n <= first.len() - offset {
                    let end = offset + n;
                    if candidates.len() == 1 && &first[offset..end] == chunk {
                        offset = end;
                        continue;
                    }
                    let start = candidates.partition_point(|(data, _)| &data[offset..end] < chunk);
                    let rest = &candidates[start..];
                    let equal = rest.partition_point(|(data, _)| &data[offset..end] == chunk);
                    if equal != 0 {
                        candidates = &rest[..equal];
                        offset = end;
                        continue;
                    }
                }
                // The file may have changed length since metadata was read.
                bytes.reserve_exact(first.len());
                bytes.extend_from_slice(&first[..offset]);
                bytes.extend_from_slice(chunk);
                break;
            }
        } else {
            // Bound the initial allocation even for a forged member size.
            bytes.reserve_exact(size.min(32 * 1024 * 1024) as usize);
        }
        reader.read_to_end(&mut bytes)?;
        Ok(Snapshot::Fresh(Bytes::from(bytes)))
    }

    // Both the system and Boot child loaders ignore missing or unusable URLs.
    // Reuse a directory scan when Boot already enumerated its nested libraries.
    pub(super) fn open_local(
        &mut self,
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
        let archive = BinaryArchive::from_class_path(self.library(&path).ok()??, target).ok()?;
        let mut unit = archive.units.into_iter().next()?;
        unit.scope = Scope::Dependency;
        Some((unit, Dependency::Jar(archive.root?)))
    }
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
    root: PathBuf,
    // Keep the logical class path name even when its target has a different
    // name. Do not resolve an alias again when embedding the resource.
    aliases: HashMap<String, PathBuf>,
    // Directory resources follow the regular file indices. They are not
    // physical files and must not enter the class or module index.
    pub listings: Vec<Listing>,
}

impl Directory {
    pub(super) fn member(&self, name: &str) -> PathBuf {
        self.aliases
            .get(name)
            .cloned()
            .unwrap_or_else(|| self.root.join(name))
    }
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
    let canonical = fs::canonicalize(&root).ok();
    let root = canonical.clone().unwrap_or(root);
    // Track only the active branch. A sibling alias to a directory already
    // scanned under another name contributes a separate resource tree.
    let mut active = HashSet::new();
    let mut aliases = HashMap::new();
    let mut pending = vec![(root.clone(), Some(String::new()))];
    let mut names = Vec::new();
    while let Some((directory, prefix)) = pending.pop() {
        let Some(prefix) = prefix else {
            active.remove(&directory);
            continue;
        };
        let Ok(children) = fs::read_dir(&directory) else {
            continue;
        };
        active.insert(directory.clone());
        pending.push((directory, None));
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
            // Directory streams list names even for dangling links.
            listing.push(file_name.to_owned());
            let Ok(mut kind) = child.file_type() else {
                continue;
            };
            let mut path = child.path();
            if kind.is_symlink() {
                let Some(base) = canonical.as_ref() else {
                    continue;
                };
                let Ok(target) = fs::canonicalize(&path) else {
                    continue;
                };
                if !target.starts_with(base) {
                    continue;
                }
                let Ok(metadata) = fs::symlink_metadata(&target) else {
                    continue;
                };
                kind = metadata.file_type();
                path = target;
            }
            if kind.is_dir() && !active.contains(&path) {
                pending.push((path, Some(name)));
            } else if kind.is_file() {
                if path != root.join(&name) {
                    aliases.insert(name.clone(), path);
                }
                names.push(name);
            }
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
    (
        files,
        Directory {
            root,
            aliases,
            listings,
        },
    )
}
