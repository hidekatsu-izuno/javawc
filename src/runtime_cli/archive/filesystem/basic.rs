//! BasicFileAttributes snapshots and timestamp changes on preopened paths.

use javawc::wasm::archive_runtime::{
    MODULE,
    filesystem::{basic as abi, file_time::FileTime, path_io},
};
use wasmtime::{ExternRef, Rooted};

use super::{Caller, GuestArray, Import, Linker, Location, Result, Runtime, absolute, cwd, units};

type Handle = Rooted<ExternRef>;

struct Snapshot {
    size: i64,
    device: u64,
    inode: u64,
    uid: u32,
    gid: u32,
    mode: i32,
    dos: i32,
    kind: i32,
    rdev: u64,
    nlink: u64,
    times: [FileTime; 4],
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::FileOwnerGet.name(),
        move |mut caller: Caller<'_, T>, path: GuestArray, follow: i32, release: i32| {
            let text = units(&mut caller, &path)?;
            let state = runtime(caller.data_mut());
            let result = location(state, &text)
                .ok_or(path_io::DENIED)
                .and_then(|location| platform::owner(location, follow != 0));
            match result {
                // Numeric unix:uid queries do not require a password database.
                Ok(uid) if release == 0 => Ok((path, uid as i32, path_io::OK)),
                Ok(uid) => {
                    let name = super::principal::principal_name(state, uid, false, release);
                    Ok((
                        super::char_array(&mut caller, &path, name.encode_utf16())?,
                        uid as i32,
                        path_io::OK,
                    ))
                }
                Err(status) => Ok((path, 0, status)),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::FilePrincipalSet.name(),
        move |mut caller: Caller<'_, T>, path: GuestArray, follow: i32, id: i32, group: i32| {
            let text = units(&mut caller, &path)?;
            let result = location(runtime(caller.data_mut()), &text)
                .ok_or(path_io::DENIED)
                .and_then(|location| {
                    platform::set_principal(location, follow != 0, id, group != 0)
                });
            Ok(result.err().unwrap_or(path_io::OK))
        },
    )?;
    // Older guests only recognize the original error codes.
    for (import, group) in [(Import::FileOwnerSet, false), (Import::FileGroupSet, true)] {
        linker.func_wrap(
            MODULE,
            import.name(),
            move |mut caller: Caller<'_, T>, path: GuestArray, follow: i32, id: i32| {
                let text = units(&mut caller, &path)?;
                let result = location(runtime(caller.data_mut()), &text)
                    .ok_or(path_io::DENIED)
                    .and_then(|location| platform::set_principal(location, follow != 0, id, group));
                Ok(match result {
                    Err(path_io::INVALID_ARGUMENT) => path_io::FAILED,
                    Err(path_io::OPERATION_NOT_PERMITTED) => path_io::DENIED,
                    other => other.err().unwrap_or(path_io::OK),
                })
            },
        )?;
    }
    linker.func_wrap(
        MODULE,
        Import::FileBasicPrincipal.name(),
        move |mut caller: Caller<'_, T>,
              handle: Handle,
              template: GuestArray,
              group: i32,
              release: i32| {
            let snapshot = snapshot(&caller, &handle)?;
            let id = if group != 0 {
                snapshot.gid
            } else {
                snapshot.uid
            };
            let name = super::principal::principal_name(
                runtime(caller.data_mut()),
                id,
                group != 0,
                release,
            );
            Ok((
                super::char_array(&mut caller, &template, name.encode_utf16())?,
                id as i32,
            ))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::FileBasicOpen.name(),
        move |mut caller: Caller<'_, T>, path: GuestArray, flags: i32, release: i32| {
            let path = units(&mut caller, &path)?;
            let Some(location) = location(runtime(caller.data_mut()), &path) else {
                return Ok((None, path_io::DENIED));
            };
            match platform::read(location, flags, release) {
                Ok(snapshot) => Ok((Some(ExternRef::new(&mut caller, snapshot)?), path_io::OK)),
                Err(status) => Ok((None, status)),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::FileBasicNumber.name(),
        |caller: Caller<'_, T>, handle: Handle, property: i32| {
            let snapshot = snapshot(&caller, &handle)?;
            Ok(match property {
                abi::SIZE => snapshot.size,
                abi::MODE => i64::from(snapshot.mode),
                abi::DOS => i64::from(snapshot.dos),
                abi::GID => i64::from(snapshot.gid),
                abi::UID => i64::from(snapshot.uid),
                abi::RDEV => snapshot.rdev as i64,
                abi::NLINK => snapshot.nlink as i64,
                abi::DEVICE => snapshot.device as i64,
                abi::INODE => snapshot.inode as i64,
                abi::KIND => i64::from(snapshot.kind),
                _ => wasmtime::bail!("invalid basic file attribute"),
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::FileBasicTime.name(),
        |caller: Caller<'_, T>, handle: Handle, property: i32| {
            let snapshot = snapshot(&caller, &handle)?;
            let time = snapshot.times[property as usize];
            Ok((time.value, time.unit, time.nanos))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::FileBasicSetTimes.name(),
        move |mut caller: Caller<'_, T>,
              path: GuestArray,
              follow: i32,
              release: i32,
              mask: i32,
              modified: i64,
              accessed: i64| {
            let path = units(&mut caller, &path)?;
            let Some(location) = location(runtime(caller.data_mut()), &path) else {
                return Ok(path_io::DENIED);
            };
            let modified = (mask & abi::CHANGE_MODIFIED != 0).then_some(modified);
            let accessed = (mask & abi::CHANGE_ACCESS != 0).then_some(accessed);
            Ok(
                platform::set_times(location, follow != 0, release, modified, accessed)
                    .err()
                    .unwrap_or(path_io::OK),
            )
        },
    )?;
    Ok(())
}

fn location(runtime: &Runtime, path: &[u16]) -> Option<Location> {
    let absolute = String::from_utf16(&absolute(path, cwd(runtime))).ok()?;
    Location::absolute(runtime, &absolute)
}

fn snapshot<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a Snapshot> {
    handle
        .data(caller)?
        .and_then(|data| data.downcast_ref())
        .ok_or_else(|| wasmtime::format_err!("invalid basic file attributes handle"))
}

#[cfg(target_os = "linux")]
mod platform {
    use javawc::wasm::archive_runtime::instant::NANOS_PER_SECOND;
    use rustix::{
        fs::{AtFlags, FileType, StatxFlags, Timestamps, fstat, statx, utimensat},
        io::Errno,
        time::Timespec,
    };

    use super::{FileTime, Location, Snapshot, abi, path_io};
    use crate::runtime_cli::unix_filesystem::open::pin_path;
    use javawc::wasm::archive_runtime::filesystem::file_time::NANOS;

    pub(super) fn owner(location: Location, follow: bool) -> Result<u32, i32> {
        let fd = pin_path(&location.dir.dir, location.path.as_bytes(), follow).map_err(status)?;
        Ok(fstat(fd).map_err(status)?.st_uid)
    }

    pub(super) fn set_principal(
        location: Location,
        follow: bool,
        id: i32,
        group: bool,
    ) -> Result<(), i32> {
        use rustix::fs::{Gid, Uid, chownat};
        if location.dir.perms.write_not_permitted() {
            return Err(path_io::DENIED);
        }
        let fd = pin_path(&location.dir.dir, location.path.as_bytes(), follow).map_err(status)?;
        // Unix reserves -1 for leaving the existing ID unchanged.
        let owner = (!group && id != -1).then(|| Uid::from_raw(id as u32));
        let group = (group && id != -1).then(|| Gid::from_raw(id as u32));
        chownat(
            fd,
            "",
            owner,
            group,
            AtFlags::EMPTY_PATH | AtFlags::SYMLINK_NOFOLLOW,
        )
        .map_err(|error| match error {
            Errno::INVAL => path_io::INVALID_ARGUMENT,
            Errno::PERM => path_io::OPERATION_NOT_PERMITTED,
            other => status(other),
        })
    }

    pub(super) fn read(location: Location, flags: i32, release: i32) -> Result<Snapshot, i32> {
        let follow = flags & abi::FOLLOW != 0;
        let (fd, dos) = if flags & abi::READ_DOS != 0 {
            super::super::attributes::dos_snapshot(location, follow)?
        } else {
            (
                pin_path(&location.dir.dir, location.path.as_bytes(), follow).map_err(status)?,
                0,
            )
        };
        let stat = fstat(&fd).map_err(status)?;
        let time = |seconds: i64, nanos: i64| {
            let nanos = if release <= 11 {
                (nanos / 1000) * 1000
            } else {
                nanos
            };
            FileTime::from_unix(seconds, nanos)
        };
        let modified = time(stat.st_mtime as i64, stat.st_mtime_nsec as i64);
        let accessed = time(stat.st_atime as i64, stat.st_atime_nsec as i64);
        let created = if release >= 17 {
            statx(&fd, "", AtFlags::EMPTY_PATH, StatxFlags::BTIME)
                .ok()
                .filter(|stat| stat.stx_mask & StatxFlags::BTIME.bits() != 0)
                .map_or(modified, |stat| {
                    time(stat.stx_btime.tv_sec, i64::from(stat.stx_btime.tv_nsec))
                })
        } else {
            modified
        };
        Ok(Snapshot {
            dos,
            uid: stat.st_uid,
            gid: stat.st_gid,
            mode: stat.st_mode as i32,
            size: stat.st_size as i64,
            device: stat.st_dev as u64,
            inode: stat.st_ino as u64,
            kind: match FileType::from_raw_mode(stat.st_mode) {
                FileType::RegularFile => abi::REGULAR,
                FileType::Directory => abi::DIRECTORY,
                FileType::Symlink => abi::SYMLINK,
                _ => abi::OTHER,
            },
            rdev: stat.st_rdev as u64,
            nlink: stat.st_nlink as u64,
            times: [
                modified,
                accessed,
                created,
                time(stat.st_ctime as i64, stat.st_ctime_nsec as i64),
            ],
        })
    }

    pub(super) fn set_times(
        location: Location,
        follow: bool,
        release: i32,
        modified: Option<i64>,
        accessed: Option<i64>,
    ) -> Result<(), i32> {
        if location.dir.perms.write_not_permitted() {
            return Err(path_io::DENIED);
        }
        let fd = pin_path(&location.dir.dir, location.path.as_bytes(), follow).map_err(status)?;
        let stat = fstat(&fd).map_err(status)?;
        let symlink = FileType::from_raw_mode(stat.st_mode) == FileType::Symlink;
        if symlink && release <= 11 {
            return Err(path_io::UNSAFE_LINK);
        }
        let granularity = if release <= 11 || (symlink && release < 25) {
            1_000
        } else {
            1
        };
        let modified = modified.unwrap_or_else(|| {
            FileTime::from_unix(stat.st_mtime as i64, stat.st_mtime_nsec as i64).to(NANOS)
        });
        let accessed = accessed.unwrap_or_else(|| {
            FileTime::from_unix(stat.st_atime as i64, stat.st_atime_nsec as i64).to(NANOS)
        });
        let convert = |nanos: i64| {
            let nanos = (nanos / granularity) * granularity;
            Timespec {
                tv_sec: nanos / NANOS_PER_SECOND,
                tv_nsec: (nanos % NANOS_PER_SECOND) as _,
            }
        };
        let set = |accessed, modified| {
            utimensat(
                &fd,
                "",
                &Timestamps {
                    last_access: convert(accessed),
                    last_modification: convert(modified),
                },
                AtFlags::EMPTY_PATH | AtFlags::SYMLINK_NOFOLLOW,
            )
        };
        match set(accessed, modified) {
            Err(Errno::INVAL) if accessed < 0 || modified < 0 => {
                set(accessed.max(0), modified.max(0)).map_err(status)
            }
            result => result.map_err(status),
        }
    }

    fn status(error: Errno) -> i32 {
        match error {
            Errno::NOENT => path_io::MISSING,
            Errno::ACCESS | Errno::PERM | Errno::XDEV => path_io::DENIED,
            Errno::NOTDIR => path_io::NOT_DIRECTORY_COMPONENT,
            Errno::LOOP => path_io::UNSAFE_LINK,
            Errno::ROFS => path_io::READ_ONLY,
            Errno::NAMETOOLONG => path_io::NAME_TOO_LONG,
            _ => path_io::FAILED,
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod platform {
    use super::{Location, Snapshot, path_io};

    pub(super) fn owner(_: Location, _: bool) -> Result<u32, i32> {
        Err(path_io::UNSUPPORTED_OPERATION)
    }

    pub(super) fn set_principal(_: Location, _: bool, _: i32, _: bool) -> Result<(), i32> {
        Err(path_io::UNSUPPORTED_OPERATION)
    }

    pub(super) fn read(_: Location, _: i32, _: i32) -> Result<Snapshot, i32> {
        Err(path_io::UNSUPPORTED_OPERATION)
    }

    pub(super) fn set_times(
        _: Location,
        _: bool,
        _: i32,
        _: Option<i64>,
        _: Option<i64>,
    ) -> Result<(), i32> {
        Err(path_io::UNSUPPORTED_OPERATION)
    }
}
