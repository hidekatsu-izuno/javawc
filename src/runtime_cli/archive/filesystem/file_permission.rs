//! FilePermission path normalization and pathname containment in the guest namespace.

use javawc::wasm::archive_runtime::{Import, MODULE, filesystem::file_permission::*};

use super::{
    Caller, GuestArray, Linker, Result, Runtime, absolute, char_array, cwd, normalize, units,
};
use super::{path::collapse_dots, real_path};
use crate::runtime_cli::archive::property_permission::action_mask;

const SLASH: u16 = b'/' as u16;
const STAR: u16 = b'*' as u16;
const DASH: u16 = b'-' as u16;
const PARENT: &[u16] = &[b'.' as u16; 2];
const TOKENS: &[(&[u8], i32)] = &[
    (b"read", READ),
    (b"write", WRITE),
    (b"execute", EXECUTE),
    (b"delete", DELETE),
    (b"readlink", READ_LINK),
];

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::FilePermissionActions.name(),
        |mut caller: Caller<'_, T>, value: GuestArray, release: i32| {
            Ok(action_mask(
                &units(&mut caller, &value)?,
                TOKENS,
                release <= 11,
            ))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::FilePermissionPath.name(),
        move |mut caller: Caller<'_, T>, value: GuestArray, canonical: i32| {
            let name = units(&mut caller, &value)?;
            let (path, flags) = inspect(runtime(caller.data_mut()), &name, canonical != 0);
            let hash = String::from_utf16_lossy(&path)
                .bytes()
                .fold(0_i32, |hash, byte| {
                    hash.wrapping_mul(31).wrapping_add(i32::from(byte))
                });
            Ok((flags, hash, char_array(&mut caller, &value, path)?))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::FilePermissionContains.name(),
        |mut caller: Caller<'_, T>,
         grant: GuestArray,
         grant_flags: i32,
         query: GuestArray,
         query_flags: i32| {
            let grant = units(&mut caller, &grant)?;
            let query = units(&mut caller, &query)?;
            Ok(i32::from(contains(
                &grant,
                grant_flags,
                &query,
                query_flags,
            )))
        },
    )?;
    Ok(())
}

fn inspect(runtime: &Runtime, name: &[u16], canonical: bool) -> (Vec<u16>, i32) {
    let mode = if canonical { CANONICAL } else { 0 };
    if name.iter().copied().eq("<<ALL FILES>>".encode_utf16()) {
        let flags = if canonical {
            mode | ALL_FILES | DIRECTORY | RECURSIVE
        } else {
            ALL_FILES
        };
        return (Vec::new(), flags);
    }
    if name.contains(&0) || String::from_utf16(name).is_err() {
        return ("-u-s-e-l-e-s-s-".encode_utf16().collect(), mode | INVALID);
    }
    let mut candidate = name.to_vec();
    let star = candidate.last() == Some(&STAR);
    if star {
        *candidate.last_mut().unwrap() = DASH;
    }
    let candidate = normalize(&candidate);
    if canonical {
        let full = String::from_utf16_lossy(&absolute(&candidate, cwd(runtime)));
        let mut path = match real_path::canonical(runtime, &full) {
            Ok(value) => {
                let mut units: Vec<_> = value.encode_utf16().collect();
                if star && let Some(last) = units.last_mut() {
                    *last = STAR;
                }
                units
            }
            Err(_) => name.to_vec(),
        };
        let mut flags = mode;
        if path.ends_with(&[SLASH, STAR]) || path.ends_with(&[SLASH, DASH]) {
            flags |= DIRECTORY;
            if path.pop() == Some(DASH) {
                flags |= RECURSIVE;
            }
        }
        return (path, flags);
    }
    let mut path = collapse_dots(&candidate);
    if path == [DASH] || path.ends_with(&[SLASH, DASH]) {
        path.pop();
        if path.len() > 1 && path.last() == Some(&SLASH) {
            path.pop();
        }
        let flags = if star {
            DIRECTORY
        } else {
            DIRECTORY | RECURSIVE
        };
        (path, flags)
    } else {
        (path, 0)
    }
}

fn contains(grant: &[u16], grant_flags: i32, query: &[u16], query_flags: i32) -> bool {
    if grant_flags & ALL_FILES != 0 {
        return true;
    }
    if grant_flags & INVALID != 0 || query_flags & (ALL_FILES | INVALID) != 0 {
        return false;
    }
    let directory = grant_flags & DIRECTORY != 0;
    let recursive = grant_flags & RECURSIVE != 0;
    let query_directory = query_flags & DIRECTORY != 0;
    let query_recursive = query_flags & RECURSIVE != 0;
    if !directory {
        return !query_directory && grant == query;
    }
    if query_recursive && !recursive {
        return false;
    }
    if grant_flags & CANONICAL != 0 {
        if recursive {
            return query.starts_with(grant) && (query_directory || query.len() > grant.len());
        }
        return if query_directory {
            grant == query
        } else {
            query.iter().rposition(|unit| *unit == SLASH) == grant.len().checked_sub(1)
                && query.starts_with(grant)
        };
    }
    if query_directory && grant == query {
        return true;
    }
    match descendant_depth(grant, query) {
        Some(depth) if recursive => depth > 0,
        Some(1) => !query_directory,
        _ => false,
    }
}

fn descendant_depth(parent: &[u16], child: &[u16]) -> Option<usize> {
    if parent.starts_with(&[SLASH]) != child.starts_with(&[SLASH]) {
        return None;
    }
    let mut parent = parent
        .split(|&unit| unit == SLASH)
        .filter(|name| !name.is_empty());
    let mut child = child
        .split(|&unit| unit == SLASH)
        .filter(|name| !name.is_empty());
    loop {
        let left = parent.next();
        let right = child.next();
        if left == right && left.is_some() {
            continue;
        }
        if left.is_some_and(|name| name != PARENT) || right == Some(PARENT) {
            return None;
        }
        return Some(
            usize::from(left.is_some())
                + parent.count()
                + usize::from(right.is_some())
                + child.count(),
        );
    }
}
