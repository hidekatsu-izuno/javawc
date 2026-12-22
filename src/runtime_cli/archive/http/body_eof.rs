//! Java response-body failures derived from the transport.

use std::{error::Error as _, io};

use hyper::{HeaderMap, header};
use javawc::wasm::archive_runtime::{
    self as abi, http_body_eof as code, http_chunk_control as control,
};
use wasmtime::{AsContextMut, Caller, EqRef, Extern, Result, Rooted, TypedFunc};
use wasmtime_wasi_http::Error;

use crate::runtime_cli::http_tls::chunk_control::{Diagnostic, Recording};

#[derive(Clone)]
pub(super) struct Factory {
    eof: Option<TypedFunc<(i32, i64, i64), Option<Rooted<EqRef>>>>,
    control: Option<TypedFunc<(i32, i32), Option<Rooted<EqRef>>>>,
}

#[derive(Clone, Copy)]
pub(super) enum Failure {
    Fixed { length: i64, received: i64 },
    CancelledFixed { length: i64, received: i64 },
    CancelledChunkData,
    CancelledChunkLength,
    CancelledUntilClose(i64),
    CancelledHttp2(u32),
    ChunkData,
    Control(Diagnostic),
    Unprocessed,
}

impl Failure {
    pub(super) fn factory<T>(caller: &mut Caller<'_, T>) -> Result<Option<Factory>> {
        let eof = caller
            .get_export(abi::HTTP_RESPONSE_BODY_EOF)
            .and_then(Extern::into_func)
            .map(|factory| factory.typed(&*caller))
            .transpose()?;
        let control = caller
            .get_export(abi::HTTP_RESPONSE_CHUNK_CONTROL)
            .and_then(Extern::into_func)
            .map(|factory| factory.typed(&*caller))
            .transpose()?;
        Ok((eof.is_some() || control.is_some()).then_some(Factory { eof, control }))
    }

    pub(super) fn java(
        self,
        factory: &Factory,
        store: impl AsContextMut,
    ) -> Result<Option<Rooted<EqRef>>> {
        let arguments = match self {
            Self::Fixed { length, received } => (code::FIXED, length, received),
            Self::CancelledFixed { length, received } => (code::CANCELLED_FIXED, length, received),
            Self::CancelledChunkData => (code::CANCELLED_CHUNK_DATA, 0, 0),
            Self::CancelledChunkLength => (code::CANCELLED_CHUNK_LENGTH, 0, 0),
            Self::CancelledUntilClose(received) => (code::CANCELLED_UNTIL_CLOSE, 0, received),
            Self::CancelledHttp2(stream) => (code::CANCELLED_HTTP2, i64::from(stream), 0),
            Self::ChunkData | Self::Control(Diagnostic::DataEof) => (code::CHUNK_DATA, 0, 0),
            Self::Unprocessed => (code::UNPROCESSED, 0, 0),
            Self::Control(diagnostic) => {
                let Some(factory) = &factory.control else {
                    return Ok(None);
                };
                let (kind, detail) = match diagnostic {
                    Diagnostic::LengthEof => (control::LENGTH_EOF, 0),
                    Diagnostic::InvalidSize(byte) => (control::INVALID_SIZE, i32::from(byte)),
                    Diagnostic::InvalidHeader => (control::INVALID_HEADER, 0),
                    Diagnostic::ExpectedCr => (control::EXPECTED_CR, 0),
                    Diagnostic::ExpectedLf => (control::EXPECTED_LF, 0),
                    Diagnostic::DataEof => unreachable!("data EOF uses the original factory"),
                };
                return factory.call(store, (kind, detail));
            }
        };
        match &factory.eof {
            Some(factory) => factory.call(store, arguments),
            None => Ok(None),
        }
    }
}

#[derive(Clone, Default)]
pub(super) enum Framing {
    #[default]
    Other,
    Http2 {
        stream: Option<u32>,
        retry_unprocessed: bool,
    },
    UntilClose {
        received: i64,
    },
    Fixed {
        length: i64,
        received: i64,
    },
    Chunked {
        recording: Option<Recording>,
        release: i32,
    },
}

impl Framing {
    pub(super) fn headers(headers: &HeaderMap, recording: Option<Recording>, release: i32) -> Self {
        if let Some(encoding) = headers.get_all(header::TRANSFER_ENCODING).iter().last() {
            return if encoding
                .to_str()
                .ok()
                .and_then(|value| value.rsplit(',').next())
                .is_some_and(|value| value.trim().eq_ignore_ascii_case("chunked"))
            {
                Self::Chunked { recording, release }
            } else {
                Self::Other
            };
        }
        if !headers.contains_key(header::CONTENT_LENGTH) {
            return Self::UntilClose { received: 0 };
        }
        headers
            .get(header::CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<i64>().ok())
            .filter(|length| *length > 0)
            .map_or(Self::Other, |length| Self::Fixed {
                length,
                received: 0,
            })
    }

    pub(super) fn record(&mut self, bytes: usize) {
        if let Self::Fixed { received, .. } | Self::UntilClose { received } = self {
            *received = received.saturating_add(bytes as i64);
        }
    }

    pub(super) fn cancelled(&self) -> Option<Failure> {
        match self {
            Self::Fixed { length, received } if received < length => {
                Some(Failure::CancelledFixed {
                    length: *length,
                    received: *received,
                })
            }
            Self::Chunked {
                recording: Some(recording),
                release,
            } => match recording.eof(*release) {
                Some(Diagnostic::LengthEof) => Some(Failure::CancelledChunkLength),
                Some(Diagnostic::DataEof) => Some(Failure::CancelledChunkData),
                _ => None,
            },
            Self::UntilClose { received } => Some(Failure::CancelledUntilClose(*received)),
            Self::Http2 {
                stream: Some(id), ..
            } => Some(Failure::CancelledHttp2(*id)),
            _ => None,
        }
    }

    pub(super) fn terminal(&self) -> Option<Failure> {
        if let Self::Chunked {
            recording: Some(recording),
            release,
        } = self
            && recording.trailers_rejected(*release)
        {
            return Some(Failure::Control(Diagnostic::ExpectedCr));
        }
        None
    }

    pub(super) fn failure(&self, error: &Error) -> Option<Failure> {
        if matches!(
            self,
            Self::Http2 {
                retry_unprocessed: true,
                ..
            }
        ) && matches!(error, Error::HttpResponseIncomplete)
        {
            return Some(Failure::Unprocessed);
        }
        let Error::Hyper(error) = error else {
            return None;
        };
        let mut cause = error.source();
        let mut io_error = None;
        while let Some(error) = cause {
            if let Some(io) = error.downcast_ref::<io::Error>() {
                io_error = Some(io);
                break;
            }
            cause = error.source();
        }
        let io = io_error?;
        let eof = io.kind() == io::ErrorKind::UnexpectedEof;
        if matches!(
            io.kind(),
            io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidInput | io::ErrorKind::InvalidData
        ) && let Self::Chunked {
            recording: Some(recording),
            release,
        } = self
            && let Some(diagnostic) = recording
                .malformed(*release)
                .or_else(|| eof.then(|| recording.eof(*release)).flatten())
        {
            return Some(Failure::Control(diagnostic));
        }
        if !eof {
            return None;
        }
        match *self {
            Self::Fixed { length, received } if received < length => {
                Some(Failure::Fixed { length, received })
            }
            // Hyper distinguishes incomplete chunk data from its shared error
            // for EOF in size lines, trailing CRLF, and trailers.
            Self::Chunked { .. }
                if io.to_string() == "end of file before message length reached" =>
            {
                Some(Failure::ChunkData)
            }
            _ => None,
        }
    }
}
