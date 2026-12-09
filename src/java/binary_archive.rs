//! Class and resource indexing for JAR, WAR and Spring Boot executable archives.

mod modules;

pub use modules::{ModuleOptions, ModulePathJar};

use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap, HashSet},
    fmt,
    io::{Cursor, Read, Seek},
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
    /// The original member name in the ZIP, including any release prefix.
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

/// An archive and its distinct classpath units. Entry contents are read on demand.
pub struct BinaryArchive<R> {
    root: ZipArchive<R>,
    dependencies: Vec<ZipArchive<Cursor<Vec<u8>>>>,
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
        Ok(Self {
            root,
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
            manifest_class_path: Vec::new(),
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
        let manifest_class_path = manifest
            .get("Class-Path")
            .unwrap_or_default()
            .split_ascii_whitespace()
            .map(str::to_owned)
            .collect();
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
            dependencies.push(library);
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
            root,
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
        if let Some(library) = entry.library {
            let (bytes, stored, member) =
                read_resource(&mut self.dependencies[library], entry.index)?;
            // The application unit precedes the dependency units.
            let unit = &self.units[library + 1];
            Ok((bytes, stored, member, Some(&unit.path)))
        } else {
            let (bytes, stored, member) = read_resource(&mut self.root, entry.index)?;
            Ok((bytes, stored, member, None))
        }
    }

    pub fn read_entry(&mut self, unit: usize, entry: usize) -> Result<Vec<u8>> {
        self.with_entry(unit, entry, read_all)
    }

    /// Reads an exact ZIP member name without multi-release classpath selection.
    pub fn read_member(&mut self, unit: usize, archive_name: &str) -> Result<Vec<u8>> {
        self.with_member(unit, archive_name, |entry| read_all(entry))
    }

    pub(crate) fn with_member<T>(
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
        if let Some(library) = unit.library {
            read_entry(
                &mut self.dependencies[library]
                    .by_name(archive_name)
                    .with_context(read)?,
            )
            .with_context(read)
        } else {
            read_entry(&mut self.root.by_name(archive_name).with_context(read)?).with_context(read)
        }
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
        if let Some(library) = unit.library {
            load(
                &mut self.dependencies[library]
                    .by_index(entry.index)
                    .with_context(read)?,
            )
            .with_context(read)
        } else {
            load(&mut self.root.by_index(entry.index).with_context(read)?).with_context(read)
        }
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

fn read_resource<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    index: usize,
) -> Result<(Vec<u8>, bool, String)> {
    let mut file = archive.by_index(index)?;
    let stored = file.compression() == zip::CompressionMethod::Stored;
    let name = file.name().context("reading a resource name")?.into_owned();
    let bytes = read_all(&mut file).with_context(|| format!("reading resource {name}"))?;
    let bytes = if name.ends_with(".class") {
        super::classfile::declaration_stub(&bytes)
            .with_context(|| format!("building a virtual class for {name}"))?
    } else {
        bytes
    };
    Ok((bytes, stored, name))
}

pub(crate) trait ArchiveMember: Read {
    /// DOS timestamps have no time zone. Treat them as UTC in the deployment.
    fn modified_seconds(&self) -> Option<i64>;
}

impl<R: Read> ArchiveMember for zip::read::ZipFile<'_, R> {
    fn modified_seconds(&self) -> Option<i64> {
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
