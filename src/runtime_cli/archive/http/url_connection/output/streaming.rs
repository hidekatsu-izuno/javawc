//! Bounded request-body production for URLConnection streaming modes.

use std::{
    pin::Pin,
    task::{Context as TaskContext, Poll},
};

use hyper::body::{Body, Frame, SizeHint};
use tokio::sync::mpsc;
use wasmtime_wasi::runtime::AbortOnDropJoinHandle;

use super::*;
use crate::runtime_cli::http_tls::legacy::ReadGate;

const CHANNEL_DEPTH: usize = 4;
const FIXED_BLOCK: usize = 32 * 1024;

#[derive(Clone, Copy)]
pub(in crate::runtime_cli::archive::http::url_connection) enum Framing {
    Fixed(u64),
    Chunked(u32),
}

impl Framing {
    fn length(self) -> Option<u64> {
        match self {
            Self::Fixed(length) => Some(length),
            Self::Chunked(_) => None,
        }
    }

    fn chunk_size(self) -> Option<usize> {
        let Self::Chunked(gross) = self else {
            return None;
        };
        let header = |size: u32| (u32::BITS - size.leading_zeros()).max(1).div_ceil(4) + 2;
        let data = gross.saturating_sub(header(gross) + 2);
        let data = data + u32::from(header(data + 1) < header(gross));
        Some(if data == 0 {
            4096 - (header(4096) + 2)
        } else {
            data
        } as usize)
    }
}

pub(in crate::runtime_cli::archive::http) struct Source {
    frames: Mutex<Option<NativeBody>>,
    length: Option<u64>,
}

impl Source {
    pub(in crate::runtime_cli::archive::http) fn body(
        &self,
    ) -> std::result::Result<(WasiBody, Option<u64>), Error> {
        let body = self
            .frames
            .lock()
            .expect("HTTP URL upload receiver")
            .take()
            .ok_or(Error::HttpProtocolError)?;
        Ok((body.boxed_unsync(), self.length))
    }
}

struct NativeBody {
    frames: mpsc::Receiver<Bytes>,
    remaining: Option<u64>,
    end: bool,
}

impl Body for NativeBody {
    type Data = Bytes;
    type Error = Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut TaskContext<'_>,
    ) -> Poll<Option<std::result::Result<Frame<Bytes>, Error>>> {
        if self.end {
            return Poll::Ready(None);
        }
        let frame = match self.frames.poll_recv(cx) {
            Poll::Ready(Some(bytes)) => {
                if let Some(remaining) = &mut self.remaining {
                    *remaining -= bytes.len() as u64;
                }
                Some(Ok(Frame::data(bytes)))
            }
            Poll::Ready(None) => {
                self.end = true;
                self.remaining
                    .filter(|&remaining| remaining != 0)
                    .map(|_| Err(Error::HttpRequestBodySize(None)))
            }
            Poll::Pending => return Poll::Pending,
        };
        Poll::Ready(frame)
    }

    fn is_end_stream(&self) -> bool {
        self.end || self.remaining == Some(0)
    }

    fn size_hint(&self) -> SizeHint {
        self.remaining
            .map_or_else(SizeHint::new, SizeHint::with_exact)
    }
}

pub(in crate::runtime_cli::archive::http::url_connection) type Job =
    AbortOnDropJoinHandle<std::result::Result<Received, i32>>;

pub(super) struct Stream {
    frames: Option<mpsc::Sender<Bytes>>,
    size: Option<u64>,
    written: u64,
    chunk: Option<usize>,
    pending: Vec<u8>,
    closed: bool,
    failed: bool,
    response: Option<Job>,
    ready: ReadGate,
}

impl Stream {
    pub(super) fn start(
        framing: Framing,
        launch: impl FnOnce(RequestBody, ReadGate) -> Job,
    ) -> Self {
        let (send, receive) = mpsc::channel(CHANNEL_DEPTH);
        let size = framing.length();
        let ready = ReadGate::default();
        let source = Source {
            frames: Mutex::new(Some(NativeBody {
                frames: receive,
                remaining: size,
                end: false,
            })),
            length: size,
        };
        let response = launch(RequestBody::UrlStream(Arc::new(source)), ready.clone());
        Self {
            frames: Some(send),
            size,
            written: 0,
            chunk: framing.chunk_size(),
            pending: Vec::new(),
            closed: false,
            failed: false,
            response: Some(response),
            ready,
        }
    }

    pub(super) fn check_write(&mut self, length: usize) -> std::result::Result<(), i32> {
        if self.closed {
            return Err(output::STREAM_CLOSED);
        }
        if self.frames.as_ref().is_none_or(mpsc::Sender::is_closed)
            && self.size != Some(self.written)
        {
            return Err(output::WRITE_FAILED);
        }
        self.written = self.written.saturating_add(length as u64);
        if self.size.is_some_and(|size| self.written > size) {
            return Err(output::TOO_MANY_BYTES);
        }
        Ok(())
    }

    pub(super) fn write_status(&self) -> i32 {
        if self.closed {
            output::STREAM_CLOSED
        } else {
            0
        }
    }

    fn emit(&self, frame: Bytes) -> std::result::Result<(), i32> {
        let sender = self.frames.as_ref().ok_or(output::STREAM_CLOSED)?;
        runtime::in_tokio(sender.send(frame)).map_err(|_| output::WRITE_FAILED)
    }

    pub(super) fn write(&mut self, mut bytes: &[u8]) -> std::result::Result<(), i32> {
        if let Some(chunk) = self.chunk {
            while !bytes.is_empty() {
                let count = (chunk - self.pending.len()).min(bytes.len());
                self.pending
                    .try_reserve(count)
                    .map_err(|_| output::CAPACITY)?;
                self.pending.extend_from_slice(&bytes[..count]);
                bytes = &bytes[count..];
                if self.pending.len() == chunk {
                    self.flush()?;
                }
            }
        } else {
            for bytes in bytes.chunks(FIXED_BLOCK) {
                self.emit(Bytes::copy_from_slice(bytes))?;
            }
        }
        Ok(())
    }

    pub(super) fn flush(&mut self) -> std::result::Result<(), i32> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let pending = Bytes::from(std::mem::take(&mut self.pending));
        self.emit(pending)
    }

    pub(super) fn close(&mut self) -> std::result::Result<(), i32> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        if self.size.is_some_and(|size| size != self.written) {
            self.abort();
            return Err(output::INSUFFICIENT_BYTES);
        }
        let result = self.flush();
        self.frames = None;
        result
    }

    pub(super) fn response(&mut self) -> std::result::Result<Job, i32> {
        self.close().map_err(|status| {
            if status == output::INSUFFICIENT_BYTES {
                output::INSUFFICIENT_STREAM
            } else {
                abi::HTTP_IO_ERROR
            }
        })?;
        if self.failed {
            return Err(output::INCOMPLETE_STREAM);
        }
        let task = self.response.take().ok_or(abi::HTTP_IO_ERROR)?;
        self.ready.enable();
        Ok(task)
    }

    pub(super) fn abort(&mut self) {
        self.closed = true;
        self.failed = true;
        self.frames = None;
        self.response = None;
        self.pending.clear();
    }
}
