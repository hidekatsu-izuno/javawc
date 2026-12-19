use crate::runtime_cli::MutexExt;
use std::{
    ffi::OsStr,
    io,
    os::{
        fd::{AsRawFd, OwnedFd},
        unix::ffi::OsStrExt,
    },
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering::Relaxed},
};

use rustix::fs::{self, FileType, Mode, OFlags, ResolveFlags};
use socket2::{Domain, SockAddr, Socket, Type};
use wasmtime_wasi::filesystem::Dir;

use super::super::{
    Datagrams, Memory, Result, abi,
    inherited::{SocketFile, status},
};

pub(in crate::runtime_cli::datagrams) struct BoundName {
    pub(in crate::runtime_cli::datagrams) host_path: PathBuf,
    pub(in crate::runtime_cli::datagrams) guest_path: Vec<u8>,
    // Keep the procfd pathname uniquely associated with its directory.
    _directory: OwnedFd,
}

impl Datagrams {
    pub(super) fn open_host_unix(&mut self) -> i32 {
        let create = || {
            let socket = Socket::new(Domain::UNIX, Type::STREAM, None)?;
            socket.set_nonblocking(true)?;
            Ok(SocketFile::new(socket, Type::STREAM))
        };
        create().map_or_else(status, |socket| self.insert_host_socket(socket))
    }

    pub(super) async fn host_unix_endpoint(
        &mut self,
        memory: &mut Memory,
        mounts: &[(String, Dir)],
        fd: i32,
        address: i64,
        length: i32,
        connect: bool,
        block: bool,
    ) -> Result<i32> {
        let Some(socket) = self
            .native
            .socket(fd)
            .filter(|socket| socket.is_unix_domain())
        else {
            return Ok(self.io_failure(fd));
        };
        if connect && socket.tcp_connect_status.load(Relaxed) == abi::UNAVAILABLE {
            return socket.poll_host_connect(if block { -1 } else { 0 }).await;
        }
        // Linux sun_path has 108 bytes including the terminator.
        if !(1..=107).contains(&length) {
            return Ok(abi::FAILED);
        }
        let bytes = memory.with_bytes(address, i64::from(length), |bytes| Ok(bytes.to_vec()))?;
        let result = if connect {
            match peer_socket(mounts, &bytes) {
                Ok((address, _target)) => {
                    let status = socket.connect_host_socket(&address, block).await?;
                    return Ok(if status == 0 {
                        abi::UNAVAILABLE
                    } else {
                        status
                    });
                }
                Err(error) => Err(error),
            }
        } else {
            socket.bind_in_mount(mounts, bytes)
        };
        Ok(result.map_or_else(status, |()| 0))
    }

    pub(super) async fn accept_host_unix(&mut self, fd: i32, block: bool) -> Result<i32> {
        let Some(listener) = self
            .native
            .socket(fd)
            .filter(|socket| socket.is_unix_domain())
        else {
            return Ok(self.io_failure(fd));
        };
        if self.next_descriptor().is_none() {
            return Ok(abi::FAILED);
        }
        let accepted = match listener.accept_host_tcp(block).await {
            Ok(socket) => socket,
            Err(error) => return Ok(status(error)),
        };
        *accepted.unix_name.lock_unpoisoned() = listener.unix_name.lock_unpoisoned().clone();
        Ok(self.insert_host_socket(accepted))
    }

    pub(super) fn host_unix_address(&self, fd: i32, peer: bool, offset: i32) -> i32 {
        let Some(socket) = self
            .native
            .socket(fd)
            .filter(|socket| socket.is_unix_domain())
        else {
            return abi::FAILED;
        };
        if !peer && let Some(name) = socket.unix_name.lock_unpoisoned().as_ref() {
            return address_byte(&name.guest_path, offset);
        }
        let address = if peer {
            socket.socket.peer_addr()
        } else {
            socket.socket.local_addr()
        };
        match address {
            Ok(address) => {
                let guest = address
                    .as_pathname()
                    .and_then(|path| self.native.unix_guest_name(path));
                address_byte(guest.as_deref().unwrap_or_default(), offset)
            }
            Err(error) => status(error),
        }
    }
}

impl SocketFile {
    fn is_unix_domain(&self) -> bool {
        self.is_stream()
            && self
                .socket
                .local_addr()
                .is_ok_and(|address| address.is_unix())
    }

    fn bind_in_mount(&self, mounts: &[(String, Dir)], guest_path: Vec<u8>) -> io::Result<()> {
        let (mount, relative) = resolve_mount(mounts, &guest_path)?;
        if mount.perms.write_not_permitted() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let leaf = relative.file_name().ok_or(io::ErrorKind::InvalidInput)?;
        let parent = relative
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let directory = open_confined(mount, parent, OFlags::DIRECTORY)?;
        let host_path = proc_path(&directory).join(leaf);
        self.socket.bind(&SockAddr::unix(&host_path)?)?;
        *self.unix_name.lock_unpoisoned() = Some(Arc::new(BoundName {
            guest_path,
            host_path,
            _directory: directory,
        }));
        Ok(())
    }
}

fn peer_socket(mounts: &[(String, Dir)], bytes: &[u8]) -> io::Result<(SockAddr, OwnedFd)> {
    let (mount, path) = resolve_mount(mounts, bytes)?;
    let target = open_confined(mount, path, OFlags::empty())?;
    if FileType::from_raw_mode(fs::fstat(&target)?.st_mode) != FileType::Socket {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // The procfd pathname resolves to the already validated socket inode even
    // if a concurrent guest renames a path or changes a symlink in the mount.
    Ok((SockAddr::unix(proc_path(&target))?, target))
}

fn resolve_mount<'a, 'b>(
    mounts: &'a [(String, Dir)],
    bytes: &'b [u8],
) -> io::Result<(&'a Dir, &'b Path)> {
    let path = Path::new(OsStr::from_bytes(bytes));
    if bytes.contains(&0) || bytes.ends_with(b"/") {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    mounts
        .iter()
        .filter_map(|(name, directory)| {
            let mount = Path::new(name);
            let relative = match path.strip_prefix(mount) {
                Ok(relative) => relative,
                Err(_) if mount == Path::new(".") && path.is_relative() => path,
                Err(_) => return None,
            };
            Some((mount.components().count(), directory, relative))
        })
        .max_by_key(|&(length, _, _)| length)
        .map(|(_, dir, path)| (dir, path))
        .ok_or(io::ErrorKind::PermissionDenied.into())
}

fn open_confined(mount: &Dir, path: &Path, flags: OFlags) -> io::Result<OwnedFd> {
    Ok(fs::openat2(
        &*mount.dir,
        path,
        flags | OFlags::PATH | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_MAGICLINKS,
    )?)
}

fn proc_path(descriptor: &OwnedFd) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", descriptor.as_raw_fd()))
}

fn address_byte(bytes: &[u8], offset: i32) -> i32 {
    if offset == -1 {
        bytes.len() as i32
    } else {
        bytes
            .get(offset as usize)
            .map_or(abi::FAILED, |&byte| i32::from(byte))
    }
}
