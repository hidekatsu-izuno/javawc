//! In-store pipes for Java NIO streams and selector wakeups.

use std::{
    collections::{HashMap, VecDeque},
    future::pending,
};

use javawc::wasm::datagram_address as abi;

use super::{Caller, Datagrams, HostState, IoBuffer, LinkerInstance, Memory, Result, selector};

pub(in crate::runtime_cli) const INTERFACE: &str = "javawc:runtime/network@0.13.0";

const ATOMIC_WRITE: usize = 4096;
const CAPACITY: usize = 16 * ATOMIC_WRITE;

#[derive(Default)]
pub(super) struct Pipes {
    endpoints: HashMap<i32, Option<End>>,
    buffers: HashMap<i32, Pipe>,
}

struct Pipe {
    bytes: VecDeque<u8>,
    reader_open: bool,
    writer_open: bool,
}

#[derive(Clone, Copy)]
struct End {
    pipe: i32,
    read: bool,
    blocking: bool,
}

impl Pipes {
    fn open(&mut self, reader: i32, writer: i32, blocking: bool) {
        self.buffers.insert(
            reader,
            Pipe {
                bytes: VecDeque::new(),
                reader_open: true,
                writer_open: true,
            },
        );
        for (fd, read) in [(reader, true), (writer, false)] {
            self.endpoints.insert(
                fd,
                Some(End {
                    pipe: reader,
                    read,
                    blocking,
                }),
            );
        }
    }

    pub(super) fn contains(&self, fd: i32) -> bool {
        self.endpoints.contains_key(&fd)
    }

    pub(super) fn close(&mut self, fd: i32, pre_close: bool) -> bool {
        let Some(end) = self.endpoints.remove(&fd) else {
            return false;
        };
        if pre_close {
            self.endpoints.insert(fd, None);
        }
        if let Some(end) = end {
            let pipe = self.buffers.get_mut(&end.pipe).unwrap();
            if end.read {
                pipe.reader_open = false;
                pipe.bytes = VecDeque::new();
            } else {
                pipe.writer_open = false;
            }
            if !pipe.reader_open && !pipe.writer_open {
                self.buffers.remove(&end.pipe);
            }
        }
        true
    }

    pub(super) fn blocking(&mut self, fd: i32, blocking: bool) -> i32 {
        let Some(Some(end)) = self.endpoints.get_mut(&fd) else {
            return abi::FAILED;
        };
        end.blocking = blocking;
        0
    }

    pub(super) fn can_block(&self, fd: i32) -> bool {
        self.endpoints
            .get(&fd)
            .and_then(|end| *end)
            .is_some_and(|end| end.blocking)
    }

    pub(super) fn readiness(&self, fd: i32) -> Option<i32> {
        let end = (*self.endpoints.get(&fd)?)?;
        let pipe = &self.buffers[&end.pipe];
        Some(if end.read {
            i32::from(!pipe.bytes.is_empty()) * selector::READ
                | i32::from(!pipe.writer_open) * selector::HANGUP
        } else if !pipe.reader_open {
            selector::ERROR
        } else if CAPACITY - pipe.bytes.len() >= ATOMIC_WRITE {
            selector::WRITE
        } else {
            0
        })
    }

    fn end(&mut self, fd: i32, reading: bool) -> std::result::Result<&mut Pipe, i32> {
        match self.endpoints.get(&fd) {
            Some(Some(end)) if end.read == reading => Ok(self.buffers.get_mut(&end.pipe).unwrap()),
            Some(None) => Err(abi::INTERRUPTED),
            _ => Err(abi::FAILED),
        }
    }

    pub(super) fn drain(&mut self, fd: i32) -> i32 {
        let pipe = match self.end(fd, true) {
            Ok(pipe) => pipe,
            Err(error) => return error,
        };
        let drained = !pipe.bytes.is_empty();
        pipe.bytes.clear();
        i32::from(drained)
    }

    fn drain_one(&mut self, fd: i32) -> i32 {
        let pipe = match self.end(fd, true) {
            Ok(pipe) => pipe,
            Err(error) => return error,
        };
        if pipe.bytes.pop_front().is_some() {
            1
        } else if pipe.writer_open {
            abi::UNAVAILABLE
        } else {
            0
        }
    }

    fn write_one(&mut self, fd: i32, byte: u8) -> i32 {
        let pipe = match self.end(fd, false) {
            Ok(pipe) => pipe,
            Err(error) => return error,
        };
        if !pipe.reader_open {
            abi::FAILED
        } else if pipe.bytes.len() == CAPACITY {
            abi::UNAVAILABLE
        } else {
            pipe.bytes.push_back(byte);
            1
        }
    }

    pub(super) fn read(&mut self, fd: i32, memory: &Memory, buffers: &[IoBuffer]) -> Result<i32> {
        let pipe = match self.end(fd, true) {
            Ok(pipe) => pipe,
            Err(error) => return Ok(error),
        };
        if buffers.iter().all(|buffer| buffer.length == 0) {
            return Ok(0);
        }
        if pipe.bytes.is_empty() {
            // The dispatcher lowers a zero-byte read to Java's EOF status.
            return Ok(if pipe.writer_open {
                abi::UNAVAILABLE
            } else {
                0
            });
        }
        let bytes = pipe.bytes.make_contiguous();
        let mut remaining = &*bytes;
        for buffer in buffers {
            if remaining.is_empty() {
                break;
            }
            let (chunk, rest) = remaining.split_at(remaining.len().min(buffer.length));
            memory.write_bytes(buffer.address, chunk)?;
            remaining = rest;
        }
        let count = bytes.len() - remaining.len();
        pipe.bytes.drain(..count);
        Ok(count as i32)
    }

    pub(super) fn write(&mut self, fd: i32, memory: &Memory, buffers: &[IoBuffer]) -> Result<i32> {
        let pipe = match self.end(fd, false) {
            Ok(pipe) => pipe,
            Err(error) => return Ok(error),
        };
        let requested = buffers
            .iter()
            .fold(0usize, |sum, buffer| sum.saturating_add(buffer.length));
        if requested == 0 {
            return Ok(0);
        }
        if !pipe.reader_open {
            return Ok(abi::FAILED);
        }
        let space = CAPACITY - pipe.bytes.len();
        if space == 0 || (requested <= ATOMIC_WRITE && requested > space) {
            return Ok(abi::UNAVAILABLE);
        }
        let length = requested.min(space);
        let mut bytes = Vec::with_capacity(length);
        for buffer in buffers {
            let count = buffer.length.min(length - bytes.len());
            if count == 0 {
                continue;
            }
            memory.with_bytes(buffer.address, count as i64, |data| {
                bytes.extend_from_slice(data);
                Ok(())
            })?;
        }
        pipe.bytes.extend(bytes);
        Ok(length as i32)
    }

    pub(super) async fn complete_io(&self, fd: i32, status: i32, wait: bool) -> i32 {
        // A blocking pipe can be made ready only by another guest task in
        // this store. Guests with a scheduler retry these operations there.
        if status == abi::UNAVAILABLE && wait && self.can_block(fd) {
            pending::<i32>().await
        } else {
            status
        }
    }
}

impl Datagrams {
    fn pipe_open(&mut self, blocking: bool) -> i64 {
        let Some(reader) = self.next_descriptor() else {
            return -1;
        };
        let Some(writer) = reader.checked_add(1) else {
            return -1;
        };
        self.next += 2;
        self.pipes.open(reader, writer, blocking);
        (i64::from(reader) << 32) | i64::from(writer)
    }

    async fn pipe_write_one(&mut self, fd: i32, byte: i32, wait: bool) -> i32 {
        let status = self.pipes.write_one(fd, byte as u8);
        self.pipes.complete_io(fd, status, wait).await
    }

    async fn pipe_drain_one(&mut self, fd: i32, wait: bool) -> i32 {
        let status = self.pipes.drain_one(fd);
        self.pipes.complete_io(fd, status, wait).await
    }
}

pub(in crate::runtime_cli) fn link_core<T: 'static>(
    linker: &mut wasmtime::Linker<T>,
    state: fn(&mut T) -> &mut Datagrams,
) -> Result<()> {
    use crate::runtime_cli::network::CORE_MODULE as MODULE;
    use wasmtime_wasi::runtime::in_tokio;

    linker.func_wrap(
        MODULE,
        "pipe-open",
        move |mut caller: Caller<'_, T>, blocking: i32| {
            state(caller.data_mut()).pipe_open(blocking != 0)
        },
    )?;
    linker.func_wrap(
        MODULE,
        "pipe-write-one",
        move |mut caller: Caller<'_, T>, fd: i32, byte: i32, wait: i32| {
            in_tokio(state(caller.data_mut()).pipe_write_one(fd, byte, wait != 0))
        },
    )?;
    linker.func_wrap(
        MODULE,
        "pipe-drain-one",
        move |mut caller: Caller<'_, T>, fd: i32, wait: i32| {
            in_tokio(state(caller.data_mut()).pipe_drain_one(fd, wait != 0))
        },
    )?;
    Ok(())
}

pub(in crate::runtime_cli) fn link_component(
    interface: &mut LinkerInstance<'_, HostState>,
) -> Result<()> {
    interface.func_wrap("pipe-open", |mut store, (blocking,): (bool,)| {
        Ok((store.data_mut().datagrams.pipe_open(blocking),))
    })?;
    interface.func_wrap_async(
        "pipe-write-one",
        |mut store, (fd, byte, wait): (i32, i32, bool)| {
            Box::new(async move {
                Ok((store
                    .data_mut()
                    .datagrams
                    .pipe_write_one(fd, byte, wait)
                    .await,))
            })
        },
    )?;
    interface.func_wrap_async("pipe-drain-one", |mut store, (fd, wait): (i32, bool)| {
        Box::new(async move { Ok((store.data_mut().datagrams.pipe_drain_one(fd, wait).await,)) })
    })?;
    Ok(())
}
