//! Archive access to the command's WASI standard input.

use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, Linker, Result, Val, ensure};
use wasmtime_wasi::{
    cli::WasiCliView,
    p2::{DynInputStream, StreamError, bindings::cli::stdin::Host as _},
    runtime,
};

use super::{Runtime, WasiAccess, http::GuestArray};

#[derive(Default)]
pub(super) enum StandardInput {
    #[default]
    Unopened,
    Reading(DynInputStream),
    Closed,
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::SystemInputRead.name(),
        move |mut caller: Caller<'_, T>, buffer: Option<GuestArray>, offset: u32, count: u32| {
            let count = if let Some(array) = &buffer {
                let length = array.len(&mut caller)?;
                ensure!(
                    offset.checked_add(count).is_some_and(|end| end <= length),
                    "invalid standard input byte range"
                );
                count.min(8192) as usize
            } else {
                1
            };
            if count == 0 {
                return Ok(0);
            }
            let bytes = match read(caller.data_mut(), state, wasi, count)? {
                Some(bytes) if bytes.is_empty() => return Ok(-1),
                Some(bytes) => bytes,
                None => return Ok(-2),
            };
            let Some(buffer) = buffer else {
                return Ok(bytes.first().copied().map_or(-1, i32::from));
            };
            for (index, &byte) in bytes.iter().enumerate() {
                buffer.set(
                    &mut caller,
                    offset + index as u32,
                    Val::I32(i32::from(byte)),
                )?;
            }
            Ok(bytes.len() as i32)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::SystemInputClose.name(),
        move |mut caller: Caller<'_, T>| {
            state(caller.data_mut()).input = StandardInput::Closed;
        },
    )?;
    Ok(())
}

/// Share the WASI stream and cursor with FileDescriptor.in. Empty data
/// represents EOF and None represents a failed read.
pub(super) fn read<T>(
    data: &mut T,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
    count: usize,
) -> Result<Option<bytes::Bytes>> {
    if matches!(state(data).input, StandardInput::Unopened) {
        let Some(wasi) = wasi else {
            return Ok(Some(bytes::Bytes::new()));
        };
        let mut cli = wasi(data).cli();
        let resource = cli.get_stdin()?;
        let input = cli.table.delete(resource)?;
        state(data).input = StandardInput::Reading(input);
    }
    let StandardInput::Reading(input) = &mut state(data).input else {
        return Ok(Some(bytes::Bytes::new()));
    };
    match runtime::in_tokio(input.blocking_read(count)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(StreamError::Closed) => Ok(Some(bytes::Bytes::new())),
        Err(StreamError::LastOperationFailed(_)) => Ok(None),
        Err(StreamError::Trap(error)) => Err(error),
    }
}
