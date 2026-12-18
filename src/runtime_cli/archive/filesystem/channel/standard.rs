//! Non-seekable command streams shared by FileDescriptor and FileChannel.
use super::{Backing, Channel, Endpoint, Handle, abi, logical_offset};
use crate::runtime_cli::archive::{
    Runtime, WasiAccess,
    stdin::{self, StandardInput},
};
use std::io::{self, Write};
use wasmtime::{Caller, ExternRef, Result, ensure};

pub(super) struct Standard {
    pub(super) number: usize,
    // File-only operations such as mapping and locking have no backing file.
    pub(super) file: Channel,
}

impl Standard {
    pub(super) fn create<T>(mut caller: Caller<'_, T>, fd: i32) -> Result<Handle> {
        ensure!((0..=2).contains(&fd), "invalid command stream");
        ExternRef::new(
            &mut caller,
            Self {
                number: fd as usize,
                file: Channel::default(),
            },
        )
    }
    pub(super) fn number<T>(caller: &Caller<'_, T>, handle: &Handle) -> Result<Option<usize>> {
        Ok(handle
            .data(caller)?
            .and_then(|v| v.downcast_ref::<Self>())
            .map(|s| s.number))
    }
}

fn closed(runtime: &Runtime, fd: usize) -> bool {
    if fd == 0 {
        matches!(runtime.input, StandardInput::Closed)
    } else {
        runtime.output_closed[fd - 1]
    }
}

pub(super) fn state(runtime: &mut Runtime, fd: usize, op: i32) -> i64 {
    if op == abi::CLOSE {
        if fd == 0 {
            runtime.input = StandardInput::Closed;
        } else {
            runtime.output_closed[fd - 1] = true;
        }
        return 0;
    }
    if closed(runtime, fd) {
        return i64::from(abi::CLOSED);
    }
    match op {
        abi::VALID | abi::REGULAR | abi::AVAILABLE | abi::SIZE => 0,
        _ => i64::from(abi::IO),
    }
}

pub(super) struct Command<T> {
    pub(super) runtime: fn(&mut T) -> &mut Runtime,
    pub(super) wasi: WasiAccess<T>,
}

impl<T> Command<T> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn transfer(
        &self,
        mut caller: Caller<'_, T>,
        fd: usize,
        backing: Backing,
        start: i32,
        length: i32,
        offset: i64,
        read: bool,
    ) -> Result<i32> {
        let state = (self.runtime)(caller.data_mut());
        if closed(state, fd) {
            return Ok(abi::CLOSED);
        }
        if read != (fd == 0) {
            return Ok(abi::NOT_WRITABLE);
        }
        if offset >= 0 {
            return Ok(abi::IO);
        }
        if length == 0 {
            return Ok(0);
        }
        let detached = state.command_stream_detached(fd);
        let bytes = Endpoint::new(&mut caller, backing)?;
        let start = logical_offset(start);
        let length = usize::try_from(length)?.min(8192);
        if read {
            if detached {
                return Ok(abi::EOF);
            }
            let Some(data) = stdin::read(caller.data_mut(), self.runtime, self.wasi, length)?
            else {
                return Ok(abi::IO);
            };
            if data.is_empty() {
                return Ok(abi::EOF);
            }
            if !bytes.write(&mut caller, start, &data)? {
                return Ok(abi::IO);
            }
            return Ok(data.len() as i32);
        }
        let mut data = vec![0; length];
        if !bytes.read(&mut caller, start, &mut data)? {
            return Ok(abi::IO);
        }
        if !detached {
            let write = |out: &mut dyn Write| out.write_all(&data).and_then(|_| out.flush());
            let result = if fd == 1 {
                write(&mut io::stdout().lock())
            } else {
                write(&mut io::stderr().lock())
            };
            if result.is_err() {
                return Ok(abi::IO);
            }
        }
        Ok(length as i32)
    }
}
