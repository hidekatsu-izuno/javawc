//! Java names and aliases for the encodings provided by the archive runtime.

use std::{collections::HashMap, sync::LazyLock};

const DATA: &str = include_str!("../../runtime_data/charset-aliases.tsv");

pub struct Entry {
    pub name: &'static str,
    pub aliases: Vec<&'static str>,
}

pub struct Registry {
    pub entries: Vec<Entry>,
    names: HashMap<String, &'static str>,
}

impl Registry {
    pub fn canonical(&self, name: &str) -> Option<&'static str> {
        self.names.get(&name.to_ascii_lowercase()).copied()
    }
}

pub fn registry(release: u16) -> &'static Registry {
    static REGISTRIES: LazyLock<HashMap<u16, Registry>> = LazyLock::new(|| {
        let mut registries = HashMap::new();
        for line in DATA.lines().filter(|line| !line.starts_with('#')) {
            let mut fields = line.split('\t');
            let releases = fields.next().unwrap();
            let name = fields.next().unwrap();
            let aliases: Vec<_> = fields.collect();
            for release in releases.split(',') {
                let registry = registries
                    .entry(release.parse().unwrap())
                    .or_insert_with(|| Registry {
                        entries: Vec::new(),
                        names: HashMap::new(),
                    });
                for label in std::iter::once(name).chain(aliases.iter().copied()) {
                    registry.names.insert(label.to_ascii_lowercase(), name);
                }
                registry.entries.push(Entry {
                    name,
                    aliases: aliases.clone(),
                });
            }
        }
        registries
    });
    &REGISTRIES[&release]
}
