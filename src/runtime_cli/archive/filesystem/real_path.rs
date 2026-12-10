//! Resolve Java paths within the guest's preopened filesystem namespace.

use javawc::wasm::archive_runtime::{
    MODULE,
    filesystem::{path_io, real_path},
};

use super::{
    Caller, GuestArray, Import, Linker, Result, Runtime, absolute, char_array, cwd,
    path::collapse_dots, units,
};

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::PathReal.name(),
        move |mut caller: Caller<'_, T>, chars: GuestArray, follow: i32, release: i32| {
            let path = units(&mut caller, &chars)?;
            let runtime = runtime(caller.data_mut());
            if follow == real_path::FILE_CANONICAL {
                let value = if path.contains(&0) {
                    Err("Invalid file path".to_owned())
                } else {
                    let absolute = absolute(&path, cwd(runtime));
                    String::from_utf16(&absolute)
                        .map_err(|_| "Invalid file path".to_owned())
                        .and_then(|path| platform::canonical(runtime, &path))
                };
                let (status, value) = match value {
                    Ok(path) => (path_io::OK, path),
                    Err(message) => (path_io::FAILED, message),
                };
                return Ok((
                    status,
                    char_array(&mut caller, &chars, value.encode_utf16())?,
                ));
            }
            let Some(absolute) = String::from_utf16(&absolute(&path, cwd(runtime))).ok() else {
                return Ok((path_io::DENIED, chars));
            };
            let (status, result) = match platform::resolve(runtime, &absolute, follow != 0, release)
            {
                Ok(path) => (path_io::OK, Some(path)),
                Err((status, at)) => (status, at),
            };
            let result = match result {
                Some(path) => char_array(&mut caller, &chars, path.encode_utf16())?,
                None => chars,
            };
            Ok((status, result))
        },
    )?;
    Ok(())
}

fn lexical_absolute(path: &str) -> String {
    let units = path.encode_utf16().collect::<Vec<_>>();
    String::from_utf16(&collapse_dots(&units)).expect("path remains valid UTF-16")
}

pub(super) fn canonical(runtime: &Runtime, absolute: &str) -> Result<String, String> {
    platform::canonical(runtime, absolute)
}

#[cfg(target_os = "linux")]
mod platform {
    use std::{
        ffi::OsStr,
        os::{fd::AsRawFd, unix::ffi::OsStrExt},
    };

    use rustix::{
        fs::{FileType, fstat},
        io::Errno,
    };

    use super::{Runtime, lexical_absolute, path_io};
    use crate::runtime_cli::unix_filesystem::open::{PATH_MAX, pin_path, resolve_mount_entry};

    pub(super) fn resolve(
        runtime: &Runtime,
        absolute: &str,
        follow: bool,
        release: i32,
    ) -> Result<String, (i32, Option<String>)> {
        if follow {
            following(runtime, absolute).map_err(|error| (status(error, release), None))
        } else {
            without_following(runtime, absolute, release)
        }
    }

    fn following(runtime: &Runtime, absolute: &str) -> Result<String, Errno> {
        let (mount, dir, target) = resolve_mount_entry(&runtime.mounts, absolute.as_bytes())
            .map_err(Errno::from_raw_os_error)?;
        let handle = pin_path(&dir.dir, target, true)?;
        let base = descriptor_path(&dir.dir)?;
        let path = descriptor_path(&handle)?;
        let suffix = path.strip_prefix(&base).map_err(|_| Errno::ACCESS)?;
        // Construct the result from the configured guest prefix.
        let mut guest = std::path::Path::new("/").join(OsStr::from_bytes(mount));
        if !suffix.as_os_str().is_empty() {
            guest.push(suffix);
        }
        Ok(guest.to_string_lossy().into_owned())
    }

    pub(super) fn canonical(runtime: &Runtime, absolute: &str) -> Result<String, String> {
        if absolute.len() >= PATH_MAX {
            return Err(message(Errno::NAMETOOLONG));
        }
        if resolve_mount_entry(&runtime.mounts, absolute.as_bytes()).is_err() {
            return Ok(lexical_absolute(absolute));
        }
        match following(runtime, absolute) {
            Ok(path) => return Ok(path),
            Err(Errno::XDEV) if !has_parent_step(absolute) => {
                return Err(message(Errno::ACCESS));
            }
            Err(_) => {}
        }

        // Unix File canonicalization permits a nonexistent final component.
        // Resolve the longest existing parent before collapsing the remaining suffix.
        let mut end = absolute.len();
        while let Some(slash) = absolute[..end].rfind('/') {
            end = slash;
            let prefix = &absolute[..end.max(1)];
            if resolve_mount_entry(&runtime.mounts, prefix.as_bytes()).is_err() {
                break;
            }
            match following(runtime, prefix) {
                Ok(mut path) => {
                    path.push_str(&absolute[end..]);
                    return Ok(lexical_absolute(&path));
                }
                Err(Errno::NOENT | Errno::NOTDIR) => {}
                Err(Errno::XDEV) if has_parent_step(prefix) => {}
                Err(Errno::XDEV) => return Err(message(Errno::ACCESS)),
                Err(error) => return Err(message(error)),
            }
        }
        Ok(lexical_absolute(absolute))
    }

    fn has_parent_step(path: &str) -> bool {
        path.split('/').any(|component| component == "..")
    }

    fn message(error: Errno) -> String {
        let message = std::io::Error::from_raw_os_error(error.raw_os_error()).to_string();
        message
            .split_once(" (os error ")
            .map_or(message.as_str(), |(description, _)| description)
            .to_owned()
    }

    fn without_following(
        runtime: &Runtime,
        absolute: &str,
        release: i32,
    ) -> Result<String, (i32, Option<String>)> {
        let mut result = String::from("/");
        let mut previous_dotdot = false;
        for element in absolute
            .split('/')
            .filter(|part| !matches!(*part, "" | "."))
        {
            if element == ".." {
                let kind = file_type(runtime, &result)
                    .map_err(|error| (status(error, release), Some(result.clone())))?;
                if kind != FileType::Symlink && !(release >= 25 && previous_dotdot) {
                    result.truncate(result.rfind('/').unwrap_or(0).max(1));
                    previous_dotdot = false;
                    continue;
                }
            }
            if result.len() > 1 {
                result.push('/');
            }
            result.push_str(element);
            previous_dotdot = element == "..";
        }
        match file_type(runtime, &result) {
            Ok(_) => Ok(result),
            Err(error) => Err((status(error, release), Some(result))),
        }
    }

    fn file_type(runtime: &Runtime, path: &str) -> Result<FileType, Errno> {
        let (_, dir, target) = resolve_mount_entry(&runtime.mounts, path.as_bytes())
            .map_err(Errno::from_raw_os_error)?;
        let handle = pin_path(&dir.dir, target, false)?;
        Ok(FileType::from_raw_mode(fstat(&handle)?.st_mode))
    }

    fn descriptor_path(fd: &impl AsRawFd) -> Result<std::path::PathBuf, Errno> {
        std::fs::read_link(format!("/proc/self/fd/{}", fd.as_raw_fd()))
            .map_err(|error| Errno::from_raw_os_error(error.raw_os_error().unwrap_or(libc::EIO)))
    }

    fn status(error: Errno, release: i32) -> i32 {
        match error {
            Errno::NOENT => path_io::MISSING,
            Errno::ACCESS | Errno::PERM | Errno::XDEV => path_io::DENIED,
            Errno::NOTDIR => path_io::NOT_DIRECTORY_COMPONENT,
            Errno::LOOP if release == 8 => path_io::SYMLINK_LOOP,
            Errno::LOOP => path_io::UNSAFE_LINK,
            Errno::NAMETOOLONG => path_io::NAME_TOO_LONG,
            _ => path_io::FAILED,
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod platform {
    use super::{Runtime, lexical_absolute, path_io};
    use crate::runtime_cli::unix_filesystem::open::resolve_mount_entry;

    pub(super) fn resolve(
        _: &Runtime,
        _: &str,
        _: bool,
        _: i32,
    ) -> Result<String, (i32, Option<String>)> {
        Err((path_io::UNSUPPORTED_OPERATION, None))
    }

    pub(super) fn canonical(runtime: &Runtime, absolute: &str) -> Result<String, String> {
        if resolve_mount_entry(&runtime.mounts, absolute.as_bytes()).is_err() {
            Ok(lexical_absolute(absolute))
        } else {
            Err("Operation not supported".to_owned())
        }
    }
}
