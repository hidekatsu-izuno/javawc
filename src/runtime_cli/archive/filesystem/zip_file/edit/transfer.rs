//! Stage a complete member before changing either mount's index.
use super::*;
use std::io::Cursor;

fn renamed(
    entries: &mut Directory,
    index: usize,
    name: &str,
    encoding: Encoding,
    method: CompressionMethod,
    preserve: bool,
    dos: u32,
) -> Result<Arc<Archive>> {
    let mut source = entries.by_index(index)?;
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    let raw = encoded::name(encoding, name)?;
    if preserve && source.compression() == method && raw.as_ref() == name.as_bytes() {
        out.raw_copy_file_rename(source, name)?;
    } else {
        let mut options = source.options().compression_method(method);
        if !preserve {
            options = options
                .last_modified_time(DateTime::try_from_msdos((dos >> 16) as u16, dos as u16)?);
        }
        out.start_file_with_options(options.name(&raw))?;
        io::copy(&mut source, &mut out)?;
    }
    output::staged(out.finish()?.into_inner(), encoding, &raw)
}

fn transfer(
    source: &Archive,
    from: &str,
    target: &Archive,
    to: &str,
    flags: i32,
    dos: u32,
) -> std::result::Result<(i32, i32), i32> {
    let same = std::ptr::eq(source, target);
    let moving = flags & abi::FS_MOVE != 0;
    let preserve = flags & abi::FS_COPY_ATTRIBUTES != 0;
    let method = if flags & abi::FS_STORED != 0 {
        CompressionMethod::Stored
    } else {
        CompressionMethod::Deflated
    };
    let from = from.trim_start_matches('/');
    let to = to.trim_start_matches('/');
    let (item, count) = {
        let mut guard = source.entries.lock_unpoisoned();
        let dir = guard.as_mut().ok_or(abi::FS_IO)?;
        if (moving || same) && !writable(source, dir) {
            return Err(abi::FS_READ_ONLY);
        }
        if dir.view.is_some() {
            return Err(abi::FS_READ_ONLY);
        }
        let changes = Changes::ensure(dir, source.encoding)?;
        let count = changes.items.len() as i32;
        if same && from == to {
            return Ok((count, count));
        }
        let prefix = format!("{from}/");
        let item = match changes.items.get(from).cloned() {
            Some(Item::Original(index)) => Some(
                renamed(dir, index, to, target.encoding, method, preserve, dos)
                    .map_err(|_| abi::FS_IO)?,
            ),
            Some(Item::Written(file)) => {
                let mut guard = file.entries.lock_unpoisoned();
                Some(
                    renamed(
                        guard.as_mut().ok_or(abi::FS_IO)?,
                        0,
                        to,
                        target.encoding,
                        method,
                        preserve,
                        dos,
                    )
                    .map_err(|_| abi::FS_IO)?,
                )
            }
            _ if from.is_empty()
                || changes.items.contains_key(&prefix)
                || changes.has_children(&prefix) =>
            {
                None
            }
            _ => return Err(abi::FS_MISSING),
        };
        (item, count)
    };
    let dest_count = {
        let mut guard = target.entries.lock_unpoisoned();
        let dir = guard.as_mut().ok_or(abi::FS_IO)?;
        if !writable(target, dir) {
            return Err(abi::FS_READ_ONLY);
        }
        let dest = Changes::ensure(dir, target.encoding)?;
        if let Some(file) = item {
            let prefix = format!("{to}/");
            if to.is_empty()
                || dest.items.contains_key(&prefix)
                || dest.has_children(&prefix)
                || (flags & abi::FS_COPY_REPLACE == 0 && dest.items.contains_key(to))
            {
                return Err(abi::FS_EXISTS);
            }
            if let Some((parent, _)) = to.rsplit_once('/') {
                let prefix = format!("{parent}/");
                if !dest.items.contains_key(&prefix) && !dest.has_children(&prefix) {
                    return Err(abi::FS_MISSING);
                }
            }
            dest.items.insert(to.to_owned(), Item::Written(file));
            if same && moving {
                dest.items.shift_remove(from);
            }
            dest.dirty = true;
        } else {
            let result = dest.change(to, abi::FS_MKDIR, dos);
            if result < 0 {
                return Err(result);
            }
        }
        dest.items.len() as i32
    };
    if same {
        return Ok((dest_count, dest_count));
    }
    if moving {
        let mut guard = source.entries.lock_unpoisoned();
        let changes = guard
            .as_mut()
            .and_then(|dir| dir.edits.as_mut())
            .ok_or(abi::FS_IO)?;
        let result = changes.change(from, abi::FS_DELETE, dos);
        if result < 0 {
            return Ok((result, dest_count));
        }
        return Ok((result, dest_count));
    }
    Ok((count, dest_count))
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ZipFsCopy.name(),
        move |mut caller: Caller<'_, T>,
              source: Handle,
              from: GuestArray,
              target: Handle,
              to: GuestArray,
              flags: i32| {
            let from = String::from_utf16(&units(&mut caller, &from)?);
            let to = String::from_utf16(&units(&mut caller, &to)?);
            let (Ok(from), Ok(to)) = (from, to) else {
                return Ok((abi::FS_IO, abi::FS_IO));
            };
            let zone = date_format::default_zone(runtime(caller.data_mut())).zone;
            let dos = zip_output::dos_time(jiff::Timestamp::now().as_millisecond(), &zone);
            Ok(transfer(
                archive(&caller, &source)?,
                &from,
                archive(&caller, &target)?,
                &to,
                flags,
                dos,
            )
            .unwrap_or_else(|e| (e, e)))
        },
    )?;
    Ok(())
}
