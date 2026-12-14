//! HTTP/1.1 response arrival and Java Expect head selection.

use std::{
    io,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, AtomicU16, Ordering},
    },
    task::{Context, Poll, ready},
};

use hyper::{Request, Response, StatusCode};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use wasmtime_wasi_http::WasiBody;

use super::chunk_control::Recording;
use super::header_size::{Counter, Limit};
use crate::runtime_cli::archive::http::continue_upload::{Expectation, Permit};

// Shared with HttpTask across redirects and retries. Once a transport owns
// the exchange, cancellation may fail the future before headers arrive.
#[derive(Clone, Default)]
pub(in crate::runtime_cli) struct Exchange(Arc<AtomicBool>);

impl Exchange {
    pub(in crate::runtime_cli) fn started(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

#[derive(Clone, Default)]
pub(in crate::runtime_cli) struct Attempt(Arc<AtomicU8>);

const CONNECTING: u8 = 0;
const WAITING: u8 = 5;
const AFTER_CONTINUE: u8 = 1;
const RECEIVING: u8 = 2;
const CLOSED_WITHOUT_RESPONSE: u8 = 3;
const CLOSED_AFTER_CONTINUE: u8 = 4;

pub(in crate::runtime_cli) enum Closure {
    NoResponse,
    AfterContinue,
}

impl Attempt {
    pub(in crate::runtime_cli) fn connecting(&self) -> bool {
        self.0.load(Ordering::Relaxed) == CONNECTING
    }

    // HTTP/1 and HTTP/2 reach this point after TCP, proxy and TLS setup.
    pub(in crate::runtime_cli) fn connected(request: &Request<WasiBody>) {
        if let Some(exchange) = request.extensions().get::<Exchange>() {
            exchange.0.store(true, Ordering::Release);
        }
        if let Some(attempt) = request.extensions().get::<Self>() {
            attempt.0.store(WAITING, Ordering::Relaxed);
        }
    }

    pub(in crate::runtime_cli) fn closure(&self) -> Option<Closure> {
        match self.0.load(Ordering::Relaxed) {
            CLOSED_WITHOUT_RESPONSE => Some(Closure::NoResponse),
            CLOSED_AFTER_CONTINUE => Some(Closure::AfterContinue),
            _ => None,
        }
    }

    fn after_continue(&self, has_tail: bool) {
        if !has_tail {
            self.0.store(AFTER_CONTINUE, Ordering::Relaxed);
        }
    }

    fn received(&self) {
        self.0.store(RECEIVING, Ordering::Relaxed);
    }

    fn closed(&self) {
        let state = self.0.load(Ordering::Relaxed);
        let closure = match state {
            WAITING => CLOSED_WITHOUT_RESPONSE,
            AFTER_CONTINUE => CLOSED_AFTER_CONTINUE,
            _ => return,
        };
        self.0.store(closure, Ordering::Relaxed);
    }
}

#[derive(Clone)]
pub(in crate::runtime_cli) struct Settings {
    header_limit: Option<Limit>,
    receive_settings: Option<super::h2_settings::ReceiveSettings>,
    head: Option<Head>,
    attempt: Option<Attempt>,
    chunks: Option<Recording>,
}

impl Settings {
    pub(in crate::runtime_cli) fn header_limit(&self) -> Option<u32> {
        self.header_limit.as_ref().map(Limit::maximum)
    }

    pub(super) fn receive_settings(&self) -> Option<super::h2_settings::ReceiveSettings> {
        self.receive_settings
    }

    pub(in crate::runtime_cli) fn for_request(request: &Request<WasiBody>) -> Self {
        if let Some(settings) = request.extensions().get::<Self>() {
            return settings.clone();
        }
        Self {
            head: Head::for_request(request),
            header_limit: request.extensions().get::<Limit>().cloned(),
            receive_settings: request.extensions().get().copied(),
            attempt: request.extensions().get::<Attempt>().cloned(),
            chunks: request.extensions().get::<Recording>().cloned(),
        }
    }

    pub(in crate::runtime_cli) fn restore<B>(&self, response: &mut Response<B>) {
        if let Some(head) = &self.head {
            head.restore(response);
        }
        if let Some(chunks) = &self.chunks {
            response.extensions_mut().insert(chunks.clone());
        }
    }
}

#[derive(Clone)]
struct Head {
    original: Arc<AtomicU16>,
    upload: Option<Permit>,
}

impl Head {
    fn for_request(request: &Request<WasiBody>) -> Option<Self> {
        request.extensions().get::<Expectation>()?;
        Some(Self {
            original: Arc::new(AtomicU16::new(0)),
            upload: request.extensions().get::<Permit>().cloned(),
        })
    }

    fn restore<B>(&self, response: &mut Response<B>) {
        if let Ok(original) = StatusCode::from_u16(self.original.load(Ordering::Relaxed)) {
            *response.status_mut() = original;
        }
    }
}

pub(in crate::runtime_cli) struct Io<T> {
    header_size: Option<Counter>,
    inner: T,
    next: Option<std::sync::mpsc::Receiver<Settings>>,
    rewrite: Option<Rewrite>,
    attempt: Option<Attempt>,
    chunks: Option<Recording>,
}

impl<T> Io<T> {
    pub(in crate::runtime_cli) fn reusable(
        inner: T,
        settings: Settings,
        next: std::sync::mpsc::Receiver<Settings>,
    ) -> Self {
        Self {
            next: Some(next),
            ..Self::new(inner, settings)
        }
    }

    pub(in crate::runtime_cli) fn new(inner: T, settings: Settings) -> Self {
        Self {
            inner,
            next: None,
            rewrite: settings.head.map(Rewrite::new),
            header_size: settings.header_limit.map(Counter::new),
            attempt: settings.attempt,
            chunks: settings.chunks,
        }
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for Io<T> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        output: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        // A pooled sender installs the next exchange's counters before
        // submitting its request. No HTTP/1.1 pipelining is allowed.
        if let Some(next) = &this.next
            && let Ok(settings) = next.try_recv()
        {
            this.rewrite = settings.head.map(Rewrite::new);
            this.header_size = settings.header_limit.map(Counter::new);
            this.attempt = settings.attempt;
            this.chunks = settings.chunks;
        }
        let io = Pin::new(&mut this.inner);
        let attempt = this.attempt.as_ref();
        let start = output.filled().len();
        let result = match &mut this.rewrite {
            Some(rewrite) => rewrite.poll_read(io, cx, output, attempt),
            None => observe_read(io, cx, output, attempt),
        };
        let observed = &output.filled()[start..];
        if let Some(counter) = &mut this.header_size {
            match counter.observe(observed) {
                Ok(true) => this.header_size = None,
                Ok(false) => {}
                Err(error) => {
                    output.set_filled(start);
                    return Poll::Ready(Err(error));
                }
            }
        }
        if !observed.is_empty()
            && let Some(chunks) = &this.chunks
            && chunks.record(observed)
        {
            this.chunks = None;
        }
        result
    }
}

fn observe_read<T: AsyncRead>(
    io: Pin<&mut T>,
    cx: &mut Context<'_>,
    output: &mut ReadBuf<'_>,
    attempt: Option<&Attempt>,
) -> Poll<io::Result<()>> {
    let Some(attempt) = attempt.filter(|_| output.remaining() != 0) else {
        return io.poll_read(cx, output);
    };
    let start = output.filled().len();
    let result = ready!(io.poll_read(cx, output));
    match &result {
        Ok(()) if output.filled().len() > start => attempt.received(),
        Ok(()) => attempt.closed(),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::ConnectionReset | io::ErrorKind::UnexpectedEof
            ) =>
        {
            attempt.closed();
        }
        Err(_) => {}
    }
    Poll::Ready(result)
}

impl<T: AsyncWrite + Unpin> AsyncWrite for Io<T> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().inner).poll_write(cx, bytes)
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().inner).poll_write_vectored(cx, bytes)
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_shutdown(cx)
    }
}

enum Phase {
    Status,
    ContinueHeaders { empty_line: bool },
    Passthrough,
}

struct Rewrite {
    head: Head,
    continued: bool,
    phase: Phase,
    pending: Vec<u8>,
    ready: usize,
}

impl Rewrite {
    fn new(head: Head) -> Self {
        Self {
            head,
            continued: false,
            phase: Phase::Status,
            pending: Vec::new(),
            ready: 0,
        }
    }

    fn poll_read<T: AsyncRead + Unpin>(
        &mut self,
        mut io: Pin<&mut T>,
        cx: &mut Context<'_>,
        output: &mut ReadBuf<'_>,
        attempt: Option<&Attempt>,
    ) -> Poll<io::Result<()>> {
        loop {
            if self.ready != 0 || output.remaining() == 0 {
                let n = self.ready.min(output.remaining());
                output.put_slice(&self.pending[..n]);
                self.pending.drain(..n);
                self.ready -= n;
                return Poll::Ready(Ok(()));
            }
            if matches!(self.phase, Phase::Passthrough) {
                return observe_read(io, cx, output, attempt);
            }
            ready!(self.advance(cx, attempt));
            if self.ready > 0 {
                continue;
            }
            let mut bytes = [0; 4096];
            let mut input = ReadBuf::new(&mut bytes);
            ready!(observe_read(io.as_mut(), cx, &mut input, attempt))?;
            if input.filled().is_empty() {
                self.phase = Phase::Passthrough;
                self.ready = self.pending.len();
                if self.ready == 0 {
                    return Poll::Ready(Ok(()));
                }
            } else {
                self.pending.extend_from_slice(input.filled());
            }
        }
    }

    fn advance(&mut self, cx: &mut Context<'_>, attempt: Option<&Attempt>) -> Poll<()> {
        match self.phase {
            Phase::Status => {
                self.ready = self
                    .pending
                    .iter()
                    .position(|byte| !matches!(byte, b'\r' | b'\n'))
                    .unwrap_or(self.pending.len());
                let bytes = &mut self.pending[self.ready..];
                let Some(prefix) = bytes.get(..13) else {
                    return Poll::Ready(());
                };
                let code = status(prefix);
                if code == Some(100) && !self.continued {
                    self.continued = true;
                    self.phase = Phase::ContinueHeaders { empty_line: false };
                    self.ready += 12;
                    return self.advance(cx, attempt);
                }
                if let Some(code @ (100 | 102..=199)) = code {
                    // After 100, Java sends the body before selecting its next response.
                    if self.continued
                        && self
                            .head
                            .upload
                            .as_ref()
                            .is_some_and(|upload| !upload.sent(cx))
                    {
                        return Poll::Pending;
                    }
                    // Keep Hyper's framing and header validation for the chosen head.
                    // This internal code allows the remaining wire bytes to be its body.
                    bytes[9..12].copy_from_slice(b"299");
                    self.head.original.store(code, Ordering::Relaxed);
                }
                self.phase = Phase::Passthrough;
                self.ready = self.pending.len();
            }
            Phase::ContinueHeaders { mut empty_line } => {
                for &byte in &self.pending[self.ready..] {
                    self.ready += 1;
                    if byte == b'\n' && empty_line {
                        if let Some(attempt) = attempt {
                            attempt.after_continue(self.ready != self.pending.len());
                        }
                        self.phase = Phase::Status;
                        return Poll::Ready(());
                    }
                    if byte != b'\r' {
                        empty_line = byte == b'\n';
                    }
                }
                self.phase = Phase::ContinueHeaders { empty_line };
            }
            Phase::Passthrough => {}
        }
        Poll::Ready(())
    }
}

fn status(prefix: &[u8]) -> Option<u16> {
    if !matches!(&prefix[..9], b"HTTP/1.0 " | b"HTTP/1.1 ")
        || !matches!(prefix[12], b' ' | b'\r' | b'\n')
        || !prefix[9..12].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    Some(
        u16::from(prefix[9] - b'0') * 100
            + u16::from(prefix[10] - b'0') * 10
            + u16::from(prefix[11] - b'0'),
    )
}
