//! Decode a bounded ByteBuffer window, leaving incomplete input with the caller.

use javawc::wasm::archive_runtime::{charset_decoder as decoder, charset_encoder as coder};
use wasmtime::{ArrayRef, Caller, Linker, Result, Rooted, ensure};

use super::charset::{self, Order};
use crate::runtime_cli::archive::http::char_array;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    use javawc::wasm::archive_runtime::{Import, MODULE};

    for (name, legacy) in Import::CharsetDecoderStep.utf16_bindings() {
        linker.func_wrap(
            MODULE,
            name,
            move |mut caller: Caller<'_, T>,
                  bytes: Rooted<ArrayRef>,
                  start: i32,
                  length: i32,
                  capacity: i32,
                  kind: i32,
                  flags: i32,
                  replacement: Rooted<ArrayRef>,
                  malformed: i32,
                  unmappable: i32| {
                ensure!(
                    (decoder::UTF8..=decoder::UTF32_LE).contains(&kind),
                    "invalid charset decoder kind"
                );
                let replacement_char =
                    if malformed == decoder::REPLACE || unmappable == decoder::REPLACE {
                        replacement.get(&mut caller, 0)?.unwrap_i32() as u16
                    } else {
                        0
                    };
                let options = Options {
                    legacy,
                    kind,
                    capacity: usize::try_from(capacity)?,
                    end: flags & decoder::END_OF_INPUT != 0,
                    array_path: flags & decoder::ARRAY_PATH != 0,
                    read_only: flags & decoder::READ_ONLY_OUTPUT != 0,
                    replacement: replacement_char,
                    malformed,
                    unmappable,
                };
                let order = match flags >> decoder::ORDER_SHIFT {
                    decoder::ORDER_BIG => Some(Order::Big),
                    decoder::ORDER_LITTLE => Some(Order::Little),
                    _ => charset::initial_order(Some(kind)),
                };
                let step = bytes.with_i8_range(
                    &mut caller,
                    u32::try_from(start)?,
                    usize::try_from(length)?,
                    |input| decode(input, order, options),
                )?;
                let output = if step.output.is_empty() {
                    None
                } else {
                    Some(char_array(&mut caller, &replacement, step.output)?)
                };
                let order = match step.order {
                    Some(Order::Big) => decoder::ORDER_BIG,
                    Some(Order::Little) => decoder::ORDER_LITTLE,
                    None => 0,
                };
                Ok((
                    output,
                    step.consumed as i32,
                    step.status,
                    step.width as i32,
                    order,
                ))
            },
        )?;
    }
    Ok(())
}

struct Options {
    legacy: bool,
    kind: i32,
    capacity: usize,
    end: bool,
    array_path: bool,
    read_only: bool,
    replacement: u16,
    malformed: i32,
    unmappable: i32,
}

struct Step {
    output: Vec<u16>,
    order: Option<Order>,
    consumed: usize,
    status: i32,
    width: usize,
}

enum Item {
    Character {
        units: [u16; 2],
        count: usize,
        width: usize,
    },
    Fault {
        width: usize,
        unmappable: bool,
    },
    Underflow,
    Overflow,
}

impl Item {
    fn single(ch: u16, width: usize) -> Self {
        Self::Character {
            units: [ch, 0],
            count: 1,
            width,
        }
    }

    fn malformed(width: usize) -> Self {
        Self::Fault {
            width,
            unmappable: false,
        }
    }
}

fn decode(input: &[u8], mut order: Option<Order>, options: Options) -> Step {
    let mut consumed = 0;
    if decoder::Utf32::from_kind(options.kind).is_some() {
        consumed = charset::utf32_start(options.kind, input, &mut order);
    }
    if options.kind == decoder::UTF16 && order.is_none() && input.len() >= 2 {
        let (initial, skip) = charset::utf16_order(input);
        order = Some(initial);
        consumed = skip;
    }
    let mut output = Vec::with_capacity(options.capacity.min(input.len()));
    let ascii_compatible = matches!(
        options.kind,
        decoder::UTF8 | decoder::ASCII | decoder::WINDOWS_1252
    );
    let (status, width) = loop {
        let bytes = &input[consumed..];
        let remaining = options.capacity - output.len();
        let Some(&first) = bytes.first() else {
            break (coder::UNDERFLOW, 0);
        };
        // Only consume a proven writable prefix. The scalar path decides whether
        // overflow or a coding error wins at the first byte beyond that prefix.
        let limit = remaining.min(bytes.len());
        if !options.read_only && limit >= 16 {
            let count = if options.kind == decoder::LATIN1 {
                limit
            } else if ascii_compatible && bytes[..8].is_ascii() {
                encoding_rs::Encoding::ascii_valid_up_to(&bytes[..limit])
            } else {
                0
            };
            if count != 0 {
                let start = output.len();
                output.resize(start + count, 0);
                encoding_rs::mem::convert_latin1_to_utf16(&bytes[..count], &mut output[start..]);
                consumed += count;
                continue;
            }
        }
        let item = match options.kind {
            decoder::UTF32..=decoder::UTF32_LE => match bytes.first_chunk::<4>() {
                None => Item::Underflow,
                Some(word) => {
                    match charset::utf32_units(order.expect("UTF-32 byte order"), *word) {
                        Some((units, count)) => Item::Character {
                            units,
                            count,
                            width: 4,
                        },
                        None => Item::malformed(4),
                    }
                }
            },
            decoder::UTF8 => utf8(bytes, remaining),
            decoder::UTF16 | decoder::UTF16_BE | decoder::UTF16_LE => {
                utf16(bytes, order.unwrap_or(Order::Big), options.legacy)
            }
            decoder::ASCII | decoder::LATIN1 | decoder::WINDOWS_1252 => {
                if remaining == 0 && options.array_path {
                    Item::Overflow
                } else {
                    match charset::single_byte(options.kind, first) {
                        Ok(ch) => Item::single(ch, 1),
                        Err(unmappable) => Item::Fault {
                            width: 1,
                            unmappable,
                        },
                    }
                }
            }
            _ => unreachable!("validated decoder kind"),
        };
        match item {
            Item::Overflow => break (coder::OVERFLOW, 0),
            Item::Underflow if !options.end => break (coder::UNDERFLOW, 0),
            Item::Character {
                units,
                count,
                width,
            } => {
                if remaining < count {
                    break (coder::OVERFLOW, 0);
                }
                if options.read_only {
                    // These multibyte loops update the input marker before
                    // the failed CharBuffer.put. Single-byte loops update it after.
                    if options.kind <= decoder::UTF16_LE
                        || decoder::Utf32::from_kind(options.kind).is_some()
                    {
                        consumed += width;
                    }
                    break (decoder::READ_ONLY_LOOP, 0);
                }
                output.extend_from_slice(&units[..count]);
                consumed += width;
                continue;
            }
            _ => {}
        }
        let (width, unmappable) = match item {
            Item::Underflow => (bytes.len(), false),
            Item::Fault { width, unmappable } => (width, unmappable),
            _ => unreachable!("decoder fault"),
        };
        let action = if unmappable {
            options.unmappable
        } else {
            options.malformed
        };
        match action {
            decoder::IGNORE => {}
            decoder::REPLACE => {
                if remaining == 0 {
                    break (coder::OVERFLOW, 0);
                }
                if options.read_only {
                    break (decoder::READ_ONLY_REPLACEMENT, 0);
                }
                output.push(options.replacement);
            }
            _ => {
                break (
                    if unmappable {
                        coder::UNMAPPABLE
                    } else {
                        coder::MALFORMED
                    },
                    width,
                );
            }
        }
        consumed += width;
    };
    Step {
        output,
        order,
        consumed,
        status,
        width,
    }
}

fn utf8(bytes: &[u8], remaining: usize) -> Item {
    let first = bytes[0];
    let width = match first {
        0..=0x7f => return Item::single(u16::from(first), 1),
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf7 => 4,
        _ => return Item::malformed(1),
    };
    if bytes.len() < width || remaining < (if width == 4 { 2 } else { 1 }) {
        let continuation = |byte: u8| (0x80..=0xbf).contains(&byte);
        let invalid_second = bytes.get(1).is_some_and(|&byte| {
            !continuation(byte)
                || first == 0xe0 && byte < 0xa0
                || first == 0xf0 && byte < 0x90
                || first == 0xf4 && byte > 0x8f
        });
        if first > 0xf4 || width >= 3 && invalid_second {
            return Item::malformed(1);
        }
        if width == 4 && bytes.get(2).is_some_and(|&byte| !continuation(byte)) {
            return Item::malformed(2);
        }
        return if bytes.len() < width {
            Item::Underflow
        } else {
            Item::Overflow
        };
    }
    match std::str::from_utf8(&bytes[..width]) {
        Ok(text) => {
            let mut units = [0; 2];
            let count = text
                .chars()
                .next()
                .expect("nonempty UTF-8")
                .encode_utf16(&mut units)
                .len();
            Item::Character {
                units,
                count,
                width,
            }
        }
        Err(error) => Item::malformed(
            decoder::utf8_error_len(&bytes[..width], error.error_len(), true)
                .expect("complete UTF-8 sequence"),
        ),
    }
}

fn utf16(bytes: &[u8], order: Order, legacy: bool) -> Item {
    let [first, second, tail @ ..] = bytes else {
        return Item::Underflow;
    };
    let unit = order.read([*first, *second]);
    match unit {
        0xd800..=0xdbff => match tail {
            [third, fourth, ..] => {
                let low = order.read([*third, *fourth]);
                if (0xdc00..=0xdfff).contains(&low) {
                    Item::Character {
                        units: [unit, low],
                        count: 2,
                        width: 4,
                    }
                } else {
                    Item::malformed(4)
                }
            }
            _ => Item::Underflow,
        },
        0xdc00..=0xdfff => Item::malformed(2),
        0xfffe if legacy => Item::malformed(2),
        _ => Item::single(unit, 2),
    }
}
