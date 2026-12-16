//! Pack OpenJDK decoder tables against the exact encoding_rs version linked
//! into this build. Java supplies all mappings, including unmappable bytes.
#[path = "../src/java/single_byte_base.rs"]
mod base;
use std::{collections::HashMap, fs, path::PathBuf};

pub fn generate() {
    let source = "data/single-byte.tsv";
    println!("cargo:rerun-if-changed={source}");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let mut names = String::new();
    let mut data = Vec::new();
    let mut offsets = HashMap::new();
    let mut indices = HashMap::new();
    let mut pool = Vec::new();
    for line in fs::read_to_string(source).unwrap().lines().skip(1) {
        let mut fields: Vec<_> = line.split('\t').collect();
        let (hex, reverse) = fields[3].split_once(' ').unwrap_or((fields[3], ""));
        assert_eq!(hex.len(), 1024);
        let mut values = [0u16; 256];
        for (i, unit) in values.iter_mut().enumerate() {
            *unit = u16::from_str_radix(&hex[i * 4..i * 4 + 4], 16).unwrap();
        }
        // The reverse index uses zero for absent entries and u8 block IDs.
        assert_eq!(values[0], 0);
        assert!(!values[1..].contains(&0));
        let mut blocks = std::collections::HashSet::new();
        let mut pages = std::collections::HashSet::new();
        for u in
            values
                .into_iter()
                .filter(|&u| u != 0xffff)
                .chain(reverse.split_ascii_whitespace().map(|entry| {
                    let (ch, byte) = entry.split_once(':').unwrap();
                    let u = u16::from_str_radix(ch, 16).unwrap();
                    assert_ne!(u, 0);
                    assert_ne!(byte, "0");
                    u
                }))
        {
            pages.insert(u >> 8);
            blocks.insert(u >> 4);
        }
        assert!(pages.len() + blocks.len() <= 255, "{}", fields[1]);
        let mut record = Vec::new();
        if let Some(base) = base::baseline(fields[1]) {
            for (i, unit) in values.into_iter().enumerate() {
                if base[i] != unit {
                    record.push(i as u8);
                    record.extend(unit.to_le_bytes());
                }
            }
        } else {
            // Share repeated 8-unit blocks (ASCII, EBCDIC and vendor variants).
            // The runtime expands these indices once, never on the hot path.
            for block in values.as_chunks::<8>().0 {
                let index = *indices.entry(*block).or_insert_with(|| {
                    let index = u16::try_from(pool.len() / 16).unwrap();
                    for unit in block {
                        pool.extend(unit.to_le_bytes());
                    }
                    index
                });
                record.extend(index.to_le_bytes());
            }
        }
        let size = record.len();
        let start = *offsets.entry(record.clone()).or_insert_with(|| {
            let start = data.len();
            data.extend(record);
            start
        });
        let descriptor = format!("{start}:{size}:{reverse}");
        fields[3] = &descriptor;
        names.push_str(&fields.join("\t"));
        names.push('\n');
    }
    fs::write(out.join("single-byte-blocks.bin"), pool).unwrap();
    fs::write(out.join("single-byte.bin"), data).unwrap();
    fs::write(out.join("single-byte.tsv"), names).unwrap();
}
