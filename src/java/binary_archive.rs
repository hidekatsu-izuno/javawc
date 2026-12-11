//! Class and resource indexing for JAR, WAR and Spring Boot executable archives.

mod class_path;
mod modules;
mod signatures;

pub use modules::{ModuleOptions, ModulePathJar};

use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap, HashSet},
    fmt, fs,
    io::{Cursor, Read, Seek, SeekFrom, Write},
    path::PathBuf,
};

use anyhow::{Context, Result, bail, ensure};
use zip::ZipArchive;

use super::{JavaVersion, classfile::ModuleDescriptor, manifest::Manifest};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Jar,
    War,
    SpringBootJar,
    SpringBootWar,
}

impl fmt::Display for Kind {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::Jar => "JAR",
            Self::War => "WAR",
            Self::SpringBootJar => "Spring Boot executable JAR",
            Self::SpringBootWar => "Spring Boot executable WAR",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Application,
    Dependency,
    Provided,
    Launcher,
    WebRoot,
}

#[derive(Debug)]
pub struct Entry {
    /// The effective path relative to this classpath entry.
    pub name: String,
    /// The original member name in the classpath unit, including any release prefix.
    pub archive_name: String,
    pub release: Option<u32>,
    index: usize,
}

impl Entry {
    pub fn is_class(&self) -> bool {
        self.name.ends_with(".class")
    }
}

#[derive(Debug)]
pub struct Unit {
    pub path: String,
    pub scope: Scope,
    pub entries: Vec<Entry>,
    library: Option<usize>,
    pub(crate) manifest: Manifest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassVersion {
    pub major: u16,
    pub minor: u16,
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(crate) struct ResourceEntry {
    library: Option<usize>,
    index: usize,
}

#[derive(Default)]
pub(crate) struct ResourceNames {
    pub entries: Vec<ResourceEntry>,
    /// The system loader's entries form the prefix inherited by the application loader.
    pub system_count: usize,
}

enum Dependency {
    Jar(ZipArchive<Cursor<Vec<u8>>>),
    Directory(PathBuf),
}

/// An archive and its distinct classpath units. Entry contents are read on demand.
pub struct BinaryArchive<R> {
    release: u16,
    signing: HashMap<Option<usize>, Option<super::jar_signing::Plan>>,
    root: Option<ZipArchive<R>>,
    dependencies: Vec<Dependency>,
    units: Vec<Unit>,
    kind: Kind,
    main_class: Option<String>,
    start_class: Option<String>,
    manifest_class_path: Vec<String>,
    automatic_module_name: Option<String>,
    outer_resources: Vec<Entry>,
    named_modules: BTreeMap<usize, ModuleDescriptor>,
    module_reads: HashMap<String, HashSet<String>>,
    resolved_system_modules: Option<HashSet<&'static str>>,
    module_options: ModuleOptions,
}

impl<R: Read + Seek> BinaryArchive<R> {
    /// Open the root of an ordinary class-path JAR, including its
    /// multi-release view, without expanding nested application libraries.
    pub fn open_class_path(input: R, target: JavaVersion) -> Result<Self> {
        let mut root = ZipArchive::new(input).context("invalid class-path JAR")?;
        let manifest = manifest(&mut root)?;
        let multi_release = manifest
            .get("Multi-Release")
            .is_some_and(|value| value.eq_ignore_ascii_case("true"));
        let entries = index(&root, u32::from(target.release()), multi_release, |name| {
            Some(name)
        })?;
        let automatic_module_name = manifest.get("Automatic-Module-Name").map(str::to_owned);
        let manifest_class_path = class_path::entries(&manifest).map(str::to_owned).collect();
        Ok(Self {
            release: target.release(),
            signing: HashMap::new(),
            root: Some(root),
            dependencies: Vec::new(),
            units: vec![Unit {
                path: ".".to_owned(),
                scope: Scope::Application,
                entries,
                library: None,
                manifest,
            }],
            kind: Kind::Jar,
            main_class: None,
            start_class: None,
            manifest_class_path,
            automatic_module_name,
            outer_resources: Vec::new(),
            named_modules: BTreeMap::new(),
            module_reads: HashMap::new(),
            resolved_system_modules: None,
            module_options: ModuleOptions::default(),
        })
    }

    /// Set `war` for an input named .war, including a static-only WAR.
    pub fn open(input: R, target: JavaVersion, war: bool) -> Result<Self> {
        let mut root = ZipArchive::new(input).context("invalid JAR or WAR")?;
        let manifest = manifest(&mut root)?;
        let main_class = manifest.get("Main-Class").map(str::to_owned);
        let start_class = manifest.get("Start-Class").map(str::to_owned);
        let automatic_module_name = manifest.get("Automatic-Module-Name").map(str::to_owned);
        let manifest_class_path = class_path::entries(&manifest).map(str::to_owned).collect();
        let executable = main_class.as_deref().is_some_and(|name| {
            name.starts_with("org.springframework.boot.loader.") && name.ends_with("Launcher")
        });
        let mut boot_layout = false;
        let mut web_layout = war;
        for name in root.file_names() {
            let name = name.context("reading an archive member name")?;
            boot_layout |=
                name.starts_with("BOOT-INF/classes/") || name.starts_with("BOOT-INF/lib/");
            web_layout |= name.starts_with("WEB-INF/");
        }
        let kind = if boot_layout {
            Kind::SpringBootJar
        } else if web_layout {
            if executable {
                Kind::SpringBootWar
            } else {
                Kind::War
            }
        } else {
            Kind::Jar
        };
        let release = u32::from(target.release());
        let (prefix, lib_prefix) = match kind {
            Kind::Jar => ("", ""),
            Kind::War | Kind::SpringBootWar => ("WEB-INF/classes/", "WEB-INF/lib/"),
            Kind::SpringBootJar => ("BOOT-INF/classes/", "BOOT-INF/lib/"),
        };
        let boot = matches!(kind, Kind::SpringBootJar | Kind::SpringBootWar);
        let outer_resources = if boot {
            index(&root, release, multi_release(&manifest), |name| Some(name))?
        } else {
            Vec::new()
        };
        let provided = "WEB-INF/lib-provided/";
        let libraries = if kind == Kind::Jar {
            Vec::new()
        } else {
            nested_libraries(
                &mut root,
                &manifest,
                boot,
                lib_prefix,
                kind == Kind::SpringBootWar,
            )?
        };
        let mut units = vec![Unit {
            path: if prefix.is_empty() { "." } else { prefix }.into(),
            scope: Scope::Application,
            entries: index(
                &root,
                release,
                kind == Kind::Jar && multi_release(&manifest),
                |name| name.strip_prefix(prefix),
            )?,
            library: None,
            manifest,
        }];
        let mut dependencies = Vec::with_capacity(libraries.len());
        for (index_in_root, path) in libraries {
            let bytes = read(&mut root, index_in_root)
                .with_context(|| format!("reading nested JAR {path}"))?;
            let mut library = ZipArchive::new(Cursor::new(bytes))
                .with_context(|| format!("invalid nested JAR {path}"))?;
            let manifest = self::manifest(&mut library)
                .with_context(|| format!("reading manifest of {path}"))?;
            let mr = multi_release(&manifest);
            units.push(Unit {
                scope: if path.starts_with(provided) {
                    Scope::Provided
                } else {
                    Scope::Dependency
                },
                path,
                entries: index(&library, release, mr, |name| Some(name))?,
                library: Some(dependencies.len()),
                manifest,
            });
            dependencies.push(Dependency::Jar(library));
        }
        if kind != Kind::Jar {
            units.push(Unit {
                path: ".".into(),
                scope: if boot {
                    Scope::Launcher
                } else {
                    Scope::WebRoot
                },
                entries: index(&root, release, false, |name| {
                    (!name.starts_with(prefix)
                        && !is_library(name, lib_prefix, kind == Kind::SpringBootWar))
                    .then_some(name)
                })?,
                library: None,
                manifest: Manifest::default(),
            });
        }
        Ok(Self {
            release: target.release(),
            signing: HashMap::new(),
            root: Some(root),
            dependencies,
            units,
            kind,
            main_class,
            start_class,
            manifest_class_path,
            automatic_module_name,
            outer_resources,
            named_modules: BTreeMap::new(),
            module_reads: HashMap::new(),
            resolved_system_modules: None,
            module_options: ModuleOptions::default(),
        })
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }
    pub fn main_class(&self) -> Option<&str> {
        self.main_class.as_deref()
    }
    pub fn start_class(&self) -> Option<&str> {
        self.start_class.as_deref()
    }
    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    /// The explicit automatic module name in the root JAR manifest, if present.
    pub fn automatic_module_name(&self) -> Option<&str> {
        self.automatic_module_name.as_deref()
    }

    pub(crate) fn root_names(&self) -> impl Iterator<Item = Result<Cow<'_, str>>> {
        self.root
            .as_ref()
            .expect("root archive")
            .file_names()
            .map(|name| name.context("reading an archive member name"))
    }

    pub fn contains_classes(&self) -> bool {
        self.units.iter().any(|unit| {
            matches!(
                unit.scope,
                Scope::Application | Scope::Dependency | Scope::Provided
            ) && unit.entries.iter().any(Entry::is_class)
        })
    }

    pub(crate) fn classpath_class_names(&self) -> Vec<String> {
        self.units
            .iter()
            .filter(|unit| {
                matches!(
                    unit.scope,
                    Scope::Application | Scope::Dependency | Scope::Provided
                )
            })
            .flat_map(|unit| &unit.entries)
            .filter_map(|entry| entry.name.strip_suffix(".class"))
            .filter(|name| !name.is_empty() && *name != "module-info")
            .map(str::to_owned)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect()
    }
    pub fn manifest_class_path(&self) -> &[String] {
        &self.manifest_class_path
    }

    pub(crate) fn has_classpath_resource(&self, name: &str) -> bool {
        self.outer_resources.iter().any(|entry| entry.name == name)
            || self.units.iter().enumerate().any(|(index, unit)| {
                matches!(
                    unit.scope,
                    Scope::Application | Scope::Dependency | Scope::Provided
                ) && !self.named_modules.contains_key(&index)
                    && unit.entries.iter().any(|entry| entry.name == name)
            })
    }

    pub(crate) fn resource_names(&self) -> BTreeMap<Vec<u16>, ResourceNames> {
        let mut resources = BTreeMap::<Vec<u16>, ResourceNames>::new();
        let boot = matches!(self.kind, Kind::SpringBootJar | Kind::SpringBootWar);
        let mut add = |entry: &Entry, library, system| {
            if entry.name.ends_with(".java") {
                return;
            }
            let position = ResourceEntry {
                library,
                index: entry.index,
            };
            let names = resources
                .entry(entry.name.encode_utf16().collect())
                .or_default();
            names.entries.push(position);
            names.system_count += usize::from(system);
        };
        for entry in &self.outer_resources {
            // The launcher is the parent of Spring Boot's application loader.
            add(entry, None, true);
        }
        for unit in &self.units {
            if matches!(
                unit.scope,
                Scope::Application | Scope::Dependency | Scope::Provided
            ) {
                for entry in &unit.entries {
                    add(entry, unit.library, !boot);
                }
            }
        }
        resources
    }

    pub(crate) fn read_resource(
        &mut self,
        entry: ResourceEntry,
    ) -> Result<(Vec<u8>, bool, String, Option<&str>)> {
        let (bytes, stored, member) = self.read_raw_resource(entry)?;
        let origin = entry
            .library
            .map(|library| self.units[library + 1].path.as_str());
        Ok((resource_bytes(&member, bytes)?, stored, member, origin))
    }

    fn read_raw_resource(&mut self, entry: ResourceEntry) -> Result<(Vec<u8>, bool, String)> {
        let (bytes, stored, name) = if let Some(library) = entry.library {
            // The application unit precedes the dependency units.
            let unit = &self.units[library + 1];
            match &mut self.dependencies[library] {
                Dependency::Jar(jar) => read_raw_resource(jar, entry.index),
                Dependency::Directory(directory) => {
                    let name = &unit.entries[entry.index].archive_name;
                    let path = directory.join(name);
                    let bytes = fs::read(&path)
                        .with_context(|| format!("reading resource {}", path.display()))?;
                    Ok((bytes, true, name.clone()))
                }
            }
        } else {
            read_raw_resource(self.root.as_mut().expect("root archive"), entry.index)
        }?;
        self.verify_member(entry.library, &name, &bytes)?;
        Ok((bytes, stored, name))
    }

    pub(crate) fn binding_archive(&mut self) -> Result<Option<Vec<u8>>> {
        let suffix = ".class".encode_utf16().collect::<Vec<_>>();
        let entries = self
            .resource_names()
            .into_iter()
            .filter_map(|(name, entries)| name.ends_with(&suffix).then_some(entries.entries))
            .flatten();
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let mut included = HashSet::new();
        for entry in entries {
            let (body, _, _) = self.read_raw_resource(entry)?;
            let digest = openssl::sha::sha256(&body);
            if included.insert(digest) {
                archive.start_file(crate::wasm::dynamic_class::binding_member(&digest), options)?;
                archive.write_all(&body)?;
            }
        }
        if included.is_empty() {
            return Ok(None);
        }
        Ok(Some(archive.finish()?.into_inner()))
    }

    pub(crate) fn linkage_namespace(&mut self) -> Result<[u8; 32]> {
        let mut input = self.root.take().expect("root archive").into_inner();
        let digest = (|| -> std::io::Result<_> {
            input.seek(SeekFrom::Start(0))?;
            let mut digest = openssl::sha::Sha256::new();
            let mut buffer = [0; 16384];
            loop {
                let count = input.read(&mut buffer)?;
                if count == 0 {
                    return Ok(digest.finish());
                }
                digest.update(&buffer[..count]);
            }
        })();
        self.root = Some(ZipArchive::new(input).context("reopening the application archive")?);
        Ok(digest.context("hashing the application archive for Wasm class linkage")?)
    }

    pub(crate) fn resource_is_zip(&self, entry: ResourceEntry) -> bool {
        entry
            .library
            .is_none_or(|library| matches!(self.dependencies[library], Dependency::Jar(_)))
    }

    pub(crate) fn resource_archives(&mut self) -> Result<Vec<(Option<String>, Vec<u8>)>> {
        let mut input = self.root.take().expect("root archive").into_inner();
        let mut bytes = Vec::new();
        let copied = input
            .seek(SeekFrom::Start(0))
            .and_then(|_| input.read_to_end(&mut bytes));
        self.root = Some(ZipArchive::new(input).context("reopening the root resource archive")?);
        copied.context("copying the root resource archive")?;
        let mut archives = vec![(None, bytes)];
        for (index, dependency) in self.dependencies.iter().enumerate() {
            if let Dependency::Jar(jar) = dependency {
                let name = self.units[index + 1].path.clone();
                archives.push((Some(name), jar.clone().into_inner().into_inner()));
            }
        }
        Ok(archives)
    }

    pub fn read_entry(&mut self, unit: usize, entry: usize) -> Result<Vec<u8>> {
        let bytes = self.with_entry(unit, entry, read_all)?;
        self.verify_entry(unit, entry, &bytes)?;
        Ok(bytes)
    }

    /// Reads an exact member name without multi-release classpath selection.
    pub fn read_member(&mut self, unit: usize, archive_name: &str) -> Result<Vec<u8>> {
        self.read_member_with_modified(unit, archive_name)
            .map(|(bytes, _)| bytes)
    }

    pub(crate) fn target_release(&self) -> u16 {
        self.release
    }

    pub(crate) fn read_member_with_modified(
        &mut self,
        unit: usize,
        archive_name: &str,
    ) -> Result<(Vec<u8>, Option<i64>)> {
        let (bytes, modified) = self.with_member(unit, archive_name, |entry| {
            let bytes = read_all(entry)?;
            Ok((bytes, entry.modified_seconds()))
        })?;
        self.verify_member(self.units[unit].library, archive_name, &bytes)?;
        Ok((bytes, modified))
    }

    fn with_member<T>(
        &mut self,
        unit: usize,
        archive_name: &str,
        read_entry: impl FnOnce(&mut dyn ArchiveMember) -> Result<T>,
    ) -> Result<T> {
        let unit = self
            .units
            .get(unit)
            .context("archive unit index out of bounds")?;
        let read = || -> String { format!("reading {archive_name} in {}", unit.path) };
        match unit.library.map(|library| &mut self.dependencies[library]) {
            Some(Dependency::Jar(jar)) => {
                read_entry(&mut jar.by_name(archive_name).with_context(read)?)
            }
            Some(Dependency::Directory(directory)) => {
                ensure!(
                    unit.entries
                        .binary_search_by(|entry| entry.name.as_str().cmp(archive_name))
                        .is_ok(),
                    "member {archive_name} is absent from {}",
                    unit.path,
                );
                let mut file = fs::File::open(directory.join(archive_name)).with_context(read)?;
                read_entry(&mut file)
            }
            None => read_entry(
                &mut self
                    .root
                    .as_mut()
                    .expect("root archive")
                    .by_name(archive_name)
                    .with_context(read)?,
            ),
        }
        .with_context(read)
    }

    /// Reads the classfile header for reporting the major and minor version.
    pub fn class_version(&mut self, unit: usize, entry: usize) -> Result<ClassVersion> {
        self.with_entry(unit, entry, |file| {
            let mut header = [0; 8];
            file.read_exact(&mut header)?;
            ensure!(
                header[..4] == [0xca, 0xfe, 0xba, 0xbe],
                "invalid classfile magic"
            );
            Ok(ClassVersion {
                minor: u16::from_be_bytes([header[4], header[5]]),
                major: u16::from_be_bytes([header[6], header[7]]),
            })
        })
    }

    fn with_entry<T>(
        &mut self,
        unit: usize,
        entry: usize,
        load: impl FnOnce(&mut dyn Read) -> Result<T>,
    ) -> Result<T> {
        let unit = self
            .units
            .get(unit)
            .context("archive unit index out of bounds")?;
        let entry = unit
            .entries
            .get(entry)
            .context("archive entry index out of bounds")?;
        let read = || format!("reading {} in {}", entry.archive_name, unit.path);
        match unit.library.map(|library| &mut self.dependencies[library]) {
            Some(Dependency::Jar(jar)) => load(&mut jar.by_index(entry.index).with_context(read)?),
            Some(Dependency::Directory(directory)) => {
                load(&mut fs::File::open(directory.join(&entry.archive_name)).with_context(read)?)
            }
            None => load(
                &mut self
                    .root
                    .as_mut()
                    .expect("root archive")
                    .by_index(entry.index)
                    .with_context(read)?,
            ),
        }
        .with_context(read)
    }
}

fn manifest<R: Read + Seek>(archive: &mut ZipArchive<R>) -> Result<Manifest> {
    let mut index = None;
    for (position, name) in archive.file_names().enumerate() {
        if name
            .context("reading an archive member name")?
            .eq_ignore_ascii_case("META-INF/MANIFEST.MF")
        {
            index = Some(position);
            break;
        }
    }
    Ok(match index {
        Some(index) => Manifest::parse(&read(archive, index)?),
        None => Manifest::default(),
    })
}

fn multi_release(manifest: &Manifest) -> bool {
    manifest
        .get("Multi-Release")
        .is_some_and(|value| value.eq_ignore_ascii_case("true"))
}

fn nested_libraries<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    manifest: &Manifest,
    boot: bool,
    prefix: &str,
    provided: bool,
) -> Result<Vec<(usize, String)>> {
    let mut candidates = Vec::new();
    for (index, name) in archive.file_names().enumerate() {
        let name = name.context("reading a nested JAR member name")?;
        if is_library(&name, prefix, provided) {
            candidates.push((index, name.into_owned()));
        }
    }
    if !boot {
        return Ok(candidates);
    }
    let default = if provided {
        "WEB-INF/classpath.idx"
    } else {
        "BOOT-INF/classpath.idx"
    };
    let index = manifest
        .get("Spring-Boot-Classpath-Index")
        .and_then(|path| archive.index_for_name(path))
        .or_else(|| archive.index_for_name(default));
    if let Some(index) = index {
        let bytes = read(archive, index)?;
        let text =
            std::str::from_utf8(&bytes).context("invalid UTF-8 in Spring Boot classpath index")?;
        let mut order = BTreeMap::new();
        for line in text.lines().filter(|line| !line.is_empty()) {
            let Some(path) = line
                .strip_prefix("- \"")
                .and_then(|path| path.strip_suffix('"'))
            else {
                bail!("invalid Spring Boot classpath index entry {line:?}");
            };
            let next = order.len();
            ensure!(
                order.insert(path, next).is_none(),
                "duplicate entry {path:?} in Spring Boot classpath index"
            );
        }
        // The loader first adds URLs found in the archive that are absent from the index.
        candidates
            .sort_by_key(|(_, path)| order.get(path.as_str()).map(|rank| rank + 1).unwrap_or(0));
    }
    Ok(candidates)
}

fn is_library(name: &str, prefix: &str, provided: bool) -> bool {
    name.ends_with(".jar")
        && (name.starts_with(prefix) || provided && name.starts_with("WEB-INF/lib-provided/"))
}

fn index<R: Read + Seek>(
    archive: &ZipArchive<R>,
    target: u32,
    mr: bool,
    select: impl for<'a> Fn(&'a str) -> Option<&'a str>,
) -> Result<Vec<Entry>> {
    let mut selected = BTreeMap::<String, Entry>::new();
    for (index, archive_name) in archive.file_names().enumerate() {
        let archive_name = archive_name.context("reading an archive member name")?;
        let Some(path) =
            select(&archive_name).filter(|path| !path.is_empty() && !path.ends_with('/'))
        else {
            continue;
        };
        let (name, release) = effective_path(path, mr, target);
        let Some(name) = name else { continue };
        if selected
            .get(name)
            .is_some_and(|current| current.release >= release)
        {
            continue;
        }
        selected.insert(
            name.to_owned(),
            Entry {
                name: name.to_owned(),
                archive_name: archive_name.into_owned(),
                release,
                index,
            },
        );
    }
    Ok(selected.into_values().collect())
}

fn effective_path(path: &str, mr: bool, target: u32) -> (Option<&str>, Option<u32>) {
    let Some(versioned) = path.strip_prefix("META-INF/versions/") else {
        return (Some(path), None);
    };
    if let Some((number, name)) = versioned.split_once('/')
        && mr
        && !number.starts_with('0')
        && number.bytes().all(|byte| byte.is_ascii_digit())
        && let Ok(release) = number.parse::<u32>()
        && (9..=target).contains(&release)
        && !name.is_empty()
        && !name.starts_with("META-INF/")
    {
        (Some(name), Some(release))
    } else {
        (None, None)
    }
}

fn read<R: Read + Seek>(archive: &mut ZipArchive<R>, index: usize) -> Result<Vec<u8>> {
    read_all(&mut archive.by_index(index)?)
}

fn read_raw_resource<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    index: usize,
) -> Result<(Vec<u8>, bool, String)> {
    let mut file = archive.by_index(index)?;
    let stored = file.compression() == zip::CompressionMethod::Stored;
    let name = file.name().context("reading a resource name")?.into_owned();
    let bytes = read_all(&mut file).with_context(|| format!("reading resource {name}"))?;
    Ok((bytes, stored, name))
}

fn resource_bytes(name: &str, bytes: Vec<u8>) -> Result<Vec<u8>> {
    if name.ends_with(".class") {
        super::classfile::bound_declaration_stub(&bytes)
            .with_context(|| format!("building a virtual class for {name}"))
    } else {
        Ok(bytes)
    }
}

pub(crate) trait ArchiveMember: Read {
    /// Modification time in Unix seconds.
    fn modified_seconds(&self) -> Option<i64>;
}

impl ArchiveMember for fs::File {
    fn modified_seconds(&self) -> Option<i64> {
        self.metadata()
            .ok()?
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs()
            .try_into()
            .ok()
    }
}

impl<R: Read> ArchiveMember for zip::read::ZipFile<'_, R> {
    fn modified_seconds(&self) -> Option<i64> {
        // DOS timestamps have no time zone. Treat them as UTC in the deployment.
        let date = self.last_modified()?;
        let date = jiff::civil::DateTime::new(
            i16::try_from(date.year()).ok()?,
            date.month() as i8,
            date.day() as i8,
            date.hour() as i8,
            date.minute() as i8,
            date.second() as i8,
            0,
        )
        .ok()?;
        Some(
            date.to_zoned_datetime(jiff::tz::TimeZone::UTC)
                .ok()?
                .timestamp()
                .as_second(),
        )
    }
}

fn read_all(entry: &mut dyn Read) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn derives_automatic_module_names_and_reads_service_configurations() {
        let jar = zip(&[
            (
                "META-INF/MANIFEST.MF",
                b"Manifest-Version: 1.0\r\nAutomatic-Module-Name: example.providers\r\n\r\n",
            ),
            ("providers/First.class", b""),
            ("providers/Second.class", b""),
            (
                "META-INF/services/api.Service",
                b" # comment\r\n providers.Second # second\r providers.First\n",
            ),
            ("META-INF/services/bad/name", b"ignored\n"),
        ]);
        let target = JavaVersion::Java11;
        let mut archive = BinaryArchive::open_class_path(Cursor::new(jar), target).unwrap();
        let name = archive
            .automatic_name("unrelated-name-1.0.jar", target)
            .unwrap();
        let descriptor = archive.read_automatic_module(name, target, false).unwrap();
        assert_eq!(descriptor.name, "example.providers");
        assert!(descriptor.automatic);
        assert_eq!(descriptor.exports, vec![("providers".into(), Vec::new())]);
        assert_eq!(
            descriptor.provides,
            vec![(
                "api/Service".into(),
                vec!["providers/Second".into(), "providers/First".into()]
            )]
        );

        let plain_jar = zip(&[("providers/First.class", b"")]);
        let plain = BinaryArchive::open_class_path(Cursor::new(plain_jar), target).unwrap();
        assert_eq!(
            plain
                .automatic_name("..example--providers-1.0-SNAPSHOT.jar", target)
                .unwrap(),
            "example.providers"
        );
        assert!(plain.automatic_name("example-2x.jar", target).is_err());
    }

    #[test]
    fn indexes_binary_deployments_and_preserves_resource_origins() {
        let java8 = b"\xca\xfe\xba\xbe\0\0\0\x34";
        let java17 = b"\xca\xfe\xba\xbe\0\0\0\x3d";
        let java21 = b"\xca\xfe\xba\xbe\0\0\0\x41";
        let multi = zip(&[
            (
                "META-INF/MANIFEST.MF",
                b"Manifest-Version: 1.0\r\nMulti-Release: TRUE\r\n\r\n",
            ),
            ("demo/Version.class", java8),
            ("META-INF/versions/17/demo/Version.class", java17),
            ("META-INF/versions/21/demo/Version.class", java21),
            ("META-INF/versions/17/version.txt", b"17"),
            ("version.txt", b"8"),
        ]);
        let other = zip(&[("version.txt", b"other")]);
        let fat = zip(&[
            ("META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\r\nMain-Class: org.springframework.boot.loader.launch.JarLauncher\r\nstart-class: demo.\r\n App\r\n\r\nName: ignored\r\nStart-Class: Wrong\r\n"),
            ("BOOT-INF/classes/demo/App.class", java17),
            ("BOOT-INF/classes/settings.bin", b"\x00\xff"),
            ("version.txt", b"parent"),
            ("ignored.java", b"source"),
            ("BOOT-INF/lib/multi.jar", &multi),
            ("BOOT-INF/lib/other.jar", &other),
            ("BOOT-INF/classpath.idx", b"- \"BOOT-INF/lib/other.jar\"\r\n- \"BOOT-INF/lib/multi.jar\"\r\n"),
        ]);
        let mut archive =
            BinaryArchive::open(Cursor::new(fat), JavaVersion::Java17, false).unwrap();
        assert_eq!(archive.kind(), Kind::SpringBootJar);
        assert_eq!(archive.start_class(), Some("demo.App"));
        assert_eq!(archive.units()[0].entries[0].name, "demo/App.class");
        assert_eq!(archive.read_entry(0, 1).unwrap(), b"\x00\xff");
        assert_eq!(archive.units()[1].path, "BOOT-INF/lib/other.jar");
        assert_eq!(archive.units()[2].path, "BOOT-INF/lib/multi.jar");
        assert_eq!(archive.read_entry(1, 0).unwrap(), b"other");
        assert_eq!(archive.read_entry(2, 2).unwrap(), b"17");
        let names = archive.resource_names();
        assert!(!names.contains_key(&"ignored.java".encode_utf16().collect::<Vec<_>>()));
        let versions = &names[&"version.txt".encode_utf16().collect::<Vec<_>>()];
        assert_eq!(versions.system_count, 1);
        let matches: Vec<_> = versions
            .entries
            .iter()
            .map(|&entry| {
                let (bytes, _, member, library) = archive.read_resource(entry).unwrap();
                (bytes, member, library.map(str::to_owned))
            })
            .collect();
        assert_eq!(
            matches,
            [
                (b"parent".to_vec(), "version.txt".into(), None),
                (
                    b"other".to_vec(),
                    "version.txt".into(),
                    Some("BOOT-INF/lib/other.jar".into())
                ),
                (
                    b"17".to_vec(),
                    "META-INF/versions/17/version.txt".into(),
                    Some("BOOT-INF/lib/multi.jar".into())
                )
            ]
        );
        assert_eq!(
            archive.class_version(2, 1).unwrap(),
            ClassVersion {
                major: 61,
                minor: 0
            }
        );
        assert_eq!(
            archive
                .read_member(2, "META-INF/versions/21/demo/Version.class")
                .unwrap(),
            java21
        );

        let war = zip(&[
            ("WEB-INF/classes/demo/App.class", java17),
            ("WEB-INF/lib/multi.jar", &multi),
            ("WEB-INF/lib-provided/other.jar", &other),
            ("WEB-INF/web.xml", b"<web-app/>"),
            ("index.html", b"Hello"),
        ]);
        let mut archive = BinaryArchive::open(Cursor::new(war), JavaVersion::Java8, true).unwrap();
        assert_eq!(archive.kind(), Kind::War);
        assert_eq!(archive.units()[2].scope, Scope::WebRoot);
        assert_eq!(archive.class_version(1, 1).unwrap().major, 52);
        assert!(
            archive.units()[2]
                .entries
                .iter()
                .any(|entry| entry.name == "index.html")
        );

        let war = zip(&[
            (
                "META-INF/MANIFEST.MF",
                b"Main-Class: org.springframework.boot.loader.WarLauncher\nStart-Class: demo.App\n",
            ),
            ("WEB-INF/classes/demo/App.class", java17),
            ("WEB-INF/lib-provided/other.jar", &other),
        ]);
        let archive = BinaryArchive::open(Cursor::new(war), JavaVersion::Java21, true).unwrap();
        assert_eq!(archive.kind(), Kind::SpringBootWar);
        assert_eq!(archive.units()[1].scope, Scope::Provided);

        let mut jar = BinaryArchive::open(Cursor::new(multi), JavaVersion::Java25, false).unwrap();
        assert_eq!(jar.kind(), Kind::Jar);
        assert_eq!(jar.class_version(0, 1).unwrap().major, 65);
    }

    #[test]
    fn resolves_local_manifest_class_path_in_java_loader_order() {
        let directory = tempfile::tempdir().unwrap();
        let deployment = directory.path();
        std::fs::create_dir(deployment.join("lib")).unwrap();
        let manifest = "META-INF/MANIFEST.MF";
        let resource = "deployment.txt";
        let root = zip(&[
            (manifest, b"Class-Path: missing.jar corrupt.jar lib/first%20jar.jar last.zip middle.jar lib https://example.invalid/remote.jar\r\n\r\n"),
            (resource, b"root"),
        ]);
        let first = zip(&[
            (manifest, b"Class-Path: ../middle.jar ../app.jar\r\n\r\n"),
            (resource, b"first"),
        ]);
        let middle = zip(&[
            (
                manifest,
                b"Multi-Release: true\r\nClass-Path: lib/first%20jar.jar#unused\r\n\r\n",
            ),
            (resource, b"middle base"),
            ("META-INF/versions/17/deployment.txt", b"middle 17"),
        ]);
        let last = zip(&[(resource, b"last")]);
        for (name, content) in [
            ("app.jar", root),
            ("lib/first jar.jar", first),
            ("middle.jar", middle),
            ("last.zip", last),
            ("corrupt.jar", b"invalid ZIP".to_vec()),
        ] {
            std::fs::write(deployment.join(name), content).unwrap();
        }
        let path = deployment.join("app.jar");
        for (target, version) in [
            (JavaVersion::Java8, b"middle base".as_slice()),
            (JavaVersion::Java17, b"middle 17".as_slice()),
        ] {
            let file = std::fs::File::open(&path).unwrap();
            let mut archive = BinaryArchive::open(file, target, false).unwrap();
            archive.resolve_manifest_class_path(&path, target).unwrap();
            let order: Vec<_> = archive
                .units
                .iter()
                .map(|unit| unit.path.as_str())
                .collect();
            let first_path = std::path::Path::new("lib").join("first jar.jar");
            assert_eq!(
                order,
                [".", first_path.to_str().unwrap(), "middle.jar", "last.zip"]
            );
            let name: Vec<_> = resource.encode_utf16().collect();
            let names = archive.resource_names();
            assert_eq!(names[&name].system_count, 4);
            let contents: Vec<_> = names[&name]
                .entries
                .iter()
                .map(|&entry| archive.read_resource(entry).unwrap().0)
                .collect();
            assert_eq!(contents, [b"root".as_slice(), b"first", version, b"last"]);
        }
    }

    #[test]
    fn indexes_manifest_class_path_directories_as_separate_units() {
        let deployment = tempfile::tempdir().unwrap();
        let root = deployment.path();
        let directory = root.join("class files");
        let manifest = "META-INF/MANIFEST.MF";
        let resource = "settings/choice.txt";
        for path in ["settings", "META-INF/versions/17/settings", "demo"] {
            std::fs::create_dir_all(directory.join(path)).unwrap();
        }
        let path = root.join("app.jar");
        std::fs::write(
            &path,
            zip(&[(
                manifest,
                b"Class-Path: class%20files/ tail.jar class%20files/\r\n\r\n",
            )]),
        )
        .unwrap();
        std::fs::write(root.join("tail.jar"), zip(&[(resource, b"jar")])).unwrap();
        std::fs::write(root.join("ignored.jar"), zip(&[(resource, b"ignored")])).unwrap();
        for (name, contents) in [
            (
                manifest,
                b"Class-Path: ignored.jar\r\nMulti-Release: true\r\n\r\n".as_slice(),
            ),
            (resource, b"directory"),
            ("META-INF/versions/17/settings/choice.txt", b"raw"),
            ("demo/DirectoryClass.class", b"\xca\xfe\xba\xbe\0\0\0\x34"),
        ] {
            std::fs::write(directory.join(name), contents).unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&directory, directory.join("cycle")).unwrap();

        let target = JavaVersion::Java25;
        let file = std::fs::File::open(&path).unwrap();
        let mut archive = BinaryArchive::open(file, target, false).unwrap();
        archive.resolve_manifest_class_path(&path, target).unwrap();
        let units: Vec<_> = archive
            .units
            .iter()
            .map(|unit| unit.path.as_str())
            .collect();
        assert_eq!(units, [".", "class files/", "tail.jar"]);
        assert_eq!(archive.classpath_class_names(), ["demo/DirectoryClass"]);
        assert_eq!(archive.class_version(1, 2).unwrap().major, 52);
        assert_eq!(
            archive
                .read_member(1, "META-INF/versions/17/settings/choice.txt")
                .unwrap(),
            b"raw"
        );
        assert!(archive.read_member(1, "../tail.jar").is_err());
        let resources = archive.resource_names();
        let cycle: Vec<_> = "cycle/settings/choice.txt".encode_utf16().collect();
        assert!(!resources.contains_key(&cycle));
        let name: Vec<_> = resource.encode_utf16().collect();
        let names = &resources[&name];
        assert_eq!(names.system_count, 2);
        let directory = archive.read_resource(names.entries[0]).unwrap();
        assert_eq!(
            directory,
            (
                b"directory".to_vec(),
                true,
                resource.into(),
                Some("class files/")
            )
        );
        assert_eq!(archive.read_resource(names.entries[1]).unwrap().0, b"jar");
    }

    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        use zip::write::SimpleFileOptions;

        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for &(name, contents) in files {
            writer
                .start_file(name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(contents).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }
}
