//! Host-side watch queues. Names are relative to the pinned preopened directory.
use crate::runtime_cli::MutexExt;
use super::{GuestArray, Location, Runtime, absolute, char_array, cwd, units};
use javawc::wasm::archive_runtime::{
    Import, MODULE,
    filesystem::{path_io, watch as op},
};
use std::sync::{Mutex, MutexGuard};
use wasmtime::{Caller, ExternRef, Linker, Result};

use crate::runtime_cli::archive::Handle;
fn state<'a, T>(
    caller: &'a Caller<'_, T>,
    handle: &Handle,
) -> Result<MutexGuard<'a, native::Service>> {
    let lock = crate::runtime_cli::archive::host_ref::<Mutex<native::Service>, _>(caller, &handle, "invalid watch service")?;
    Ok(lock.lock_unpoisoned())
}
const DEFAULT_LIMIT: usize = 512;

// Long.decode with the JDK's event-list bounds, evaluated at the first key.
fn event_limit(rt: &Runtime, mask: i32) -> usize {
    if mask & op::CONFIGURABLE_LIMIT == 0 {
        return DEFAULT_LIMIT;
    }
    *rt.watch_event_limit.get_or_init(|| {
        rt.properties
            .get("jdk.nio.file.WatchService.maxEventsPerPoll")
            .and_then(|value| {
                let negative = value.starts_with('-');
                let raw = value.strip_prefix(['+', '-']).unwrap_or(value);
                let (digits, radix) = if let Some(hex) = raw
                    .strip_prefix("0x")
                    .or_else(|| raw.strip_prefix("0X"))
                    .or_else(|| raw.strip_prefix('#'))
                {
                    (hex, 16)
                } else if raw.starts_with('0') && raw.len() > 1 {
                    (&raw[1..], 8)
                } else {
                    (raw, 10)
                };
                if digits.starts_with(['+', '-']) {
                    return None;
                }
                let units = negative
                    .then_some(b'-' as u16)
                    .into_iter()
                    .chain(digits.encode_utf16())
                    .collect::<Vec<_>>();
                super::super::integer_parse::parse(&units, radix, 25, true)
            })
            .map(|n| n.clamp(1, i64::from(i32::MAX - 8)) as usize)
            .unwrap_or(DEFAULT_LIMIT)
    })
}

struct Event {
    kind: i32,
    count: i32,
    name: Option<String>,
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::WatchCreate.name(),
        |mut caller: Caller<'_, T>| {
            native::Service::new()
                .map(|service| ExternRef::new(&mut caller, Mutex::new(service)))
                .transpose()
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::WatchRegister.name(),
        move |mut caller: Caller<'_, T>, handle: Handle, path: GuestArray, mask: i32| {
            if state(&caller, &handle)?.action(0, op::CHECK_OPEN) == op::CLOSED {
                return Ok(op::REGISTER_CLOSED);
            }
            let path = units(&mut caller, &path)?;
            let rt = runtime(caller.data_mut());
            let Some(loc) = String::from_utf16(&absolute(&path, cwd(rt)))
                .ok()
                .and_then(|p| Location::absolute(rt, &p))
            else {
                return Ok(-path_io::DENIED);
            };
            let limit = event_limit(rt, mask);
            Ok(state(&caller, &handle)?
                .register(loc, mask, limit)
                .unwrap_or_else(|e| -e))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::WatchAction.name(),
        |caller: Caller<'_, T>, handle: Handle, id: i32, action: i32| {
            Ok(state(&caller, &handle)?.action(id, action))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::WatchNext.name(),
        |mut caller: Caller<'_, T>, handle: Handle, id: i32, template: GuestArray| {
            let event = state(&caller, &handle)?.next(id);
            match event {
                Some(event) => Ok((
                    event.kind,
                    event.count,
                    event
                        .name
                        .map(|s| char_array(&mut caller, &template, s.encode_utf16()))
                        .transpose()?,
                )),
                None => Ok((0, 0, None)),
            }
        },
    )?;
    Ok(())
}

use std::collections::{HashMap, VecDeque};

#[derive(Default)]
struct Key {
    valid: bool,
    signalled: bool,
    events: VecDeque<Event>,
    // Indices are stable until pollEvents detaches the entire queue.
    modified: HashMap<String, usize>,
    // Freeze one pollEvents batch while it is copied to Wasm.
    batch: Option<VecDeque<Event>>,
}

#[derive(Default)]
struct Queues {
    limit: usize,
    keys: HashMap<i32, Key>,
    ready: VecDeque<i32>,
}

impl Queues {
    fn register(&mut self, id: i32, limit: usize) {
        self.limit = limit;
        self.keys.entry(id).or_default().valid = true;
    }

    fn signal(&mut self, id: i32, kind: i32, name: Option<String>) {
        let Some(key) = self.keys.get_mut(&id) else {
            return;
        };
        if !key.valid {
            return;
        }
        if kind == 0 {
            key.valid = false;
        } else {
            let last = key.events.back_mut();
            if let Some(last) = last
                && (last.kind == op::OVERFLOW || (last.kind == kind && last.name == name))
            {
                last.count = last.count.saturating_add(1);
                return;
            }
            if let Some(path) = &name {
                if kind == op::MODIFY {
                    if let Some(&index) = key.modified.get(path) {
                        let event = &mut key.events[index];
                        event.count = event.count.saturating_add(1);
                        return;
                    }
                    key.modified.insert(path.clone(), key.events.len());
                } else {
                    key.modified.remove(path);
                }
            }
            if kind == op::OVERFLOW || key.events.len() >= self.limit {
                key.events.clear();
                key.modified.clear();
                key.events.push_back(Event {
                    kind: op::OVERFLOW,
                    count: 1,
                    name: None,
                });
            } else {
                key.events.push_back(Event {
                    kind,
                    count: 1,
                    name,
                });
            }
        }
        if !key.signalled {
            key.signalled = true;
            self.ready.push_back(id);
        }
    }

    fn action(&mut self, id: i32, op: i32) -> i32 {
        if op == op::CLOSE {
            self.ready.clear();
            self.keys.retain(|_, key| {
                key.valid = false;
                key.modified.clear();
                !key.events.is_empty() || key.batch.is_some()
            });
            return 0;
        }
        if op == op::POLL {
            return self.ready.pop_front().unwrap_or(0);
        }
        let Some(key) = self.keys.get_mut(&id) else {
            return 0;
        };
        if !key.valid {
            return 0;
        }
        match op {
            op::CANCEL => {
                key.valid = false;
                // A pending ready ID remains observable. Only keep host state
                // if pollEvents can still return data after cancellation.
                if key.events.is_empty() && key.batch.is_none() {
                    self.keys.remove(&id);
                }
                return 0;
            }
            op::RESET if key.signalled => {
                if key.events.is_empty() {
                    key.signalled = false;
                } else if !self.ready.contains(&id) {
                    self.ready.push_back(id);
                }
            }
            _ => {}
        }
        i32::from(key.valid)
    }

    fn next(&mut self, id: i32) -> Option<Event> {
        let key = self.keys.get_mut(&id)?;
        let batch = key.batch.get_or_insert_with(|| {
            key.modified.clear();
            std::mem::take(&mut key.events)
        });
        let event = batch.pop_front();
        if event.is_none() {
            key.batch = None;
            if !key.valid && key.events.is_empty() {
                self.keys.remove(&id);
            }
        }
        event
    }
}

#[cfg(any(not(target_os = "linux"), test))]
mod polling;
#[cfg(not(target_os = "linux"))]
use polling as native;

#[cfg(target_os = "linux")]
mod native {
    use super::{Event, Location, Queues, op, path_io};
    use crate::runtime_cli::unix_filesystem::open::pin_path;
    use rustix::{
        fs::{
            FileType, fstat,
            inotify::{self, CreateFlags, ReadFlags, WatchFlags},
        },
        io::Errno,
    };
    use std::{
        mem::MaybeUninit,
        os::fd::{AsRawFd, OwnedFd},
    };
    pub(super) struct Service {
        fd: Option<OwnedFd>,
        queues: Queues,
    }
    fn status(e: Errno) -> i32 {
        match e {
            Errno::NOENT => path_io::MISSING,
            Errno::NOTDIR => path_io::NOT_DIRECTORY,
            Errno::ACCESS | Errno::XDEV | Errno::PERM => path_io::DENIED,
            Errno::LOOP => path_io::SYMLINK_LOOP,
            _ => path_io::FAILED,
        }
    }
    impl Service {
        pub(super) fn new() -> Option<Self> {
            Some(Self {
                fd: Some(inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK).ok()?),
                queues: Queues::default(),
            })
        }
        pub(super) fn register(
            &mut self,
            loc: Location,
            mask: i32,
            limit: usize,
        ) -> Result<i32, i32> {
            let dir = pin_path(&loc.dir.dir, loc.path.as_bytes(), true).map_err(status)?;
            if FileType::from_raw_mode(fstat(&dir).map_err(status)?.st_mode) != FileType::Directory
            {
                return Err(path_io::NOT_DIRECTORY);
            }
            let mut flags = WatchFlags::ONLYDIR;
            if mask & op::CREATE != 0 {
                flags |= WatchFlags::CREATE | WatchFlags::MOVED_TO;
            }
            if mask & op::DELETE != 0 {
                flags |= WatchFlags::DELETE | WatchFlags::MOVED_FROM;
            }
            if mask & op::MODIFY != 0 {
                flags |= WatchFlags::MODIFY | WatchFlags::ATTRIB;
            }
            // inotify has no *at variant. Address only the already resolved live fd.
            let id = inotify::add_watch(
                self.fd.as_ref().ok_or(path_io::FAILED)?,
                format!("/proc/self/fd/{}", dir.as_raw_fd()),
                flags,
            )
            .map_err(status)?;
            self.queues.register(id, limit);
            Ok(id)
        }
        fn pump(&mut self) {
            let Some(fd) = &self.fd else {
                return;
            };
            let mut buffer = [MaybeUninit::uninit(); 16384];
            let mut reader = inotify::Reader::new(fd, &mut buffer);
            let mut events = Vec::new();
            // Bound work even if another process is constantly writing files.
            while events.len() < 1024 || !reader.is_buffer_empty() {
                let event = match reader.next() {
                    Ok(e) => e,
                    Err(Errno::INTR) => continue,
                    Err(_) => break,
                };
                let flags = event.events();
                let kind = if flags.contains(ReadFlags::IGNORED) {
                    0
                } else if flags.contains(ReadFlags::QUEUE_OVERFLOW) {
                    op::OVERFLOW
                } else if flags.intersects(ReadFlags::CREATE | ReadFlags::MOVED_TO) {
                    op::CREATE
                } else if flags.intersects(ReadFlags::DELETE | ReadFlags::MOVED_FROM) {
                    op::DELETE
                } else if flags.intersects(ReadFlags::MODIFY | ReadFlags::ATTRIB) {
                    op::MODIFY
                } else {
                    continue;
                };
                let name = event.file_name().map(|s| s.to_string_lossy().into_owned());
                if kind == 0 || kind == op::OVERFLOW || name.is_some() {
                    events.push((event.wd(), kind, name));
                }
            }
            for (id, kind, name) in events {
                if kind == op::OVERFLOW {
                    for id in self.queues.keys.keys().copied().collect::<Vec<_>>() {
                        self.queues.signal(id, kind, None);
                    }
                } else {
                    self.queues.signal(id, kind, name);
                }
            }
        }
        pub(super) fn action(&mut self, id: i32, op: i32) -> i32 {
            if self.fd.is_none() {
                return if matches!(op, op::POLL | op::CHECK_OPEN) {
                    op::CLOSED
                } else {
                    0
                };
            }
            if op == op::CHECK_OPEN {
                return 0;
            }
            self.pump();
            if op == op::CLOSE {
                self.fd.take();
            } else if op == op::CANCEL && self.queues.keys.get(&id).is_some_and(|key| key.valid)
                && let Some(fd) = &self.fd
            {
                let _ = inotify::remove_watch(fd, id);
            }
            self.queues.action(id, op)
        }
        pub(super) fn next(&mut self, id: i32) -> Option<Event> {
            if self.queues.keys.get(&id)?.batch.is_none() {
                self.pump();
            }
            self.queues.next(id)
        }
    }
}
