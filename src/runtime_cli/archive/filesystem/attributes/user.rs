//! The Linux user namespace on descriptors opened beneath a guest preopen.
use super::*;
use crate::runtime_cli::{
    archive::http::char_array,
    http_io::{GuestBytes, bytes_array},
};
use std::sync::Mutex;
use wasmtime::{ExternRef, Rooted};

fn target<T>(
    caller: &mut Caller<'_, T>,
    runtime: fn(&mut T) -> &mut Runtime,
    path: GuestArray,
    query: GuestArray,
) -> Result<Option<(Location, String)>> {
    let path = units(caller, &path)?;
    let query = String::from_utf16_lossy(&units(caller, &query)?);
    let Some(name) = query.strip_prefix("user:") else {
        return Ok(None);
    };
    let state = runtime(caller.data_mut());
    let absolute = String::from_utf16_lossy(&absolute(&path, cwd(state)));
    Ok(Location::absolute(state, &absolute).map(|loc| (loc, name.to_owned())))
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::FileUserOpen.name(),
        move |mut caller: Caller<'_, T>, path: GuestArray, query: GuestArray, follow: i32| {
            let Some((location, names)) = target(&mut caller, runtime, path, query)? else {
                return Ok((None, path_io::DENIED));
            };
            match native::open(location, &names, follow != 0) {
                Ok(iter) => Ok((
                    Some(ExternRef::new(&mut caller, Mutex::new(Some(iter)))?),
                    path_io::OK,
                )),
                Err(status) => Ok((None, status)),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::FileUserNext.name(),
        |mut caller: Caller<'_, T>,
         handle: Rooted<ExternRef>,
         chars: GuestArray,
         bytes: Option<GuestArray>| {
            let next = {
                let iter = handle
                    .data(&caller)?
                    .and_then(|d| d.downcast_ref::<Mutex<Option<native::Iter>>>())
                    .ok_or_else(|| wasmtime::format_err!("invalid attribute cursor"))?;
                let mut iter = iter.lock().unwrap_or_else(|e| e.into_inner());
                let next = iter.as_mut().and_then(|iter| iter.next(bytes.is_some()));
                // Close the descriptor on completion or failure without waiting for GC.
                if !matches!(next, Some(Ok(_))) {
                    iter.take();
                }
                next
            };
            match next {
                None => Ok((None, None, path_io::OK)),
                Some(Err(status)) => Ok((None, None, status)),
                Some(Ok((name, value))) => Ok((
                    Some(char_array(&mut caller, &chars, name.encode_utf16())?),
                    bytes
                        .as_ref()
                        .map(|array| bytes_array(&mut caller, array, &value))
                        .transpose()?,
                    path_io::OK,
                )),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::FileUserWrite.name(),
        move |mut caller: Caller<'_, T>,
              path: GuestArray,
              query: GuestArray,
              follow: i32,
              value: GuestArray| {
            let Some((location, name)) = target(&mut caller, runtime, path, query)? else {
                return Ok(path_io::DENIED);
            };
            let length = value.len(&caller)? as usize;
            if length > abi::XATTR_MAX {
                return Ok(path_io::FAILED);
            }
            let source = GuestBytes::new(&caller, &value, 0, length as i32)?;
            let mut data = vec![0; length];
            source.copy_to(&mut caller, 0, &mut data)?;
            Ok(native::write(location, &name, follow != 0, &data)
                .err()
                .unwrap_or(path_io::OK))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::FileUserValue.name(),
        move |mut caller: Caller<'_, T>,
              path: GuestArray,
              query: GuestArray,
              follow: i32,
              op: i32,
              template: GuestArray| {
            let Some((location, name)) = target(&mut caller, runtime, path, query)? else {
                return Ok((None, 0, path_io::DENIED));
            };
            match native::value(location, &name, follow != 0, op) {
                Ok((data, length)) => Ok((
                    data.map(|data| bytes_array(&mut caller, &template, &data))
                        .transpose()?,
                    length,
                    path_io::OK,
                )),
                Err(abi::USER_NO_DATA_LENGTH) => {
                    Ok((None, abi::USER_NO_DATA_LENGTH, path_io::FAILED))
                }
                Err(status) => Ok((None, 0, status)),
            }
        },
    )?;
    Ok(())
}

#[cfg(target_os = "linux")]
mod native {
    use super::{Location, abi, path_io, platform};
    use rustix::fs::{
        OFlags, XattrFlags, fgetxattr, fgetxattr_query, flistxattr, fremovexattr, fsetxattr,
    };
    use std::os::fd::OwnedFd;

    pub(super) struct Iter {
        fd: OwnedFd,
        names: std::vec::IntoIter<String>,
    }
    impl Iter {
        pub(super) fn next(&mut self, values: bool) -> Option<Result<(String, Vec<u8>), i32>> {
            let name = self.names.next()?;
            if !values {
                return Some(Ok((name, Vec::new())));
            }
            Some(
                read(&self.fd, &name)
                    .map_err(platform::status)
                    .map(|value| (name, value)),
            )
        }
    }

    fn value_error(error: rustix::io::Errno) -> i32 {
        if error == rustix::io::Errno::NODATA {
            abi::USER_NO_DATA_LENGTH
        } else {
            platform::status(error)
        }
    }

    fn read(fd: &OwnedFd, name: &str) -> rustix::io::Result<Vec<u8>> {
        let mut value = vec![0; abi::XATTR_MAX];
        let len = fgetxattr(fd, format!("user.{name}"), &mut value[..])?;
        value.truncate(len);
        Ok(value)
    }

    pub(super) fn value(
        location: Location,
        name: &str,
        follow: bool,
        op: i32,
    ) -> Result<(Option<Vec<u8>>, i32), i32> {
        if op == abi::USER_DELETE && location.dir.perms.write_not_permitted() {
            return Err(path_io::DENIED);
        }
        let fd = platform::open(location, ACCESS, follow)?;
        match op {
            abi::USER_READ => {
                let data = read(&fd, name).map_err(value_error)?;
                let size = data.len() as i32;
                Ok((Some(data), size))
            }
            abi::USER_SIZE => fgetxattr_query(fd, format!("user.{name}"))
                .map(|size| (None, size as i32))
                .map_err(value_error),
            abi::USER_DELETE => fremovexattr(fd, format!("user.{name}"))
                .map(|_| (None, 0))
                .map_err(value_error),
            _ => Err(path_io::FAILED),
        }
    }
    const ACCESS: OFlags = OFlags::RDONLY.union(OFlags::NONBLOCK);
    pub(super) fn open(location: Location, fields: &str, follow: bool) -> Result<Iter, i32> {
        let fd = platform::open(location, ACCESS, follow)?;
        let mut names = Vec::new();
        for field in fields.trim_end_matches(',').split_terminator(',') {
            if field == "*" {
                names.clear();
                let mut raw = vec![0; abi::XATTR_MAX];
                let len = flistxattr(&fd, &mut raw[..]).map_err(platform::status)?;
                for part in raw[..len].split(|&b| b == 0) {
                    if let Some(name) = part.strip_prefix(b"user.") {
                        names.push(String::from_utf8_lossy(name).into_owned());
                    }
                }
                break;
            }
            names.push(field.to_owned());
        }
        Ok(Iter {
            fd,
            names: names.into_iter(),
        })
    }
    pub(super) fn write(
        location: Location,
        name: &str,
        follow: bool,
        value: &[u8],
    ) -> Result<(), i32> {
        if location.dir.perms.write_not_permitted() {
            return Err(path_io::DENIED);
        }
        let fd = platform::open(location, ACCESS, follow)?;
        fsetxattr(&fd, format!("user.{name}"), value, XattrFlags::empty()).map_err(platform::status)
    }
}

#[cfg(not(target_os = "linux"))]
mod native {
    use super::{Location, path_io};
    pub(super) struct Iter;
    impl Iter {
        pub(super) fn next(&mut self, _: bool) -> Option<Result<(String, Vec<u8>), i32>> {
            None
        }
    }
    pub(super) fn value(
        _: Location,
        _: &str,
        _: bool,
        _: i32,
    ) -> Result<(Option<Vec<u8>>, i32), i32> {
        Err(path_io::UNSUPPORTED_OPERATION)
    }
    pub(super) fn open(_: Location, _: &str, _: bool) -> Result<Iter, i32> {
        Err(path_io::UNSUPPORTED_OPERATION)
    }
    pub(super) fn write(_: Location, _: &str, _: bool, _: &[u8]) -> Result<(), i32> {
        Err(path_io::UNSUPPORTED_OPERATION)
    }
}
