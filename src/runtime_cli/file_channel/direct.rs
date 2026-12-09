//! Direct file transfers through aligned host buffers and existing WASI capabilities.

use std::{
    collections::HashMap,
    fs::File,
    io,
    sync::{Arc, Weak},
};

use javawc::wasm::nio_file_abi as abi;
use wasmtime::{
    Result,
    component::{Linker, Resource},
};
use wasmtime_wasi::filesystem::{Descriptor, File as WasiFile, OpenMode};

use super::{Buffers, HostState, Memory};

pub(in crate::runtime_cli) const CORE_MODULE: &str = "javawc:runtime/file-direct";
pub(in crate::runtime_cli) const INTERFACE: &str = "javawc:runtime/file-direct@0.1.0";

#[derive(Default)]
pub(in crate::runtime_cli) struct Files {
    // The weak reference keeps the identity stable without keeping the
    // original WASI file open.
    files: HashMap<usize, (Weak<File>, DirectFile)>,
}

impl Files {
    pub(in crate::runtime_cli) fn enable(&mut self, descriptor: &WasiFile, append: bool) -> i32 {
        if let Some(entry) = self.get(&descriptor.file) {
            return entry.alignment as i32;
        }
        let Ok(direct) = DirectFile::open(descriptor, append) else {
            return -1;
        };
        let alignment = direct.alignment as i32;
        self.files.insert(
            Arc::as_ptr(&descriptor.file) as usize,
            (Arc::downgrade(&descriptor.file), direct),
        );
        alignment
    }

    pub(in crate::runtime_cli) fn get(&self, original: &Arc<File>) -> Option<&DirectFile> {
        self.files
            .get(&(Arc::as_ptr(original) as usize))
            .map(|(_, file)| file)
    }

    pub(in crate::runtime_cli) fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    pub(in crate::runtime_cli) fn close(&mut self, original: &Arc<File>) {
        self.files.remove(&(Arc::as_ptr(original) as usize));
    }
}

#[derive(Clone)]
pub(in crate::runtime_cli) struct DirectFile {
    file: Arc<File>,
    alignment: usize,
    append: bool,
}

impl DirectFile {
    fn open(descriptor: &WasiFile, append: bool) -> io::Result<Self> {
        let writable = descriptor.open_mode.contains(OpenMode::WRITE);
        if (append && !writable)
            || (writable && descriptor.perms.write_not_permitted())
            || !descriptor.file.metadata()?.is_file()
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let alignment = file_alignment(&descriptor.file)?;
        if !alignment.is_power_of_two() || alignment > abi::TRANSFER_LIMIT as usize {
            return Err(io::ErrorKind::Unsupported.into());
        }
        let file = uncached(descriptor, append)?;
        Ok(Self {
            file: Arc::new(file),
            alignment,
            append,
        })
    }

    pub(in crate::runtime_cli) async fn transfer(
        &self,
        memory: &mut Memory,
        address: i64,
        count: i32,
        offset: i64,
        flags: i32,
    ) -> Result<i64> {
        let Ok(offset) = u64::try_from(offset) else {
            return Ok(abi::FAILED);
        };
        let read = flags & abi::READ != 0;
        if (read || !self.append) && offset % self.alignment as u64 != 0 {
            return Ok(abi::FAILED);
        }
        let Some(buffers) =
            Buffers::parse_aligned(memory, address, count, flags, self.alignment as i64)?
        else {
            return Ok(abi::FAILED);
        };
        if buffers.length == 0 {
            return Ok(if read { abi::EOF } else { 0 });
        }
        let size = buffers.length as usize;
        let Some(mut storage) = super::super::native_memory::zeroed(size + self.alignment - 1)
        else {
            return Ok(abi::FAILED);
        };
        let start = storage.as_ptr().align_offset(self.alignment);
        if !read {
            buffers.gather(memory, &mut storage[start..start + size])?;
        }
        let file = self.clone();
        let (storage, result) = tokio::task::spawn_blocking(move || {
            let result = file.io(&mut storage[start..start + size], offset, read);
            (storage, result)
        })
        .await?;
        match result {
            Ok(bytes) if read => buffers.scatter(memory, &storage[start..start + bytes]),
            Ok(bytes) => Ok(bytes as i64),
            Err(error) => Ok(match error.kind() {
                io::ErrorKind::WouldBlock => abi::UNAVAILABLE,
                io::ErrorKind::Interrupted => abi::INTERRUPTED,
                _ => abi::FAILED,
            }),
        }
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn io(&self, bytes: &mut [u8], offset: u64, read: bool) -> io::Result<usize> {
        use std::io::Write;
        use std::os::unix::fs::FileExt;

        if read {
            self.file.read_at(bytes, offset)
        } else if self.append {
            self.file.as_ref().write(bytes)
        } else {
            self.file.write_at(bytes, offset)
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    fn io(&self, _: &mut [u8], _: u64, _: bool) -> io::Result<usize> {
        let _ = &self.file;
        Err(io::ErrorKind::Unsupported.into())
    }
}

#[cfg(target_os = "linux")]
fn file_alignment(file: &File) -> io::Result<usize> {
    use rustix::fs::{AtFlags, StatxFlags, fstatvfs, statx};

    let alignment = fstatvfs(file)?.f_frsize;
    let limits = statx(file, "", AtFlags::EMPTY_PATH, StatxFlags::DIOALIGN)
        .ok()
        .filter(|stat| stat.stx_mask & StatxFlags::DIOALIGN.bits() != 0);
    let alignment = if let Some(limits) = limits {
        if !limits.stx_dio_mem_align.is_power_of_two()
            || !limits.stx_dio_offset_align.is_power_of_two()
        {
            return Err(io::ErrorKind::Unsupported.into());
        }
        alignment.max(u64::from(
            limits.stx_dio_mem_align.max(limits.stx_dio_offset_align),
        ))
    } else {
        alignment
    };
    usize::try_from(alignment).map_err(io::Error::other)
}

#[cfg(target_os = "linux")]
fn uncached(descriptor: &WasiFile, append: bool) -> io::Result<File> {
    use std::{
        fs::OpenOptions,
        os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    };

    // The live capability names the same open inode through renames and while
    // mapped. Opening it in the original access mode gives the direct path
    // its own flags while maps and streams retain their buffered handle.
    let fd = descriptor.file.as_raw_fd();
    OpenOptions::new()
        .read(descriptor.open_mode.contains(OpenMode::READ))
        .write(descriptor.open_mode.contains(OpenMode::WRITE))
        .append(append)
        .custom_flags(libc::O_DIRECT)
        .open(format!("/proc/self/fd/{fd}"))
}

#[cfg(target_os = "macos")]
fn file_alignment(file: &File) -> io::Result<usize> {
    use std::os::fd::AsRawFd;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstatvfs(file.as_raw_fd(), &mut stat) } < 0 {
        return Err(io::Error::last_os_error());
    }
    usize::try_from(stat.f_frsize).map_err(io::Error::other)
}

#[cfg(target_os = "macos")]
fn uncached(descriptor: &WasiFile, append: bool) -> io::Result<File> {
    use std::os::fd::AsRawFd;

    let file = descriptor.file.try_clone()?;
    let fd = file.as_raw_fd();
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0
        || (append && unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_APPEND) } < 0)
    {
        return Err(io::Error::last_os_error());
    }
    if unsafe { libc::fcntl(fd, libc::F_NOCACHE, 1) } < 0 {
        let error = io::Error::last_os_error();
        if append {
            unsafe { libc::fcntl(fd, libc::F_SETFL, flags) };
        }
        return Err(error);
    }
    Ok(file)
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn file_alignment(_: &File) -> io::Result<usize> {
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn uncached(_: &WasiFile, _: bool) -> io::Result<File> {
    Err(io::ErrorKind::Unsupported.into())
}

pub(in crate::runtime_cli) fn link(linker: &mut Linker<HostState>) -> Result<()> {
    let mut interface = linker.instance(INTERFACE)?;
    interface.func_wrap(
        "enable",
        |mut store, (file, append): (Resource<Descriptor>, i32)| {
            let state = store.data_mut();
            let Descriptor::File(file) = state.table.get(&file)? else {
                return Ok((-1,));
            };
            Ok((state.direct_files.enable(file, append != 0),))
        },
    )?;
    interface.func_wrap("close", |mut store, (file,): (Resource<Descriptor>,)| {
        let state = store.data_mut();
        if let Descriptor::File(file) = state.table.get(&file)? {
            state.direct_files.close(&file.file);
        }
        Ok(())
    })?;
    Ok(())
}
