//! Track the wire position used for HTTP/1 chunk diagnostics.

use std::sync::{Arc, Mutex};

const HEAD_LIMIT: usize = 512 * 1024;
const CHUNK_LINE_LIMIT: usize = 2050;

#[derive(Clone, Default)]
pub(in crate::runtime_cli) struct Recording(Arc<Mutex<Phase>>);

#[derive(Clone, Copy)]
pub(in crate::runtime_cli) enum Diagnostic {
    LengthEof,
    DataEof,
    InvalidSize(i8),
    InvalidHeader,
    ExpectedCr,
    ExpectedLf,
}

enum Phase {
    Head(Vec<u8>),
    Size(Size),
    Data(u64),
    DataCr,
    DataLf,
    EndCr,
    EndLf,
    TrailerPrefix,
    Trailers,
    Failed(Diagnostic),
    Complete,
    Unknown,
}

impl Default for Phase {
    fn default() -> Self {
        Self::Head(Vec::new())
    }
}

#[derive(Default)]
struct Size {
    length: u64,
    bytes: usize,
    digits: bool,
    extension: bool,
    cr: bool,
}

impl Recording {
    /// Returns true when the remaining reads cannot change the diagnostic.
    pub(super) fn record(&self, mut input: &[u8]) -> bool {
        let mut phase = self.0.lock().expect("HTTP/1 chunk observation");
        while !input.is_empty() {
            match &mut *phase {
                Phase::Head(head) => {
                    let line = input
                        .iter()
                        .position(|&byte| byte == b'\n')
                        .map_or(input.len(), |end| end + 1);
                    let count = line.min(HEAD_LIMIT - head.len());
                    head.extend_from_slice(&input[..count]);
                    input = &input[count..];
                    if head.ends_with(b"\r\n\r\n") || head.ends_with(b"\n\n") {
                        *phase = header(head);
                    } else if head.len() == HEAD_LIMIT {
                        *phase = Phase::Unknown;
                    }
                }
                Phase::Data(remaining) => {
                    let count = (*remaining).min(input.len() as u64);
                    *remaining -= count;
                    input = &input[count as usize..];
                    if *remaining == 0 {
                        *phase = Phase::DataCr;
                    }
                }
                Phase::Complete | Phase::Unknown | Phase::Trailers | Phase::Failed(_) => {
                    return true;
                }
                _ => {
                    if let Some(next) = phase.control(input[0]) {
                        *phase = next;
                    }
                    input = &input[1..];
                }
            }
        }
        matches!(
            *phase,
            Phase::Complete | Phase::Unknown | Phase::Trailers | Phase::Failed(_)
        )
    }

    pub(in crate::runtime_cli) fn eof(&self, release: i32) -> Option<Diagnostic> {
        let phase = self.0.lock().expect("HTTP/1 chunk observation");
        match *phase {
            Phase::Size(_) | Phase::EndCr | Phase::EndLf => Some(Diagnostic::LengthEof),
            Phase::Data(_) | Phase::DataCr | Phase::DataLf => Some(Diagnostic::DataEof),
            Phase::TrailerPrefix if release >= 21 => Some(Diagnostic::LengthEof),
            _ => None,
        }
    }

    pub(in crate::runtime_cli) fn malformed(&self, release: i32) -> Option<Diagnostic> {
        let phase = self.0.lock().expect("HTTP/1 chunk observation");
        match *phase {
            Phase::Failed(
                diagnostic @ (Diagnostic::InvalidSize(_) | Diagnostic::InvalidHeader),
            ) => Some(diagnostic),
            Phase::Failed(diagnostic @ (Diagnostic::ExpectedCr | Diagnostic::ExpectedLf))
                if release <= 17 =>
            {
                Some(diagnostic)
            }
            Phase::TrailerPrefix | Phase::Trailers if release <= 17 => Some(Diagnostic::ExpectedCr),
            _ => None,
        }
    }

    pub(in crate::runtime_cli) fn trailers_rejected(&self, release: i32) -> bool {
        release <= 17
            && matches!(
                *self.0.lock().expect("HTTP/1 chunk observation"),
                Phase::TrailerPrefix | Phase::Trailers
            )
    }
}

impl Phase {
    fn control(&mut self, byte: u8) -> Option<Self> {
        Some(match self {
            Self::Size(size) => return size.read(byte),
            Self::DataCr if byte == b'\r' => Self::DataLf,
            Self::DataCr => Self::Failed(Diagnostic::ExpectedCr),
            Self::DataLf if byte == b'\n' => Self::Size(Size::default()),
            Self::DataLf => Self::Failed(Diagnostic::ExpectedLf),
            Self::EndCr if byte == b'\r' => Self::EndLf,
            Self::EndCr => Self::TrailerPrefix,
            Self::EndLf if byte == b'\n' => Self::Complete,
            Self::EndLf => Self::Failed(Diagnostic::ExpectedLf),
            Self::TrailerPrefix => Self::Trailers,
            _ => unreachable!("only chunk control bytes are scanned here"),
        })
    }
}

impl Size {
    fn read(&mut self, byte: u8) -> Option<Phase> {
        if self.bytes == CHUNK_LINE_LIMIT {
            return Some(Phase::Unknown);
        }
        self.bytes += 1;
        if self.cr {
            return Some(if byte != b'\n' {
                Phase::Failed(Diagnostic::InvalidHeader)
            } else if self.length != 0 {
                Phase::Data(self.length)
            } else {
                Phase::EndCr
            });
        }
        if byte == b'\r' {
            if !self.digits {
                return Some(Phase::Unknown);
            }
            self.cr = true;
        } else if !self.extension {
            if let Some(digit) = char::from(byte).to_digit(16) {
                self.digits = true;
                let Some(length) = self
                    .length
                    .checked_mul(16)
                    .and_then(|length| length.checked_add(u64::from(digit)))
                else {
                    return Some(Phase::Unknown);
                };
                self.length = length;
            } else if !self.digits {
                return Some(Phase::Failed(Diagnostic::InvalidSize(byte as i8)));
            } else if matches!(byte, b';' | b' ' | b'\t') {
                self.extension = true;
            } else {
                return Some(Phase::Unknown);
            }
        }
        None
    }
}

fn header(head: &[u8]) -> Phase {
    let mut fields = [httparse::EMPTY_HEADER; 128];
    let mut response = httparse::Response::new(&mut fields);
    if !response
        .parse(head)
        .is_ok_and(|result| result.is_complete())
    {
        return Phase::Unknown;
    }
    match response.code {
        Some(100 | 102..=199) => return Phase::Head(Vec::new()),
        Some(101 | 204 | 304) | None => return Phase::Unknown,
        _ => {}
    }
    if response.version == Some(1)
        && response
            .headers
            .iter()
            .filter(|header| header.name.eq_ignore_ascii_case("transfer-encoding"))
            .next_back()
            .and_then(|header| std::str::from_utf8(header.value).ok())
            .and_then(|value| value.rsplit(',').next())
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("chunked"))
    {
        Phase::Size(Size::default())
    } else {
        Phase::Unknown
    }
}
