//! CharsetDecoder kinds, actions, and bounded-step flags.

pub const UTF8: i32 = 0;
pub const UTF16: i32 = 1;
pub const UTF16_BE: i32 = 2;
pub const UTF16_LE: i32 = 3;
pub const ASCII: i32 = 4;
pub const LATIN1: i32 = 5;
pub const WINDOWS_1252: i32 = 6;
pub const UTF32: i32 = 7;
pub const UTF32_BE: i32 = 8;
pub const UTF32_LE: i32 = 9;
// Reserved below the double-byte IDs, outside the single-byte table.
pub const ISCII: i32 = 238;
pub const CESU8: i32 = 239;
pub const UTF16_LE_BOM: i32 = 240;
pub const UTF32_BE_BOM: i32 = 241;
pub const UTF32_LE_BOM: i32 = 242;
pub const fn bom(kind: i32) -> &'static [u8] {
    match kind {
        UTF16 => &[0xfe, 0xff],
        UTF16_LE_BOM => &[0xff, 0xfe],
        UTF32_BE_BOM => &[0, 0, 0xfe, 0xff],
        UTF32_LE_BOM => &[0xff, 0xfe, 0, 0],
        _ => &[],
    }
}
pub use super::double_byte::{
    BASE as DOUBLE_BYTE, EUC_JP, EUC_LINUX, EUC_OPEN, EUC_TW, GB18030, IBM964, IBM970, IBM970_8,
    IBM1383, IBM1383_8, IBM29626C, IBM33722, JIS0208, JIS0208_8, JIS0212, JIS0212_8,
};
pub use super::double_byte::{hkscs, jis0213};
pub use super::single_byte::BASE as SINGLE_BYTE;
pub fn valid_kind(kind: i32) -> bool {
    (UTF8..=UTF32_LE).contains(&kind)
        || (ISCII..=UTF32_LE_BOM).contains(&kind)
        || kind == super::iso2022::AUTO
        || (super::iso2022::JP..=super::iso2022::LAST).contains(&kind)
        || super::host::codec(kind).is_some()
        || super::single_byte::codec(kind).is_some()
        || super::double_byte::codec(kind).is_some()
}
pub const IGNORE: i32 = 0;
pub const REPLACE: i32 = 1;
pub const REPORT: i32 = 2;

pub const END_OF_INPUT: i32 = 1;
pub const ARRAY_PATH: i32 = 2;
pub const READ_ONLY_OUTPUT: i32 = 4;
pub const ORDER_SHIFT: i32 = 3;
pub const ORDER_BIG: i32 = 1;
pub const ORDER_LITTLE: i32 = 2;
pub const READ_ONLY_LOOP: i32 = 4;
pub const READ_ONLY_REPLACEMENT: i32 = 5;

pub fn average(kind: i32) -> f32 {
    if kind == EUC_TW {
        2.0
    } else if matches!(kind, EUC_LINUX | GB18030 | IBM33722 | IBM964) {
        1.0
    } else if Utf32::from_kind(kind).is_some() {
        0.25
    } else if (UTF16..=UTF16_LE).contains(&kind)
        || kind == UTF16_LE_BOM
        || (super::iso2022::JP..=super::iso2022::MS21).contains(&kind)
        || super::host::codec(kind).is_some()
        || kind == super::iso2022::AUTO
        || kind >= DOUBLE_BYTE
    {
        0.5
    } else {
        1.0
    }
}

/// Java reports an encoded UTF-16 surrogate as a single malformed UTF-8 input.
pub fn utf8_error_len(invalid: &[u8], standard: Option<usize>, end: bool) -> Option<usize> {
    if matches!(invalid, [0xed, 0xa0..=0xbf, ..]) {
        match invalid.get(2) {
            Some(0x80..=0xbf) => Some(3),
            None if !end => None,
            _ => Some(2),
        }
    } else {
        standard
    }
}

pub fn decode_utf8_with_replacement(mut bytes: &[u8]) -> String {
    let mut text = String::new();
    loop {
        match std::str::from_utf8(bytes) {
            Ok(valid) => {
                text.push_str(valid);
                return text;
            }
            Err(error) => {
                let (valid, invalid) = bytes.split_at(error.valid_up_to());
                text.push_str(std::str::from_utf8(valid).expect("validated UTF-8 prefix"));
                text.push(char::REPLACEMENT_CHARACTER);
                let length =
                    utf8_error_len(invalid, error.error_len(), true).unwrap_or(invalid.len());
                bytes = &invalid[length..];
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Utf32 {
    Auto,
    Big,
    Little,
}

impl Utf32 {
    pub fn kind(self) -> i32 {
        match self {
            Self::Auto => UTF32,
            Self::Big => UTF32_BE,
            Self::Little => UTF32_LE,
        }
    }

    pub fn from_kind(kind: i32) -> Option<Self> {
        match kind {
            UTF32 => Some(Self::Auto),
            UTF32_BE | UTF32_BE_BOM => Some(Self::Big),
            UTF32_LE | UTF32_LE_BOM => Some(Self::Little),
            _ => None,
        }
    }

    // A matching BOM is consumed even by a fixed-order Java UTF-32 decoder.
    pub fn start(self, input: &[u8]) -> (Self, usize) {
        match input {
            [0, 0, 0xfe, 0xff, ..] if self != Self::Little => (Self::Big, 4),
            [0xff, 0xfe, 0, 0, ..] if self != Self::Big => (Self::Little, 4),
            _ if self == Self::Little => (Self::Little, 0),
            _ => (Self::Big, 0),
        }
    }

    pub fn read(self, bytes: [u8; 4]) -> u32 {
        if self == Self::Little {
            u32::from_le_bytes(bytes)
        } else {
            u32::from_be_bytes(bytes)
        }
    }

    pub fn encode(self, ch: char) -> [u8; 4] {
        if self == Self::Little {
            (ch as u32).to_le_bytes()
        } else {
            (ch as u32).to_be_bytes()
        }
    }
}
