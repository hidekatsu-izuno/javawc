use std::borrow::Cow;

use wasmtime::{Result, ensure, error::Context};

use crate::runtime_cli::archive::structured::Encoding;

pub(super) enum Decoder {
    Utf8(Vec<u8>),
    Utf16 {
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

const REPLACEMENT: u16 = 0xfffd;

impl Decoder {
    pub(super) fn new(encoding: Encoding) -> Self {
        match encoding {
            Encoding::Utf8 => Self::Utf8(Vec::new()),
            Encoding::Utf16 | Encoding::Utf16Be | Encoding::Utf16Le => Self::Utf16 {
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
            Self::Utf8(pending) => utf8(input, end, pending, out),
            Self::Utf16 { order, pending } => utf16(input, end, order, pending, out),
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
                out.resize(capacity, 0);
                let (result, consumed, written, _) = decoder.decode_to_utf16(input, out, end);
                ensure!(
                    result == encoding_rs::CoderResult::InputEmpty && consumed == input.len(),
                    "input buffer exceeded its decoded length"
                );
                out.truncate(written);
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

fn utf8(input: &[u8], end: bool, pending: &mut Vec<u8>, out: &mut Vec<u16>) {
    let bytes = with_pending(pending, input);
    let mut bytes = bytes.as_ref();
    while !bytes.is_empty() {
        match std::str::from_utf8(bytes) {
            Ok(text) => {
                out.extend(text.encode_utf16());
                break;
            }
            Err(error) => {
                let (valid, invalid) = bytes.split_at(error.valid_up_to());
                out.extend(
                    std::str::from_utf8(valid)
                        .expect("validated UTF-8 prefix")
                        .encode_utf16(),
                );
                let count = if matches!(invalid, [0xed, 0xa0..=0xbf, ..]) {
                    // OpenJDK treats an encoded surrogate as one malformed sequence.
                    match invalid.get(2) {
                        Some(0x80..=0xbf) => Some(3),
                        None if !end => None,
                        _ => Some(2),
                    }
                } else {
                    error.error_len()
                };
                if let Some(count) = count {
                    out.push(REPLACEMENT);
                    bytes = &invalid[count..];
                } else {
                    if end {
                        out.push(REPLACEMENT);
                    } else {
                        pending.extend_from_slice(invalid);
                    }
                    break;
                }
            }
        }
    }
}

fn utf16(
    input: &[u8],
    end: bool,
    order: &mut Option<Order>,
    pending: &mut Vec<u8>,
    out: &mut Vec<u16>,
) {
    let bytes = with_pending(pending, input);
    let mut bytes = bytes.as_ref();
    if order.is_none() {
        if bytes.len() < 2 && !end {
            pending.extend_from_slice(bytes);
            return;
        }
        let initial = match bytes {
            [0xfe, 0xff, tail @ ..] => {
                bytes = tail;
                Order::Big
            }
            [0xff, 0xfe, tail @ ..] => {
                bytes = tail;
                Order::Little
            }
            _ => Order::Big,
        };
        *order = Some(initial);
    }
    let read = match order.expect("UTF-16 byte order") {
        Order::Big => u16::from_be_bytes,
        Order::Little => u16::from_le_bytes,
    };
    while let [first, second, rest @ ..] = bytes {
        let unit = read([*first, *second]);
        if (0xd800..=0xdbff).contains(&unit) {
            let [third, fourth, tail @ ..] = rest else {
                break;
            };
            let low = read([*third, *fourth]);
            if (0xdc00..=0xdfff).contains(&low) {
                out.extend([unit, low]);
            } else {
                out.push(REPLACEMENT);
            }
            bytes = tail;
        } else {
            out.push(if (0xdc00..=0xdfff).contains(&unit) {
                REPLACEMENT
            } else {
                unit
            });
            bytes = rest;
        }
    }
    if end {
        if !bytes.is_empty() {
            out.push(REPLACEMENT);
        }
    } else {
        pending.extend_from_slice(bytes);
    }
}
