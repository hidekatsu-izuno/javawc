//! Transfers between checked Java native buffers and WASI file capabilities.

pub(super) mod copy;
pub(super) mod direct;

use javawc::wasm::{datagram_address::IOV_MAX, nio_file_abi as abi};
use wasmtime::{
    Caller, Extern, Linker, Result, bail,
    component::{Linker as ComponentLinker, Resource},
    error::Context,
};
use wasmtime_wasi::{
    cli::WasiCliView,
    filesystem::{Descriptor, OpenMode, WasiFilesystemView},
    p2::{
        DynOutputStream, StreamError,
        bindings::{
            cli::{stderr, stdin, stdout},
            filesystem::types::{ErrorCode, HostDescriptor},
            io::streams::{HostInputStream, HostOutputStream},
        },
    },
};

use super::{http_host::HostState, native_memory::Memory};

pub(super) const CORE_MODULE: &str = "javawc:runtime/file-channel";
pub(super) const INTERFACE: &str = "javawc:runtime/file-channel@0.1.0";

#[derive(Clone, Copy)]
struct Span {
    address: i64,
    length: i64,
}

struct Buffers {
    spans: Vec<Span>,
    length: i64,
}

impl Buffers {
    fn parse(memory: &Memory, address: i64, count: i32, flags: i32) -> Result<Option<Self>> {
        Self::parse_aligned(memory, address, count, flags, 1)
    }

    fn parse_aligned(
        memory: &Memory,
        address: i64,
        count: i32,
        flags: i32,
        alignment: i64,
    ) -> Result<Option<Self>> {
        if count < 0 {
            return Ok(None);
        }
        let aligned = |address: i64, length: i64| {
            length == 0 || (length > 0 && address % alignment == 0 && length % alignment == 0)
        };
        let mut buffers = Self {
            spans: Vec::new(),
            length: 0,
        };
        if flags & abi::VECTOR == 0 {
            if !aligned(address, i64::from(count)) {
                return Ok(None);
            }
            buffers.push(address, i64::from(count));
        } else {
            let width = 16;
            let length = i64::from(count.min(IOV_MAX)) * width as i64;
            let valid = memory.with_bytes(address, length, |iovec| {
                for entry in iovec.chunks_exact(width) {
                    let address = i64::from_le_bytes(entry[..8].try_into().unwrap());
                    let length = i64::from_le_bytes(entry[8..].try_into().unwrap());
                    if !aligned(address, length) {
                        return Ok(false);
                    }
                    buffers.push(address, length);
                    if buffers.length == abi::TRANSFER_LIMIT && alignment == 1 {
                        break;
                    }
                }
                Ok(true)
            })?;
            if !valid {
                return Ok(None);
            }
        }
        if flags & abi::READ != 0 {
            for span in &buffers.spans {
                memory.check_write(span.address, span.length)?;
            }
        }
        Ok(Some(buffers))
    }

    fn push(&mut self, address: i64, length: i64) {
        let length = length.min(abi::TRANSFER_LIMIT - self.length);
        if length > 0 {
            self.spans.push(Span { address, length });
            self.length += length;
        }
    }

    fn gather(&self, memory: &Memory, mut output: &mut [u8]) -> Result<()> {
        for span in &self.spans {
            let count = output.len().min(span.length as usize);
            if count == 0 {
                break;
            }
            let (part, rest) = output.split_at_mut(count);
            memory.with_bytes(span.address, count as i64, |bytes| {
                part.copy_from_slice(bytes);
                Ok(())
            })?;
            output = rest;
        }
        Ok(())
    }

    fn gather_owned(&self, memory: &Memory) -> Result<Vec<u8>> {
        let mut output = vec![0; self.length as usize];
        self.gather(memory, &mut output)?;
        Ok(output)
    }

    fn scatter(&self, memory: &Memory, mut input: &[u8]) -> Result<i64> {
        let received = input.len() as i64;
        for span in &self.spans {
            let count = input.len().min(span.length as usize);
            if count == 0 {
                break;
            }
            let (part, rest) = input.split_at(count);
            memory.write_bytes(span.address, part)?;
            input = rest;
        }
        Ok(if received > 0 { received } else { abi::EOF })
    }
}

pub(super) fn link_core<T: 'static>(
    linker: &mut Linker<T>,
    native: fn(&T) -> &Memory,
) -> Result<()> {
    linker.func_wrap(
        CORE_MODULE,
        "length",
        move |caller: Caller<'_, T>, address: i64, count: i32, flags: i32| {
            Ok(
                Buffers::parse(native(caller.data()), address, count, flags)?
                    .map_or(-1, |buffers| buffers.length as i32),
            )
        },
    )?;
    linker.func_wrap(
        CORE_MODULE,
        "copy",
        move |mut caller: Caller<'_, T>,
              address: i64,
              count: i32,
              flags: i32,
              start: u32,
              length: u32| {
            let Some(Extern::Memory(memory)) = caller.get_export("memory") else {
                bail!("file channel has no linear-memory staging area");
            };
            let (linear, data) = memory.data_and_store_mut(&mut caller);
            let native = native(data);
            let buffers = Buffers::parse(native, address, count, flags)?
                .context("invalid file-channel buffers")?;
            let length = usize::try_from(length)?;
            if length > buffers.length as usize {
                bail!("file-channel transfer exceeds the buffers");
            }
            let start = start as usize;
            let staged = start
                .checked_add(length)
                .and_then(|end| linear.get_mut(start..end))
                .context("invalid file-channel staging area")?;
            if flags & abi::READ != 0 {
                buffers.scatter(native, staged)?;
            } else {
                buffers.gather(native, staged)?;
            }
            Ok(())
        },
    )?;
    Ok(())
}

pub(super) fn link_component(linker: &mut ComponentLinker<HostState>) -> Result<()> {
    let mut interface = linker.instance(INTERFACE)?;
    interface.func_wrap_async(
        "transfer",
        |mut store,
         (fd, address, count, offset, flags): (Resource<Descriptor>, i64, i32, i64, i32)| {
            Box::new(async move {
                Ok((file_transfer(store.data_mut(), fd, address, count, offset, flags).await?,))
            })
        },
    )?;
    interface.func_wrap_async(
        "transfer-standard",
        |mut store, (fd, address, count, _, flags): (i32, i64, i32, i64, i32)| {
            Box::new(async move {
                Ok((standard_transfer(store.data_mut(), fd, address, count, flags).await?,))
            })
        },
    )?;
    Ok(())
}

async fn file_transfer(
    state: &mut HostState,
    file: Resource<Descriptor>,
    address: i64,
    count: i32,
    offset: i64,
    flags: i32,
) -> Result<i64> {
    if flags & abi::UNIX_ERRNO != 0 {
        let Descriptor::File(open) = state.table.get(&file)? else {
            return Ok(abi::unix_error(if flags & abi::READ != 0 {
                21 // EISDIR
            } else {
                abi::EBADF
            }));
        };
        let mode = if flags & abi::READ != 0 {
            OpenMode::READ
        } else {
            OpenMode::WRITE
        };
        if !open.open_mode.contains(mode) {
            return Ok(abi::unix_error(abi::EBADF));
        }
    }
    if !state.direct_files.is_empty()
        && let Descriptor::File(open) = state.table.get(&file)?
        && let Some(direct) = state.direct_files.get(&open.file)
    {
        return direct
            .clone()
            .transfer(&mut state.native_memory, address, count, offset, flags)
            .await;
    }
    let Ok(offset) = u64::try_from(offset) else {
        return Ok(abi::FAILED);
    };
    let Some(buffers) = Buffers::parse(&state.native_memory, address, count, flags)? else {
        return Ok(abi::FAILED);
    };
    if flags & abi::READ != 0 {
        return match state
            .filesystem()
            .read(file, buffers.length as u64, offset)
            .await
        {
            Ok((bytes, _)) => buffers.scatter(&state.native_memory, &bytes),
            Err(error) => Ok(fs_status(error.downcast()?, flags)),
        };
    }
    let bytes = buffers.gather_owned(&state.native_memory)?;
    if flags & abi::APPEND != 0 {
        let output = match state.filesystem().append_via_stream(file) {
            Ok(output) => output,
            Err(error) => return Ok(fs_status(error.downcast()?, flags)),
        };
        write_stream(state, output, bytes).await
    } else {
        match state.filesystem().write(file, bytes, offset).await {
            Ok(count) => Ok(count as i64),
            Err(error) => Ok(fs_status(error.downcast()?, flags)),
        }
    }
}

async fn standard_transfer(
    state: &mut HostState,
    fd: i32,
    address: i64,
    count: i32,
    flags: i32,
) -> Result<i64> {
    if !matches!(fd, 0..=2) || flags & abi::POSITIONED != 0 || (fd == 0) != (flags & abi::READ != 0)
    {
        return Ok(abi::FAILED);
    }
    let Some(buffers) = Buffers::parse(&state.native_memory, address, count, flags)? else {
        return Ok(abi::FAILED);
    };
    if fd == 0 {
        if buffers.length == 0 {
            return Ok(abi::EOF);
        }
        let input = stdin::Host::get_stdin(&mut state.cli())?;
        let read = HostInputStream::blocking_read(
            &mut state.table,
            Resource::new_borrow(input.rep()),
            buffers.length as u64,
        )
        .await;
        HostInputStream::drop(&mut state.table, input).await?;
        match read {
            Ok(bytes) if bytes.is_empty() => Ok(abi::UNAVAILABLE),
            Ok(bytes) => buffers.scatter(&state.native_memory, &bytes),
            Err(StreamError::Closed) => Ok(abi::EOF),
            Err(error) => stream_status(error),
        }
    } else {
        let bytes = buffers.gather_owned(&state.native_memory)?;
        let output = if fd == 1 {
            stdout::Host::get_stdout(&mut state.cli())?
        } else {
            stderr::Host::get_stderr(&mut state.cli())?
        };
        write_stream(state, output, bytes).await
    }
}

async fn write_stream(
    state: &mut HostState,
    stream: Resource<DynOutputStream>,
    bytes: Vec<u8>,
) -> Result<i64> {
    let count = bytes.len() as i64;
    let write = state
        .table
        .get_mut(&stream)?
        .blocking_write_and_flush(bytes.into())
        .await;
    HostOutputStream::drop(&mut state.table, stream).await?;
    match write {
        Ok(()) => Ok(count),
        Err(error) => stream_status(error),
    }
}

fn fs_status(error: ErrorCode, flags: i32) -> i64 {
    match error {
        ErrorCode::Interrupted => abi::INTERRUPTED,
        error if flags & abi::UNIX_ERRNO != 0 => abi::unix_error(match error {
            ErrorCode::Access => 13,
            ErrorCode::WouldBlock => 11,
            ErrorCode::BadDescriptor => abi::EBADF,
            ErrorCode::Quota => 122,
            ErrorCode::FileTooLarge => 27,
            ErrorCode::Invalid => abi::EINVAL,
            ErrorCode::IsDirectory => 21,
            ErrorCode::InsufficientMemory => 12,
            ErrorCode::InsufficientSpace => 28,
            ErrorCode::Overflow => 75,
            ErrorCode::NotPermitted => 1,
            ErrorCode::Pipe => 32,
            ErrorCode::ReadOnly => 30,
            _ => abi::EIO,
        }),
        ErrorCode::WouldBlock => abi::UNAVAILABLE,
        _ => abi::FAILED,
    }
}

fn stream_status(error: StreamError) -> Result<i64> {
    match error {
        StreamError::Closed => Ok(abi::FAILED),
        StreamError::LastOperationFailed(error) => Ok(
            match error
                .downcast_ref::<std::io::Error>()
                .map(std::io::Error::kind)
            {
                Some(std::io::ErrorKind::Interrupted) => abi::INTERRUPTED,
                Some(std::io::ErrorKind::WouldBlock) => abi::UNAVAILABLE,
                _ => abi::FAILED,
            },
        ),
        StreamError::Trap(error) => Err(error),
    }
}
