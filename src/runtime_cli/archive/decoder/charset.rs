use std::borrow::Cow;

use javawc::wasm::archive_runtime::charset_decoder as abi;
use wasmtime::{Result, ensure, error::Context};

use crate::runtime_cli::archive::structured::Encoding;

pub(super) enum Decoder {
    Utf8(Vec<u8>),
    Utf32 {
        kind: i32,
        order: Option<Order>,
        pending: Vec<u8>,
    },
    Utf16 {
        legacy: bool,
        order: Option<Order>,
        pending: Vec<u8>,
    },
    Ascii,
    Latin1,
    Other(encoding_rs::Decoder),
}

#[derive(Clone, Copy)]
pub(super) enum Order {
    Big,
    Little,
}

impl Order {
    pub(super) fn read(self, bytes: [u8; 2]) -> u16 {
        match self {
            Self::Big => u16::from_be_bytes(bytes),
            Self::Little => u16::from_le_bytes(bytes),
        }
    }
}

const REPLACEMENT: u16 = 0xfffd;

#[derive(Clone, Copy, Debug)]
pub(super) struct Invalid {
    pub offset: usize,
    pub length: usize,
    pub unmappable: bool,
}

#[derive(Clone, Copy)]
struct Action<'a> {
    mode: i32,
    replacement: &'a [u16],
}

impl Action<'_> {
    const READER: Self = Self {
        mode: abi::REPLACE,
        replacement: &[REPLACEMENT],
    };

    fn handle(
        self,
        offset: usize,
        length: usize,
        unmappable: bool,
        out: &mut Vec<u16>,
    ) -> std::result::Result<(), Invalid> {
        if self.mode == abi::REPORT {
            return Err(Invalid {
                offset,
                length,
                unmappable,
            });
        }
        if self.mode == abi::REPLACE {
            out.extend_from_slice(self.replacement);
        }
        Ok(())
    }
}

pub(super) fn kind(encoding: Encoding) -> Option<i32> {
    Some(match encoding {
        Encoding::Utf32(order) => order.kind(),
        Encoding::Utf8 => abi::UTF8,
        Encoding::Utf16 => abi::UTF16,
        Encoding::Utf16Be => abi::UTF16_BE,
        Encoding::Utf16Le => abi::UTF16_LE,
        Encoding::Ascii => abi::ASCII,
        Encoding::Latin1 => abi::LATIN1,
        Encoding::Other(encoding) if std::ptr::eq(encoding, encoding_rs::WINDOWS_1252) => {
            abi::WINDOWS_1252
        }
        Encoding::Other(_) => return None,
    })
}

pub(super) fn initial_order(kind: Option<i32>) -> Option<Order> {
    match kind {
        Some(abi::UTF16_BE) => Some(Order::Big),
        Some(abi::UTF16_LE) => Some(Order::Little),
        _ => None,
    }
}

pub(super) fn utf16_order(input: &[u8]) -> (Order, usize) {
    match input {
        [0xfe, 0xff, ..] => (Order::Big, 2),
        [0xff, 0xfe, ..] => (Order::Little, 2),
        _ => (Order::Big, 0),
    }
}

pub(super) fn single_byte(kind: i32, byte: u8) -> std::result::Result<u16, bool> {
    if kind == abi::ASCII && !byte.is_ascii() {
        return Err(false);
    }
    if kind == abi::WINDOWS_1252 && (0x80..=0x9f).contains(&byte) {
        let unit = abi::WINDOWS_1252_EXTENDED[usize::from(byte - 0x80)];
        return if unit == 0 { Err(true) } else { Ok(unit) };
    }
    Ok(u16::from(byte))
}

pub(super) fn decode_prefix(
    legacy: bool,
    kind: i32,
    input: &[u8],
    end: bool,
    order: &mut Option<Order>,
    out: &mut Vec<u16>,
) -> std::result::Result<usize, Invalid> {
    let mut pending = Vec::new();
    let report = Action {
        mode: abi::REPORT,
        replacement: &[],
    };
    match kind {
        abi::UTF32..=abi::UTF32_LE => utf32(kind, input, end, order, &mut pending, out, report)?,
        abi::UTF8 => utf8(input, end, &mut pending, out, report)?,
        abi::UTF16 | abi::UTF16_BE | abi::UTF16_LE => {
            utf16(legacy, input, end, order, &mut pending, out, report)?;
        }
        _ => decode_complete(legacy, kind, input, &[], abi::REPORT, abi::REPORT, out)?,
    }
    Ok(input.len() - pending.len())
}

pub(super) fn reports_with_full_output(kind: Option<i32>, input: &[u8]) -> bool {
    match kind {
        Some(abi::UTF32..=abi::UTF32_LE) => input.len() >= 4,
        Some(abi::UTF8) => {
            matches!(input, [0x80..=0xc1 | 0xf5..=0xff, ..])
                || matches!(
                    input,
                    [0xe0, 0x80..=0x9f, ..] | [0xf0, 0x80..=0x8f, ..] | [0xf4, 0x90..=0xbf, ..]
                )
        }
        Some(abi::UTF16 | abi::UTF16_BE | abi::UTF16_LE) => input.len() >= 2,
        _ => false,
    }
}

pub(super) fn decode_complete(
    legacy: bool,
    kind: i32,
    input: &[u8],
    replacement: &[u16],
    malformed: i32,
    unmappable: i32,
    out: &mut Vec<u16>,
) -> std::result::Result<(), Invalid> {
    if kind == abi::LATIN1
        || (matches!(kind, abi::ASCII | abi::WINDOWS_1252 | abi::UTF8) && input.is_ascii())
    {
        let start = out.len();
        out.resize(start + input.len(), 0);
        encoding_rs::mem::convert_latin1_to_utf16(input, &mut out[start..]);
        return Ok(());
    }
    let replace_malformed = Action {
        mode: malformed,
        replacement,
    };
    match kind {
        abi::UTF32..=abi::UTF32_LE => utf32(
            kind,
            input,
            true,
            &mut None,
            &mut Vec::new(),
            out,
            replace_malformed,
        )?,
        abi::UTF8 => utf8(input, true, &mut Vec::new(), out, replace_malformed)?,
        abi::UTF16 | abi::UTF16_BE | abi::UTF16_LE => {
            let mut order = initial_order(Some(kind));
            utf16(
                legacy,
                input,
                true,
                &mut order,
                &mut Vec::new(),
                out,
                replace_malformed,
            )?;
        }
        abi::ASCII => {
            for (offset, &byte) in input.iter().enumerate() {
                if byte.is_ascii() {
                    out.push(u16::from(byte));
                } else {
                    replace_malformed.handle(offset, 1, false, out)?;
                }
            }
        }
        abi::WINDOWS_1252 => {
            let replace_unmappable = Action {
                mode: unmappable,
                replacement,
            };
            for (offset, &byte) in input.iter().enumerate() {
                match single_byte(kind, byte) {
                    Ok(unit) => out.push(unit),
                    Err(unmappable) => replace_unmappable.handle(offset, 1, unmappable, out)?,
                }
            }
        }
        _ => unreachable!("validated charset decoder kind"),
    }
    Ok(())
}

impl Decoder {
    pub(super) fn new(encoding: Encoding) -> Self {
        Self::with_policy(encoding, false)
    }
    pub(super) fn with_policy(encoding: Encoding, legacy: bool) -> Self {
        match encoding {
            Encoding::Utf32(order) => Self::Utf32 {
                kind: order.kind(),
                order: None,
                pending: Vec::new(),
            },
            Encoding::Utf8 => Self::Utf8(Vec::new()),
            Encoding::Utf16 | Encoding::Utf16Be | Encoding::Utf16Le => Self::Utf16 {
                legacy,
                order: match encoding {
                    Encoding::Utf16 => None,
                    Encoding::Utf16Be => Some(Order::Big),
                    _ => Some(Order::Little),
                },
                pending: Vec::new(),
            },
            Encoding::Ascii => Self::Ascii,
            Encoding::Latin1 => Self::Latin1,
            Encoding::Other(encoding) => Self::Other(encoding.new_decoder_without_bom_handling()),
        }
    }

    pub(super) fn decode(&mut self, input: &[u8], end: bool, out: &mut Vec<u16>) -> Result<()> {
        match self {
            Self::Utf32 {
                kind,
                order,
                pending,
            } => utf32(*kind, input, end, order, pending, out, Action::READER)
                .expect("replacement decoder"),
            Self::Utf8(pending) => utf8(input, end, pending, out, Action::READER)
                .expect("replacement decoder cannot report errors"),
            Self::Utf16 {
                legacy,
                order,
                pending,
            } => utf16(*legacy, input, end, order, pending, out, Action::READER)
                .expect("replacement decoder cannot report errors"),
            Self::Ascii => out.extend(input.iter().map(|&byte| {
                if byte.is_ascii() {
                    u16::from(byte)
                } else {
                    REPLACEMENT
                }
            })),
            Self::Latin1 => out.extend(input.iter().copied().map(u16::from)),
            Self::Other(decoder) => {
                let capacity = decoder
                    .max_utf16_buffer_length(input.len())
                    .context("input is too large to decode")?;
                let start = out.len();
                out.resize(start + capacity, 0);
                let (result, consumed, written, _) =
                    decoder.decode_to_utf16(input, &mut out[start..], end);
                ensure!(
                    result == encoding_rs::CoderResult::InputEmpty && consumed == input.len(),
                    "input buffer exceeded its decoded length"
                );
                out.truncate(start + written);
            }
        }
        Ok(())
    }
}

fn with_pending<'a>(pending: &mut Vec<u8>, input: &'a [u8]) -> Cow<'a, [u8]> {
    if pending.is_empty() {
        Cow::Borrowed(input)
    } else {
        let mut joined = std::mem::take(pending);
        joined.extend_from_slice(input);
        Cow::Owned(joined)
    }
}

fn utf8(
    input: &[u8],
    end: bool,
    pending: &mut Vec<u8>,
    out: &mut Vec<u16>,
    action: Action<'_>,
) -> std::result::Result<(), Invalid> {
    let complete = with_pending(pending, input);
    let mut bytes = complete.as_ref();
    while !bytes.is_empty() {
        match std::str::from_utf8(bytes) {
            Ok(text) => {
                let start = out.len();
                out.resize(start + text.len(), 0);
                let written = encoding_rs::mem::convert_str_to_utf16(text, &mut out[start..]);
                out.truncate(start + written);
                break;
            }
            Err(error) => {
                let (valid, invalid) = bytes.split_at(error.valid_up_to());
                out.extend(
                    std::str::from_utf8(valid)
                        .expect("validated UTF-8 prefix")
                        .encode_utf16(),
                );
                let count = abi::utf8_error_len(invalid, error.error_len(), end);
                if let Some(count) = count.or_else(|| end.then_some(invalid.len())) {
                    action.handle(complete.len() - invalid.len(), count, false, out)?;
                    bytes = &invalid[count..];
                } else {
                    pending.extend_from_slice(invalid);
                    break;
                }
            }
        }
    }
    Ok(())
}

fn utf16(
    legacy: bool,
    input: &[u8],
    end: bool,
    order: &mut Option<Order>,
    pending: &mut Vec<u8>,
    out: &mut Vec<u16>,
    action: Action<'_>,
) -> std::result::Result<(), Invalid> {
    let complete = with_pending(pending, input);
    let mut bytes = complete.as_ref();
    if order.is_none() {
        if bytes.len() < 2 && !end {
            pending.extend_from_slice(bytes);
            return Ok(());
        }
        let (initial, skip) = utf16_order(bytes);
        *order = Some(initial);
        bytes = &bytes[skip..];
    }
    let order = order.expect("UTF-16 byte order");
    while let [first, second, rest @ ..] = bytes {
        let unit = order.read([*first, *second]);
        if (0xd800..=0xdbff).contains(&unit) {
            let [third, fourth, tail @ ..] = rest else {
                break;
            };
            let low = order.read([*third, *fourth]);
            if (0xdc00..=0xdfff).contains(&low) {
                out.extend([unit, low]);
            } else {
                action.handle(complete.len() - bytes.len(), 4, false, out)?;
            }
            bytes = tail;
        } else {
            if (0xdc00..=0xdfff).contains(&unit) || (legacy && unit == 0xfffe) {
                action.handle(complete.len() - bytes.len(), 2, false, out)?;
            } else {
                out.push(unit);
            }
            bytes = rest;
        }
    }
    if end {
        if !bytes.is_empty() {
            action.handle(complete.len() - bytes.len(), bytes.len(), false, out)?;
        }
    } else {
        pending.extend_from_slice(bytes);
    }
    Ok(())
}

pub(super) fn utf32_start(kind: i32, input: &[u8], order: &mut Option<Order>) -> usize {
    if order.is_some() || input.len() < 4 {
        return 0;
    }
    let (initial, skip) = abi::Utf32::from_kind(kind)
        .expect("UTF-32 kind")
        .start(input);
    *order = Some(if initial == abi::Utf32::Little {
        Order::Little
    } else {
        Order::Big
    });
    skip
}

// OpenJDK accepts a BMP surrogate value as a single Java char here.
pub(super) fn utf32_units(order: Order, word: [u8; 4]) -> Option<([u16; 2], usize)> {
    let value = match order {
        Order::Big => u32::from_be_bytes(word),
        Order::Little => u32::from_le_bytes(word),
    };
    if value <= 0xffff {
        return Some(([value as u16, 0], 1));
    }
    let mut pair = [0; 2];
    char::from_u32(value)?.encode_utf16(&mut pair);
    Some((pair, 2))
}

fn utf32(
    kind: i32,
    input: &[u8],
    end: bool,
    order: &mut Option<Order>,
    pending: &mut Vec<u8>,
    out: &mut Vec<u16>,
    action: Action<'_>,
) -> std::result::Result<(), Invalid> {
    let complete = with_pending(pending, input);
    let skip = utf32_start(kind, &complete, order);
    let (words, tail) = complete[skip..].as_chunks::<4>();
    for (index, &word) in words.iter().enumerate() {
        if let Some((units, n)) = utf32_units(order.expect("UTF-32 byte order"), word) {
            out.extend_from_slice(&units[..n]);
        } else {
            action.handle(skip + index * 4, 4, false, out)?;
        }
    }
    if end && !tail.is_empty() {
        action.handle(complete.len() - tail.len(), tail.len(), false, out)?;
    } else {
        pending.extend_from_slice(tail);
    }
    Ok(())
}
