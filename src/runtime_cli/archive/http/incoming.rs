//! A response body whose connection stays open while Java reads its stream.

use std::{
    future::poll_fn,
    sync::{Arc, Mutex},
    task::Poll,
};

use hyper::body::Bytes;
use javawc::wasm::archive_runtime::{self as abi, Import};
use tokio::sync::watch;
use wasmtime::{Caller, ExternRef, Linker, Result, Rooted, bail, error::Context};
use wasmtime_wasi::runtime::{self, AbortOnDropJoinHandle};
use wasmtime_wasi_http::{Error, WasiBody};

use crate::runtime_cli::http_io::{BodyFrames, GuestBytes};

use super::{
    super::{
        Runtime,
        stages::{self, IoEvents},
    },
    GuestArray,
    asynchronous::BodyRegistration,
    bytes_array,
};

type Access<T> = fn(&mut T) -> &mut Runtime;

pub(super) struct IncomingTransport {
    body: BodyFrames,
    _connection: Option<AbortOnDropJoinHandle<std::result::Result<(), Error>>>,
}

impl IncomingTransport {
    pub(super) fn new(
        body: WasiBody,
        connection: Option<AbortOnDropJoinHandle<std::result::Result<(), Error>>>,
    ) -> Self {
        Self {
            body: BodyFrames::new(body),
            _connection: connection,
        }
    }

    pub(super) fn at_end(&self) -> bool {
        self.body.at_end()
    }

    pub(super) async fn next_data(&mut self) -> std::result::Result<Option<Bytes>, Error> {
        let bytes = self.body.read(usize::MAX).await?;
        Ok((!bytes.is_empty()).then_some(bytes))
    }
}

pub(super) struct IncomingBody {
    state: Mutex<State>,
    cancelled: watch::Sender<bool>,
}

enum State {
    Open {
        transport: IncomingTransport,
        _registration: BodyRegistration,
    },
    End,
    Closed,
}

enum ReadError {
    Io,
    Capacity,
    Guest(wasmtime::Error),
}

impl IncomingBody {
    fn new(state: State) -> Self {
        Self {
            state: Mutex::new(state),
            cancelled: watch::channel(false).0,
        }
    }

    pub(super) fn empty() -> Self {
        Self::new(State::End)
    }

    pub(super) fn open(transport: IncomingTransport, registration: BodyRegistration) -> Self {
        Self::new(State::Open {
            transport,
            _registration: registration,
        })
    }

    pub(super) fn close(&self) {
        self.cancelled.send_replace(true);
        *self.state.lock().expect("HTTP response stream") = State::Closed;
    }

    fn available(&self) -> usize {
        let Ok(mut state) = self.state.try_lock() else {
            return 0;
        };
        runtime::in_tokio(state.fill(false, &mut self.cancelled.subscribe()));
        match &*state {
            State::Open { transport, .. } => transport.body.available(),
            _ => 0,
        }
    }

    fn chunk(
        &self,
        events: &IoEvents,
        limit: usize,
    ) -> Option<std::result::Result<Bytes, ReadError>> {
        let mut state = self.state.lock().expect("HTTP response stream");
        let mut cancelled = self.cancelled.subscribe();
        events.wait(async {
            state.fill(true, &mut cancelled).await;
            match &mut *state {
                State::Open { transport, .. } => {
                    let chunk = transport.body.take(limit);
                    let end = transport.at_end();
                    if end {
                        *state = State::End;
                    }
                    Ok(chunk)
                }
                State::End => Ok(Bytes::new()),
                State::Closed => Err(ReadError::Io),
            }
        })
    }
}

impl State {
    // Blocking callers wait for bytes, EOF, or cancellation. available() only
    // polls frames that are ready, making the currently readable bytes visible.
    async fn fill(&mut self, block: bool, cancelled: &mut watch::Receiver<bool>) {
        let Self::Open { transport, .. } = self else {
            return;
        };
        let result = if *cancelled.borrow() {
            Err(Error::ConnectionTerminated)
        } else if block {
            tokio::select! {
                biased;
                _ = cancelled.wait_for(|closed| *closed) => Err(Error::ConnectionTerminated),
                result = poll_fn(|cx| transport.body.poll_fill(cx)) => result,
            }
        } else {
            let poll = poll_fn(|cx| Poll::Ready(transport.body.poll_fill(cx))).await;
            let Poll::Ready(result) = poll else { return };
            result
        };
        if result.is_err() {
            *self = Self::Closed;
        } else if transport.at_end() {
            *self = Self::End;
        }
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>, runtime: Access<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::ReadHttpBody.name(),
        move |caller: Caller<'_, T>, stream, destination, offset, len, fill| {
            read(caller, stream, destination, offset, len, fill, runtime)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ReadHttpBodyArray.name(),
        move |caller: Caller<'_, T>, stream, template, len| {
            read_array(caller, stream, template, len, runtime)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SkipHttpBody.name(),
        move |mut caller: Caller<'_, T>,
              stream: Option<Rooted<ExternRef>>,
              len: i64|
              -> Result<i64> {
            let body = body(&caller, stream)?;
            let len = usize::try_from(len.max(0)).unwrap_or(usize::MAX);
            match read_chunks(&mut caller, runtime, &body, len, true, |_, _, _| Ok(())) {
                Ok(skipped) => Ok(skipped as i64),
                Err(error) => Ok(i64::from(status(error)?)),
            }
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::HttpBodyControl.name(),
        |caller: Caller<'_, T>, stream: Option<Rooted<ExternRef>>, op: i32| -> Result<i32> {
            let body = body(&caller, stream)?;
            match op {
                abi::HTTP_BODY_AVAILABLE => Ok(body.available().min(i32::MAX as usize) as i32),
                abi::HTTP_BODY_CLOSE => {
                    body.close();
                    Ok(0)
                }
                _ => bail!("invalid HTTP body operation"),
            }
        },
    )?;
    Ok(())
}

fn read<T: 'static>(
    mut caller: Caller<'_, T>,
    stream: Option<Rooted<ExternRef>>,
    destination: Option<GuestArray>,
    offset: i32,
    len: i32,
    fill: i32,
    runtime: Access<T>,
) -> Result<i32> {
    let body = body(&caller, stream)?;
    if let Some(destination) = destination {
        let destination = GuestBytes::new(&caller, &destination, offset, len)?;
        match read_chunks(
            &mut caller,
            runtime,
            &body,
            destination.len(),
            fill != 0,
            |caller, index, bytes| {
                destination
                    .copy_from(caller, index, &bytes)
                    .map_err(ReadError::Guest)
            },
        ) {
            Ok(0) if len != 0 && fill == 0 => Ok(-1),
            Ok(count) => Ok(count as i32),
            Err(error) => status(error),
        }
    } else {
        let mut result = -1;
        match read_chunks(&mut caller, runtime, &body, 1, false, |_, _, bytes| {
            result = i32::from(bytes[0]);
            Ok(())
        }) {
            Ok(_) => Ok(result),
            Err(error) => status(error),
        }
    }
}

fn read_array<T: 'static>(
    mut caller: Caller<'_, T>,
    stream: Option<Rooted<ExternRef>>,
    template: GuestArray,
    len: i32,
    runtime: Access<T>,
) -> Result<(i32, Option<GuestArray>)> {
    let body = body(&caller, stream)?;
    let mut result = Vec::new();
    let limit = usize::try_from(len).unwrap_or(i32::MAX as usize + 1);
    match read_chunks(&mut caller, runtime, &body, limit, true, |_, _, bytes| {
        if result.len() + bytes.len() > i32::MAX as usize
            || result.try_reserve(bytes.len()).is_err()
        {
            return Err(ReadError::Capacity);
        }
        result.extend_from_slice(&bytes);
        Ok(())
    }) {
        Ok(_) => Ok((0, Some(bytes_array(&mut caller, &template, &result)?))),
        Err(error) => Ok((status(error)?, None)),
    }
}

fn read_chunks<T: 'static>(
    caller: &mut Caller<'_, T>,
    runtime: Access<T>,
    body: &IncomingBody,
    limit: usize,
    fill: bool,
    mut consume: impl FnMut(&mut Caller<'_, T>, usize, Bytes) -> std::result::Result<(), ReadError>,
) -> std::result::Result<usize, ReadError> {
    let mut count = 0;
    while count < limit {
        let events = IoEvents::new(runtime(caller.data_mut()));
        let Some(chunk) = body.chunk(&events, limit - count) else {
            // The stream lock is released before a Java callback can read or close it.
            stages::poll_ready(caller, runtime).map_err(ReadError::Guest)?;
            continue;
        };
        let chunk = chunk?;
        if chunk.is_empty() {
            break;
        }
        let length = chunk.len();
        consume(caller, count, chunk)?;
        count += length;
        if !fill {
            break;
        }
    }
    Ok(count)
}

fn body<T>(caller: &Caller<'_, T>, stream: Option<Rooted<ExternRef>>) -> Result<Arc<IncomingBody>> {
    let stream = stream.context("missing HTTP body reference")?;
    stream
        .data(caller)?
        .and_then(|value| value.downcast_ref::<Arc<IncomingBody>>())
        .cloned()
        .context("invalid HTTP body reference")
}

fn status(error: ReadError) -> Result<i32> {
    match error {
        ReadError::Io => Ok(abi::HTTP_BODY_IO_ERROR),
        ReadError::Capacity => Ok(abi::HTTP_BODY_CAPACITY),
        ReadError::Guest(error) => Err(error),
    }
}
