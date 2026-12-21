//! Shared versioned Unicode tables and UTF-16 readers.
use crate::wasm::archive_runtime::string_case as abi;
use wasmtime::Result;

type Record = [u8; 24];

pub struct CaseData {
    pub release: i32,
    pub release_index: usize,
    index: &'static CaseIndex,
    mappings: &'static [Record],
    properties: &'static [[u8; 8]],
    expansions: &'static [[u8; 2]],
}

const CASES: [&[u8]; 5] = [
    include_bytes!("../runtime_data/case-mapping-8.bin"),
    include_bytes!("../runtime_data/case-mapping-11.bin"),
    include_bytes!("../runtime_data/case-mapping-17.bin"),
    include_bytes!("../runtime_data/case-mapping-21.bin"),
    include_bytes!("../runtime_data/case-mapping-25.bin"),
];

pub fn release_index(release: i32) -> Result<usize> {
    crate::java::JavaVersion::from_release_i32(release)
        .map(crate::java::JavaVersion::index)
        .ok_or_else(|| wasmtime::format_err!("case mapping for unsupported Java release {release}"))
}

const fn u32_at(record: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([
        record[offset],
        record[offset + 1],
        record[offset + 2],
        record[offset + 3],
    ])
}

// All supported tables have their last change below U+20000. The const
// builder checks the bounds and ordering when the runtime is compiled.
const PAGES: usize = 0x20000 / 64;

struct Index {
    // Number of records before the page, including for empty pages.
    starts: [u16; PAGES],
    // Mask zero is shared by all empty pages.
    mask_ids: [u8; PAGES],
    masks: [u64; 256],
}

impl Index {
    const fn build<const N: usize>(records: &[[u8; N]]) -> Self {
        let mut index = Self {
            starts: [0; PAGES],
            mask_ids: [0; PAGES],
            masks: [0; 256],
        };
        assert!(records.len() <= u16::MAX as usize);
        let mut next_mask = 1;
        let mut i = 0;
        while i < records.len() {
            let code = u32_at(&records[i], 0) as usize;
            assert!(i == 0 || code > u32_at(&records[i - 1], 0) as usize);
            let page = code / 64;
            if index.mask_ids[page] == 0 {
                assert!(next_mask < index.masks.len());
                index.mask_ids[page] = next_mask as u8;
                next_mask += 1;
            }
            index.masks[index.mask_ids[page] as usize] |= 1 << (code % 64);
            i += 1;
        }
        let mut page = 1;
        while page < PAGES {
            let previous = index.masks[index.mask_ids[page - 1] as usize];
            index.starts[page] = index.starts[page - 1] + previous.count_ones() as u16;
            page += 1;
        }
        index
    }

    // Exact mappings need a set bit. Properties apply from a change point
    // through the last code point before the next change, even across pages.
    fn exact(&self, code: u32) -> Option<usize> {
        let page = code as usize / 64;
        let mask = self.masks[*self.mask_ids.get(page)? as usize];
        let bit = 1u64 << (code % 64);
        if mask & bit == 0 {
            return None;
        }
        Some(self.starts[page] as usize + (mask & (bit - 1)).count_ones() as usize)
    }

    fn through(&self, code: u32) -> usize {
        let page = code as usize / 64;
        let mask = self.masks[self.mask_ids[page] as usize];
        let through = u64::MAX >> (63 - code % 64);
        self.starts[page] as usize + (mask & through).count_ones() as usize
    }
}

struct CaseIndex {
    mappings: Index,
    properties: Index,
}

impl CaseIndex {
    const fn build(data: &[u8]) -> Self {
        let (_, data_records) = data.split_at(8);
        let (mappings, rest) = data_records.split_at(u32_at(data, 0) as usize * 24);
        let (properties, _) = rest.split_at(u32_at(data, 4) as usize * 8);
        assert!(u32_at(properties, 0) == 0 && u32_at(properties, properties.len() - 4) == 0);
        Self {
            mappings: Index::build(mappings.as_chunks::<24>().0),
            properties: Index::build(properties.as_chunks::<8>().0),
        }
    }
}

static INDEXES: [CaseIndex; 5] = [
    CaseIndex::build(CASES[0]),
    CaseIndex::build(CASES[1]),
    CaseIndex::build(CASES[2]),
    CaseIndex::build(CASES[3]),
    CaseIndex::build(CASES[4]),
];

impl CaseData {
    pub fn load(release: i32) -> Result<Self> {
        let release_index = release_index(release)?;
        let data = CASES[release_index];
        let (mappings, rest) = data[8..].split_at(u32_at(data, 0) as usize * 24);
        let (properties, expansions) = rest.split_at(u32_at(data, 4) as usize * 8);
        Ok(Self {
            release,
            release_index,
            index: &INDEXES[release_index],
            mappings: mappings.as_chunks::<24>().0,
            properties: properties.as_chunks::<8>().0,
            expansions: expansions.as_chunks::<2>().0,
        })
    }

    fn mapping(&self, code: u32) -> Option<&Record> {
        self.index.mappings.exact(code).map(|i| &self.mappings[i])
    }

    pub fn simple(&self, code: u32, operation: i32) -> u32 {
        let field = match operation {
            abi::LOWER => 4,
            abi::UPPER => 8,
            abi::TITLE => 12,
            _ => unreachable!("simple Java case mapping"),
        };
        if code < 128 {
            return match (operation, code) {
                (abi::LOWER, 65..=90) => code + 32,
                (abi::UPPER | abi::TITLE, 97..=122) => code - 32,
                _ => code,
            };
        }
        self.mapping(code)
            .map_or(code, |record| u32_at(record, field))
    }

    pub fn full(&self, code: u32, upper: bool) -> Mapping<'_> {
        if code < 128 {
            return Mapping::Point(self.simple(code, if upper { abi::UPPER } else { abi::LOWER }));
        }
        let Some(record) = self.mapping(code) else {
            return Mapping::Point(code);
        };
        let expansion = u32_at(record, if upper { 20 } else { 16 });
        if expansion == 0 {
            Mapping::Point(u32_at(record, if upper { 8 } else { 4 }))
        } else {
            let start = (expansion >> 4) as usize;
            Mapping::Expansion(&self.expansions[start..start + (expansion & 15) as usize])
        }
    }

    pub fn properties(&self, code: u32) -> u32 {
        if code as usize >= PAGES * 64 {
            return 0;
        }
        let index = self.index.properties.through(code);
        u32_at(&self.properties[index - 1], 4)
    }

    pub fn combining(&self, code: u32) -> u8 {
        (self.properties(code) >> 8) as u8
    }
}

pub enum Mapping<'a> {
    Point(u32),
    Expansion(&'a [[u8; 2]]),
    Special(&'static [u16]),
}

impl Mapping<'_> {
    pub fn append(self, output: &mut Vec<u16>) {
        match self {
            Self::Point(code) if code <= 0xffff => output.push(code as u16),
            Self::Point(code) => {
                let code = code - 0x10000;
                output.extend([0xd800 + (code >> 10) as u16, 0xdc00 + (code & 0x3ff) as u16]);
            }
            Self::Expansion(units) => output.extend(units.iter().copied().map(u16::from_be_bytes)),
            Self::Special(units) => output.extend_from_slice(units),
        }
    }
}

pub fn point_at(text: &[u16], index: usize) -> (u32, usize) {
    let high = text[index];
    if (0xd800..=0xdbff).contains(&high)
        && let Some(&low) = text.get(index + 1)
        && (0xdc00..=0xdfff).contains(&low)
    {
        (supplementary(high, low), 2)
    } else {
        (u32::from(high), 1)
    }
}

pub fn point_before(text: &[u16], index: usize) -> (u32, usize) {
    let low = text[index - 1];
    if (0xdc00..=0xdfff).contains(&low) && index > 1 && (0xd800..=0xdbff).contains(&text[index - 2])
    {
        (supplementary(text[index - 2], low), 2)
    } else {
        (u32::from(low), 1)
    }
}

fn supplementary(high: u16, low: u16) -> u32 {
    0x10000 + (u32::from(high - 0xd800) << 10) + u32::from(low - 0xdc00)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexed_case_data_matches_every_record_and_gap() -> Result<()> {
        for release in [8, 11, 17, 21, 25] {
            let data = CaseData::load(release)?;
            // Walk the original sorted records independently of the page index.
            let mut mappings = data.mappings.iter().peekable();
            let mut changes = data.properties.iter().peekable();
            let mut flags = 0;
            for code in 0..=0x10ffff {
                let expected = mappings.next_if(|record| u32_at(*record, 0) == code);
                if let Some(change) = changes.next_if(|record| u32_at(*record, 0) == code) {
                    flags = u32_at(change, 4);
                }
                assert_eq!(data.mapping(code), expected, "Java {release}, U+{code:04X}");
                assert_eq!(data.properties(code), flags, "Java {release}, U+{code:04X}");
            }
            assert!(mappings.next().is_none() && changes.next().is_none());
            for code in [0x110000, i32::MAX as u32, u32::MAX] {
                assert_eq!(data.properties(code), 0);
                assert_eq!(data.simple(code, abi::UPPER), code);
            }
        }
        Ok(())
    }
}
