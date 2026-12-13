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
pub const WINDOWS_1252_EXTENDED: [u16; 32] = [
    0x20ac, 0, 0x201a, 0x0192, 0x201e, 0x2026, 0x2020, 0x2021, 0x02c6, 0x2030, 0x0160, 0x2039,
    0x0152, 0, 0x017d, 0, 0, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014, 0x02dc,
    0x2122, 0x0161, 0x203a, 0x0153, 0, 0x017e, 0x0178,
];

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
    if (UTF32..=UTF32_LE).contains(&kind) {
        0.25
    } else if (UTF16..=UTF16_LE).contains(&kind) {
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
            UTF32_BE => Some(Self::Big),
            UTF32_LE => Some(Self::Little),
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
