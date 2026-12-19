//! JVM-wide reservations around platform byte-range locks.

use crate::runtime_cli::MutexExt;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use javawc::wasm::{archive_runtime::filesystem::channel as abi, nio_file_abi as native};
use wasmtime::{Caller, Linker, Result};
use wasmtime_wasi::filesystem::{Descriptor, File as WasiFile};

use super::{File, Handle, channel};
use crate::runtime_cli::{file_channel::copy::file_key, file_locks::Locks};

type Key = (u64, u64);
pub(in crate::runtime_cli::archive) type Shared = Arc<Mutex<Table>>;

#[derive(Default)]
pub(in crate::runtime_cli::archive) struct Table {
    locks: Locks,
    entries: HashMap<Key, Vec<Entry>>,
    last_token: i64,
}

struct Entry {
    owner: usize,
    token: i64,
    position: i64,
    size: i64,
    shared: bool,
    acquired: bool,
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    use javawc::wasm::archive_runtime::{Import, MODULE};

    linker.func_wrap(
        MODULE,
        Import::NioChannelLock.name(),
        |caller: Caller<'_, T>, handle: Handle, position: i64, size: i64, shared: i32| {
            let mut channel = channel(&caller, &handle)?.lock_unpoisoned();
            if let Some(file) = channel.as_mut() {
                Ok(file.reserve(position, size, shared != 0))
            } else {
                Ok(i64::from(abi::CLOSED))
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioChannelLockState.name(),
        |caller: Caller<'_, T>, handle: Handle, token: i64, operation: i32| {
            let channel = channel(&caller, &handle)?.lock_unpoisoned();
            let Some(file) = channel.as_ref() else {
                return Ok(abi::CLOSED);
            };
            Ok(file.lock_state(token, operation))
        },
    )?;
    Ok(())
}

impl File {
    fn reserve(&mut self, position: i64, size: i64, shared: bool) -> i64 {
        if shared && !self.readable() {
            return i64::from(abi::NOT_READABLE);
        }
        if !shared && !self.writable() {
            return i64::from(abi::NOT_WRITABLE);
        }
        let Descriptor::File(file) = &self.descriptor else {
            return i64::from(abi::IS_DIRECTORY);
        };
        let Some(end) = position
            .checked_add(size)
            .filter(|_| position >= 0 && size >= 0)
        else {
            return i64::from(abi::IO);
        };
        let key = if let Some(key) = self.lock_key {
            key
        } else {
            let Ok(Some(key)) = file
                .file
                .metadata()
                .and_then(|metadata| file_key(&file.file, &metadata))
            else {
                return i64::from(abi::IO);
            };
            self.lock_key = Some(key);
            key
        };
        let mut table = self.lock_table.lock_unpoisoned();
        if table.entries.get(&key).is_some_and(|entries| {
            entries
                .iter()
                .any(|entry| position < entry.position + entry.size && entry.position < end)
        }) {
            return i64::from(abi::LOCK_OVERLAP);
        }
        let Some(token) = table.last_token.checked_add(1) else {
            return i64::from(abi::IO);
        };
        table.last_token = token;
        table.entries.entry(key).or_default().push(Entry {
            owner: owner(file),
            token,
            position,
            size,
            shared,
            acquired: false,
        });
        token
    }

    pub(super) fn lock_state(&self, token: i64, operation: i32) -> i32 {
        let (Some(key), Descriptor::File(file)) = (self.lock_key, &self.descriptor) else {
            return abi::IO;
        };
        let mut table = self.lock_table.lock_unpoisoned();
        table.state(key, file, token, operation)
    }

    pub(super) fn close_locks(&mut self) {
        let (Some(key), Descriptor::File(file)) = (self.lock_key.take(), &self.descriptor) else {
            return;
        };
        let mut table = self.lock_table.lock_unpoisoned();
        let _ = table.locks.close(&file.file);
        table.remove(key, |entry| entry.owner == owner(file));
    }
}

impl Table {
    fn state(&mut self, key: Key, file: &WasiFile, token: i64, operation: i32) -> i32 {
        let Some(entry) = self.entries.get_mut(&key).and_then(|entries| {
            entries
                .iter_mut()
                .find(|entry| entry.token == token && entry.owner == owner(file))
        }) else {
            return abi::IO;
        };
        if operation == abi::LOCK_POLL {
            if entry.acquired {
                return abi::LOCK_READY;
            }
            return match self
                .locks
                .try_lock(file, entry.position, entry.size, entry.shared)
            {
                native::LOCKED => {
                    entry.acquired = true;
                    abi::LOCK_READY
                }
                native::NO_LOCK | native::LOCK_INTERRUPTED => abi::LOCK_WAITING,
                _ => abi::IO,
            };
        }

        if operation != abi::LOCK_RELEASE {
            return abi::IO;
        }
        if entry.acquired
            && self.locks.unlock(&file.file, entry.position, entry.size) != native::LOCKED
        {
            return abi::IO;
        }
        self.remove(key, |entry| entry.token == token);
        abi::LOCK_READY
    }

    fn remove(&mut self, key: Key, remove: impl Fn(&Entry) -> bool) {
        if let std::collections::hash_map::Entry::Occupied(mut entries) = self.entries.entry(key) {
            entries.get_mut().retain(|entry| !remove(entry));
            if entries.get().is_empty() {
                entries.remove();
            }
        }
    }
}

fn owner(file: &WasiFile) -> usize {
    Arc::as_ptr(&file.file) as usize
}
