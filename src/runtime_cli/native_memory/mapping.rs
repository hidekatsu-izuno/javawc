//! File-backed regions addressed through checked offsets.

use std::{cell::RefCell, collections::BTreeMap, fs::File, io, ops::Range};

use wasmtime_wasi::filesystem::{File as WasiFile, OpenMode};

pub(in crate::runtime_cli) const PAGE_SIZE: usize = 4096;

pub(in crate::runtime_cli) struct Mapping {
    file: WasiFile,
    position: u64,
    pub(in crate::runtime_cli) length: usize,
    mode: Mode,
}

enum Mode {
    ReadOnly,
    Shared,
    Private(RefCell<BTreeMap<usize, Vec<u8>>>),
}

impl Mapping {
    pub(in crate::runtime_cli) fn new(
        file: WasiFile,
        mode: i32,
        position: i64,
        length: i64,
    ) -> io::Result<Self> {
        let position = u64::try_from(position).map_err(io::Error::other)?;
        let length = usize::try_from(length).map_err(io::Error::other)?;
        let end = position
            .checked_add(length as u64)
            .ok_or(io::ErrorKind::InvalidInput)?;
        if length == 0 || !position.is_multiple_of(PAGE_SIZE as u64) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mode = match mode {
            0 => Mode::ReadOnly,
            1 => Mode::Shared,
            2 => Mode::Private(RefCell::default()),
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        };
        if !file.open_mode.contains(OpenMode::READ)
            || (!matches!(mode, Mode::ReadOnly)
                && (file.perms.write_not_permitted() || !file.open_mode.contains(OpenMode::WRITE)))
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let metadata = file.file.metadata()?;
        if !metadata.is_file() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if metadata.len() < end {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(Self {
            file,
            position,
            length,
            mode,
        })
    }

    pub(in crate::runtime_cli) fn file_region(&self) -> (&File, u64, bool) {
        (
            &self.file.file,
            self.position,
            matches!(self.mode, Mode::Shared),
        )
    }

    pub(in crate::runtime_cli) fn writable(&self) -> bool {
        !matches!(self.mode, Mode::ReadOnly)
    }

    pub(in crate::runtime_cli) fn read(
        &self,
        mut offset: usize,
        mut dst: &mut [u8],
    ) -> io::Result<()> {
        if let Mode::Private(pages) = &self.mode {
            let pages = pages.borrow();
            while !dst.is_empty() {
                let page_start = offset & !(PAGE_SIZE - 1);
                let start = offset - page_start;
                let count = dst.len().min(PAGE_SIZE - start);
                let (chunk, rest) = dst.split_at_mut(count);
                if let Some(page) = pages.get(&page_start) {
                    chunk.copy_from_slice(&page[start..start + count]);
                } else {
                    read_exact_at(&self.file.file, chunk, self.position + offset as u64)?;
                }
                dst = rest;
                offset += count;
            }
            Ok(())
        } else {
            read_exact_at(&self.file.file, dst, self.position + offset as u64)
        }
    }

    pub(in crate::runtime_cli) fn write(
        &self,
        mut offset: usize,
        mut src: &[u8],
    ) -> io::Result<()> {
        match &self.mode {
            Mode::ReadOnly => Err(io::ErrorKind::PermissionDenied.into()),
            Mode::Shared => {
                let position = self.position + offset as u64;
                if self.file.file.metadata()?.len() < position + src.len() as u64 {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                write_all_at(&self.file.file, src, position)
            }
            Mode::Private(pages) => {
                use std::collections::btree_map::Entry;

                let mut pages = pages.borrow_mut();
                while !src.is_empty() {
                    let page_start = offset & !(PAGE_SIZE - 1);
                    let start = offset - page_start;
                    let count = src.len().min(PAGE_SIZE - start);
                    let page = match pages.entry(page_start) {
                        Entry::Occupied(entry) => entry.into_mut(),
                        Entry::Vacant(entry) => {
                            let size = PAGE_SIZE.min(self.length - page_start);
                            let mut copy = super::zeroed(size).ok_or(io::ErrorKind::OutOfMemory)?;
                            read_exact_at(
                                &self.file.file,
                                &mut copy,
                                self.position + page_start as u64,
                            )?;
                            entry.insert(copy)
                        }
                    };
                    page[start..start + count].copy_from_slice(&src[..count]);
                    src = &src[count..];
                    offset += count;
                }
                Ok(())
            }
        }
    }

    pub(in crate::runtime_cli) fn force(&self) -> io::Result<()> {
        if matches!(self.mode, Mode::Shared) {
            self.file.file.sync_data()?;
        }
        Ok(())
    }

    pub(in crate::runtime_cli) fn is_loaded(&self, range: Range<usize>) -> io::Result<bool> {
        if range.is_empty() {
            return Ok(true);
        }
        let pages_range = (range.start & !(PAGE_SIZE - 1))..range.end;
        if matches!(&self.mode, Mode::Private(pages)
            if pages.borrow().range(pages_range.clone()).count() == pages_range.len().div_ceil(PAGE_SIZE))
        {
            return Ok(true);
        }
        cache_is_loaded(
            &self.file.file,
            self.position + range.start as u64,
            range.len(),
        )
    }

    pub(in crate::runtime_cli) fn load(&self, range: Range<usize>) -> io::Result<()> {
        let mut byte = [0];
        if range.is_empty() {
            return Ok(());
        }
        let start = range.start & !(PAGE_SIZE - 1);
        for offset in (start..range.end).step_by(PAGE_SIZE) {
            self.read(offset, &mut byte)?;
        }
        Ok(())
    }

    pub(in crate::runtime_cli) fn unload(&self, range: Range<usize>) -> io::Result<()> {
        if range.is_empty() {
            return Ok(());
        }
        // Unloading affects entire pages. A partial first page may have a
        // private copy beginning before the requested slice.
        let range = (range.start & !(PAGE_SIZE - 1))..range.end;
        if let Mode::Private(pages) = &self.mode {
            pages
                .borrow_mut()
                .retain(|&offset, _| !range.contains(&offset));
        }
        discard_cached(
            &self.file.file,
            self.position + range.start as u64,
            range.len() as u64,
        )
    }
}

#[cfg(unix)]
fn read_exact_at(file: &File, buffer: &mut [u8], offset: u64) -> io::Result<()> {
    use std::os::unix::fs::FileExt;
    file.read_exact_at(buffer, offset)
}

#[cfg(unix)]
fn write_all_at(file: &File, data: &[u8], offset: u64) -> io::Result<()> {
    use std::os::unix::fs::FileExt;
    file.write_all_at(data, offset)
}

#[cfg(windows)]
fn read_exact_at(file: &File, mut buffer: &mut [u8], mut offset: u64) -> io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !buffer.is_empty() {
        match file.seek_read(buffer, offset) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(size) => {
                buffer = &mut buffer[size..];
                offset += size as u64;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

#[cfg(windows)]
fn write_all_at(file: &File, mut data: &[u8], mut offset: u64) -> io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !data.is_empty() {
        match file.seek_write(data, offset) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(size) => {
                data = &data[size..];
                offset += size as u64;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
struct CacheView {
    address: *mut libc::c_void,
    length: usize,
}

#[cfg(target_os = "linux")]
impl CacheView {
    const PAGES: usize = 256;

    fn new(file: &File, offset: libc::off_t, length: usize) -> io::Result<Self> {
        use std::os::fd::AsRawFd;

        // SAFETY: The kernel chooses a fresh range. PROT_NONE and no exposed
        // references allow the file to be truncated while residency is queried.
        let address = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                length,
                libc::PROT_NONE,
                libc::MAP_SHARED,
                file.as_raw_fd(),
                offset,
            )
        };
        if address == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { address, length })
    }

    fn is_loaded(&self) -> io::Result<bool> {
        let mut resident = [0; Self::PAGES];
        let pages = self.length.div_ceil(rustix::param::page_size());
        let flags = resident
            .get_mut(..pages)
            .ok_or(io::ErrorKind::InvalidInput)?;
        // SAFETY: The mapping is live and page-aligned. The checked slice
        // contains one writable byte for each page, including a partial page.
        if unsafe { libc::mincore(self.address, self.length, flags.as_mut_ptr()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(flags.iter().all(|byte| byte & 1 != 0))
    }
}

#[cfg(target_os = "linux")]
impl Drop for CacheView {
    fn drop(&mut self) {
        // SAFETY: This owner releases its original mmap range exactly once.
        unsafe { libc::munmap(self.address, self.length) };
    }
}

#[cfg(target_os = "linux")]
fn cache_is_loaded(file: &File, offset: u64, length: usize) -> io::Result<bool> {
    let page_size = rustix::param::page_size();
    if page_size == 0 {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let leading = (offset % page_size as u64) as usize;
    let start = offset - leading as u64;
    let length = length
        .checked_add(leading)
        .ok_or(io::ErrorKind::InvalidInput)?;
    let chunk_size = page_size
        .checked_mul(CacheView::PAGES)
        .ok_or(io::ErrorKind::InvalidInput)?;
    for consumed in (0..length).step_by(chunk_size) {
        let size = chunk_size.min(length - consumed);
        let at = start
            .checked_add(consumed as u64)
            .ok_or(io::ErrorKind::InvalidInput)?;
        let offset = libc::off_t::try_from(at).map_err(io::Error::other)?;
        if !CacheView::new(file, offset, size)?.is_loaded()? {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(not(target_os = "linux"))]
fn cache_is_loaded(_: &File, _: u64, _: usize) -> io::Result<bool> {
    // With no page-cache query, the hint conservatively reports a miss.
    Ok(false)
}

#[cfg(target_os = "linux")]
fn discard_cached(file: &File, offset: u64, length: u64) -> io::Result<()> {
    use rustix::fs::{Advice, fadvise};

    let Some(length) = std::num::NonZeroU64::new(length) else {
        return Ok(());
    };
    libc::off_t::try_from(offset).map_err(io::Error::other)?;
    libc::off_t::try_from(length.get()).map_err(io::Error::other)?;
    fadvise(file, offset, Some(length), Advice::DontNeed)?;
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn discard_cached(_: &File, _: u64, _: u64) -> io::Result<()> {
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn cache_queries_check_range_and_release_views_on_failure() {
    let file = tempfile::tempfile().unwrap();
    let page = rustix::param::page_size();
    let length = page * CacheView::PAGES + 1;
    file.set_len(length as u64).unwrap();
    let view = CacheView::new(&file, 0, length).unwrap();
    assert_eq!(
        view.is_loaded().unwrap_err().kind(),
        io::ErrorKind::InvalidInput
    );
    drop(view);
    assert!(CacheView::new(&file, 0, 0).is_err());
    assert!(cache_is_loaded(&file, 1, usize::MAX).is_err());
    assert!(cache_is_loaded(&file, 1, length - 1).is_ok());
    assert!(discard_cached(&file, u64::MAX, 1).is_err());
    assert!(discard_cached(&file, 0, u64::MAX).is_err());
    assert!(discard_cached(&file, 0, 0).is_ok());
}
