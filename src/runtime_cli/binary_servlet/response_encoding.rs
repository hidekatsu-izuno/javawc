//! Response charset selection and encoding of character output.

use hyper::header::{self, HeaderValue};
use javawc::wasm::archive_runtime as abi;
use wasmtime::{Caller, Linker, Result};

use crate::runtime_cli::archive::{TextEncoding, http::charset_parameter};

use super::{Exchange, GuestArray, Host, active, parameters::guest_units, response_output::Mode};

pub(super) struct ResponseEncoding {
    default: Option<Vec<u16>>,
    label: Option<Vec<u16>>,
    explicit: bool,
    writer: Option<TextEncoding>,
    wrote_text: bool,
    pending_high: Option<u16>,
}

pub(super) fn link(linker: &mut Linker<Host>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        abi::Import::ServletSetResponseText.name(),
        |mut caller: Caller<'_, Host>,
         token: i64,
         field: i32,
         value: Option<GuestArray>|
         -> Result<i32> {
            let value = guest_units(&mut caller, value)?;
            let Some(exchange) = active(&mut caller, token) else {
                return Ok(0);
            };
            match field {
                abi::SERVLET_RESPONSE_MEDIA_TYPE => {
                    let value = value.as_deref().map(String::from_utf16_lossy);
                    Ok(i32::from(exchange.set_content_type(value.as_deref())))
                }
                abi::SERVLET_RESPONSE_CHARSET => {
                    exchange.set_response_encoding(value);
                    Ok(1)
                }
                _ => Ok(0),
            }
        },
    )?;
    Ok(())
}

impl ResponseEncoding {
    pub(super) fn new(default: Option<Vec<u16>>) -> Self {
        Self {
            default,
            label: None,
            explicit: false,
            writer: None,
            wrote_text: false,
            pending_high: None,
        }
    }

    pub(super) fn units(&self) -> Vec<u16> {
        self.label
            .as_ref()
            .or(self.default.as_ref())
            .cloned()
            .unwrap_or_else(|| "ISO-8859-1".encode_utf16().collect())
    }

    pub(super) fn reset(&mut self) {
        self.label = None;
        self.explicit = false;
        self.writer = None;
        self.discard_buffer();
    }

    pub(super) fn discard_buffer(&mut self) {
        self.wrote_text = false;
        self.pending_high = None;
    }

    pub(super) fn writer(&self) -> Option<TextEncoding> {
        self.writer
    }

    pub(super) fn has_buffered_character(&self) -> bool {
        self.pending_high.is_some()
    }

    pub(super) fn encode(&mut self, units: &[u16]) -> Vec<u8> {
        let Some((&last, rest)) = units.split_last() else {
            return Vec::new();
        };
        let previous = self.pending_high.take();
        let units = if (0xd800..=0xdbff).contains(&last) {
            self.pending_high = Some(last);
            rest
        } else {
            units
        };
        let encoding = self.writer.unwrap_or(TextEncoding::Latin1);
        let replacement = match encoding {
            TextEncoding::Utf16
            | TextEncoding::Utf16Be
            | TextEncoding::Utf16Le
            | TextEncoding::Utf32(_) => char::REPLACEMENT_CHARACTER,
            _ => '?',
        };
        let text: String = char::decode_utf16(previous.into_iter().chain(units.iter().copied()))
            .map(|unit| unit.unwrap_or(replacement))
            .collect();
        match encoding {
            TextEncoding::Utf32(order) => text.chars().flat_map(|ch| order.encode(ch)).collect(),
            TextEncoding::Utf8 => text.into_bytes(),
            encoding @ (TextEncoding::Ascii | TextEncoding::Latin1) => {
                let max = if matches!(encoding, TextEncoding::Latin1) {
                    255
                } else {
                    127
                };
                text.chars()
                    .map(|ch| if u32::from(ch) <= max { ch as u8 } else { b'?' })
                    .collect()
            }
            encoding @ (TextEncoding::Utf16 | TextEncoding::Utf16Be | TextEncoding::Utf16Le) => {
                let mut bytes = Vec::new();
                if matches!(encoding, TextEncoding::Utf16) && !self.wrote_text && !text.is_empty() {
                    bytes.extend_from_slice(&[0xfe, 0xff]);
                }
                self.wrote_text |= !text.is_empty();
                for unit in text.encode_utf16() {
                    let pair = if matches!(encoding, TextEncoding::Utf16Le) {
                        unit.to_le_bytes()
                    } else {
                        unit.to_be_bytes()
                    };
                    bytes.extend_from_slice(&pair);
                }
                bytes
            }
            TextEncoding::Double(codec) => codec.encoder().encode_text(&text, false).unwrap(),
            TextEncoding::Single(codec) => text
                .chars()
                .map(|ch| codec.mapping().encode(ch).unwrap_or(b'?'))
                .collect(),
            TextEncoding::Other(codec) => {
                let (bytes, _, unmappable) = codec.encode(&text);
                if !unmappable {
                    return bytes.into_owned();
                }
                let text: String = text
                    .chars()
                    .map(|ch| {
                        let mut storage = [0; 4];
                        if codec.encode(ch.encode_utf8(&mut storage)).2 {
                            '?'
                        } else {
                            ch
                        }
                    })
                    .collect();
                codec.encode(&text).0.into_owned()
            }
        }
    }
}

impl Exchange {
    pub(super) fn select_writer(&mut self) -> i32 {
        match self.output {
            Mode::Stream => return 0,
            Mode::Writer => {
                return if self.encoding.writer.is_some() {
                    1
                } else {
                    abi::SERVLET_WRITER_UNSUPPORTED_ENCODING
                };
            }
            Mode::Unselected => {}
        }

        if !self.is_committed() && self.encoding.label.is_none() {
            self.encoding.label = Some(self.encoding.units());
            self.update_content_type();
        }
        self.output = Mode::Writer;
        self.encoding.writer = match self.encoding.label.as_deref() {
            Some(label) => String::from_utf16(label)
                .ok()
                .and_then(|label| TextEncoding::open(&label)),
            None => Some(TextEncoding::Latin1),
        };
        if self.encoding.writer.is_some() {
            1
        } else {
            abi::SERVLET_WRITER_UNSUPPORTED_ENCODING
        }
    }

    pub(super) fn set_response_encoding(&mut self, encoding: Option<Vec<u16>>) {
        if !self.is_committed() && !self.including() && self.output != Mode::Writer {
            self.encoding.explicit = encoding.is_some();
            self.encoding.label = encoding;
            self.update_content_type();
        }
    }

    pub(super) fn set_locale_encoding(&mut self, encoding: Option<Vec<u16>>, clear: bool) {
        if self.output != Mode::Writer && !self.encoding.explicit && (clear || encoding.is_some()) {
            self.encoding.label = encoding;
            self.update_content_type();
        }
    }

    pub(super) fn set_content_type(&mut self, content_type: Option<&str>) -> bool {
        if self.is_committed() || self.including() {
            return true;
        }
        let Some(content_type) = content_type else {
            self.encoding.label = None;
            self.encoding.explicit = false;
            self.headers.remove(header::CONTENT_TYPE);
            return true;
        };
        let Ok(header) = HeaderValue::from_str(content_type) else {
            return false;
        };
        if self.output != Mode::Writer
            && let Some(label) = charset_parameter(content_type)
        {
            self.encoding.label = Some(label.encode_utf16().collect());
            self.encoding.explicit = true;
        }
        self.headers.insert(header::CONTENT_TYPE, header);
        self.update_content_type();
        true
    }

    fn update_content_type(&mut self) {
        let Some(header) = self.headers.get(header::CONTENT_TYPE) else {
            return;
        };
        let Ok(content_type) = header.to_str() else {
            return;
        };
        let mut value = if charset_parameter(content_type).is_some() {
            without_charset(content_type)
        } else {
            content_type.to_owned()
        };
        if let Some(label) = self.encoding.label.as_deref()
            && let Ok(label) = String::from_utf16(label)
        {
            value.push_str(";charset=");
            value.push_str(&label);
        }
        if let Ok(value) = HeaderValue::from_str(&value) {
            self.headers.insert(header::CONTENT_TYPE, value);
        }
    }
}

fn without_charset(content_type: &str) -> String {
    let (mut quoted, mut escaped) = (false, false);
    let mut fields = content_type.split(|ch| {
        if escaped {
            escaped = false;
        } else if ch == '"' {
            quoted = !quoted;
        } else if quoted && ch == '\\' {
            escaped = true;
        } else if !quoted && ch == ';' {
            return true;
        }
        false
    });
    let mut value = fields.next().unwrap_or_default().to_owned();
    for field in fields {
        if !field
            .split_once('=')
            .is_some_and(|(key, _)| key.trim().eq_ignore_ascii_case("charset"))
        {
            value.push(';');
            value.push_str(field);
        }
    }
    value
}
