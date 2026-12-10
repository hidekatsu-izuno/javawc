//! Java owns the stream handle; each connection consumes its own request bytes.

mod streaming;

use super::*;
use crate::runtime_cli::http_tls::legacy::ReadGate;
use javawc::wasm::archive_runtime::url_output as output;
use wasmtime_wasi::runtime::AbortOnDropJoinHandle;

pub(super) use streaming::Framing;
pub(in crate::runtime_cli::archive::http) use streaming::Source;

pub(super) struct Output(Mutex<State>);

enum State {
    Buffered(Buffer),
    Streaming(Box<streaming::Stream>),
}

#[derive(Default)]
struct Buffer {
    bytes: Vec<u8>,
    closed: bool,
}

pub(super) enum Finished {
    Buffered(RequestBody),
    Streaming(std::result::Result<Received, i32>),
}

impl Default for Output {
    fn default() -> Self {
        Self(Mutex::new(State::Buffered(Buffer::default())))
    }
}

impl Output {
    pub(super) fn streaming(
        framing: Framing,
        launch: impl FnOnce(
            RequestBody,
            ReadGate,
        ) -> AbortOnDropJoinHandle<std::result::Result<Received, i32>>,
    ) -> Self {
        Self(Mutex::new(State::Streaming(Box::new(
            streaming::Stream::start(framing, launch),
        ))))
    }

    pub(super) fn finish(&self) -> Finished {
        match &mut *self.0.lock().expect("URL request output") {
            State::Buffered(state) => {
                state.closed = true;
                let body = Bytes::from(std::mem::take(&mut state.bytes));
                Finished::Buffered(RequestBody::Bytes(body))
            }
            State::Streaming(stream) => Finished::Streaming(stream.response()),
        }
    }

    pub(super) fn abort(&self) {
        if let State::Streaming(stream) = &mut *self.0.lock().expect("URL request output") {
            stream.abort();
        }
    }

    fn write<T: 'static>(
        &self,
        mut caller: Caller<'_, T>,
        input: Option<GuestArray>,
        offset: i32,
        length: i32,
    ) -> Result<i32> {
        let mut state = self.0.lock().expect("URL request output");
        let source = input
            .as_ref()
            .map(|array| GuestBytes::new(&caller, array, offset, length))
            .transpose()?;
        let length = source.as_ref().map_or(1, GuestBytes::len);
        match &mut *state {
            State::Buffered(state) => {
                if state.closed {
                    return Ok(0);
                }
                let previous = state.bytes.len();
                if length > i32::MAX as usize - previous || state.bytes.try_reserve(length).is_err()
                {
                    return Ok(output::CAPACITY);
                }
                if let Some(source) = source {
                    state.bytes.resize(previous + length, 0);
                    if let Err(error) = source.copy_to(&mut caller, 0, &mut state.bytes[previous..])
                    {
                        state.bytes.truncate(previous);
                        return Err(error);
                    }
                } else {
                    state.bytes.push(offset as u8);
                }
            }
            State::Streaming(stream) => {
                if let Err(status) = stream.check_write(length) {
                    return Ok(status);
                }
                if let Some(source) = source {
                    let mut bytes = [0; 32 * 1024];
                    for start in (0..length).step_by(bytes.len()) {
                        let count = (length - start).min(bytes.len());
                        source.copy_to(&mut caller, start, &mut bytes[..count])?;
                        if let Err(status) = stream.write(&bytes[..count]) {
                            return Ok(status);
                        }
                    }
                } else if let Err(status) = stream.write(&[offset as u8]) {
                    return Ok(status);
                }
            }
        }
        Ok(0)
    }

    fn control(&self, operation: i32) -> Result<i32> {
        match (&mut *self.0.lock().expect("URL request output"), operation) {
            (State::Buffered(state), output::IGNORE_WRITES) => Ok(i32::from(state.closed)),
            (State::Buffered(state), output::CLOSE) => {
                state.closed = true;
                Ok(0)
            }
            (State::Buffered(_), output::FLUSH) => Ok(0),
            (State::Streaming(stream), output::IGNORE_WRITES) => Ok(stream.write_status()),
            (State::Streaming(stream), output::CLOSE) => Ok(stream.close().err().unwrap_or(0)),
            (State::Streaming(stream), output::FLUSH) => Ok(stream.flush().err().unwrap_or(0)),
            _ => wasmtime::bail!("unknown HTTP URL output operation {operation}"),
        }
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::WriteHttpUrlOutput.name(),
        |caller: Caller<'_, T>,
         reference: Rooted<ExternRef>,
         input: Option<GuestArray>,
         offset: i32,
         length: i32| { stream(&caller, &reference)?.write(caller, input, offset, length) },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::HttpUrlOutputControl.name(),
        |caller: Caller<'_, T>, reference: Rooted<ExternRef>, operation: i32| {
            stream(&caller, &reference)?.control(operation)
        },
    )?;
    Ok(())
}

fn stream<T>(caller: &Caller<'_, T>, reference: &Rooted<ExternRef>) -> Result<Arc<Output>> {
    reference
        .data(caller)?
        .and_then(|value| value.downcast_ref::<Arc<Output>>())
        .cloned()
        .context("invalid HTTP URL output stream")
}
