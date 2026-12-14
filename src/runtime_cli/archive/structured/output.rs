//! In-memory Java byte and character streams and their text encodings.

use std::borrow::Cow;
use wasmtime::{ArrayRef, ArrayRefPre, AsContextMut, Val};

use super::*;
use abi::charset_decoder::Utf32;

#[derive(Clone, Copy)]
pub(in crate::runtime_cli) enum Encoding {
    Utf8,
    Utf16,
    Utf16Be,
    Utf16Le,
    Utf32(Utf32),
    Ascii,
    Latin1,
    Other(&'static encoding_rs::Encoding),
}

impl Encoding {
    fn known(kind: i32) -> Result<Self> {
        use abi::charset_decoder as id;
        Ok(match kind {
            id::UTF8 => Self::Utf8,
            id::UTF16 => Self::Utf16,
            id::UTF16_BE => Self::Utf16Be,
            id::UTF16_LE => Self::Utf16Le,
            id::ASCII => Self::Ascii,
            id::LATIN1 => Self::Latin1,
            _ => Self::Utf32(Utf32::from_kind(kind).context("invalid text encoding ID")?),
        })
    }

    pub(in crate::runtime_cli) fn open(label: &str) -> Option<Self> {
        let (first, suffix) = label.as_bytes().split_first()?;
        if !first.is_ascii_alphanumeric()
            || !suffix.iter().all(|&unit| {
                unit.is_ascii_alphanumeric() || matches!(unit, b'-' | b'+' | b'.' | b':' | b'_')
            })
        {
            return None;
        }
        Some(match label.to_ascii_lowercase().as_str() {
            "utf-8" | "utf8" | "unicode-1-1-utf-8" => Self::Utf8,
            "utf-32" | "utf32" | "utf_32" => Self::Utf32(Utf32::Auto),
            "utf-32be" | "utf_32be" | "x-utf-32be" => Self::Utf32(Utf32::Big),
            "utf-32le" | "utf_32le" | "x-utf-32le" => Self::Utf32(Utf32::Little),
            "utf-16" | "utf16" | "unicode" => Self::Utf16,
            "utf-16be" | "utf_16be" | "unicodebigunmarked" => Self::Utf16Be,
            "utf-16le" | "utf_16le" | "unicodelittleunmarked" => Self::Utf16Le,
            "us-ascii" | "ascii" | "iso646-us" | "ansi_x3.4-1968" => Self::Ascii,
            "iso-8859-1" | "iso8859_1" | "iso8859-1" | "latin1" | "l1" => Self::Latin1,
            "x-macroman" => Self::Other(encoding_rs::MACINTOSH),
            "x-maccyrillic" => Self::Other(encoding_rs::X_MAC_CYRILLIC),
            "x-windows-874" => Self::Other(encoding_rs::WINDOWS_874),
            "gb18030-2022" => Self::Other(encoding_rs::GB18030),
            label => Self::Other(encoding_rs::Encoding::for_label_no_replacement(
                label.as_bytes(),
            )?),
        })
    }

    pub(in crate::runtime_cli::archive) fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf32(Utf32::Auto) => "UTF-32",
            Self::Utf32(Utf32::Big) => "UTF-32BE",
            Self::Utf32(Utf32::Little) => "UTF-32LE",
            Self::Utf16 => "UTF-16",
            Self::Utf16Be => "UTF-16BE",
            Self::Utf16Le => "UTF-16LE",
            Self::Ascii => "US-ASCII",
            Self::Latin1 => "ISO-8859-1",
            Self::Other(encoding) if encoding == encoding_rs::GB18030 => "GB18030",
            Self::Other(encoding) if encoding == encoding_rs::MACINTOSH => "x-MacRoman",
            Self::Other(encoding) if encoding == encoding_rs::X_MAC_CYRILLIC => "x-MacCyrillic",
            Self::Other(encoding) if encoding == encoding_rs::WINDOWS_874 => "x-windows-874",
            Self::Other(encoding) => encoding.name(),
        }
    }

    pub(super) fn can_encode(self, ch: char) -> bool {
        match self {
            Self::Ascii => ch.is_ascii(),
            Self::Latin1 => ch as u32 <= 0xff,
            Self::Other(encoding) if !ch.is_ascii() => {
                let mut storage = [0; 4];
                !encoding.encode(ch.encode_utf8(&mut storage)).2
            }
            _ => true,
        }
    }

    pub(in crate::runtime_cli) fn encode_strict(self, text: &str) -> Option<Cow<'_, [u8]>> {
        match self {
            Self::Utf8 => Some(Cow::Borrowed(text.as_bytes())),
            Self::Ascii | Self::Latin1 if text.is_ascii() => Some(Cow::Borrowed(text.as_bytes())),
            Self::Ascii => None,
            Self::Latin1 => text
                .chars()
                .map(|ch| u8::try_from(ch).ok())
                .collect::<Option<Vec<_>>>()
                .map(Cow::Owned),
            Self::Other(encoding) => {
                let (bytes, _, errors) = encoding.encode(text);
                (!errors).then_some(bytes)
            }
            Self::Utf16 | Self::Utf16Be | Self::Utf16Le | Self::Utf32(_) => {
                Some(Cow::Owned(self.encode(text)))
            }
        }
    }

    pub(super) fn encode(self, text: &str) -> Vec<u8> {
        match self {
            Self::Utf32(order) => text.chars().flat_map(|ch| order.encode(ch)).collect(),
            Self::Utf8 => text.as_bytes().to_vec(),
            Self::Utf16 | Self::Utf16Be | Self::Utf16Le => {
                let mut output = Vec::new();
                if matches!(self, Self::Utf16) {
                    output.extend_from_slice(&[0xfe, 0xff]);
                }
                for unit in text.encode_utf16() {
                    let bytes = if matches!(self, Self::Utf16Le) {
                        unit.to_le_bytes()
                    } else {
                        unit.to_be_bytes()
                    };
                    output.extend_from_slice(&bytes);
                }
                output
            }
            Self::Ascii | Self::Latin1 => text
                .chars()
                .map(|ch| if self.can_encode(ch) { ch as u8 } else { b'?' })
                .collect(),
            Self::Other(encoding) => encoding.encode(text).0.into_owned(),
        }
    }

    pub(in crate::runtime_cli::archive) fn encode_string(self, units: &[u16]) -> Vec<u8> {
        if units.is_empty() {
            return Vec::new();
        }
        if let Some(bytes) = super::super::decoder::encode_replacing(self, units) {
            return bytes;
        }
        let text: String = char::decode_utf16(units.iter().copied())
            .map(|unit| unit.unwrap_or('?'))
            .collect();
        if let Self::Other(codec) = self {
            let (bytes, _, unmappable) = codec.encode(&text);
            if !unmappable {
                return bytes.into_owned();
            }
            // The Java String API substitutes replacement bytes for characters
            // outside the charset. encoding_rs would write HTML references.
            let text: String = text
                .chars()
                .map(|ch| if self.can_encode(ch) { ch } else { '?' })
                .collect();
            return self.encode(&text);
        }
        self.encode(&text)
    }

    pub(in crate::runtime_cli) fn decode(self, input: &[u8]) -> Cow<'_, str> {
        match self {
            Self::Utf32(_) => {
                let mut units = Vec::new();
                super::super::decoder::decode_replacing(self, input, false, &mut units)
                    .expect("UTF-32 replacement");
                Cow::Owned(String::from_utf16_lossy(&units))
            }
            Self::Utf8 => String::from_utf8_lossy(input),
            Self::Utf16 | Self::Utf16Be | Self::Utf16Le => {
                let (input, le) = match self {
                    Self::Utf16 if input.starts_with(&[0xff, 0xfe]) => (&input[2..], true),
                    Self::Utf16 if input.starts_with(&[0xfe, 0xff]) => (&input[2..], false),
                    _ => (input, matches!(self, Self::Utf16Le)),
                };
                let units = input.chunks(2).map(|bytes| match bytes {
                    &[first, last] if le => u16::from_le_bytes([first, last]),
                    &[first, last] => u16::from_be_bytes([first, last]),
                    _ => 0xfffd,
                });
                Cow::Owned(
                    char::decode_utf16(units)
                        .map(|ch| ch.unwrap_or(char::REPLACEMENT_CHARACTER))
                        .collect(),
                )
            }
            Self::Ascii => Cow::Owned(
                input
                    .iter()
                    .map(|&byte| {
                        if byte.is_ascii() {
                            char::from(byte)
                        } else {
                            char::REPLACEMENT_CHARACTER
                        }
                    })
                    .collect(),
            ),
            Self::Latin1 => Cow::Owned(input.iter().map(|&byte| char::from(byte)).collect()),
            Self::Other(encoding) => encoding.decode_without_bom_handling(input).0,
        }
    }

    pub(in crate::runtime_cli) fn decode_strict(self, input: &[u8]) -> Option<Cow<'_, str>> {
        if matches!(self, Self::Latin1) {
            return Some(self.decode(input));
        }
        if matches!(self, Self::Ascii) {
            return std::str::from_utf8(input)
                .ok()
                .filter(|text| text.is_ascii())
                .map(Cow::Borrowed);
        }
        let (codec, input) = match self {
            Self::Utf32(order) => {
                let (order, skip) = order.start(input);
                let (words, tail) = input[skip..].as_chunks::<4>();
                if !tail.is_empty() {
                    return None;
                }
                return words
                    .iter()
                    .map(|&word| char::from_u32(order.read(word)))
                    .collect::<Option<String>>()
                    .map(Cow::Owned);
            }
            Self::Utf16 if input.starts_with(&[0xff, 0xfe]) => (encoding_rs::UTF_16LE, &input[2..]),
            Self::Utf16 if input.starts_with(&[0xfe, 0xff]) => (encoding_rs::UTF_16BE, &input[2..]),
            Self::Utf16 | Self::Utf16Be => (encoding_rs::UTF_16BE, input),
            Self::Utf16Le => (encoding_rs::UTF_16LE, input),
            Self::Utf8 => (encoding_rs::UTF_8, input),
            Self::Other(codec) => (codec, input),
            Self::Latin1 | Self::Ascii => unreachable!(),
        };
        codec.decode_without_bom_handling_and_without_replacement(input)
    }
}

fn encoding<T>(caller: &mut Caller<'_, T>, label: Option<GuestArray>) -> Result<Option<Encoding>> {
    let Some(label) = label else {
        return Ok(Some(Encoding::Utf8));
    };
    // StandardCharsets supplies short canonical names. Read those packed
    // units once without allocating either a Vec or a Rust String.
    let len = label.len(&*caller)? as usize;
    let mut buf = [0u16; 10];
    if let Some(name) = buf.get_mut(..len) {
        label.copy_i16_range_to_slice(&mut *caller, 0, name)?;
        for charset in [
            Encoding::Utf8,
            Encoding::Utf16,
            Encoding::Utf16Be,
            Encoding::Utf16Le,
            Encoding::Ascii,
            Encoding::Latin1,
        ] {
            let canonical = charset.name();
            if canonical.len() == len && name.iter().copied().eq(canonical.bytes().map(u16::from)) {
                return Ok(Some(charset));
            }
        }
        return Ok(Encoding::open(&String::from_utf16_lossy(name)));
    }
    Ok(Encoding::open(&string(caller, &label)?))
}

struct StreamEncoder {
    encoding: Encoding,
    high: Option<u16>,
    started: bool,
    strict: bool,
    bytes: Vec<u8>,
}

impl StreamEncoder {
    const CAPACITY: usize = 8192;

    // ASCII occupies exactly one UTF-8 byte. Keep the normal encoder's
    // packet boundaries even if a previous write left a partial packet.
    fn write_text(
        &mut self,
        text: &[u16],
        separator: &[u16],
        packets: &mut Vec<Vec<u8>>,
    ) -> Result<(), i32> {
        if self.high.is_none()
            && matches!(self.encoding, Encoding::Utf8)
            && text.iter().chain(separator).all(|&unit| unit < 128)
        {
            let mut units = text.iter().chain(separator).map(|&unit| unit as u8);
            let mut remaining = text.len() + separator.len();
            self.started |= remaining != 0;
            while remaining != 0 {
                if self.bytes.len() == Self::CAPACITY {
                    packets.push(std::mem::take(&mut self.bytes));
                }
                let count = remaining.min(Self::CAPACITY - self.bytes.len());
                self.bytes.extend(units.by_ref().take(count));
                remaining -= count;
            }
            return Ok(());
        }
        self.write(text, packets)?;
        self.write(separator, packets)
    }

    fn name(&self) -> &'static str {
        match self.encoding {
            Encoding::Utf8 => "UTF8",
            Encoding::Utf16 => "UTF-16",
            Encoding::Utf16Be => "UnicodeBigUnmarked",
            Encoding::Utf16Le => "UnicodeLittleUnmarked",
            Encoding::Ascii => "ASCII",
            Encoding::Latin1 => "ISO8859_1",
            other => other.name(),
        }
    }

    fn write(&mut self, input: &[u16], packets: &mut Vec<Vec<u8>>) -> Result<(), i32> {
        for &unit in input {
            if let Some(high) = self.high.take() {
                if (0xdc00..=0xdfff).contains(&unit) {
                    let cp =
                        0x10000 + ((u32::from(high) - 0xd800) << 10) + (u32::from(unit) - 0xdc00);
                    self.put(char::from_u32(cp), packets)?;
                    continue;
                }
                self.put(None, packets)?;
            }
            if (0xd800..=0xdbff).contains(&unit) {
                self.high = Some(unit);
            } else {
                self.put(char::from_u32(u32::from(unit)), packets)?;
            }
        }
        Ok(())
    }

    fn put(&mut self, scalar: Option<char>, packets: &mut Vec<Vec<u8>>) -> Result<(), i32> {
        if self.strict {
            let scalar = scalar.ok_or(1)?;
            if !self.encoding.can_encode(scalar) {
                return Err(-(scalar.len_utf16() as i32));
            }
        }
        let mut storage = [0; 4];
        match self.encoding {
            Encoding::Utf32(order) => self.push(
                &order.encode(scalar.unwrap_or(char::REPLACEMENT_CHARACTER)),
                packets,
            ),
            Encoding::Utf8 => self.push(
                scalar.unwrap_or('?').encode_utf8(&mut storage).as_bytes(),
                packets,
            ),
            Encoding::Utf16 | Encoding::Utf16Be | Encoding::Utf16Le => {
                if matches!(self.encoding, Encoding::Utf16) && !self.started {
                    self.push(&[0xfe, 0xff], packets);
                }
                let mut units = [0; 2];
                let units = scalar
                    .unwrap_or(char::REPLACEMENT_CHARACTER)
                    .encode_utf16(&mut units);
                for (index, unit) in units.iter().enumerate() {
                    let bytes = if matches!(self.encoding, Encoding::Utf16Le) {
                        unit.to_le_bytes()
                    } else {
                        unit.to_be_bytes()
                    };
                    storage[index * 2..index * 2 + 2].copy_from_slice(&bytes);
                }
                self.push(&storage[..units.len() * 2], packets);
            }
            encoding => {
                let ch = scalar.filter(|&ch| encoding.can_encode(ch)).unwrap_or('?');
                self.push(&encoding.encode(ch.encode_utf8(&mut storage)), packets);
            }
        }
        self.started = true;
        Ok(())
    }

    fn push(&mut self, bytes: &[u8], packets: &mut Vec<Vec<u8>>) {
        if self.bytes.len() + bytes.len() > Self::CAPACITY {
            packets.push(std::mem::replace(
                &mut self.bytes,
                Vec::with_capacity(Self::CAPACITY),
            ));
        }
        self.bytes.extend_from_slice(bytes);
    }

    fn finish(&mut self, close: bool, packets: &mut Vec<Vec<u8>>) -> Result<(), i32> {
        if close && self.high.take().is_some() {
            self.put(None, packets)?;
        }
        if !self.bytes.is_empty() {
            packets.push(std::mem::take(&mut self.bytes));
        }
        Ok(())
    }
}

fn encode_batch<T>(
    caller: &mut Caller<'_, T>,
    runtime: fn(&mut T) -> &mut super::super::Runtime,
    handle: &Handle,
    input: Option<(GuestArray, i32, i32)>,
    mode: i32,
    bytes: &GuestArray,
    batch: &GuestArray,
) -> Result<(GuestArray, i32)> {
    let chars = input
        .map(|(input, offset, length)| char_range(caller, &input, offset, length))
        .transpose()?;
    let separator: Cow<'_, [u16]> = if mode == abi::text_writer::PRINTLN && chars.is_some() {
        match runtime(caller.data_mut()).line_separator() {
            "\n" => Cow::Borrowed(&[10]),
            "\r\n" => Cow::Borrowed(&[13, 10]),
            other => Cow::Owned(other.encode_utf16().collect()),
        }
    } else {
        Cow::Borrowed(&[])
    };
    let mut packets = Vec::new();
    let result = {
        let mut encoder = data::<Mutex<StreamEncoder>, _>(caller, handle)?
            .lock()
            .expect("stream encoder");
        match chars {
            Some(chars) => encoder
                .write_text(&chars, &separator, &mut packets)
                .and_then(|()| {
                    if matches!(mode, abi::text_writer::PRINT | abi::text_writer::PRINTLN) {
                        encoder.finish(false, &mut packets)
                    } else {
                        Ok(())
                    }
                }),
            None => encoder.finish(mode == 2, &mut packets),
        }
    };
    let chunks = packets
        .into_iter()
        .map(|packet| {
            bytes_array(&mut *caller, bytes, &packet).map(|bytes| Val::AnyRef(Some(bytes.into())))
        })
        .collect::<Result<Vec<_>>>()?;
    let ty = batch.ty(&*caller)?;
    let constructor = ArrayRefPre::new(&mut *caller, ty);
    let result = result.err().unwrap_or(0);
    Ok((ArrayRef::new_fixed(caller, &constructor, &chunks)?, result))
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut super::super::Runtime,
) -> Result<()> {
    for (import, strict) in [
        (Import::StreamWriterOpen, false),
        (Import::StreamWriterOpenStrict, true),
    ] {
        linker.func_wrap(
            abi::MODULE,
            import.name(),
            move |mut caller: Caller<'_, T>, label: Option<GuestArray>| {
                let Some(encoding) = encoding(&mut caller, label)? else {
                    return Ok(None);
                };
                let encoder = Mutex::new(StreamEncoder {
                    encoding,
                    high: None,
                    started: false,
                    strict,
                    bytes: Vec::new(),
                });
                ExternRef::new(&mut caller, encoder).map(Some)
            },
        )?;
    }
    linker.func_wrap(
        abi::MODULE,
        Import::StreamWriterEncoding.name(),
        |mut caller: Caller<'_, T>, handle: Handle, template: GuestArray| {
            let name = data::<Mutex<StreamEncoder>, _>(&caller, &handle)?
                .lock()
                .expect("stream encoder")
                .name();
            char_array(&mut caller, &template, name.encode_utf16())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::StreamWriterEncode.name(),
        move |mut caller: Caller<'_, T>,
              handle: Handle,
              input: Option<GuestArray>,
              offset: i32,
              length: i32,
              mode: i32,
              bytes: GuestArray,
              batch: GuestArray| {
            encode_batch(
                &mut caller,
                runtime,
                &handle,
                input.map(|input| (input, offset, length)),
                mode,
                &bytes,
                &batch,
            )
            .map(|(batch, _)| batch)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::StreamWriterEncodeChecked.name(),
        move |mut caller: Caller<'_, T>,
              handle: Handle,
              input: Option<GuestArray>,
              offset: i32,
              length: i32,
              mode: i32,
              bytes: GuestArray,
              batch: GuestArray| {
            encode_batch(
                &mut caller,
                runtime,
                &handle,
                input.map(|input| (input, offset, length)),
                mode,
                &bytes,
                &batch,
            )
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::JavaCharsetName.name(),
        |mut caller: Caller<'_, T>, name: GuestArray, release: i32| {
            let label = string(&mut caller, &name)?;
            ensure!(
                matches!(release, 8 | 11 | 17 | 21 | 25),
                "invalid Java charset release"
            );
            let registry = abi::charsets::registry(release as u16);
            registry
                .canonical(&label)
                .map(|canonical| char_array(&mut caller, &name, canonical.encode_utf16()))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextCharsetName.name(),
        |mut caller: Caller<'_, T>, name: GuestArray, template: GuestArray| {
            encoding(&mut caller, Some(name))?
                .map(|encoding| char_array(&mut caller, &template, encoding.name().encode_utf16()))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextEncodeKnown.name(),
        |mut caller: Caller<'_, T>, chars: GuestArray, kind: i32, template: GuestArray| {
            let encoding = Encoding::known(kind)?;
            let bytes = encoding.encode_string(&units(&mut caller, &chars)?);
            bytes_array(&mut caller, &template, &bytes)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextEncode.name(),
        |mut caller: Caller<'_, T>,
         chars: GuestArray,
         charset: Option<GuestArray>,
         template: GuestArray| {
            let Some(encoding) = encoding(&mut caller, charset)? else {
                return Ok(None);
            };
            let bytes = encoding.encode_string(&units(&mut caller, &chars)?);
            Ok(Some(bytes_array(&mut caller, &template, &bytes)?))
        },
    )?;
    for (name, legacy) in Import::TextDecodeKnown.utf16_bindings() {
        linker.func_wrap(
            abi::MODULE,
            name,
            move |mut caller: Caller<'_, T>,
                  array: GuestArray,
                  offset: i32,
                  length: i32,
                  kind: i32,
                  template: GuestArray| {
                let encoding = Encoding::known(kind)?;
                decode_array(
                    &mut caller,
                    array,
                    offset,
                    length,
                    encoding,
                    template,
                    legacy,
                )
            },
        )?;
    }
    for (name, legacy) in Import::TextDecode.utf16_bindings() {
        linker.func_wrap(
            abi::MODULE,
            name,
            move |mut caller: Caller<'_, T>,
                  array: GuestArray,
                  offset: i32,
                  length: i32,
                  charset: Option<GuestArray>,
                  template: GuestArray| {
                let Some(encoding) = encoding(&mut caller, charset)? else {
                    return Ok(None);
                };
                decode_array(
                    &mut caller,
                    array,
                    offset,
                    length,
                    encoding,
                    template,
                    legacy,
                )
                .map(Some)
            },
        )?;
    }
    linker.func_wrap(
        abi::MODULE,
        Import::StreamBufferWrite.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         input: Option<GuestArray>,
         offset: i32,
         length: i32| {
            let buffer = data::<Input, _>(&caller, &handle)?.clone();
            let mut buffer = buffer.lock().expect("stream buffer");
            if let Some(input) = input {
                return buffer.append(&mut caller, &input, offset, length);
            }
            match &mut *buffer {
                InputData::Bytes(bytes) => bytes.push(offset as u8),
                InputData::Chars(chars) => chars.push(offset as u16),
            }
            Ok(())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::StreamBufferLength.name(),
        |caller: Caller<'_, T>, handle: Handle| {
            let buffer = data::<Input, _>(&caller, &handle)?
                .lock()
                .expect("stream buffer");
            let length = match &*buffer {
                InputData::Bytes(bytes) => bytes.len(),
                InputData::Chars(chars) => chars.len(),
            };
            Ok(i32::try_from(length)?)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::StreamBufferClear.name(),
        |caller: Caller<'_, T>, handle: Handle| {
            let mut buffer = data::<Input, _>(&caller, &handle)?
                .lock()
                .expect("stream buffer");
            match &mut *buffer {
                InputData::Bytes(bytes) => bytes.clear(),
                InputData::Chars(chars) => chars.clear(),
            }
            Ok(())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::StreamBufferBytes.name(),
        |mut caller: Caller<'_, T>, handle: Handle, template: GuestArray| {
            let buffer = data::<Input, _>(&caller, &handle)?.clone();
            let lock = buffer.lock().expect("stream buffer");
            let InputData::Bytes(bytes) = &*lock else {
                wasmtime::bail!("expected a byte stream");
            };
            bytes_array(&mut caller, &template, bytes)
        },
    )?;
    for (name, legacy) in Import::StreamBufferText.utf16_bindings() {
        linker.func_wrap(
            abi::MODULE,
            name,
            move |mut caller: Caller<'_, T>,
                  handle: Handle,
                  charset: Option<GuestArray>,
                  template: GuestArray| {
                let Some(encoding) = encoding(&mut caller, charset)? else {
                    return Ok(None);
                };
                let buffer = data::<Input, _>(&caller, &handle)?.clone();
                let lock = buffer.lock().expect("stream buffer");
                let chars = match &*lock {
                    InputData::Bytes(bytes) => {
                        let chars = decode_chars(encoding, bytes, legacy)?;
                        super::super::http::char_array_from_slice(&mut caller, &template, &chars)?
                    }
                    InputData::Chars(chars) => {
                        super::super::http::char_array_from_slice(&mut caller, &template, chars)?
                    }
                };
                Ok(Some(chars))
            },
        )?;
    }
    Ok(())
}

pub(in crate::runtime_cli) fn char_range(
    caller: &mut impl AsContextMut,
    input: &GuestArray,
    offset: i32,
    length: i32,
) -> Result<Vec<u16>> {
    let mut out = Vec::new();
    append_chars(caller, input, offset, length, &mut out)?;
    Ok(out)
}

pub(super) fn append_chars(
    caller: &mut impl AsContextMut,
    input: &GuestArray,
    offset: i32,
    length: i32,
    out: &mut Vec<u16>,
) -> Result<()> {
    let start = u32::try_from(offset)?;
    let end = start
        .checked_add(u32::try_from(length)?)
        .context("character stream range")?;
    ensure!(
        matches!(
            input.ty(caller.as_context())?.element_type(),
            StorageType::I16
        ) && end <= input.len(caller.as_context())?,
        "invalid character stream range"
    );
    let old = out.len();
    let count = (end - start) as usize;
    out.try_reserve(count).context("growing character stream")?;
    out.resize(old + count, 0);
    if let Err(error) = input.copy_i16_range_to_slice(caller, start, &mut out[old..]) {
        out.truncate(old);
        return Err(error);
    }
    Ok(())
}

fn decode_array<T>(
    caller: &mut Caller<'_, T>,
    array: GuestArray,
    offset: i32,
    length: i32,
    encoding: Encoding,
    template: GuestArray,
    legacy: bool,
) -> Result<GuestArray> {
    let chars = array.with_i8_range(
        &mut *caller,
        u32::try_from(offset)?,
        usize::try_from(length)?,
        |bytes| decode_chars(encoding, bytes, legacy),
    )??;
    super::super::http::char_array_from_slice(caller, &template, &chars)
}

fn decode_chars(encoding: Encoding, bytes: &[u8], legacy: bool) -> Result<Vec<u16>> {
    let capacity = match encoding {
        Encoding::Utf16 | Encoding::Utf16Be | Encoding::Utf16Le => bytes.len().div_ceil(2),
        _ => bytes.len(),
    };
    let mut out = Vec::with_capacity(capacity);
    super::super::decoder::decode_replacing(encoding, bytes, legacy, &mut out)?;
    Ok(out)
}
