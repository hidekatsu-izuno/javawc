//! Java names and aliases for the encodings provided by the archive runtime.

use std::collections::HashMap;

const DATA: &str = include_str!("../../data/charset-aliases.tsv");

pub struct Entry {
    pub name: &'static str,
    pub(crate) encoding: std::sync::OnceLock<crate::Encoding>,
    pub aliases: Vec<&'static str>,
}

pub struct Registry {
    pub entries: Vec<Entry>,
    tables: HashMap<&'static str, i32>,
    names: HashMap<String, usize>,
}

impl Registry {
    /// Only entries in the selected release's registry can bypass name lookup.
    pub fn encoding_kind(&self, name: &str) -> Option<i32> {
        // Table indices are local to a runtime build. Never embed them in Wasm.
        self.kind_for(self.canonical(name)?)
            .filter(|&id| id < super::single_byte::BASE)
    }

    pub fn kind_for(&self, name: &str) -> Option<i32> {
        use super::charset_decoder as id;
        Some(match name {
            "x-ISCII91" => id::ISCII,
            "CESU-8" => id::CESU8,
            "UTF-8" => id::UTF8,
            "UTF-16" => id::UTF16,
            "UTF-16BE" => id::UTF16_BE,
            "UTF-16LE" => id::UTF16_LE,
            "US-ASCII" => id::ASCII,
            "ISO-8859-1" => id::LATIN1,
            "x-UTF-16LE-BOM" => id::UTF16_LE_BOM,
            "X-UTF-32BE-BOM" => id::UTF32_BE_BOM,
            "X-UTF-32LE-BOM" => id::UTF32_LE_BOM,
            "UTF-32" => id::UTF32,
            "UTF-32BE" => id::UTF32_BE,
            "UTF-32LE" => id::UTF32_LE,
            name => *self.tables.get(name)?,
        })
    }

    pub fn single_byte(&self, name: &str) -> Option<&'static super::single_byte::Codec> {
        super::single_byte::codec(*self.tables.get(self.canonical(name)?)?)
    }

    pub fn double_byte(&self, name: &str) -> Option<&'static super::double_byte::Codec> {
        super::double_byte::codec(*self.tables.get(self.canonical(name)?)?)
    }

    pub fn canonical(&self, name: &str) -> Option<&'static str> {
        self.index(name).map(|i| self.entries[i].name)
    }

    pub fn index(&self, name: &str) -> Option<usize> {
        self.names.get(&name.to_ascii_lowercase()).copied()
    }
}

pub fn registry(release: u16) -> &'static Registry {
    static REGISTRIES: [std::sync::OnceLock<Registry>; 5] =
        [const { std::sync::OnceLock::new() }; 5];
    let i = [8, 11, 17, 21, 25]
        .iter()
        .position(|&v| v == release)
        .expect("supported charset release");
    REGISTRIES[i].get_or_init(|| {
        let release = release.to_string();
        let available = |versions: &str| versions.split(',').any(|v| v == release);
        let mut entries = Vec::new();
        let mut tables = HashMap::new();
        for line in DATA.lines().filter(|line| !line.starts_with('#')) {
            let mut fields = line.split('\t');
            if available(fields.next().unwrap()) {
                entries.push(Entry {
                    encoding: Default::default(),
                    name: fields.next().unwrap(),
                    aliases: fields.collect(),
                });
            }
        }
        use super::iso2022;
        tables.extend([
            ("ISO-2022-KR", iso2022::KR),
            ("x-JISAutoDetect", iso2022::AUTO),
            ("ISO-2022-CN", iso2022::CN),
            ("x-ISO-2022-CN-GB", iso2022::CN_GB),
            ("x-ISO-2022-CN-CNS", iso2022::CN_CNS),
            ("ISO-2022-JP", iso2022::JP),
            ("ISO-2022-JP-2", iso2022::JP2),
            (
                "x-windows-iso2022jp",
                if release == "8" {
                    iso2022::WIN8
                } else {
                    iso2022::WIN
                },
            ),
            ("x-windows-50220", iso2022::MS20),
            ("x-windows-50221", iso2022::MS21),
        ]);
        for codec in super::single_byte::CODECS
            .iter()
            .filter(|codec| available(codec.versions))
        {
            tables.insert(codec.name, codec.kind);
            entries.push(Entry {
                encoding: Default::default(),
                name: codec.name,
                aliases: codec.aliases.clone(),
            });
        }
        for codec in super::double_byte::CODECS
            .iter()
            .filter(|codec| available(codec.versions))
        {
            tables.insert(codec.name, codec.kind);
            entries.push(Entry {
                encoding: Default::default(),
                name: codec.name,
                aliases: codec.aliases.clone(),
            });
        }
        for codec in super::host::CODECS.iter() {
            let kind = if release == "8" && codec.kind < super::host::MIXED {
                super::host::FIRST + codec.kind - super::host::IBM300
            } else {
                codec.kind
            };
            tables.insert(codec.name, kind);
            entries.push(Entry {
                encoding: Default::default(),
                name: codec.name,
                aliases: codec.aliases.clone(),
            });
        }
        entries.sort_by_cached_key(|e| e.name.to_ascii_lowercase());
        let mut names = HashMap::new();
        for (index, entry) in entries.iter().enumerate() {
            for label in std::iter::once(entry.name).chain(entry.aliases.iter().copied()) {
                names.insert(label.to_ascii_lowercase(), index);
            }
        }
        Registry {
            entries,
            names,
            tables,
        }
    })
}
