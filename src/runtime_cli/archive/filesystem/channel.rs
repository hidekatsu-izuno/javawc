//! Random-access channels backed by files opened in WASI preopens.

use crate::runtime_cli::MutexExt;
mod asynchronous;
pub(in crate::runtime_cli::archive) mod locking;
mod mapping;
mod standard;
mod transfer;
use crate::runtime_cli::archive::{Runtime, WasiAccess};
use standard::{Command, Standard};

pub(in crate::runtime_cli) use mapping::{
    Backing as BufferBacking, Endpoint as BufferEndpoint, logical_offset as buffer_offset,
};

use std::sync::{Arc, Mutex};

use javawc::wasm::archive_runtime::{
    Import, MODULE,
    filesystem::{
        channel as abi,
        output::{APPEND, DSYNC, FILE_OUTPUT_STREAM, SYNC},
    },
};
use wasmtime::{Caller, ExternRef, Linker, Result, component::Resource, error::Context};
use wasmtime_wasi::{
    filesystem::{Descriptor, OpenMode},
    p2::bindings::filesystem::types::{DescriptorType, HostDescriptor},
};

use super::{ErrorCode, Filesystem, Location, copy, in_tokio, output::OpenedFile};
use crate::runtime_cli::archive::http::GuestArray;
use mapping::{Backing, Endpoint, logical_offset};

use crate::runtime_cli::archive::Handle;
type Channel = Arc<Mutex<Option<File>>>;
const CHUNK_SIZE: usize = 128 * 1024;

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::NioStandardChannel.name(),
        Standard::create::<T>,
    )?;
    locking::link(linker)?;
    mapping::link(linker)?;
    asynchronous::link(linker)?;
    transfer::link(linker)?;
    linker.func_wrap(
        MODULE,
        Import::NioChannelEmpty.name(),
        |mut caller: Caller<'_, T>| {
            let channel: Channel = Arc::new(Mutex::new(None));
            ExternRef::new(&mut caller, channel)
        },
    )?;
    // Older archives import the array-only signature.
    linker.func_wrap(
        MODULE,
        Import::NioChannelTransfer.name(),
        move |caller: Caller<'_, T>,
              handle: Handle,
              array: GuestArray,
              start: i32,
              length: i32,
              offset: i64,
              read: i32| {
            transfer(
                Command { runtime, wasi },
                caller,
                handle,
                Some(array.to_eqref()),
                start,
                length,
                offset,
                read,
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioChannelTransferBuffer.name(),
        move |caller: Caller<'_, T>,
              handle: Handle,
              backing: Backing,
              start: i32,
              length: i32,
              offset: i64,
              read: i32| {
            transfer(
                Command { runtime, wasi },
                caller,
                handle,
                backing,
                start,
                length,
                offset,
                read,
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioChannelState.name(),
        move |mut caller: Caller<'_, T>,
              handle: Handle,
              operation: i32,
              argument: i64|
              -> Result<i64> {
            if let Some(fd) = Standard::number(&caller, &handle)? {
                return Ok(standard::state(runtime(caller.data_mut()), fd, operation));
            }
            let mut channel = channel(&caller, &handle)?.lock_unpoisoned();
            if operation == abi::CLOSE {
                channel.take();
                return Ok(0);
            }
            let Some(file) = channel.as_mut() else {
                return Ok(i64::from(abi::CLOSED));
            };
            if matches!(operation, abi::TRUNCATE | abi::SET_LENGTH) && !file.writable() {
                return Ok(i64::from(abi::NOT_WRITABLE));
            }
            Ok(in_tokio(file.state(operation, argument)).unwrap_or(i64::from(abi::IO)))
        },
    )?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn transfer<T>(
    command: Command<T>,
    mut caller: Caller<'_, T>,
    handle: Handle,
    backing: Backing,
    start: i32,
    length: i32,
    offset: i64,
    read: i32,
) -> Result<i32> {
    if let Some(fd) = Standard::number(&caller, &handle)? {
        return command.transfer(caller, fd, backing, start, length, offset, read != 0);
    }
    let channel = channel(&caller, &handle)?.clone();
    let mut channel = channel.lock_unpoisoned();
    let Some(file) = channel.as_mut() else {
        return Ok(abi::CLOSED);
    };
    if read != 0 && !file.readable() {
        return Ok(abi::NOT_READABLE);
    }
    if read == 0 && !file.writable() {
        return Ok(abi::NOT_WRITABLE);
    }
    if length == 0 {
        return Ok(0);
    }
    let bytes = Endpoint::new(&mut caller, backing)?;
    let start = logical_offset(start);
    let offset = u64::try_from(offset).ok();
    let length = usize::try_from(length)?.min(CHUNK_SIZE);
    let position = offset.unwrap_or(file.position);
    if read != 0 {
        if matches!(file.descriptor, Descriptor::Dir(_)) {
            return Ok(abi::IS_DIRECTORY);
        }
        let data = in_tokio(file.read(position, length));
        let Ok(data) = data else { return Ok(abi::IO) };
        if data.is_empty() {
            return Ok(abi::EOF);
        }
        if !bytes.write(&mut caller, start, &data)? {
            return Ok(abi::IO);
        }
        if offset.is_none() {
            file.position += data.len() as u64;
        }
        return Ok(data.len() as i32);
    }
    let mut data = vec![0; length];
    if !bytes.read(&mut caller, start, &mut data)? {
        return Ok(abi::IO);
    }
    let count = in_tokio(file.write(position, data));
    let Ok(count) = count else { return Ok(abi::IO) };
    if offset.is_none() && !file.append {
        file.position += count;
    }
    Ok(count as i32)
}

fn channel<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a Channel> {
    handle
        .data(caller)?
        .and_then(|data| {
            data.downcast_ref()
                .or_else(|| data.downcast_ref::<Standard>().map(|s| &s.file))
        })
        .context("invalid file channel")
}

pub(super) struct File {
    descriptor: Descriptor,
    position: u64,
    append: bool,
    sync: Option<bool>,
    lock_table: locking::Shared,
    lock_key: Option<(u64, u64)>,
}

impl File {
    pub(super) async fn open(
        location: Location,
        options: i32,
        lock_table: locking::Shared,
    ) -> std::result::Result<Self, ErrorCode> {
        let mut opened = OpenedFile::open(location, options).await?;
        opened.unlink_if_requested().await;
        let descriptor = opened.take()?;
        if options & FILE_OUTPUT_STREAM != 0 && matches!(descriptor, Descriptor::Dir(_)) {
            return Err(ErrorCode::IsDirectory);
        }
        Ok(Self {
            descriptor,
            position: 0,
            append: options & APPEND != 0,
            sync: (options & (SYNC | DSYNC) != 0).then_some(options & SYNC != 0),
            lock_table,
            lock_key: None,
        })
    }

    fn readable(&self) -> bool {
        match &self.descriptor {
            Descriptor::File(file) => file.open_mode.contains(OpenMode::READ),
            Descriptor::Dir(_) => true,
        }
    }

    fn writable(&self) -> bool {
        matches!(&self.descriptor, Descriptor::File(file) if file.open_mode.contains(OpenMode::WRITE))
    }

    fn view(&self) -> Result<(Filesystem, Resource<Descriptor>)> {
        let mut fs = Filesystem::default();
        let descriptor = fs.table.push(self.descriptor.clone())?;
        Ok((fs, descriptor))
    }

    async fn read(&self, offset: u64, length: usize) -> Result<Vec<u8>> {
        let (mut fs, descriptor) = self.view()?;
        let (data, _) = fs.view().read(descriptor, length as u64, offset).await?;
        Ok(data)
    }

    async fn write(&self, offset: u64, data: Vec<u8>) -> Result<u64> {
        let (mut fs, descriptor) = self.view()?;
        let mut view = fs.view();
        let count = if self.append {
            let count = data.len() as u64;
            let stream = view.append_via_stream(copy(&descriptor))?;
            let mut stream = view.table.delete(stream)?;
            stream.blocking_write_and_flush(data.into()).await?;
            count
        } else {
            view.write(copy(&descriptor), data, offset).await?
        };
        if let Some(metadata) = self.sync {
            if metadata {
                view.sync(descriptor).await?;
            } else {
                view.sync_data(descriptor).await?;
            }
        }
        Ok(count)
    }

    async fn state(&mut self, operation: i32, argument: i64) -> Result<i64> {
        match operation {
            abi::VALID => Ok(0),
            abi::POSITION if !self.append => Ok(self.position as i64),
            abi::SEEK => {
                self.position = u64::try_from(argument)?;
                Ok(0)
            }
            abi::SKIP => {
                self.position = self
                    .position
                    .checked_add_signed(argument)
                    .filter(|position| *position <= i64::MAX as u64)
                    .context("invalid relative seek")?;
                Ok(0)
            }
            abi::SIZE | abi::POSITION | abi::AVAILABLE | abi::REGULAR => {
                let (mut fs, descriptor) = self.view()?;
                let metadata = fs.view().stat(descriptor).await?;
                if operation == abi::REGULAR {
                    return Ok(i64::from(metadata.type_ == DescriptorType::RegularFile));
                }
                let size = metadata.size;
                if operation == abi::AVAILABLE {
                    Ok(size.saturating_sub(self.position).min(i32::MAX as u64) as i64)
                } else {
                    Ok(i64::try_from(size)?)
                }
            }
            abi::TRUNCATE => {
                let size = u64::try_from(argument)?;
                let (mut fs, descriptor) = self.view()?;
                let mut view = fs.view();
                if size < view.stat(copy(&descriptor)).await?.size {
                    view.set_size(descriptor, size).await?;
                }
                self.position = self.position.min(size);
                Ok(0)
            }
            abi::SET_LENGTH => {
                let length = u64::try_from(argument)?;
                let (mut fs, descriptor) = self.view()?;
                let mut view = fs.view();
                view.set_size(copy(&descriptor), length).await?;
                if let Some(metadata) = self.sync {
                    if metadata {
                        view.sync(descriptor).await?;
                    } else {
                        view.sync_data(descriptor).await?;
                    }
                }
                self.position = self.position.min(length);
                Ok(0)
            }
            abi::FORCE if !self.writable() => Ok(0),
            abi::FORCE => {
                let (mut fs, descriptor) = self.view()?;
                if argument == 0 {
                    fs.view().sync_data(descriptor).await?;
                } else {
                    fs.view().sync(descriptor).await?;
                }
                Ok(0)
            }
            _ => wasmtime::bail!("unknown file channel operation {operation}"),
        }
    }
}

impl Drop for File {
    fn drop(&mut self) {
        self.close_locks();
    }
}
