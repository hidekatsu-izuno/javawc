//! Incremental encoding of Java UTF-16 code units within a byte-buffer window.

use super::charset_decoder::{
    ASCII, IGNORE, LATIN1, UTF8, UTF16, UTF16_BE, UTF16_LE, UTF32, UTF32_BE, UTF32_LE, WINDOWS_1252,
};

pub const UNDERFLOW: i32 = 0;
pub const OVERFLOW: i32 = 1;
pub const MALFORMED: i32 = 2;
pub const UNMAPPABLE: i32 = 3;

pub const RESET: i32 = 0;
pub const CODING: i32 = 1;
pub const END: i32 = 2;
pub const FLUSHED: i32 = 3;

pub const END_OF_INPUT: i32 = 1;
pub const BOM_WRITTEN: i32 = 2;

pub fn widths(kind: i32) -> (f32, f32) {
    match kind {
        UTF8 => (1.1, 3.0),
        UTF32 | UTF32_BE | UTF32_LE => (4.0, 4.0),
        UTF16 => (2.0, 4.0),
        UTF16_BE | UTF16_LE => (2.0, 2.0),
        _ => (1.0, 1.0),
    }
}

pub fn replacement(kind: i32) -> &'static [u8] {
    match kind {
        UTF16 | UTF16_BE => &[0xff, 0xfd],
        UTF16_LE => &[0xfd, 0xff],
        UTF32 | UTF32_BE => &[0, 0, 0xff, 0xfd],
        UTF32_LE => &[0xfd, 0xff, 0, 0],
        _ => b"?",
    }
}

pub struct Options<'a> {
    pub kind: i32,
    pub flags: i32,
    pub malformed: i32,
    pub unmappable: i32,
    pub replacement: &'a [u8],
}

pub struct Step {
    pub consumed: usize,
    pub bytes: Vec<u8>,
    pub status: i32,
    pub error_len: usize,
    pub bom_written: bool,
}

pub fn encode(input: &[u16], capacity: usize, options: Options<'_>) -> Step {
    let estimate = match options.kind {
        ASCII | LATIN1 | WINDOWS_1252 => input.len(),
        UTF16 | UTF16_BE | UTF16_LE => input.len().saturating_mul(2).saturating_add(2),
        UTF32 | UTF32_BE | UTF32_LE => input.len().saturating_mul(4),
        _ => input.len().saturating_mul(3),
    };
    let mut step = Step {
        consumed: 0,
        bytes: Vec::with_capacity(capacity.min(estimate)),
        status: UNDERFLOW,
        error_len: 0,
        bom_written: options.flags & BOM_WRITTEN != 0,
    };
    if options.kind == UTF16 && !step.bom_written && !input.is_empty() {
        if capacity < 2 {
            step.status = OVERFLOW;
            return step;
        }
        step.bytes.extend([0xfe, 0xff]);
        step.bom_written = true;
    }
    // Only bypass the scalar loop for a complete, representable window.
    // Invalid surrogates and partial writes need Java's error and position rules.
    let available = capacity - step.bytes.len();
    if available >= input.len() {
        use encoding_rs::mem;
        match options.kind {
            UTF8 | ASCII | WINDOWS_1252 if mem::is_basic_latin(input) => {
                step.bytes.extend(input.iter().map(|&u| u as u8));
            }
            LATIN1 if mem::is_utf16_latin1(input) => {
                step.bytes.extend(input.iter().map(|&u| u as u8));
            }
            UTF8 if available / 3 >= input.len()
                && mem::utf16_valid_up_to(input) == input.len() =>
            {
                step.bytes.resize(input.len() * 3, 0);
                let written = mem::convert_utf16_to_utf8(input, &mut step.bytes);
                step.bytes.truncate(written);
            }
            UTF16 | UTF16_BE | UTF16_LE
                if available / 2 >= input.len() && mem::utf16_valid_up_to(input) == input.len() =>
            {
                if options.kind == UTF16_LE {
                    step.bytes
                        .extend(input.iter().flat_map(|u| u.to_le_bytes()));
                } else {
                    step.bytes
                        .extend(input.iter().flat_map(|u| u.to_be_bytes()));
                }
            }
            _ => return encode_remaining(input, capacity, options, step),
        }
        step.consumed = input.len();
        return step;
    }
    encode_remaining(input, capacity, options, step)
}

fn encode_remaining(input: &[u16], capacity: usize, options: Options<'_>, mut step: Step) -> Step {
    let mut storage = [0_u8; 4];
    while step.consumed < input.len() {
        let remaining = &input[step.consumed..];
        let Some((scalar, width)) = read_scalar(remaining, options.flags & END_OF_INPUT != 0)
        else {
            break;
        };
        let encoded = scalar.and_then(|scalar| encode_scalar(options.kind, scalar, &mut storage));
        let encoded = match encoded {
            Some(size) => &storage[..size],
            None => {
                let (action, result) = if scalar.is_some() {
                    (options.unmappable, UNMAPPABLE)
                } else {
                    (options.malformed, MALFORMED)
                };
                match action {
                    IGNORE => &[],
                    super::charset_decoder::REPLACE => options.replacement,
                    _ => {
                        step.status = result;
                        step.error_len = width;
                        break;
                    }
                }
            }
        };
        if encoded.len() > capacity - step.bytes.len() {
            step.status = OVERFLOW;
            break;
        }
        step.bytes.extend_from_slice(encoded);
        step.consumed += width;
    }
    step
}

pub fn can_encode(kind: i32, input: &[u16]) -> bool {
    let mut remaining = input;
    let mut output = [0; 4];
    while !remaining.is_empty() {
        let Some((Some(scalar), width)) = read_scalar(remaining, true) else {
            return false;
        };
        if encode_scalar(kind, scalar, &mut output).is_none() {
            return false;
        }
        remaining = &remaining[width..];
    }
    true
}

// In incremental mode, a trailing high surrogate stays in the source buffer.
fn read_scalar(input: &[u16], end: bool) -> Option<(Option<char>, usize)> {
    match input[0] {
        high @ 0xd800..=0xdbff => match input.get(1).copied() {
            Some(low @ 0xdc00..=0xdfff) => {
                let scalar = 0x10000 + ((u32::from(high) - 0xd800) << 10) + u32::from(low) - 0xdc00;
                Some((char::from_u32(scalar), 2))
            }
            None if !end => None,
            _ => Some((None, 1)),
        },
        0xdc00..=0xdfff => Some((None, 1)),
        unit => Some((char::from_u32(u32::from(unit)), 1)),
    }
}

fn encode_scalar(kind: i32, scalar: char, output: &mut [u8; 4]) -> Option<usize> {
    let value = u32::from(scalar);
    match kind {
        UTF8 => return Some(scalar.encode_utf8(output).len()),
        UTF32 | UTF32_BE | UTF32_LE => {
            *output = if kind == UTF32_LE {
                value.to_le_bytes()
            } else {
                value.to_be_bytes()
            };
            return Some(4);
        }
        UTF16 | UTF16_BE | UTF16_LE => {
            let mut units = [0_u16; 2];
            let encoded = scalar.encode_utf16(&mut units);
            for (slot, unit) in encoded.iter().enumerate() {
                let bytes = if kind == UTF16_LE {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                };
                output[slot * 2..slot * 2 + 2].copy_from_slice(&bytes);
            }
            return Some(encoded.len() * 2);
        }
        ASCII if value < 0x80 => output[0] = value as u8,
        LATIN1 if value <= 0xff => output[0] = value as u8,
        WINDOWS_1252 if value < 0x80 || (0xa0..=0xff).contains(&value) => output[0] = value as u8,
        WINDOWS_1252 => {
            let unit = u16::try_from(value).ok()?;
            let index = super::charset_decoder::WINDOWS_1252_EXTENDED
                .iter()
                .position(|&entry| entry == unit)?;
            output[0] = 0x80 + index as u8;
        }
        _ => return None,
    }
    Some(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wasm::archive_runtime::charset_decoder::{REPLACE, REPORT};

    #[test]
    fn leaves_incomplete_and_overflowing_surrogates_unconsumed() {
        let options = |flags| Options {
            kind: UTF8,
            flags,
            malformed: REPORT,
            unmappable: REPORT,
            replacement: b"?",
        };
        let incomplete = encode(&[0xd834], 4, options(0));
        assert_eq!((incomplete.consumed, incomplete.status), (0, UNDERFLOW));
        let malformed = encode(&[0xd834], 4, options(END_OF_INPUT));
        assert_eq!(
            (malformed.consumed, malformed.status, malformed.error_len),
            (0, MALFORMED, 1)
        );
        let overflow = encode(&[0xd834, 0xdd1e], 3, options(0));
        assert_eq!((overflow.consumed, overflow.status), (0, OVERFLOW));
        let complete = encode(&[0xd834, 0xdd1e], 4, options(0));
        assert_eq!(complete.bytes, b"\xf0\x9d\x84\x9e");
        assert_eq!((complete.consumed, complete.status), (2, UNDERFLOW));
    }

    #[test]
    fn honors_output_boundaries_for_bom_and_replacement() {
        let mut options = Options {
            kind: UTF16,
            flags: END_OF_INPUT,
            malformed: REPLACE,
            unmappable: REPORT,
            replacement: b"\xff\xfd",
        };
        let bom = encode(&[0xdc00], 2, Options { ..options });
        assert_eq!(bom.bytes, b"\xfe\xff");
        assert_eq!(
            (bom.consumed, bom.status, bom.bom_written),
            (0, OVERFLOW, true)
        );
        options.flags |= BOM_WRITTEN;
        let replacement = encode(&[0xdc00], 2, options);
        assert_eq!(replacement.bytes, b"\xff\xfd");
        assert_eq!((replacement.consumed, replacement.status), (1, UNDERFLOW));
    }
}
