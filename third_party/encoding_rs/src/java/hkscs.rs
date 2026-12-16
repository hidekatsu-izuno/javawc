//! HKSCS reserves a surrogate marker in the BMP table. All supplementary
//! mappings are in plane 2 and use the existing Big5 data at that pointer.
use super::codec;
use crate::data::{big5_is_astral, big5_low_bits};
use std::sync::OnceLock;

pub const FIRST: i32 = 519;
pub const LAST: i32 = 526;
pub const MARKER: u16 = 0xd800;
pub fn kind(name: &str, versions: &str) -> i32 {
    let offset = match name {
        "Big5-HKSCS" => 0,
        "x-Big5-HKSCS-2001" => 2,
        "x-MS950-HKSCS" => 4,
        "x-MS950-HKSCS-XP" => 6,
        _ => unreachable!(),
    };
    FIRST + offset + i32::from(versions != "8")
}

pub fn low(key: u16) -> Option<u16> {
    let [lead, trail] = key.to_be_bytes();
    let col = match trail {
        0x40..=0x7e => trail - 0x40,
        0xa1..=0xfe => trail - 0x62,
        _ => return None,
    };
    let pointer = usize::from(lead.checked_sub(0x87)?) * 157 + usize::from(col);
    let low = big5_low_bits(pointer);
    (low != 0 && big5_is_astral(pointer)).then_some(low)
}

pub fn encode(kind: i32, cp: u32) -> Option<u16> {
    let legacy = (kind - FIRST) % 2 == 0;
    let xp = kind >= FIRST + 6;
    if legacy && cp == 0xfffd {
        return Some(if xp { 0xfedd } else { 0xfefd });
    }
    if xp || cp >> 16 != 2 {
        return None;
    }
    if legacy && cp == 0x2fffd {
        return Some(0xfefe);
    }
    // Build one inverse for all three variants only on first plane-2 output.
    static REVERSE: OnceLock<Vec<(u16, u16)>> = OnceLock::new();
    let reverse = REVERSE.get_or_init(|| {
        let mut pairs = (0x8740..=0xfefe)
            .filter_map(|key| Some((low(key)?, key)))
            .collect::<Vec<_>>();
        pairs.sort_unstable();
        pairs
    });
    let i = reverse.binary_search_by_key(&(cp as u16), |v| v.0).ok()?;
    let key = reverse[i].1;
    if matches!(kind, 521 | 522) && codec(kind)?.decoder().get(key) != MARKER {
        return None;
    }
    Some(key)
}
