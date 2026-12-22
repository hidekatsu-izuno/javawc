//! Runtime parsing of the JVM binary form of a module declaration.

use std::collections::{BTreeSet, HashSet};

use anyhow::{Context, Result, ensure};

use super::classfile::module::{MANDATED, RequiresMetadata, STATIC_PHASE, TRANSITIVE};

pub mod version;
use super::{
    JavaVersion,
    classfile::{ClassFile, MODULE, ModuleDescriptor, SYNTHETIC},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(i32)]
pub enum DirectiveKind {
    Requires,
    Exports,
    Opens,
    Provides,
}

impl DirectiveKind {
    pub const ALL: [Self; 4] = [Self::Requires, Self::Exports, Self::Opens, Self::Provides];

    pub fn from_id(id: i32) -> Option<Self> {
        Self::ALL.get(usize::try_from(id).ok()?).copied()
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct Directive {
    pub name: String,
    pub flags: u16,
    pub version: Option<String>,
    pub members: Vec<String>,
}

impl ModuleDescriptor {
    pub(crate) fn directives(&self, kind: DirectiveKind) -> Vec<Directive> {
        match kind {
            DirectiveKind::Requires => self
                .requires
                .iter()
                .map(|(name, transitive)| {
                    let metadata = self.file.requires.get(name);
                    let mut flags =
                        metadata.map_or(0, |metadata| metadata.flags & (SYNTHETIC | MANDATED));
                    if *transitive {
                        flags |= TRANSITIVE;
                    }
                    if self.static_requires.contains(name) {
                        flags |= STATIC_PHASE;
                    }
                    if self.automatic && name == "java.base" {
                        flags |= MANDATED;
                    }
                    Directive {
                        name: name.clone(),
                        flags,
                        version: metadata.and_then(|entry| entry.version.clone()),
                        members: Vec::new(),
                    }
                })
                .collect(),
            DirectiveKind::Exports | DirectiveKind::Opens if self.automatic => Vec::new(),
            DirectiveKind::Exports | DirectiveKind::Opens => {
                let (entries, modifiers) = if kind == DirectiveKind::Exports {
                    (&self.exports, &self.file.exports_flags)
                } else {
                    (&self.opens, &self.file.opens_flags)
                };
                entries
                    .iter()
                    .map(|(package, targets)| {
                        let mut members = targets.clone();
                        members.sort_unstable_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
                        Directive {
                            name: package.clone(),
                            flags: modifiers.get(package).copied().unwrap_or(0)
                                & (SYNTHETIC | MANDATED),
                            version: None,
                            members,
                        }
                    })
                    .collect()
            }
            DirectiveKind::Provides => self
                .provides
                .iter()
                .map(|(service, providers)| Directive {
                    name: service.replace('/', "."),
                    flags: 0,
                    version: None,
                    members: providers
                        .iter()
                        .map(|name| name.replace('/', "."))
                        .collect(),
                })
                .collect(),
        }
    }
}

#[derive(Clone)]
pub struct ParsedModule(pub(crate) ModuleDescriptor);

impl ParsedModule {
    pub fn is_automatic(&self) -> bool { self.0.automatic }

    pub fn with_packages(mut self, packages: BTreeSet<String>) -> Result<Self> {
        ensure!(self.0.packages.is_subset(&packages), "missing module package");
        self.0.packages = packages;
        self.0.file.packages_declared = true;
        Ok(self)
    }

    pub fn proxy(name: String, concealed: String, shared: bool) -> Self {
        let base = "java.base".to_owned();
        let mut module = ModuleDescriptor {
            packages: [concealed].into(),
            requires: vec![(base.clone(), false)],
            name,
            ..ModuleDescriptor::default()
        };
        if shared {
            module.packages.insert(module.name.clone());
            module.exports.push((module.name.clone(), Vec::new()));
        }
        module.file.flags = SYNTHETIC;
        module.file.packages_declared = true;
        module.file.requires.insert(
            base,
            RequiresMetadata {
                flags: MANDATED,
                version: None,
            },
        );
        Self(module)
    }

    /// Parse one descriptor, returning the number of bytes it occupies.
    pub fn read(bytes: &[u8], target: JavaVersion, preview: bool) -> Result<(Self, usize)> {
        let (file, consumed) = ClassFile::read_prefix(bytes, target, preview, false)?;
        ensure!(
            file.access == MODULE,
            "module-info.class must declare ACC_MODULE"
        );
        let major = file.version.major;
        let mut module = file.module.context("Module attribute is missing")?;
        validate_directives(&module, major, target)?;

        let mut required: BTreeSet<_> = module
            .exports
            .iter()
            .chain(&module.opens)
            .map(|(package, _)| package.clone())
            .collect();
        for class in module
            .provides
            .iter()
            .flat_map(|(_, providers)| providers)
            .chain(module.file.main_class.iter())
        {
            let (package, _) = class
                .rsplit_once('/')
                .context("module class is in an unnamed package")?;
            required.insert(package.replace('/', "."));
        }
        if module.file.packages_declared {
            ensure!(
                required.is_subset(&module.packages),
                "ModulePackages omits a declared package"
            );
        } else {
            module.packages = required;
        }
        Ok((Self(module), consumed))
    }

    pub fn name(&self) -> &str {
        &self.0.name
    }
    pub fn is_open(&self) -> bool {
        self.0.open
    }
    pub fn has_package_list(&self) -> bool {
        self.0.file.packages_declared
    }
    pub fn packages(&self) -> &BTreeSet<String> {
        &self.0.packages
    }
    pub fn uses(&self) -> &[String] {
        &self.0.uses
    }
    pub fn version(&self) -> Option<&str> {
        self.0.file.version.as_deref()
    }
    pub fn main_class(&self) -> Option<&str> {
        self.0.file.main_class.as_deref()
    }
    pub fn file_flags(&self) -> u16 {
        self.0.file.flags
    }
    pub fn directives(&self, kind: DirectiveKind) -> Vec<Directive> {
        self.0.directives(kind)
    }
}

fn validate_directives(module: &ModuleDescriptor, major: u16, target: JavaVersion) -> Result<()> {
    let mut seen = HashSet::new();
    for (name, _) in &module.requires {
        ensure!(
            name != &module.name && seen.insert(name),
            "invalid requires directive for {name}"
        );
    }
    if module.name == "java.base" {
        ensure!(
            module.requires.is_empty(),
            "java.base has a requires directive"
        );
    } else {
        let (_, transitive) = module
            .requires
            .iter()
            .find(|(name, _)| name == "java.base")
            .context("requires java.base is missing")?;
        if target >= JavaVersion::Java21 {
            ensure!(
                module
                    .file
                    .requires
                    .get("java.base")
                    .is_none_or(|entry| entry.flags & SYNTHETIC == 0),
                "requires java.base is synthetic"
            );
        }
        if major >= 54 {
            ensure!(
                !module.static_requires.contains("java.base"),
                "requires java.base is static"
            );
            ensure!(
                !transitive || target >= JavaVersion::Java25,
                "requires java.base is transitive"
            );
        }
    }
    ensure!(
        !module.open || module.opens.is_empty(),
        "an open module contains opens directives"
    );
    for entries in [&module.exports, &module.opens] {
        seen.clear();
        for (package, targets) in entries {
            ensure!(
                seen.insert(package),
                "duplicate package directive for {package}"
            );
            let mut modules = HashSet::new();
            ensure!(
                targets.iter().all(|target| modules.insert(target)),
                "duplicate target of {package}"
            );
        }
    }
    seen.clear();
    ensure!(
        module.uses.iter().all(|service| seen.insert(service)),
        "duplicate uses directive"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::java::{compiler::emit::write_platform_module, platform::system_modules};

    #[test]
    fn reads_one_module_and_derives_packages_when_absent() {
        let target = JavaVersion::Java25;
        let mut descriptor =
            system_modules(target.release()).unwrap().descriptors["java.net.http"].clone();
        descriptor.packages.clear();
        let mut bytes = write_platform_module(&descriptor, target.release()).unwrap();
        let length = bytes.len();
        bytes.extend([0x41, 0x42]);
        let (module, consumed) = ParsedModule::read(&bytes, target, false).unwrap();
        assert_eq!(consumed, length);
        assert_eq!(module.name(), "java.net.http");
        assert!(!module.has_package_list());
        assert!(module.packages().contains("java.net.http"));
        assert!(ClassFile::read(&bytes, target, false).is_err());

        descriptor.packages.insert("other.package".into());
        let bytes = write_platform_module(&descriptor, target.release()).unwrap();
        assert!(ParsedModule::read(&bytes, target, false).is_err());
    }
}
