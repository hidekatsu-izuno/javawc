//! OpenJDK EUC-TW and IBM964 share CNS 11643 planes 1 and 2, except for
//! nine leading rows of plane 1. The inverse maps are built on first use.
use super::{Decoded, EUC_TW, IBM964, MISSING, Record, Table};
use std::sync::OnceLock;
include!("../../data/taiwan.rs");
const DATA: &[u8] = include_bytes!("../../data/taiwan.bin");
const PLANES: [u8; 9] = [1, 2, 3, 4, 5, 6, 7, 15, 13];

const fn record(metadata: &'static str) -> Record {
    Record {
        metadata,
        runs: &[],
        decode: &[],
        encode: &[],
        gb: &[],
    }
}
pub(super) static RECORDS: [Record; 3] = [
    record("8,11,17,21,25\tx-EUC-TW\tEUC_TW\t\t\t\tCNS\t\tEUC-TW\tcns11643\teuc_tw\teuctw"),
    record("8\tx-IBM964\tCp964\t\t\t\tCNS\t\t964\tcp964\tibm-964\tibm964"),
    record("11,17,21,25\tx-IBM964\tCp964\t\t\t\tCNS\t\t964\tcp964\tibm-964\tibm-euctw\tibm964"),
];

fn scalar(ibm: bool, i: usize) -> Option<u32> {
    let pos = if ibm && i < 9 * 94 { OFFSETS[9] + i } else { i };
    let value = u16::from_le_bytes([DATA[pos * 2], DATA[pos * 2 + 1]]);
    if value == MISSING {
        return None;
    }
    let mut cp = u32::from(value);
    if (OFFSETS[2]..OFFSETS[8]).contains(&i) {
        let bit = i - OFFSETS[2];
        if DATA[2 * OFFSETS[10] + bit / 8] & (1 << (bit % 8)) != 0 {
            cp += 0x20000
        }
    }
    Some(cp)
}

pub(super) fn next(kind: i32, b: &[u8]) -> Decoded {
    let ibm = kind == IBM964;
    let (plane, pair, width) = match b[0] {
        0x8e if b.len() < 4 => return Decoded::Incomplete,
        0x8e => {
            let p = match b[1] {
                0xa2 => 1,
                0xa3..=0xa7 if !ibm => usize::from(b[1] - 0xa1),
                0xaf if !ibm => 7,
                0xac if ibm => 9,
                0xad if ibm => 8,
                _ => return Decoded::Malformed(2),
            };
            (p, &b[2..], 4)
        }
        0x8f | 0xa0 | 0xff if ibm => return Decoded::Malformed(1),
        v if v < 128 || ibm && v < 160 => return Decoded::Unit(u16::from(v), 1),
        _ if b.len() < 2 => return Decoded::Incomplete,
        _ => (0, b, 2),
    };
    if !(0xa1..=0xfe).contains(&pair[0]) {
        return Decoded::Malformed(if ibm {
            3
        } else if width == 4 {
            4
        } else {
            1
        });
    }
    if !(0xa1..=0xfe).contains(&pair[1]) {
        return Decoded::Malformed(if ibm || width == 4 { width } else { 1 });
    }
    let at = usize::from(pair[0] - 0xa1) * 94 + usize::from(pair[1] - 0xa1);
    let cp = if plane == 9 {
        (at < 6204).then_some(0xe000 + at as u32)
    } else {
        let i = OFFSETS[plane] + at;
        if i >= OFFSETS[plane + 1] {
            return Decoded::Unmappable(width);
        }
        scalar(ibm, i)
    };
    match cp {
        None => Decoded::Unmappable(width),
        Some(u) if u <= 0xffff => Decoded::Unit(u as u16, width),
        Some(u) => Decoded::Supplementary(u),
    }
}

fn inverse(ibm: bool, supp: bool) -> Table {
    let mut t = Table::new(false, false);
    for p in 0..PLANES.len() {
        if ibm && (2..8).contains(&p) || !ibm && p == 8 || supp && p < 2 {
            continue;
        }
        for i in OFFSETS[p]..OFFSETS[p + 1] {
            if let Some(cp) = scalar(ibm, i)
                && (cp > 0xffff) == supp
            {
                t.set(cp as u16, i as u16);
            }
        }
    }
    t.rows.shrink_to_fit();
    t
}

pub(super) fn write(kind: i32, ch: char, out: &mut [u8; 4]) -> Option<usize> {
    static BMP: OnceLock<Table> = OnceLock::new();
    static SUPP: OnceLock<Table> = OnceLock::new();
    static IBM: OnceLock<Table> = OnceLock::new();
    let ibm = kind == IBM964;
    let cp = ch as u32;
    if cp < 128 || ibm && cp < 160 && !matches!(cp, 142 | 143) {
        out[0] = cp as u8;
        return Some(1);
    }
    let (plane, at) = if ibm && (0xe000..0xe000 + 6204).contains(&cp) {
        (12, (cp - 0xe000) as usize)
    } else {
        let cell = match (ibm, cp >> 16) {
            (true, 0) => &IBM,
            (false, 0) => &BMP,
            (false, 2) => &SUPP,
            _ => return None,
        };
        let t = cell.get_or_init(|| inverse(ibm, cp > 0xffff));
        let [hi, lo] = (cp as u16).to_be_bytes();
        let key = t.rows[t.index[hi as usize] as usize][lo as usize];
        if key == MISSING {
            return None;
        }
        let i = usize::from(key);
        let p = OFFSETS.partition_point(|&o| o <= i) - 1;
        (PLANES[p], i - OFFSETS[p])
    };
    let row = 0xa1 + (at / 94) as u8;
    let col = 0xa1 + (at % 94) as u8;
    if plane == 1 {
        out[..2].copy_from_slice(&[row, col]);
        Some(2)
    } else {
        *out = [0x8e, 0xa0 + plane, row, col];
        Some(4)
    }
}

// Compare the packed data and generated inverses against the JDK dumps.
pub(super) fn verify(kind: i32) {
    let mut hash = 0u64;
    let mut push = |v: u64| hash = hash.wrapping_mul(31).wrapping_add(v);
    for p in 0..=16 {
        for i in 0..if p == 0 { 256 } else { 94 * 94 } {
            let bytes = [0x8e, 0xa0 + p, 0xa1 + (i / 94) as u8, 0xa1 + (i % 94) as u8];
            let single = [i as u8];
            let input = match p {
                0 => &single[..],
                1 => &bytes[2..],
                _ => &bytes[..],
            };
            push(match next(kind, input) {
                Decoded::Unit(u, _) => u64::from(u),
                Decoded::Supplementary(u) => u64::from(u),
                _ => u64::from(u32::MAX),
            });
        }
    }
    for ch in char::MIN..=char::MAX {
        let mut bytes = [0; 4];
        if let Some(n) = write(kind, ch, &mut bytes) {
            let code = u32::from_be_bytes(bytes) >> ((4 - n) * 8);
            push((u64::from(ch as u32) << 32) | u64::from(code));
        }
    }
    assert_eq!(hash, HASHES[usize::from(kind != EUC_TW)]);
}
