//! POSIX descriptor aliases over the Preview 1 adapter's owned descriptors.

use std::collections::HashMap;

use javawc::wasm::{datagram_address, nio_file_abi as abi};
use wasmtime::{AsContextMut, Caller, Extern, Linker, Result, bail};
use wasmtime_wasi::{
    p1::{WasiP1Ctx, types::Errno, wasi_snapshot_preview1 as p1},
    runtime::in_tokio,
};
use wiggle::GuestMemory;

use super::{Host, release_tracked_file};

const FIRST_ALIAS: i32 = datagram_address::FIRST_DESCRIPTOR / 2;
const WASI: &str = "wasi_snapshot_preview1";
const BADF: i32 = Errno::Badf as i32;

#[derive(Default)]
struct Backing {
    aliases: u32,
    original_closed: bool,
}

pub(super) struct Aliases {
    next: i32,
    aliases: HashMap<i32, i32>,
    backing: HashMap<i32, Backing>,
}

impl Default for Aliases {
    fn default() -> Self {
        Self {
            next: FIRST_ALIAS,
            aliases: HashMap::new(),
            backing: HashMap::new(),
        }
    }
}

impl Aliases {
    pub(super) fn is_duplicated(&self, fd: i32) -> bool {
        self.aliases.contains_key(&fd) || self.backing.contains_key(&fd)
    }

    pub(super) fn resolve(&self, fd: i32) -> Option<i32> {
        if fd >= FIRST_ALIAS {
            return self.aliases.get(&fd).copied();
        }
        (fd >= 0
            && !self
                .backing
                .get(&fd)
                .is_some_and(|file| file.original_closed))
        .then_some(fd)
    }

    fn duplicate(&mut self, backing: i32) -> i32 {
        if self.next == datagram_address::FIRST_DESCRIPTOR {
            return -24; // EMFILE
        }
        let fd = self.next;
        self.next += 1;
        self.aliases.insert(fd, backing);
        self.backing.entry(backing).or_default().aliases += 1;
        fd
    }

    // Return the Preview 1 descriptor only when its last logical owner closes.
    fn close(&mut self, fd: i32) -> Result<Option<i32>, i32> {
        let backing = self.resolve(fd).ok_or(BADF)?;
        let Some(file) = self.backing.get_mut(&backing) else {
            return Ok(Some(backing));
        };
        if fd == backing {
            file.original_closed = true;
        } else {
            self.aliases.remove(&fd);
            file.aliases -= 1;
        }
        if file.aliases != 0 {
            return Ok(None);
        }
        let original_closed = file.original_closed;
        self.backing.remove(&backing);
        Ok(original_closed.then_some(backing))
    }
}

fn guest_memory<'a>(
    caller: &'a mut Caller<'_, Host>,
    export: &'a Option<Extern>,
) -> Result<(&'a mut WasiP1Ctx, GuestMemory<'a>)> {
    use p1::WasiSnapshotPreview1;

    let fuel = caller.as_context_mut().hostcall_fuel();
    let (wasi, memory) = match export {
        Some(Extern::Memory(memory)) => {
            let (bytes, host) = memory.data_and_store_mut(caller);
            (&mut host.wasi, GuestMemory::Unshared(bytes))
        }
        Some(Extern::SharedMemory(memory)) => (
            &mut caller.data_mut().wasi,
            GuestMemory::Shared(memory.data()),
        ),
        _ => bail!("missing required memory export"),
    };
    wasi.set_hostcall_fuel(fuel);
    Ok((wasi, memory))
}

pub(super) fn link(linker: &mut Linker<Host>) -> Result<()> {
    linker.func_wrap(
        super::unix_filesystem::CORE_MODULE,
        "duplicate",
        |mut caller: Caller<'_, Host>, fd: i32| -> Result<i32> {
            let host = caller.data_mut();
            let Some(backing) = host.descriptor_aliases.resolve(fd) else {
                return Ok(-abi::EBADF);
            };
            use p1::WasiSnapshotPreview1;
            let status = in_tokio(
                host.wasi
                    .fd_fdstat_get(&mut GuestMemory::Unshared(&mut []), (backing as u32).into()),
            );
            match status {
                Ok(_) => Ok(host.descriptor_aliases.duplicate(backing)),
                Err(error) => Ok(-match error.downcast()? {
                    Errno::Badf => abi::EBADF,
                    _ => abi::EIO,
                }),
            }
        },
    )?;

    linker.allow_shadowing(true);
    macro_rules! forward {
        ($name:ident($($arg:ident : $ty:ty),* $(,)?) $(, $second_fd:ident)?) => {
            linker.func_wrap(
                WASI,
                stringify!($name),
                |mut caller: Caller<'_, Host>, fd: i32, $($arg: $ty),*| -> Result<i32> {
                    let aliases = &caller.data().descriptor_aliases;
                    let Some(fd) = aliases.resolve(fd) else {
                        return Ok(BADF);
                    };
                    $(
                        let Some($second_fd) = aliases.resolve($second_fd) else {
                            return Ok(BADF);
                        };
                    )?
                    let export = caller.get_export("memory");
                    let (wasi, mut guest) = guest_memory(&mut caller, &export)?;
                    Ok(i32::from(in_tokio(async { p1::$name(wasi, &mut guest, fd, $($arg),*).await })?))
                },
            )?;
        };
    }
    forward!(fd_read(iov: i32, count: i32, out: i32));
    forward!(fd_write(iov: i32, count: i32, out: i32));
    forward!(fd_pread(iov: i32, count: i32, offset: i64, out: i32));
    forward!(fd_pwrite(iov: i32, count: i32, offset: i64, out: i32));
    forward!(fd_seek(offset: i64, whence: i32, out: i32));
    forward!(fd_fdstat_get(out: i32));
    forward!(fd_filestat_get(out: i32));
    forward!(fd_filestat_set_size(size: i64));
    forward!(fd_sync());
    forward!(fd_datasync());
    forward!(fd_readdir(buffer: i32, size: i32, cookie: i64, out: i32));
    forward!(
        path_open(
            lookup: i32,
            path: i32,
            len: i32,
            oflags: i32,
            base: i64,
            inherit: i64,
            fdflags: i32,
            out: i32,
        )
    );
    forward!(path_filestat_get(lookup: i32, path: i32, len: i32, out: i32));
    forward!(
        path_filestat_set_times(
            lookup: i32,
            path: i32,
            len: i32,
            atime: i64,
            mtime: i64,
            flags: i32,
        )
    );
    forward!(path_readlink(path: i32, len: i32, buffer: i32, size: i32, out: i32));
    forward!(path_create_directory(path: i32, len: i32));
    forward!(path_remove_directory(path: i32, len: i32));
    forward!(path_unlink_file(path: i32, len: i32));
    forward!(
        path_rename(path: i32, len: i32, target_fd: i32, target: i32, target_len: i32),
        target_fd
    );
    linker.func_wrap(
        WASI,
        "fd_close",
        |mut caller: Caller<'_, Host>, fd: i32| -> Result<i32> {
            let host = caller.data_mut();
            let backing = match host.descriptor_aliases.close(fd) {
                Ok(Some(backing)) => backing,
                Ok(None) => return Ok(0),
                Err(error) => return Ok(error),
            };
            let status = release_tracked_file(host, backing);
            let result = in_tokio(p1::fd_close(
                &mut host.wasi,
                &mut GuestMemory::Unshared(&mut []),
                backing,
            ))?;
            Ok(if result == 0 && status != 0 {
                Errno::Io as i32
            } else {
                i32::from(result)
            })
        },
    )?;
    linker.allow_shadowing(false);
    Ok(())
}
