//! Numeric character reference handling in Java 11 and 17 XML properties.

use std::io::{self, Read};

pub(super) struct References<R> {
    input: R,
    markup: Markup,
    reference: Reference,
    rejected: bool,
}

enum Markup {
    Text,
    Open,
    Declaration,
    Element,
    Attribute(u8),
    Skip(&'static [u8], [u8; 3]),
}

#[derive(Default)]
enum Reference {
    #[default]
    None,
    Ampersand,
    NumberStart,
    Digits {
        radix: u32,
        number: u32,
    },
}

impl<R> References<R> {
    pub(super) fn new(input: R) -> Self {
        Self {
            input,
            markup: Markup::Element,
            reference: Reference::None,
            rejected: false,
        }
    }

    fn reference(&mut self, byte: u8) -> bool {
        let delimiter = if byte == b'&' {
            Reference::Ampersand
        } else {
            Reference::None
        };
        self.reference = match std::mem::take(&mut self.reference) {
            Reference::Ampersand if byte == b'#' => Reference::NumberStart,
            Reference::NumberStart if byte == b'x' => Reference::Digits {
                radix: 16,
                number: 0,
            },
            Reference::NumberStart if byte.is_ascii_digit() => Reference::Digits {
                radix: 10,
                number: u32::from(byte - b'0'),
            },
            Reference::Digits { number, .. } if byte == b';' && number > u32::from(u16::MAX) => {
                return false;
            }
            Reference::Digits { radix, number } => match char::from(byte).to_digit(radix) {
                Some(digit) => Reference::Digits {
                    radix,
                    number: number.saturating_mul(radix).saturating_add(digit),
                },
                None => delimiter,
            },
            _ => delimiter,
        };
        true
    }

    fn accept(&mut self, byte: u8) -> bool {
        match &mut self.markup {
            Markup::Text if byte == b'<' => {
                self.reference = Reference::None;
                self.markup = Markup::Open;
            }
            Markup::Text => return self.reference(byte),
            Markup::Open => {
                self.markup = match byte {
                    b'?' => Markup::Skip(b"?>", [0; 3]),
                    b'!' => Markup::Declaration,
                    _ => Markup::Element,
                }
            }
            Markup::Declaration => {
                self.markup = Markup::Skip(
                    match byte {
                        b'-' => b"-->",
                        b'[' => b"]]>",
                        _ => b">",
                    },
                    [0; 3],
                )
            }
            Markup::Element => match byte {
                b'>' => self.markup = Markup::Text,
                b'\'' | b'"' => self.markup = Markup::Attribute(byte),
                _ => (),
            },
            Markup::Attribute(quote) if byte == *quote => {
                self.reference = Reference::None;
                self.markup = Markup::Element;
            }
            Markup::Attribute(_) => return self.reference(byte),
            Markup::Skip(end, previous) => {
                previous.rotate_left(1);
                previous[2] = byte;
                if previous.ends_with(end) {
                    self.markup = Markup::Text;
                }
            }
        }
        true
    }
}

impl<R: Read> Read for References<R> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if output.is_empty() {
            return Ok(0);
        }
        if self.rejected {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Supplementary character reference",
            ));
        }
        let count = self.input.read(output)?;
        for (index, &byte) in output[..count].iter().enumerate() {
            if !self.accept(byte) {
                self.rejected = true;
                return if index == 0 {
                    Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Supplementary character reference",
                    ))
                } else {
                    Ok(index)
                };
            }
        }
        Ok(count)
    }
}
