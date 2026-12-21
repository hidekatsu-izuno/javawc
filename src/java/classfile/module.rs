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

// Only ClassFile.parse needs the original pool references and table order.
#[derive(Default)]
pub(crate) struct ModuleData {
    pub index: u16,
    pub flags: u16,
    pub version_index: u16,
    pub requires: Vec<(u16, u16, u16)>,
    pub uses: Vec<u16>,
    pub provides: Vec<(u16, Vec<u16>)>,
    pub exports: Vec<PackageRow>,
    pub opens: Vec<PackageRow>,
    pub packages: Vec<(u16, String)>,
    pub target: Option<Vec<u16>>,
    pub resolution: Option<u16>,
    pub hash_algorithm: Option<Vec<u16>>,
    pub hashes: Vec<ModuleHash>,
}

pub(crate) struct ModuleHash {
    pub index: u16,
    pub name: String,
    pub bytes: Vec<u8>,
}

impl ModuleData {
    pub(super) fn read_hashes(&mut self, pool: &Pool, input: &mut Reader<'_>) -> Result<()> {
        ensure!(self.hash_algorithm.is_none(), "duplicate ModuleHashes attribute");
        let algorithm = pool.entry(input.u16()?)?.text_units();
        ensure!(algorithm.is_some(), "invalid ModuleHashes algorithm");
        self.hash_algorithm = algorithm;
        for _ in 0..input.u16()? {
            let index = input.u16()?;
            let name = module_name(pool, index)?;
            let length = usize::from(input.u16()?);
            self.hashes.push(ModuleHash {
                index,
                name,
                bytes: input.bytes(length)?.to_vec(),
            });
        }
        Ok(())
    }
}

pub(crate) struct PackageRow {
    pub index: u16,
    pub name: String,
    pub flags: u16,
    pub targets: Vec<u16>,
}

pub(super) fn read(
    pool: &Pool,
    input: &mut Reader<'_>,
    mut data: Option<&mut ModuleData>,
) -> Result<ModuleDescriptor> {
    let index = input.u16()?;
    let name = module_name(pool, index)?;
    let flags = input.u16()?;
    let version_index = input.u16()?;
    if let Some(data) = data.as_mut() {
        data.version_index = version_index;
        data.index = index;
        data.flags = flags;
    }
    let open = flags & OPEN != 0;
    let mut file = ModuleFileMetadata {
        flags: flags & !OPEN,
        version: version(pool, version_index)?,
        ..ModuleFileMetadata::default()
    };
    let mut requires = Vec::new();
    let mut static_requires = HashSet::new();
    for _ in 0..input.u16()? {
        let index = input.u16()?;
        let name = module_name(pool, index)?;
        let flags = input.u16()?;
        let version_index = input.u16()?;
        if let Some(data) = data.as_mut() {
            data.requires.push((index, flags, version_index));
        }
        if flags & STATIC_PHASE != 0 {
            static_requires.insert(name.clone());
        }
        let metadata = RequiresMetadata {
            flags: flags & !(TRANSITIVE | STATIC_PHASE),
            version: version(pool, version_index)?,
        };
        if metadata.flags != 0 || metadata.version.is_some() {
            file.requires.insert(name.clone(), metadata);
        }
        requires.push((name, flags & TRANSITIVE != 0));
    }
    let mut exports = Vec::new();
    let mut opens = Vec::new();
    for (packages, metadata, is_open) in [
        (&mut exports, &mut file.exports_flags, false),
        (&mut opens, &mut file.opens_flags, true),
    ] {
        // exports and opens share the same entry layout
        for _ in 0..input.u16()? {
            let index = input.u16()?;
            let package = package_name(pool, index)?;
            let flags = input.u16()?;
            if flags != 0 {
                metadata.insert(package.clone(), flags);
            }
            let mut targets = Vec::new();
            let mut indices = Vec::new();
            for _ in 0..input.u16()? {
                let target = input.u16()?;
                targets.push(module_name(pool, target)?);
                if data.is_some() {
                    indices.push(target);
                }
            }
            if let Some(data) = data.as_mut() {
                let rows = if is_open { &mut data.opens } else { &mut data.exports };
                rows.push(PackageRow {
                    index,
                    name: package.replace('.', "/"),
                    flags,
                    targets: indices,
                });
            }
            packages.push((package, targets));
        }
    }
    let uses = (0..input.u16()?)
        .map(|_| {
            let index = input.u16()?;
            if let Some(data) = data.as_mut() {
                data.uses.push(index);
            }
            pool.class(index)
        })
        .collect::<Result<Vec<_>>>()?;

    let mut seen = HashSet::new();
    let mut provides = Vec::new();
    for _ in 0..input.u16()? {
        let service_index = input.u16()?;
        let service = pool.class(service_index)?;
        ensure!(
            seen.insert(service.clone()),
            "duplicate provides entry for {service}"
        );
        let count = input.u16()?;
        ensure!(count != 0, "no implementations for {service}");
        let mut defined = HashSet::new();
        let mut providers = Vec::with_capacity(usize::from(count));
        let mut indices = Vec::new();
        for _ in 0..count {
            let index = input.u16()?;
            let implementation = pool.class(index)?;
            if data.is_some() {
                indices.push(index);
            }
            ensure!(
                defined.insert(implementation.clone()),
                "duplicate provider {implementation}"
            );
            providers.push(implementation);
        }
        if let Some(data) = data.as_mut() {
            data.provides.push((service_index, indices));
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

fn version(pool: &Pool, index: u16) -> Result<Option<String>> {
    (index != 0).then(|| pool.text(index)).transpose()
}
