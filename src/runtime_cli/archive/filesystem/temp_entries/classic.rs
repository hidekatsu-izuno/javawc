//! Exclusive java.io.File temporary entries over the archive's preopened directories.

use javawc::wasm::archive_runtime::{
    Import, MODULE,
    filesystem::{path_io, temporary as abi},
};
use wasmtime::{Caller, Linker, Result};

use super::super::{SEPARATOR, join, normalize};
use super::{GuestArray, Location, Runtime, char_array, units};

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::FileTemporaryCreate.name(),
        move |mut caller: Caller<'_, T>,
              prefix: GuestArray,
              suffix: GuestArray,
              parent: GuestArray,
              release: i32| {
            let spelling = normalize(&units(&mut caller, &prefix)?);
            let prefix_name = spelling.rsplit(|&unit| unit == SEPARATOR).next().unwrap();
            let suffix = units(&mut caller, &suffix)?;
            let parent = normalize(&units(&mut caller, &parent)?);
            let parent = if parent.is_empty() {
                &[SEPARATOR][..]
            } else {
                &parent[..]
            };
            let state = runtime(caller.data_mut());
            let limit = if release == 8 {
                usize::MAX
            } else {
                name_limit(state, parent, release)
            };
            loop {
                let name = make_name(prefix_name, &suffix, limit, release)?;
                if name.contains(&SEPARATOR) || name.contains(&0) {
                    return Ok((
                        abi::CLASSIC_INVALID_NAME,
                        Some(char_array(&mut caller, &prefix, name)?),
                    ));
                }
                let path = join(parent, &name);
                let Some(location) = Location::resolve(state, &path, release) else {
                    return Ok((path_io::DENIED, None));
                };
                match exclusive(location) {
                    path_io::OK => {
                        return Ok((path_io::OK, Some(char_array(&mut caller, &prefix, path)?)));
                    }
                    path_io::ALREADY_EXISTS => {}
                    status => return Ok((status, None)),
                }
            }
        },
    )?;
    Ok(())
}

fn name_limit(state: &Runtime, parent: &[u16], release: i32) -> usize {
    Location::resolve(state, parent, release)
        .map(|location| {
            crate::runtime_cli::unix_filesystem::query_at(&location.dir, &location.path, 0, 9)
        })
        .and_then(|limit| usize::try_from(limit).ok())
        .filter(|&limit| limit != 0)
        .unwrap_or(255)
}

fn make_name(prefix: &[u16], suffix: &[u16], limit: usize, release: i32) -> Result<Vec<u16>> {
    let value = super::random_number()?;
    let value = if release >= 21 {
        value
    } else {
        let signed = value as i64;
        if signed == i64::MIN {
            0
        } else {
            signed.unsigned_abs()
        }
    };
    let number: Vec<_> = value.to_string().encode_utf16().collect();
    let mut prefix_count = prefix.len();
    let mut suffix_count = suffix.len();
    let mut number_count = number.len();
    let mut overflow = (prefix_count + number_count + suffix_count).saturating_sub(limit);
    if overflow > 0 {
        prefix_count = shorten(prefix_count, overflow, 3);
        overflow = (prefix_count + number_count + suffix_count).saturating_sub(limit);
        if overflow > 0 {
            let keep = if suffix.starts_with(&[u16::from(b'.')]) {
                4
            } else {
                0
            };
            suffix_count = shorten(suffix_count, overflow, keep);
            suffix_count = shorten(suffix_count, overflow, 3);
            overflow = (prefix_count + number_count + suffix_count).saturating_sub(limit);
        }
        if overflow > 0 && overflow <= number_count.saturating_sub(5) {
            number_count = shorten(number_count, overflow, 5);
        }
    }
    let units: Vec<_> = prefix[..prefix_count]
        .iter()
        .chain(&number[..number_count])
        .chain(&suffix[..suffix_count])
        .copied()
        .collect();
    Ok(normalize(&units))
}

fn shorten(count: usize, overflow: usize, minimum: usize) -> usize {
    count.saturating_sub(overflow).max(minimum).min(count)
}

#[cfg(target_os = "linux")]
fn exclusive(location: Location) -> i32 {
    super::create(location, false, 0o666)
}

#[cfg(not(target_os = "linux"))]
fn exclusive(location: Location) -> i32 {
    use javawc::wasm::archive_runtime::filesystem::mutation;
    match location.mutate(None, 0, mutation::CREATE) {
        1 => path_io::OK,
        0 => path_io::ALREADY_EXISTS,
        _ => path_io::FAILED,
    }
}
