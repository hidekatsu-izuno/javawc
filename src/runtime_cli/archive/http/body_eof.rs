//! Java HTTP/1 response failures derived from the transport's premature EOF.

use std::{error::Error as _, io};

use hyper::{HeaderMap, header};
use javawc::wasm::archive_runtime::{self as abi, http_body_eof as code};
use wasmtime::{AsContextMut, Caller, EqRef, Extern, Result, Rooted, TypedFunc};
use wasmtime_wasi_http::Error;

pub(super) type Factory = TypedFunc<(i32, i64, i64), Option<Rooted<EqRef>>>;

#[derive(Clone, Copy)]
pub(super) enum Failure {
    Fixed { length: i64, received: i64 },
    ChunkData,
}

impl Failure {
    pub(super) fn factory<T>(caller: &mut Caller<'_, T>) -> Result<Option<Factory>> {
        caller
            .get_export(abi::HTTP_RESPONSE_BODY_EOF)
            .and_then(Extern::into_func)
            .map(|factory| factory.typed(&*caller))
            .transpose()
    }

    pub(super) fn java(
        self,
        factory: &Factory,
        store: impl AsContextMut,
    ) -> Result<Option<Rooted<EqRef>>> {
        let arguments = match self {
            Self::Fixed { length, received } => (code::FIXED, length, received),
            Self::ChunkData => (code::CHUNK_DATA, 0, 0),
        };
        factory.call(store, arguments)
    }
}

#[derive(Default)]
pub(super) enum Framing {
    #[default]
    Other,
    Fixed {
        length: i64,
        received: i64,
    },
    Chunked,
}

impl Framing {
    pub(super) fn headers(headers: &HeaderMap) -> Self {
        if let Some(encoding) = headers.get_all(header::TRANSFER_ENCODING).iter().last() {
            return if encoding
                .to_str()
                .ok()
                .and_then(|value| value.rsplit(',').next())
                .is_some_and(|value| value.trim().eq_ignore_ascii_case("chunked"))
            {
                Self::Chunked
            } else {
                Self::Other
            };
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
        if let Self::Fixed { received, .. } = self {
            *received = received.saturating_add(bytes as i64);
        }
    }

    pub(super) fn failure(&self, error: &Error) -> Option<Failure> {
        let Error::Hyper(error) = error else {
            return None;
        };
        let mut cause = error.source();
        let eof = loop {
            let error = cause?;
            if let Some(io) = error.downcast_ref::<io::Error>()
                && io.kind() == io::ErrorKind::UnexpectedEof
            {
                break io;
            }
            cause = error.source();
        };
        match *self {
            Self::Fixed { length, received } if received < length => {
                Some(Failure::Fixed { length, received })
            }
            // Hyper distinguishes incomplete chunk data from its shared error
            // for EOF in size lines, trailing CRLF, and trailers.
            Self::Chunked if eof.to_string() == "end of file before message length reached" => {
                Some(Failure::ChunkData)
            }
            _ => None,
        }
    }
}
