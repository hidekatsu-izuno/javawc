//! Attribute updates belong to the mount until it is closed.
use super::*;
use zip::write::FullFileOptions;

#[derive(Default, Clone)]
pub(super) struct Update {
    pub(super) mode: Option<u32>,
    times: Option<[i64; 3]>,
    dos: Option<u32>,
}

fn ticks(ms: i64) -> u64 {
    ms.saturating_add(11_644_473_600_000).saturating_mul(10_000) as u64
}

impl Update {
    pub(super) fn options(
        &self,
        mut options: SimpleFileOptions,
        directory: bool,
    ) -> Result<FullFileOptions<'static, 'static>> {
        if let Some(mode) = self.mode {
            // Existing raw attributes override unix_permissions in the ZIP writer.
            let kind = if directory { 0o040000 } else { 0o100000 };
            options = options
                .system(zip::System::Unix)
                .external_attributes((kind | mode) << 16);
        }
        if let Some(dos) = self.dos {
            options = options
                .last_modified_time(DateTime::try_from_msdos((dos >> 16) as u16, dos as u16)?);
        }
        let mut options = options.into_full_options();
        if let Some(times) = self.times {
            let [m, a, c] = times.map(|ms| ticks(ms / 1000 * 1000));
            options = options.with_ntfs_times(m, a, c)?;
        }
        Ok(options)
    }
}

impl Changes {
    pub(in super::super) fn mode(&self, name: &str) -> Option<i32> {
        self.attributes.get(name)?.mode.map(|m| m as i32)
    }

    pub(in super::super) fn apply(&self, data: &mut Metadata) {
        if let Some(update) = self.attributes.get(&data.name)
            && let Some(times) = update.times
        {
            let extra = data.extra.get_or_insert_with(Vec::new);
            extra.extend_from_slice(&[10, 0, 32, 0, 0, 0, 0, 0, 1, 0, 24, 0]);
            for time in times {
                extra.extend_from_slice(&ticks(time).to_le_bytes());
            }
        }
    }
}

pub(super) fn write<R: Read>(
    out: &mut ZipWriter<&mut File>,
    mut source: zip::read::ZipFile<'_, R>,
    update: Option<&Update>,
) -> Result<()> {
    let Some(update) = update else {
        out.raw_copy_file(source)?;
        return Ok(());
    };
    if update.times.is_none() && source.system() == zip::System::Unix {
        let time = source.last_modified().unwrap_or_default();
        out.raw_copy_file_touch(source, time, update.mode)?;
        return Ok(());
    }
    let options = update.options(source.options(), source.is_dir())?;
    let raw = source.name_raw().to_owned();
    let legacy = source.flags().as_u16() & (1 << 11) == 0;
    encoded::write(out, &raw, legacy, options, &mut source)?;
    Ok(())
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ZipFsSet.name(),
        move |mut caller: Caller<'_, T>,
              handle: Handle,
              path: GuestArray,
              mask: i32,
              m: i64,
              a: i64,
              c: i64,
              mode: i32| {
            let Ok(raw) = String::from_utf16(&units(&mut caller, &path)?) else {
                return Ok(abi::FS_IO);
            };
            let zone = date_format::default_zone(runtime(caller.data_mut())).zone;
            let zip = archive(&caller, &handle)?;
            let mut guard = zip.entries.lock_unpoisoned();
            let dir = guard.as_mut().context("closed ZipFS")?;
            if !writable(zip, dir) {
                return Ok(abi::FS_READ_ONLY);
            }
            let Ok(changes) = Changes::ensure(dir, zip.encoding) else {
                return Ok(abi::FS_IO);
            };
            let lookup = changes.lookup(raw.trim_start_matches('/'), true);
            if lookup < 0 {
                return Ok(abi::FS_MISSING);
            }
            let index = lookup as usize;
            let mut metadata = match changes.item(index)? {
                Item::Original(i) => zip.physical_metadata(dir, i)?,
                Item::Written(file) => file.metadata(0)?,
                Item::Directory(dos) => changes.directory(index, dos)?,
            };
            let changes = dir.edits.as_mut().context("missing ZipFS edits")?;
            changes.apply(&mut metadata);
            let record = changes.attributes.entry(metadata.name).or_default();
            if mode >= 0 {
                record.mode = Some(mode as u32 & 0o777);
            }
            if mask != 0 {
                let mut times =
                    zip_input::extra_times(metadata.extra.as_deref().unwrap_or_default(), false)
                        .map(|v| v.map(|us| us / 1000));
                let default =
                    times[0].unwrap_or_else(|| zip_input::dos_time(metadata.dos, &zone, false));
                for (i, value) in [m, a, c].into_iter().enumerate() {
                    if mask & (1 << i) != 0 {
                        times[i] = Some(value);
                    }
                }
                let times = times.map(|t| t.unwrap_or(default));
                record.dos = Some(zip_output::dos_time(times[0], &zone));
                record.times = Some(times);
            }
            changes.dirty = true;
            Ok(0)
        },
    )?;
    Ok(())
}
