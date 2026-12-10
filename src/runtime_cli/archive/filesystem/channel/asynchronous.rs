//! Positioned operations executed away from the guest carrier.

use std::sync::{Arc, Mutex, Weak};

use javawc::wasm::archive_runtime::{
    Import, MODULE,
    filesystem::{asynchronous as abi, channel as errors},
};
use wasmtime::{Caller, ExternRef, Linker, Result, error::Context};
use wasmtime_wasi::{
    filesystem::{Descriptor, File as WasiFile},
    p2::bindings::filesystem::types::HostDescriptor,
};

use super::mapping::{Backing, Endpoint, logical_offset};
use super::{CHUNK_SIZE, Channel, Filesystem, Handle, channel, copy, in_tokio};

use crate::runtime_cli::archive::http::GuestArray;

type SharedJob = Arc<Mutex<Job>>;
type ChannelRef = Weak<Mutex<Option<super::File>>>;

enum Job {
    Pending,
    Done(std::result::Result<Transfer, i32>),
    Cancelled,
}

struct Transfer {
    count: i32,
    data: Vec<u8>,
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    // Older archives import the array-only signatures.
    linker.func_wrap(
        MODULE,
        Import::NioAsyncFileSubmit.name(),
        |caller: Caller<'_, T>,
         handle: Handle,
         array: GuestArray,
         start: i32,
         length: i32,
         position: i64,
         read: i32,
         inline: i32| {
            submit_transfer(
                caller,
                handle,
                Some(array.to_eqref()),
                start,
                length,
                position,
                read,
                inline,
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioAsyncFileSubmitBuffer.name(),
        submit_transfer::<T>,
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioAsyncFilePoll.name(),
        |caller: Caller<'_, T>, handle: Handle, array: Option<GuestArray>, start: i32| {
            poll_transfer(caller, handle, array.map(|array| array.to_eqref()), start)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioAsyncFilePollBuffer.name(),
        poll_transfer::<T>,
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioAsyncFileCancel.name(),
        |caller: Caller<'_, T>, handle: Handle| {
            let mut job = job(&caller, &handle)?.lock().unwrap();
            if !matches!(*job, Job::Pending) {
                return Ok(0i32);
            }
            *job = Job::Cancelled;
            Ok(1)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioAsyncLockSubmit.name(),
        |mut caller: Caller<'_, T>, handle: Handle, token: i64| {
            let channel = channel(&caller, &handle)?;
            let job = submit_lock(channel, token);
            ExternRef::new(&mut caller, job)
        },
    )?;
    Ok(())
}

fn submit_transfer<T>(
    mut caller: Caller<'_, T>,
    channel_handle: Handle,
    backing: Backing,
    start: i32,
    length: i32,
    position: i64,
    read: i32,
    inline: i32,
) -> Result<Handle> {
    let position = u64::try_from(position)?;
    let read = read != 0;
    let file = channel(&caller, &channel_handle)?.clone();
    let length = usize::try_from(length)?.min(CHUNK_SIZE);
    let job = submit(&file, read, position, length, inline != 0, || {
        let target = Endpoint::new(&mut caller, backing)?;
        let mut data = vec![0; length];
        Ok(target
            .read(&mut caller, logical_offset(start), &mut data)?
            .then_some(data))
    })?;
    ExternRef::new(&mut caller, job)
}

fn poll_transfer<T>(
    mut caller: Caller<'_, T>,
    handle: Handle,
    target: Backing,
    start: i32,
) -> Result<(i32, i32)> {
    let job = job(&caller, &handle)?.clone();
    let state = job.lock().unwrap();
    match &*state {
        Job::Pending => Ok((abi::PENDING, 0)),
        Job::Cancelled => Ok((abi::CANCELLED, 0)),
        Job::Done(Err(error)) => Ok((*error, 0)),
        Job::Done(Ok(output)) => {
            if !output.data.is_empty() {
                let target = Endpoint::new(&mut caller, target)?;
                if !target.write(&mut caller, logical_offset(start), &output.data)? {
                    return Ok((errors::IO, 0));
                }
            }
            Ok((abi::SUCCESS, output.count))
        }
    }
}

fn job<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a SharedJob> {
    handle
        .data(caller)?
        .and_then(|data| data.downcast_ref())
        .context("invalid asynchronous file operation")
}

fn submit(
    file: &Channel,
    read: bool,
    position: u64,
    length: usize,
    inline: bool,
    snapshot: impl FnOnce() -> Result<Option<Vec<u8>>>,
) -> Result<SharedJob> {
    let channel = Arc::downgrade(file);
    let opened = {
        let file = file.lock().unwrap();
        match file.as_ref() {
            None => Err(if inline {
                abi::ASYNC_CLOSED
            } else {
                errors::CLOSED
            }),
            Some(file) if read && !file.readable() => Err(errors::NOT_READABLE),
            Some(file) if !read && !file.writable() => Err(errors::NOT_WRITABLE),
            Some(file) => match &file.descriptor {
                Descriptor::File(descriptor) => Ok((descriptor.clone(), file.sync)),
                Descriptor::Dir(_) => Err(errors::IS_DIRECTORY),
            },
        }
    };
    let (descriptor, sync) = match opened {
        Ok(opened) => opened,
        Err(error) => return Ok(completed(Err(error))),
    };
    if length == 0 {
        return Ok(completed(Ok(Transfer {
            count: 0,
            data: Vec::new(),
        })));
    }
    let data = if read {
        Vec::new()
    } else if let Some(data) = snapshot()? {
        data
    } else {
        return Ok(completed(Err(errors::IO)));
    };
    if inline {
        let result = in_tokio(perform(
            descriptor, sync, &channel, read, position, length, data,
        ));
        return Ok(completed(result));
    }

    let shared = Arc::new(Mutex::new(Job::Pending));
    let job = shared.clone();
    in_tokio(async move {
        tokio::spawn(async move {
            let result = perform(descriptor, sync, &channel, read, position, length, data).await;
            let mut job = job.lock().unwrap();
            if matches!(*job, Job::Pending) {
                *job = Job::Done(if open(&channel) {
                    result
                } else {
                    Err(abi::ASYNC_CLOSED)
                });
            }
        });
    });
    Ok(shared)
}

fn completed(result: std::result::Result<Transfer, i32>) -> SharedJob {
    Arc::new(Mutex::new(Job::Done(result)))
}

fn submit_lock(channel: &Channel, token: i64) -> SharedJob {
    use std::time::Duration;

    if token < 0 {
        return completed(Err(token as i32));
    }
    let channel = Arc::downgrade(channel);
    let shared = Arc::new(Mutex::new(Job::Pending));
    let job = shared.clone();
    in_tokio(async move {
        tokio::spawn(async move {
            let result = loop {
                let status = channel.upgrade().map_or(errors::CLOSED, |channel| {
                    let channel = channel.lock().unwrap();
                    let Some(file) = channel.as_ref() else {
                        return errors::CLOSED;
                    };
                    let status = file.lock_state(token, errors::LOCK_POLL);
                    if status < 0 {
                        file.lock_state(token, errors::LOCK_RELEASE);
                    }
                    status
                });
                match status {
                    errors::LOCK_READY => {
                        break Ok(Transfer {
                            count: 0,
                            data: Vec::new(),
                        });
                    }
                    errors::LOCK_WAITING => tokio::time::sleep(Duration::from_millis(10)).await,
                    errors::CLOSED => break Err(abi::ASYNC_CLOSED),
                    error => break Err(error),
                }
            };
            let mut job = job.lock().unwrap();
            if matches!(*job, Job::Pending) {
                *job = Job::Done(result);
            }
        });
    });
    shared
}

async fn perform(
    descriptor: WasiFile,
    sync: Option<bool>,
    channel: &ChannelRef,
    read: bool,
    position: u64,
    length: usize,
    data: Vec<u8>,
) -> std::result::Result<Transfer, i32> {
    if !open(channel) {
        return Err(abi::ASYNC_CLOSED);
    }
    transfer(descriptor, sync, read, position, length, data)
        .await
        .map_err(|_| errors::IO)
}

fn open(channel: &ChannelRef) -> bool {
    channel
        .upgrade()
        .is_some_and(|channel| channel.lock().unwrap().is_some())
}

async fn transfer(
    file: WasiFile,
    sync: Option<bool>,
    read: bool,
    position: u64,
    length: usize,
    data: Vec<u8>,
) -> Result<Transfer> {
    let mut fs = Filesystem::default();
    let fd = fs.table.push(Descriptor::File(file))?;
    let mut view = fs.view();
    if read {
        let (data, _) = view.read(fd, length as u64, position).await?;
        let count = if data.is_empty() {
            -1
        } else {
            data.len() as i32
        };
        return Ok(Transfer { count, data });
    }
    let count = view.write(copy(&fd), data, position).await? as i32;
    if let Some(metadata) = sync {
        if metadata {
            view.sync(fd).await?;
        } else {
            view.sync_data(fd).await?;
        }
    }
    Ok(Transfer {
        count,
        data: Vec::new(),
    })
}
