//! Bounded XML input and Java stream callbacks shared by SAX and StAX.

use std::io::{self, Read};

use encoding_rs::{DecoderResult, UTF_8, UTF_16BE, UTF_16LE};
use fastxml::{Parser, event::XmlEvent};
use javawc::wasm::archive_runtime::sax as abi;
use wasmtime::{AsContextMut, EqRef, OwnedRooted, Result, RootScope, Rooted, StructRef, TypedFunc};

use super::{Encoding, GuestArray};
use crate::runtime_cli::{
    archive::{char_range, object::Payload},
    http_io::GuestBytes,
};

type GuestRef = Option<Rooted<EqRef>>;
pub(super) type ReadGuest = TypedFunc<(GuestRef, GuestRef, i32), GuestRef>;

pub(super) struct Input<F> {
    read_chunk: F,
    encoding: Encoding,
    decoder: Decoder,
    output: Vec<u8>,
    position: usize,
    eof: bool,
}

impl<F: FnMut() -> io::Result<Vec<u8>>> Input<F> {
    pub(super) fn new(
        characters: bool,
        label: Option<&str>,
        mut read_chunk: F,
    ) -> io::Result<Self> {
        let mut raw = Vec::new();
        let mut eof = false;
        let mut read_more = |raw: &mut Vec<u8>| -> io::Result<bool> {
            if !eof {
                let chunk = read_chunk()?;
                eof = chunk.is_empty();
                raw.extend(chunk);
            }
            Ok(!eof)
        };
        let encoding = match (characters, label) {
            (true, _) => Encoding::Utf16Le,
            (false, Some(label)) => match open_encoding(label)? {
                Encoding::Utf16 => {
                    while raw.len() < 2 && read_more(&mut raw)? {}
                    if raw.starts_with(b"\xff\xfe") {
                        Encoding::Utf16Le
                    } else {
                        Encoding::Utf16Be
                    }
                }
                encoding => encoding,
            },
            (false, None) => detect_encoding(&mut raw, read_more)?,
        };
        let mut input = Self {
            read_chunk,
            encoding,
            decoder: Decoder::new(encoding),
            output: Vec::new(),
            position: 0,
            eof,
        };
        if !raw.is_empty() {
            input.decoder.decode(&raw, eof, &mut input.output)?;
        }
        Ok(input)
    }

    pub(super) fn encoding(&self) -> &'static str {
        self.encoding.name()
    }

    fn next(&mut self) -> io::Result<()> {
        let raw = (self.read_chunk)()?;
        self.eof = raw.is_empty();
        self.position = 0;
        self.decoder.decode(&raw, self.eof, &mut self.output)
    }
}

fn open_encoding(label: &str) -> io::Result<Encoding> {
    Encoding::open(label)
        .ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, label.to_owned()))
}

fn detect_encoding(
    raw: &mut Vec<u8>,
    mut read_more: impl FnMut(&mut Vec<u8>) -> io::Result<bool>,
) -> io::Result<Encoding> {
    while raw.len() < 4 && read_more(raw)? {}
    if raw.starts_with(b"\xfe\xff") || raw.starts_with(b"\0<\0?") {
        return Ok(Encoding::Utf16Be);
    }
    if raw.starts_with(b"\xff\xfe") || raw.starts_with(b"<\0?\0") {
        return Ok(Encoding::Utf16Le);
    }
    if raw.starts_with(b"\xef\xbb\xbf") {
        raw.drain(..3);
    }
    // A declaration has XML whitespace after "xml". A processing instruction can share the prefix.
    const PREFIX: &[u8] = b"<?xml";
    while PREFIX.starts_with(raw) && read_more(raw)? {}
    if raw.starts_with(PREFIX)
        && matches!(raw.get(PREFIX.len()), Some(b' ' | b'\t' | b'\r' | b'\n'))
    {
        let mut start = PREFIX.len();
        loop {
            if let Some(end) = raw[start..].windows(2).position(|pair| pair == b"?>") {
                return declaration_encoding(&raw[..start + end + 2]);
            }
            start = raw.len() - 1;
            if !read_more(raw)? {
                break;
            }
        }
    }
    Ok(Encoding::Utf8)
}

fn declaration_encoding(declaration: &[u8]) -> io::Result<Encoding> {
    let mut label = None;
    let mut scanned = false;
    let result = Parser::from_reader(declaration).for_each_event(|event| {
        if let XmlEvent::Declaration { encoding, .. } = event {
            label.clone_from(encoding);
            scanned = true;
            // End lookahead after fastxml has validated the declaration.
            return Err(io::Error::other("XML declaration scanned").into());
        }
        Ok(())
    });
    if !scanned {
        result.map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
    }
    label.as_deref().map_or(Ok(Encoding::Utf8), open_encoding)
}

enum Decoder {
    SingleByte(Encoding),
    Multibyte(encoding_rs::Decoder),
}

impl Decoder {
    fn new(encoding: Encoding) -> Self {
        let codec = match encoding {
            Encoding::Ascii | Encoding::Latin1 => return Self::SingleByte(encoding),
            Encoding::Utf8 => UTF_8,
            Encoding::Utf16 | Encoding::Utf16Be => UTF_16BE,
            Encoding::Utf16Le => UTF_16LE,
            Encoding::Other(codec) => codec,
        };
        Self::Multibyte(codec.new_decoder_with_bom_removal())
    }

    fn decode(&mut self, raw: &[u8], eof: bool, output: &mut Vec<u8>) -> io::Result<()> {
        let malformed = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Malformed XML character encoding",
            )
        };
        match self {
            Self::SingleByte(encoding) => {
                let text = encoding.decode_strict(raw).ok_or_else(malformed)?;
                output.clear();
                output.extend_from_slice(text.as_bytes());
            }
            Self::Multibyte(decoder) => {
                let capacity = decoder
                    .max_utf8_buffer_length_without_replacement(raw.len())
                    .ok_or_else(|| io::Error::other("XML input exceeds the decoder capacity"))?;
                output.resize(capacity, 0);
                let (result, _, written) =
                    decoder.decode_to_utf8_without_replacement(raw, output, eof);
                if result != DecoderResult::InputEmpty {
                    return Err(malformed());
                }
                output.truncate(written);
            }
        }
        Ok(())
    }
}

impl<F: FnMut() -> io::Result<Vec<u8>>> Read for Input<F> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if output.is_empty() {
            return Ok(0);
        }
        while self.position == self.output.len() && !self.eof {
            self.next()?;
        }
        let available = &self.output[self.position..];
        let count = output.len().min(available.len());
        output[..count].copy_from_slice(&available[..count]);
        self.position += count;
        Ok(count)
    }
}

pub(super) fn read_guest(
    caller: &mut impl AsContextMut,
    context: Rooted<StructRef>,
    read: &ReadGuest,
    scratch: GuestArray,
    characters: bool,
) -> Result<(Option<OwnedRooted<EqRef>>, Vec<u8>)> {
    let mut scope = RootScope::new(caller);
    let capacity = i32::try_from(scratch.len(&scope)?)?;
    let count = loop {
        let exception = read.call(
            &mut scope,
            (Some(context.to_eqref()), Some(scratch.to_eqref()), capacity),
        )?;
        if let Some(error) = exception {
            return Ok((Some(error.to_owned_rooted(&mut scope)?), Vec::new()));
        }
        let count = context
            .payload_field(&mut scope, abi::READ_COUNT)?
            .unwrap_i32();
        if count != 0 {
            break count;
        }
    };
    wasmtime::ensure!(
        (-1..=capacity).contains(&count),
        "invalid XML input read count"
    );
    let bytes = if count == -1 {
        Vec::new()
    } else if characters {
        char_range(&mut scope, &scratch, 0, count)?
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .collect()
    } else {
        let input = GuestBytes::new(&scope, &scratch, 0, count)?;
        let mut bytes = vec![0; count as usize];
        input.copy_to(&mut scope, 0, &mut bytes)?;
        bytes
    };
    Ok((None, bytes))
}
