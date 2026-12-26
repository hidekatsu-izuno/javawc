//! ZipFS output becomes visible when its channel closes. Seal the entry once,
//! so subsequent reads and final archive assembly reuse the compressed bytes.
use super::spool::Spool;
use super::*;
use crate::runtime_cli::archive::filesystem::channel::{BufferBacking, BufferEndpoint};

struct Output {
    source: SharedFile,
    name: String,
    compression: CompressionMethod,
    data: Spool,
    failed: bool,
    pos: usize,
    mode: Option<u32>,
}

type Writer = Mutex<Option<Output>>;

fn writer<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a Arc<Writer>> {
    crate::runtime_cli::archive::host_ref(caller, handle, "invalid ZipFS writer")
}

impl Output {
    fn open(zip: &Archive, path: String, flags: i32) -> std::result::Result<Self, i32> {
        let append = flags & abi::FS_APPEND != 0;
        if append && flags & abi::FS_TRUNCATE != 0 {
            return Err(abi::FS_BAD_OPTIONS);
        }
        let name = path.trim_start_matches('/');
        let mut guard = zip.entries.lock_unpoisoned();
        let dir = guard.as_mut().ok_or(abi::FS_IO)?;
        if !writable(zip, dir) {
            return Err(abi::FS_READ_ONLY);
        }
        let force = dir.mount_options & abi::MOUNT_TEMP_FILE != 0;
        let edits = Changes::ensure(dir, zip.encoding)?;
        let prefix = format!("{name}/");
        if name.is_empty() || edits.items.contains_key(&prefix) || edits.has_children(&prefix) {
            return Err(abi::FS_EXISTS);
        }
        let mut data = Spool::new(zip.location.as_deref().ok_or(abi::FS_IO)?.clone(), force)
            .map_err(|_| abi::FS_IO)?;
        let mut compression = if flags & abi::FS_STORED != 0 {
            CompressionMethod::Stored
        } else {
            CompressionMethod::Deflated
        };
        let mut mode = initial_mode(flags);
        if let Some(item) = edits.items.get(name).cloned() {
            mode = None;
            if flags & abi::FS_NEW != 0 {
                return Err(abi::FS_EXISTS);
            }
            let mut load = |entries: &mut Directory, index| -> Result<()> {
                let mut file = entries.by_index(index)?;
                compression = file.compression();
                if file.system() == zip::System::Unix {
                    mode = Some((file.external_attributes() >> 16) & 0o777);
                }
                if flags & abi::FS_TRUNCATE == 0 {
                    data.append_from(&mut file)?;
                }
                Ok(())
            };
            match item {
                Item::Original(index) => load(dir, index),
                Item::Written(file) => {
                    let mut staged = file.entries.lock_unpoisoned();
                    load(staged.as_mut().ok_or(abi::FS_IO)?, 0)
                }
                Item::Directory(_) => return Err(abi::FS_EXISTS),
            }
            .map_err(|_| abi::FS_IO)?;
        } else {
            if flags & (abi::FS_NEW | abi::FS_CREATE) == 0 {
                return Err(abi::FS_MISSING);
            }
            if let Some((parent, _)) = name.rsplit_once('/') {
                let prefix = format!("{parent}/");
                if !edits.items.contains_key(&prefix) && !edits.has_children(&prefix) {
                    return Err(abi::FS_MISSING);
                }
            }
        }
        Ok(Self {
            source: zip.file.clone(),
            name: name.to_owned(),
            compression,
            pos: if append { data.len() } else { 0 },
            failed: false,
            mode,
            data,
        })
    }

    fn finish(self, zip: &Archive, dos: u32) -> Result<i32> {
        wasmtime::ensure!(
            Arc::ptr_eq(&self.source, &zip.file),
            "different ZipFS mount"
        );
        let time = DateTime::try_from_msdos((dos >> 16) as u16, dos as u16)?;
        wasmtime::ensure!(!self.failed, "failed ZipFS output");
        let raw = encoded::name(zip.encoding, &self.name)?;
        let options = SimpleFileOptions::default()
            .compression_method(self.compression)
            .last_modified_time(time);
        let entry = self.data.seal(options, &raw, zip.encoding)?;
        let mut guard = zip.entries.lock_unpoisoned();
        let edits = guard
            .as_mut()
            .and_then(|dir| dir.edits.as_mut())
            .context("closed ZipFS")?;
        if let Some(mode) = self.mode {
            edits
                .attributes
                .entry(self.name.clone())
                .or_default()
                .mode
                .get_or_insert(mode);
        }
        edits.items.insert(self.name, Item::Written(entry));
        edits.dirty = true;
        Ok(i32::try_from(edits.items.len())?)
    }
}

pub(super) fn staged(mut bytes: Vec<u8>, encoding: Encoding, raw: &[u8]) -> Result<Arc<Archive>> {
    if encoded::ambiguous(raw, encoding) {
        encoded::clear_efs(&mut bytes)?;
    }
    let len = bytes.len() as u64;
    from_storage(Backing::Bytes(bytes), len, encoding)
}

pub(super) fn from_storage(backing: Backing, len: u64, encoding: Encoding) -> Result<Arc<Archive>> {
    let (mut entry, _) = Archive::from_backing(backing, len, encoding, false)
        .map_err(|_| wasmtime::format_err!("invalid staged entry"))?;
    // User-created .class files are ordinary bytes, never declaration stubs.
    entry.declarations = None;
    Ok(Arc::new(entry))
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ZipFsOutput.name(),
        |mut caller: Caller<'_, T>, handle: Handle, path: GuestArray, flags: i32| {
            let Ok(name) = String::from_utf16(&units(&mut caller, &path)?) else {
                return Ok((None, abi::FS_IO));
            };
            match Output::open(archive(&caller, &handle)?, name, flags) {
                Ok(value) => Ok((
                    Some(ExternRef::new(
                        &mut caller,
                        Arc::new(Mutex::new(Some(value))),
                    )?),
                    0,
                )),
                Err(status) => Ok((None, status)),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZipFsPosition.name(),
        |caller: Caller<'_, T>, handle: Handle, value: i64, operation: i32| {
            let mut guard = writer(&caller, &handle)?.lock_unpoisoned();
            let out = guard.as_mut().context("closed ZipFS writer")?;
            Ok(match operation {
                abi::FS_POSITION => out.pos as i64,
                abi::FS_SIZE => out.data.len() as i64,
                abi::FS_SEEK if (0..i64::from(i32::MAX)).contains(&value) => {
                    out.pos = (value as usize).min(out.data.len());
                    out.pos as i64
                }
                _ => -1,
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZipFsTransfer.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         backing: BufferBacking,
         start: i32,
         length: i32,
         read: i32| {
            let endpoint = BufferEndpoint::new(&mut caller, backing)?;
            let offset = usize::try_from(start)?;
            let length = usize::try_from(length)?;
            // Clone the writer reference before borrowing the guest buffer.
            let cell = writer(&caller, &handle)?.clone();
            let mut guard = cell.lock_unpoisoned();
            let out = guard.as_mut().context("closed ZipFS writer")?;
            if out.failed {
                return Ok(abi::FS_IO);
            }
            let count = if read != 0 {
                if out.pos == out.data.len() {
                    return Ok(-1i32);
                }
                length.min(out.data.len() - out.pos)
            } else {
                length
            };
            if out
                .data
                .transfer(&mut caller, &endpoint, offset, out.pos, count, read != 0)
                .is_err()
            {
                // A partial write must never replace a previously valid member.
                out.failed = read == 0;
                return Ok(abi::FS_IO);
            }
            out.pos += count;
            Ok(count as i32)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ZipFsFinish.name(),
        move |mut caller: Caller<'_, T>, handle: Handle, output: Handle| {
            let zone = date_format::default_zone(runtime(caller.data_mut())).zone;
            let dos = zip_output::dos_time(jiff::Timestamp::now().as_millisecond(), &zone);
            let Some(out) = writer(&caller, &output)?.lock_unpoisoned().take() else {
                return Ok(abi::FS_IO);
            };
            Ok(out
                .finish(archive(&caller, &handle)?, dos)
                .unwrap_or(abi::FS_IO))
        },
    )?;
    Ok(())
}
