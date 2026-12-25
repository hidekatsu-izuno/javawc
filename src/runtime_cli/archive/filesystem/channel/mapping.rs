//! Checked, capability-backed mapped byte buffers.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use crate::runtime_cli::MutexExt;
use std::{io, ops::Range, sync::Mutex};

use unjw::wasm::archive_runtime::{
    Import, MODULE,
    filesystem::{channel, mapping as abi},
};
use wasmtime::{Caller, EqRef, ExternRef, Linker, Result, Rooted, error::Context};
use wasmtime_wasi::{filesystem::Descriptor, p2::bindings::filesystem::types::HostDescriptor};

use super::{CHUNK_SIZE, File, Handle, channel as open_channel, in_tokio};
use crate::runtime_cli::{
    archive::{http::GuestArray, object::Payload},
    file_channel::copy::file_key,
    http_io::GuestBytes,
    native_memory::mapping::Mapping,
};

type Region = Mutex<Option<Mapping>>;
pub(in crate::runtime_cli) type Backing = Option<Rooted<EqRef>>;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::NioChannelMap.name(),
        |mut caller: Caller<'_, T>, handle: Handle, mode: i32, position: i64, size: i64| {
            let mapped = {
                let channel = open_channel(&caller, &handle)?.lock_unpoisoned();
                if let Some(file) = channel.as_ref() {
                    in_tokio(file.map(mode, position, size))
                } else {
                    Err(channel::CLOSED)
                }
            };
            match mapped {
                Ok((mapping, skip)) => {
                    let handle = ExternRef::new(&mut caller, Mutex::new(mapping))?;
                    Ok((Some(handle), skip, 0))
                }
                Err(error) => Ok((None, 0, error)),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioMappedBits.name(),
        |caller: Caller<'_, T>,
         handle: Handle,
         offset: i32,
         width: i32,
         little: i32,
         write: i32,
         data: i64| {
            let mapping = region(&caller, &handle)?.lock_unpoisoned();
            let mapping = mapping
                .as_ref()
                .context("empty mapped byte buffer scalar access")?;
            let width = usize::try_from(width)?;
            wasmtime::ensure!(
                matches!(width, 1 | 2 | 4 | 8),
                "invalid mapped byte buffer width"
            );
            let range = range(mapping, offset, width)?;
            let mut bits = if write != 0 {
                data.to_le_bytes()
            } else {
                [0; 8]
            };
            let bytes = &mut bits[..width];
            let result = if write != 0 {
                if little == 0 {
                    bytes.reverse();
                }
                mapping.write(range.start, bytes)
            } else {
                let read = mapping.read(range.start, bytes);
                if little == 0 {
                    bytes.reverse();
                }
                read
            };
            Ok((i64::from_le_bytes(bits), i32::from(result.is_err())))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioMappedCopy.name(),
        |mut caller: Caller<'_, T>,
         source: Backing,
         start: i32,
         target: Backing,
         offset: i32,
         length: i32| {
            let source = Endpoint::new(&mut caller, source)?;
            let target = Endpoint::new(&mut caller, target)?;
            let length = usize::try_from(length)?;
            if length == 0 {
                return Ok(0);
            }
            let start = logical_offset(start);
            let offset = logical_offset(offset);
            let backwards = reversed(&caller, &source, start, &target, offset, length)?;
            let mut data = vec![0; length.min(CHUNK_SIZE)];
            let mut done = 0;
            while done < length {
                let count = (length - done).min(data.len());
                let relative = if backwards {
                    length - done - count
                } else {
                    done
                };
                let bytes = &mut data[..count];
                if !source.read(&mut caller, start + relative, bytes)?
                    || !target.write(&mut caller, offset + relative, bytes)?
                {
                    return Ok(1);
                }
                done += count;
            }
            Ok(0)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioMappedControl.name(),
        |caller: Caller<'_, T>, handle: Handle, operation: i32, offset: i32, length: i32| {
            let mut mapping = region(&caller, &handle)?.lock_unpoisoned();
            if operation == abi::RELEASE {
                mapping.take();
                return Ok(0);
            }
            let Some(mapping) = mapping.as_ref() else {
                return Ok(i32::from(operation == abi::IS_LOADED));
            };
            let range = range(mapping, offset, usize::try_from(length)?)?;
            let state = match operation {
                abi::IS_LOADED => mapping.is_loaded(range).map(i32::from),
                abi::LOAD => mapping.load(range).map(|()| 0),
                abi::UNLOAD => mapping.unload(range).map(|()| 0),
                abi::FORCE if range.is_empty() => Ok(0),
                abi::FORCE => mapping.force().map(|()| 0),
                _ => wasmtime::bail!("invalid mapped byte buffer operation {operation}"),
            };
            Ok(state.unwrap_or(-1))
        },
    )?;
    Ok(())
}

impl File {
    async fn map(
        &self,
        mode: i32,
        position: i64,
        size: i64,
    ) -> std::result::Result<(Option<Mapping>, i32), i32> {
        if !self.readable() {
            return Err(channel::NOT_READABLE);
        }
        if mode != abi::READ_ONLY && !self.writable() {
            return Err(channel::NOT_WRITABLE);
        }
        let Descriptor::File(file) = &self.descriptor else {
            return Err(channel::IS_DIRECTORY);
        };
        let Some(end) = position
            .checked_add(size)
            .filter(|_| position >= 0 && (0..=i64::from(i32::MAX)).contains(&size))
        else {
            return Err(channel::IO);
        };
        let (mut fs, descriptor) = self.view().map_err(|_| channel::IO)?;
        let mut view = fs.view();
        let current = view
            .stat(super::copy(&descriptor))
            .await
            .map_err(|_| channel::IO)?
            .size;
        if (end as u64) > current {
            if !self.writable() {
                return Err(abi::CANNOT_EXTEND);
            }
            view.set_size(descriptor, end as u64)
                .await
                .map_err(|_| channel::IO)?;
        }
        if size == 0 {
            return Ok((None, 0));
        }
        let page_size = crate::runtime_cli::native_memory::mapping::PAGE_SIZE as i64;
        let skip = position % page_size;
        let mapping = Mapping::new(file.clone(), mode, position - skip, size + skip)
            .map_err(|_| channel::IO)?;
        Ok((Some(mapping), skip as i32))
    }
}

pub(in crate::runtime_cli) fn logical_offset(value: i32) -> usize {
    value as u32 as usize
}

fn range(mapping: &Mapping, offset: i32, length: usize) -> Result<Range<usize>> {
    range_at(mapping, logical_offset(offset), length)
}

fn range_at(mapping: &Mapping, start: usize, length: usize) -> Result<Range<usize>> {
    let end = start
        .checked_add(length)
        .context("mapped byte buffer range overflow")?;
    wasmtime::ensure!(
        end <= mapping.length,
        "mapped byte buffer range out of bounds"
    );
    Ok(start..end)
}

fn region<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a Region> {
    crate::runtime_cli::archive::host_ref(caller, &handle, "invalid mapped byte buffer")
}

pub(in crate::runtime_cli) enum Endpoint {
    Array(GuestArray),
    Mapped(Handle),
}

impl Endpoint {
    pub(in crate::runtime_cli) fn new<T>(
        caller: &mut Caller<'_, T>,
        value: Backing,
    ) -> Result<Self> {
        let value = value.context("null byte buffer backing")?;
        if let Some(array) = value.rooted_array(&mut *caller)? {
            return Ok(Self::Array(array));
        }
        let object = value
            .rooted_struct(&mut *caller)?
            .context("invalid byte buffer backing")?;
        let field = object.payload_field(&mut *caller, 0)?;
        let handle = field
            .externref()
            .flatten()
            .context("missing mapped buffer handle")?
            .to_rooted(&mut *caller)?;
        Ok(Self::Mapped(handle))
    }

    /// Snapshot a range into an owned transport buffer before leaving the store.
    /// Validate the range against its backing before allocating the destination.
    pub(in crate::runtime_cli) fn snapshot<T>(
        &self,
        caller: &mut Caller<'_, T>,
        offset: i32,
        length: i32,
    ) -> Result<Option<Vec<u8>>> {
        match self {
            Self::Array(array) => {
                let source = GuestBytes::new(&*caller, array, offset, length)?;
                let mut data = vec![0; source.len()];
                source.copy_to(caller, 0, &mut data)?;
                Ok(Some(data))
            }
            Self::Mapped(handle) => {
                let backing = region(caller, handle)?.lock_unpoisoned();
                let mapping = backing.as_ref().context("empty mapped byte buffer read")?;
                let range = range(mapping, offset, usize::try_from(length)?)?;
                let mut data = vec![0; range.len()];
                Ok(mapping.read(range.start, &mut data).ok().map(|()| data))
            }
        }
    }

    pub(in crate::runtime_cli) fn read<T>(
        &self,
        caller: &mut Caller<'_, T>,
        offset: usize,
        bytes: &mut [u8],
    ) -> Result<bool> {
        match self {
            Self::Array(array) => {
                GuestBytes::new(
                    &*caller,
                    array,
                    i32::try_from(offset)?,
                    i32::try_from(bytes.len())?,
                )?
                .copy_to(caller, 0, bytes)?;
                Ok(true)
            }
            Self::Mapped(handle) => {
                let backing = region(caller, handle)?.lock_unpoisoned();
                let mapping = backing.as_ref().context("empty mapped byte buffer read")?;
                let range = range_at(mapping, offset, bytes.len())?;
                Ok(mapping.read(range.start, bytes).is_ok())
            }
        }
    }

    pub(in crate::runtime_cli) fn write<T>(
        &self,
        caller: &mut Caller<'_, T>,
        offset: usize,
        bytes: &[u8],
    ) -> Result<bool> {
        match self {
            Self::Array(array) => {
                GuestBytes::new(
                    &*caller,
                    array,
                    i32::try_from(offset)?,
                    i32::try_from(bytes.len())?,
                )?
                .copy_from(caller, 0, bytes)?;
                Ok(true)
            }
            Self::Mapped(handle) => {
                let backing = region(caller, handle)?.lock_unpoisoned();
                let mapping = backing.as_ref().context("empty mapped byte buffer write")?;
                let range = range_at(mapping, offset, bytes.len())?;
                Ok(mapping.write(range.start, bytes).is_ok())
            }
        }
    }
}

fn reversed<T>(
    caller: &Caller<'_, T>,
    source: &Endpoint,
    start: usize,
    target: &Endpoint,
    offset: usize,
    length: usize,
) -> Result<bool> {
    let (Endpoint::Mapped(source), Endpoint::Mapped(target)) = (source, target) else {
        return Ok(false);
    };
    let source = region(caller, source)?;
    let target = region(caller, target)?;
    if std::ptr::eq(source, target) {
        return Ok(offset > start && offset - start < length);
    }
    let (target_key, offset) = {
        let target = target.lock_unpoisoned();
        let target = target.as_ref().context("empty target mapped byte buffer")?;
        let (file, position, shared) = target.file_region();
        if !shared {
            return Ok(false);
        }
        (key(file)?, position + offset as u64)
    };
    let source = source.lock_unpoisoned();
    let source = source.as_ref().context("empty source mapped byte buffer")?;
    let (file, position, _) = source.file_region();
    let start = position + start as u64;
    Ok(offset > start
        && offset - start < length as u64
        && target_key.is_some()
        && key(file)? == target_key)
}

fn key(file: &std::fs::File) -> io::Result<Option<(u64, u64)>> {
    file_key(file, &file.metadata()?)
}
