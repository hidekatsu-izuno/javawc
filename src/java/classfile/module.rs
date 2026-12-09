use std::collections::{BTreeSet, HashMap, HashSet};

use anyhow::{Result, bail, ensure};

use super::{Constant, Pool, Reader};

pub(crate) const OPEN: u16 = 0x0020;
pub(crate) const TRANSITIVE: u16 = 0x0020;
pub(crate) const STATIC_PHASE: u16 = 0x0040;
pub(crate) const MANDATED: u16 = 0x8000;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ModuleFileMetadata {
    pub flags: u16,
    pub version: Option<String>,
    pub main_class: Option<String>,
    pub packages_declared: bool,
    pub requires: HashMap<String, RequiresMetadata>,
    pub exports_flags: HashMap<String, u16>,
    pub opens_flags: HashMap<String, u16>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RequiresMetadata {
    pub flags: u16,
    pub version: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ModuleDescriptor {
    pub name: String,
    pub automatic: bool,
    pub open: bool,
    pub packages: BTreeSet<String>,
    pub requires: Vec<(String, bool)>,
    pub static_requires: HashSet<String>,
    pub exports: Vec<(String, Vec<String>)>,
    pub opens: Vec<(String, Vec<String>)>,
    pub uses: Vec<String>,
    pub provides: Vec<(String, Vec<String>)>,
    pub file: ModuleFileMetadata,
}

impl ModuleDescriptor {
    pub fn exports_at_runtime(&self, package: &str, to: &str) -> bool {
        self.opens_at_runtime(package, to) || grants(&self.exports, package, to)
    }

    pub fn opens_at_runtime(&self, package: &str, to: &str) -> bool {
        self.automatic || self.open || grants(&self.opens, package, to)
    }
}

fn grants(packages: &[(String, Vec<String>)], package: &str, to: &str) -> bool {
    packages.iter().any(|(name, targets)| {
        name == package && (targets.is_empty() || targets.iter().any(|target| target == to))
    })
}

pub(super) fn read(pool: &Pool, input: &mut Reader<'_>) -> Result<ModuleDescriptor> {
    let name = module_name(pool, input.u16()?)?;
    let flags = input.u16()?;
    let open = flags & OPEN != 0;
    let mut file = ModuleFileMetadata {
        flags: flags & !OPEN,
        version: version(pool, input)?,
        ..ModuleFileMetadata::default()
    };
    let mut requires = Vec::new();
    let mut static_requires = HashSet::new();
    for _ in 0..input.u16()? {
        let name = module_name(pool, input.u16()?)?;
        let flags = input.u16()?;
        if flags & STATIC_PHASE != 0 {
            static_requires.insert(name.clone());
        }
        let metadata = RequiresMetadata {
            flags: flags & !(TRANSITIVE | STATIC_PHASE),
            version: version(pool, input)?,
        };
        if metadata.flags != 0 || metadata.version.is_some() {
            file.requires.insert(name.clone(), metadata);
        }
        requires.push((name, flags & TRANSITIVE != 0));
    }
    let mut exports = Vec::new();
    let mut opens = Vec::new();
    for (packages, metadata) in [
        (&mut exports, &mut file.exports_flags),
        (&mut opens, &mut file.opens_flags),
    ] {
        // exports and opens share the same entry layout
        for _ in 0..input.u16()? {
            let package = package_name(pool, input.u16()?)?;
            let flags = input.u16()?;
            if flags != 0 {
                metadata.insert(package.clone(), flags);
            }
            let mut targets = Vec::new();
            for _ in 0..input.u16()? {
                targets.push(module_name(pool, input.u16()?)?);
            }
            packages.push((package, targets));
        }
    }
    let uses = (0..input.u16()?)
        .map(|_| pool.class(input.u16()?))
        .collect::<Result<Vec<_>>>()?;

    let mut seen = HashSet::new();
    let mut provides = Vec::new();
    for _ in 0..input.u16()? {
        let service = pool.class(input.u16()?)?;
        ensure!(
            seen.insert(service.clone()),
            "duplicate provides entry for {service}"
        );
        let count = input.u16()?;
        ensure!(count != 0, "no implementations for {service}");
        let mut defined = HashSet::new();
        let mut providers = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            let implementation = pool.class(input.u16()?)?;
            ensure!(
                defined.insert(implementation.clone()),
                "duplicate provider {implementation}"
            );
            providers.push(implementation);
        }
        provides.push((service, providers));
    }
    Ok(ModuleDescriptor {
        name,
        automatic: false,
        open,
        packages: BTreeSet::new(),
        requires,
        static_requires,
        exports,
        opens,
        uses,
        provides,
        file,
    })
}

pub(super) fn package_name(pool: &Pool, index: u16) -> Result<String> {
    let Constant::Package(name) = *pool.entry(index)? else {
        bail!("constant #{index} must be Package");
    };
    Ok(pool.text(name)?.replace('/', "."))
}

fn module_name(pool: &Pool, index: u16) -> Result<String> {
    let Constant::Module(name) = *pool.entry(index)? else {
        bail!("constant #{index} must be Module");
    };
    pool.text(name)
}

fn version(pool: &Pool, input: &mut Reader<'_>) -> Result<Option<String>> {
    let index = input.u16()?;
    (index != 0).then(|| pool.text(index)).transpose()
}
