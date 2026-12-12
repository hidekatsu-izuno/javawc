//! Read-only weights and locale defaults extracted from the matching OpenJDK.

use std::{
    collections::{BTreeMap, HashMap},
    io::{Cursor, Read},
    sync::OnceLock,
};

use crate::java::JavaVersion;
use anyhow::{Context, Result};
use zip::ZipArchive;

pub(super) const UNMAPPED: u32 = u32::MAX;
pub(super) const EXPANSION: u32 = 0x7e00_0000;
pub(super) const CONTRACTION: u32 = 0x7f00_0000;

pub struct Candidate {
    pub text: Vec<u16>,
    pub weight: u32,
}

pub struct Table {
    pub rules: Vec<u16>,
    pub french: bool,
    pub reorder: bool,
    pub max_secondary: u16,
    pub max_tertiary: u16,
    latin1: [u32; 256],
    weights: HashMap<u32, u32>,
    pub expansions: Vec<Vec<u32>>,
    pub contractions: Vec<Vec<Candidate>>,
}

impl Table {
    pub fn weight(&self, code_point: u32) -> u32 {
        self.latin1
            .get(code_point as usize)
            .copied()
            .or_else(|| self.weights.get(&code_point).copied())
            .unwrap_or(UNMAPPED)
    }
}

#[derive(Clone, Copy)]
pub struct Profile {
    pub table: i32,
    pub strength: i32,
    pub decomposition: i32,
    pub available: bool,
}

pub struct Data {
    pub tables: Vec<Table>,
    pub profiles: BTreeMap<String, Profile>,
}

impl Data {
    pub fn profile(&self, locale: &[String; 4]) -> Profile {
        let [language, script, country, variant] = locale.each_ref().map(String::as_str);
        for script in [script, ""] {
            let mut variant = variant;
            loop {
                let key = format!("{language}_{script}_{country}_{variant}");
                if let Some(profile) = self.profiles.get(&key) {
                    return *profile;
                }
                if variant.is_empty() {
                    break;
                }
                variant = variant.rsplit_once('_').map_or("", |(parent, _)| parent);
            }
            if let Some(profile) = self.profiles.get(&format!("{language}_{script}__")) {
                return *profile;
            }
        }
        self.profiles["___"]
    }
}

pub fn for_release(release: JavaVersion) -> &'static Data {
    const ARCHIVES: [&[u8]; 5] = [
        include_bytes!("../../runtime_data/collator-8.zip"),
        include_bytes!("../../runtime_data/collator-11.zip"),
        include_bytes!("../../runtime_data/collator-17.zip"),
        include_bytes!("../../runtime_data/collator-21.zip"),
        include_bytes!("../../runtime_data/collator-25.zip"),
    ];
    static DATA: [OnceLock<Data>; 5] = [const { OnceLock::new() }; 5];
    let index = match release {
        JavaVersion::Java8 => 0,
        JavaVersion::Java11 => 1,
        JavaVersion::Java17 => 2,
        JavaVersion::Java21 => 3,
        JavaVersion::Java25 => 4,
    };
    DATA[index].get_or_init(|| {
        let mut zip = ZipArchive::new(Cursor::new(ARCHIVES[index]))
            .expect("embedded OpenJDK collation archive");
        let mut file = zip
            .by_name("collator")
            .expect("embedded OpenJDK collation data");
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .expect("reading OpenJDK collation data");
        read(&mut Reader(Cursor::new(&bytes))).expect("decoding OpenJDK collation data")
    })
}

struct Reader<'a>(Cursor<&'a [u8]>);

impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut bytes = [0; N];
        self.0.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    fn short(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.bytes()?))
    }

    fn int(&mut self) -> Result<u32> {
        Ok(u32::from_be_bytes(self.bytes()?))
    }

    fn list<T>(&mut self, read: impl Fn(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        (0..self.int()?).map(|_| read(self)).collect()
    }

    fn text(&mut self) -> Result<Vec<u16>> {
        self.list(Self::short)
    }
}

fn read(reader: &mut Reader<'_>) -> Result<Data> {
    let tables = reader.list(|reader| {
        let rules = reader.text()?;
        let [french, reorder] = reader.bytes()?;
        let max_secondary = reader.short()?;
        let max_tertiary = reader.short()?;
        let mut latin1 = [UNMAPPED; 256];
        let mut weights = HashMap::new();
        loop {
            let code_point = reader.int()?;
            if code_point == u32::MAX {
                break;
            }
            let weight = reader.int()?;
            if let Some(slot) = latin1.get_mut(code_point as usize) {
                *slot = weight;
            } else {
                weights.insert(code_point, weight);
            }
        }
        let expansions = reader.list(|reader| reader.list(Reader::int))?;
        let contractions = reader.list(|reader| {
            let candidates = reader.list(|reader| {
                let text = reader.text()?;
                let weight = reader.int()?;
                let [forward] = reader.bytes()?;
                Ok((Candidate { text, weight }, forward != 0))
            })?;
            Ok(candidates
                .into_iter()
                .enumerate()
                .filter_map(|(index, (candidate, forward))| {
                    (index == 0 || forward).then_some(candidate)
                })
                .collect())
        })?;
        Ok(Table {
            rules,
            french: french != 0,
            reorder: reorder != 0,
            max_secondary,
            max_tertiary,
            latin1,
            weights,
            expansions,
            contractions,
        })
    })?;
    let profiles = reader.list(|reader| {
        let locale = String::from_utf16(&reader.text()?).context("collator locale name")?;
        let table = reader.int()? as i32;
        let [strength, decomposition, available] = reader.bytes()?;
        Ok((
            locale,
            Profile {
                table,
                strength: i32::from(strength),
                decomposition: i32::from(decomposition),
                available: available != 0,
            },
        ))
    })?;
    Ok(Data {
        tables,
        profiles: profiles.into_iter().collect(),
    })
}
