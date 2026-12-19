//! Demand-driven HTTP request bodies backed by WASI files.

use crate::runtime_cli::MutexExt;
use std::sync::Mutex;

use hyper::body::Bytes;
use javawc::wasm::archive_runtime::{Import, MODULE, http_file as abi};
use wasmtime::{Caller, ExternRef, Linker, Result, error::Context};
use wasmtime_wasi::p2::{DynInputStream, StreamError};

use super::{
    DescriptorFlags, ErrorCode, Filesystem, GuestArray, HostDescriptor, Location, OpenFlags,
    PathFlags, Runtime, in_tokio, units,
};
use crate::runtime_cli::http_io::{GuestBytes, bytes_array};

const CHUNK: usize = 16 * 1024;
use crate::runtime_cli::archive::Handle;

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::HttpFileLength.name(),
        move |mut caller: Caller<'_, T>, path: GuestArray| -> Result<i64> {
            let path = units(&mut caller, &path)?;
            let Some(location) = Location::resolve(runtime(caller.data_mut()), &path, 25) else {
                return Ok(-1);
            };
            Ok(match location.stat(true) {
                Ok(stat) => i64::try_from(stat.size).unwrap_or(-1),
                Err(error)
                    if matches!(
                        error.downcast_ref::<ErrorCode>(),
                        Some(ErrorCode::NoEntry | ErrorCode::NotDirectory)
                    ) =>
                {
                    abi::MISSING
                }
                Err(_) => -1,
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::OpenHttpFile.name(),
        move |mut caller: Caller<'_, T>, path: GuestArray| {
            let path = units(&mut caller, &path)?;
            let stream = Location::resolve(runtime(caller.data_mut()), &path, 25)
                .and_then(|location| in_tokio(open(location)).ok());
            let pending = if stream.is_some() {
                abi::WAIT
            } else {
                abi::OPEN_FAILED
            };
            let handle = ExternRef::new(
                &mut caller,
                Mutex::new(Input {
                    stream,
                    buffered: None,
                    pending,
                    demand: 0,
                    draining: false,
                    ended: false,
                }),
            )?;
            Ok((handle, pending))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::RequestHttpFile.name(),
        |caller: Caller<'_, T>, handle: Handle, amount: i64, initial: i32| -> Result<i32> {
            let mut input = input(&caller, &handle)?.lock_unpoisoned();
            Ok(i32::from(input.request(amount, initial != 0)))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ReadHttpFile.name(),
        |mut caller: Caller<'_, T>, handle: Handle, template: GuestArray| {
            let (event, data) = input(&caller, &handle)?.lock_unpoisoned().next(CHUNK)?;
            let data = data
                .map(|data| bytes_array(&mut caller, &template, &data))
                .transpose()?;
            Ok((event, data))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ReadHttpFileInto.name(),
        |mut caller: Caller<'_, T>, handle: Handle, buffer: GuestArray| -> Result<(i32, i32)> {
            let capacity = i32::try_from(buffer.len(&caller)?)?;
            wasmtime::ensure!(capacity > 0, "empty HTTP file buffer");
            let dest = GuestBytes::new(&caller, &buffer, 0, capacity)?;
            let (event, data) = input(&caller, &handle)?.lock_unpoisoned().next(dest.len())?;
            let Some(data) = data else {
                return Ok((event, 0));
            };
            dest.copy_from(&mut caller, 0, &data)?;
            Ok((event, data.len() as i32))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CloseHttpFile.name(),
        |caller: Caller<'_, T>, handle: Handle| {
            input(&caller, &handle)?.lock_unpoisoned().close();
            Ok(())
        },
    )?;
    Ok(())
}

async fn open(location: Location) -> Result<DynInputStream> {
    let mut fs = Filesystem::default();
    let (dir, path) = fs.location(location)?;
    let mut view = fs.view();
    let file = view
        .open_at(
            dir,
            PathFlags::SYMLINK_FOLLOW,
            path,
            OpenFlags::empty(),
            DescriptorFlags::READ,
        )
        .await?;
    let stream = view.read_via_stream(file, 0)?;
    Ok(view.table.delete(stream)?)
}

fn input<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a Mutex<Input>> {
    crate::runtime_cli::archive::host_ref(caller, &handle, "invalid HTTP file subscription")
}

struct Input {
    stream: Option<DynInputStream>,
    buffered: Option<Bytes>,
    pending: i32,
    demand: u64,
    draining: bool,
    ended: bool,
}

impl Input {
    fn request(&mut self, amount: i64, initial: bool) -> bool {
        if self.ended {
            return false;
        }
        if initial {
            if self.pending == abi::WAIT {
                return false;
            }
        } else if amount <= 0 {
            self.pending = abi::BAD_DEMAND;
        } else {
            self.demand = self.demand.saturating_add(amount as u64);
        }
        // Subscription callbacks can request more data on the same store.
        !std::mem::replace(&mut self.draining, true)
    }

    fn next(&mut self, limit: usize) -> Result<(i32, Option<Bytes>)> {
        if self.ended {
            return Ok((abi::WAIT, None));
        }
        if self.pending != abi::WAIT {
            let event = self.pending;
            self.close();
            return Ok((event, None));
        }
        if self.buffered.is_none() {
            // Read one chunk ahead so EOF can be reported after the exact last demand.
            let stream = self.stream.as_mut().context("missing HTTP file input")?;
            match in_tokio(stream.blocking_read(limit)) {
                Ok(data) if !data.is_empty() => self.buffered = Some(data),
                Ok(_) | Err(StreamError::Closed) => {
                    self.close();
                    return Ok((abi::END, None));
                }
                Err(StreamError::LastOperationFailed(_)) => {
                    self.close();
                    return Ok((abi::READ_FAILED, None));
                }
                Err(StreamError::Trap(error)) => return Err(error),
            }
        }
        if self.demand == 0 {
            self.draining = false;
            return Ok((abi::WAIT, None));
        }
        self.demand -= 1;
        Ok((abi::DATA, self.buffered.take()))
    }

    fn close(&mut self) {
        self.ended = true;
        self.stream.take();
        self.buffered.take();
    }
}
