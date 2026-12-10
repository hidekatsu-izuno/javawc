//! Records the received HTTP/1 head for legacy URLConnection header indexing.

use std::{
    future::Future,
    io::{self, IoSlice},
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll, Waker},
    time::Duration,
};

use hyper::Response;
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    time::{self, Sleep},
};

const MAX_HEAD: usize = 512 * 1024;

#[derive(Clone)]
pub(in crate::runtime_cli) struct ResponseHead {
    pub(in crate::runtime_cli) status_line: String,
    pub(in crate::runtime_cli) fields: Vec<(String, String)>,
}

#[derive(Default)]
struct State {
    pending: Vec<u8>,
    finished: bool,
}

#[derive(Clone)]
pub(super) struct Capture(Arc<Mutex<State>>);

impl Capture {
    pub(super) fn new() -> Self {
        Self(Arc::new(Mutex::new(State::default())))
    }

    fn record(&self, bytes: &[u8]) -> bool {
        let mut state = self.0.lock().expect("legacy HTTP response head");
        if state.finished {
            return true;
        }
        for &octet in bytes {
            if state.pending.is_empty() && matches!(octet, b'\r' | b'\n') {
                continue;
            }
            if state.pending.len() == MAX_HEAD {
                state.pending.clear();
                state.finished = true;
                break;
            }
            state.pending.push(octet);
            if !state.pending.ends_with(b"\r\n\r\n") && !state.pending.ends_with(b"\n\n") {
                continue;
            }
            if interim(&state.pending) {
                state.pending.clear();
            } else {
                state.finished = true;
                break;
            }
        }
        state.finished
    }

    pub(super) fn attach<T>(self, response: &mut Response<T>) {
        // Hyper has already accepted the response. Recording is only used
        // for Java's names, order and status line, never for message framing.
        let mut state = self.0.lock().expect("legacy HTTP response head");
        if let Some(head) = state.finished.then(|| parse(&state.pending)).flatten() {
            response.extensions_mut().insert(head);
        }
        state.pending = Vec::new();
    }
}

fn interim(bytes: &[u8]) -> bool {
    let line = bytes
        .split(|&octet| octet == b'\n')
        .next()
        .unwrap_or_default();
    let status = line
        .split(|octet| octet.is_ascii_whitespace())
        .filter(|token| !token.is_empty())
        .nth(1);
    let status = status.and_then(|token| std::str::from_utf8(token).ok()?.parse::<u16>().ok());
    status.is_some_and(|status| (100..200).contains(&status) && status != 101)
}

fn parse(bytes: &[u8]) -> Option<ResponseHead> {
    let mut lines = bytes.split(|&octet| octet == b'\n');
    let status_line = text(lines.next()?);
    if !status_line.starts_with("HTTP/") {
        return None;
    }
    let mut fields = Vec::new();
    for line in lines {
        if trim(line).is_empty() {
            break;
        }
        let colon = line.iter().position(|&octet| octet == b':')?;
        fields.push((text(&line[..colon]), text(&line[colon + 1..])));
    }
    Some(ResponseHead {
        status_line,
        fields,
    })
}

fn trim(mut bytes: &[u8]) -> &[u8] {
    while bytes
        .first()
        .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\r'))
    {
        bytes = &bytes[1..];
    }
    while bytes
        .last()
        .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\r'))
    {
        bytes = &bytes[..bytes.len() - 1];
    }
    bytes
}

fn text(bytes: &[u8]) -> String {
    trim(bytes).iter().copied().map(char::from).collect()
}

pub(super) struct RecordIo<T> {
    io: T,
    capture: Option<Capture>,
    timeout: Option<ReadTimeout>,
    pending: Option<Pin<Box<Sleep>>>,
}

impl<T> RecordIo<T> {
    pub(super) fn new(io: T, capture: Option<Capture>, timeout: Option<ReadTimeout>) -> Self {
        Self {
            io,
            capture,
            timeout,
            pending: None,
        }
    }

    pub(super) fn finish_timeout(&mut self) {
        self.timeout = None;
        self.pending = None;
    }
}

#[derive(Clone)]
pub(super) struct ReadTimeout {
    delay: Duration,
    expired: Arc<AtomicBool>,
    gate: Option<ReadGate>,
}

impl ReadTimeout {
    pub(super) fn new(delay: Option<Duration>) -> Option<Self> {
        Some(Self {
            delay: delay?,
            expired: Arc::new(AtomicBool::new(false)),
            gate: None,
        })
    }

    pub(super) fn with_gate(mut self, gate: Option<ReadGate>) -> Self {
        self.gate = gate;
        self
    }

    pub(super) fn expired(&self) -> bool {
        self.expired.load(Ordering::Relaxed)
    }
}

#[derive(Clone, Default)]
pub(in crate::runtime_cli) struct ReadGate(Arc<Mutex<(bool, Option<Waker>)>>);

impl ReadGate {
    pub(in crate::runtime_cli) fn enable(&self) {
        let wake = {
            let mut state = self.0.lock().expect("HTTP upload read gate");
            state.0 = true;
            state.1.take()
        };
        if let Some(wake) = wake {
            wake.wake();
        }
    }

    fn enabled(&self, context: &Context<'_>) -> bool {
        let mut state = self.0.lock().expect("HTTP upload read gate");
        if !state.0 {
            state.1 = Some(context.waker().clone());
        }
        state.0
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for RecordIo<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let start = buffer.filled().len();
        let result = Pin::new(&mut self.io).poll_read(cx, buffer);
        if result.is_ready() {
            self.pending = None;
        } else if let Some(timeout) = self.timeout.clone()
            && timeout.gate.as_ref().is_none_or(|gate| gate.enabled(cx))
        {
            let wait = self
                .pending
                .get_or_insert_with(|| Box::pin(time::sleep(timeout.delay)));
            if wait.as_mut().poll(cx).is_ready() {
                timeout.expired.store(true, Ordering::Relaxed);
                return Poll::Ready(Err(io::Error::from(io::ErrorKind::TimedOut)));
            }
        }
        if matches!(result, Poll::Ready(Ok(())))
            && self
                .capture
                .as_ref()
                .is_some_and(|capture| capture.record(&buffer.filled()[start..]))
        {
            self.capture = None;
            self.finish_timeout();
        }
        result
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for RecordIo<T> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.io).poll_write(cx, bytes)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.io).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.io).poll_shutdown(cx)
    }

    fn is_write_vectored(&self) -> bool {
        self.io.is_write_vectored()
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.io).poll_write_vectored(cx, bytes)
    }
}
