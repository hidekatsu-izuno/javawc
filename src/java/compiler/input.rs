use crate::java::identifier::digit_value;

use super::{Diagnostic, DiagnosticKind, Span};

/// Source after Java's first two lexical translations, with raw UTF-16 locations.
#[derive(Debug)]
pub(super) struct Input {
    pub(super) units: Vec<u16>,
    spans: Vec<Span>,
    raw_length: usize,
}

impl Input {
    pub(super) fn translate(
        source: &[u16],
        release: i32,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Self {
        let mut input = Self {
            units: Vec::with_capacity(source.len()),
            spans: Vec::with_capacity(source.len()),
            raw_length: source.len(),
        };
        let mut offset = 0;
        let mut odd_backslashes = false;
        let mut after_escape = false;
        let mut after_cr = false;
        while let Some(&raw) = source.get(offset) {
            let start = offset;
            offset += 1;
            let mut unit = raw;
            let eligible = raw == u16::from(b'\\') && (!odd_backslashes || after_escape);
            let escaped = eligible && source.get(offset) == Some(&u16::from(b'u'));
            if escaped {
                while source.get(offset) == Some(&u16::from(b'u')) {
                    offset += 1;
                }
                let first_digit = offset;
                let mut code = 0;
                for _ in 0..4 {
                    let Some(digit) = source
                        .get(offset)
                        .and_then(|&digit| hex_digit(digit, release))
                    else {
                        break;
                    };
                    code = (code << 4) | u16::from(digit);
                    offset += 1;
                }
                if offset != first_digit + 4 {
                    diagnostics.push(Diagnostic {
                        kind: DiagnosticKind::MalformedUnicodeEscape,
                        span: Span {
                            start: offset,
                            end: (offset + 1).min(source.len()),
                        },
                    });
                    continue;
                }
                unit = code;
            }

            odd_backslashes = unit == u16::from(b'\\') && !odd_backslashes;
            after_escape = escaped;
            if after_cr && unit == u16::from(b'\n') {
                input.spans.last_mut().expect("preceding CR").end = offset;
            } else {
                input.units.push(if unit == u16::from(b'\r') {
                    u16::from(b'\n')
                } else {
                    unit
                });
                input.spans.push(Span { start, end: offset });
            }
            after_cr = unit == u16::from(b'\r');
        }
        input
    }

    pub(super) fn start(&self, position: usize) -> usize {
        self.spans
            .get(position)
            .map_or(self.raw_length, |span| span.start)
    }

    pub(super) fn span(&self, start: usize, end: usize) -> Span {
        let raw_start = self.start(start);
        Span {
            start: raw_start,
            end: if start == end {
                raw_start
            } else {
                self.spans[end - 1].end
            },
        }
    }
}

fn hex_digit(unit: u16, release: i32) -> Option<u8> {
    if unit < 128 {
        char::from(unit as u8).to_digit(16).map(|digit| digit as u8)
    } else {
        digit_value(i32::from(unit), release, 16).map(|digit| digit as u8)
    }
}
