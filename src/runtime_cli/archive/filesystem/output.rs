//! Writable streams over the application's WASI directory capabilities.

use std::sync::{Arc, Mutex};

use javawc::wasm::archive_runtime::{Import, MODULE, filesystem::output as abi};
use wasmtime::{Caller, ExternRef, Linker, Result, Rooted, component::Resource, error::Context};
use wasmtime_wasi::{
    filesystem::{Descriptor, File},
    p2::{DynOutputStream, FsError, bindings::filesystem::types::HostDescriptor},
};

use super::{
    DescriptorFlags, ErrorCode, Filesystem, Location, OpenFlags, PathFlags, Runtime, absolute,
    channel, char_array, copy, cwd, in_tokio, units,
};
use crate::runtime_cli::{archive::http::GuestArray, http_io::GuestBytes};

type Handle = Rooted<ExternRef>;
type Stream = Arc<Mutex<Option<OutputFile>>>;

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::NioOutputOpen.name(),
        move |mut caller: Caller<'_, T>, path: GuestArray, options: i32| {
            let text = units(&mut caller, &path)?;
            let file_output = options & abi::FILE_OUTPUT_STREAM != 0;
            if file_output && text.contains(&0) {
                return Ok((None, abi::INVALID_PATH, None));
            }
            let runtime = runtime(caller.data_mut());
            let locks = (options & abi::NATIVE_CHANNEL != 0).then(|| runtime.channel_locks.clone());
            let file = if file_output && text.is_empty() {
                Err(ErrorCode::NoEntry)
            } else {
                String::from_utf16(&absolute(&text, cwd(runtime)))
                    .map_err(|_| ErrorCode::IllegalByteSequence)
                    .and_then(|name| Location::absolute(runtime, &name).ok_or(ErrorCode::Access))
                    .and_then(|location| {
                        in_tokio(async {
                            if let Some(locks) = locks {
                                let file = channel::File::open(location, options, locks).await?;
                                ExternRef::new(&mut caller, Arc::new(Mutex::new(Some(file))))
                                    .map_err(|_| ErrorCode::Io)
                            } else {
                                let file = OutputFile::open(location, options).await?;
                                ExternRef::new(&mut caller, Arc::new(Mutex::new(Some(file))))
                                    .map_err(|_| ErrorCode::Io)
                            }
                        })
                    })
            };
            match file {
                Ok(file) => Ok((Some(file), abi::OK, None)),
                Err(error) => {
                    let (status, reason) = open_error(error, options);
                    let reason = reason
                        .map(|reason| char_array(&mut caller, &path, reason.encode_utf16()))
                        .transpose()?;
                    Ok((None, status, reason))
                }
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioOutputWrite.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         array: Option<GuestArray>,
         offset: i32,
         length: i32|
         -> Result<i32> {
            let empty = array.is_some() && length == 0;
            let stream = stream(&caller, &handle)?.clone();
            let mut stream = stream.lock().unwrap();
            let Some(file) = stream.as_mut() else {
                return Ok(if empty { abi::OK } else { abi::CLOSED });
            };
            if matches!(file, OutputFile::ReadOnly { .. }) {
                return Ok(abi::NON_WRITABLE);
            }
            if empty {
                return Ok(abi::OK);
            }
            if let Some(array) = array {
                let bytes = GuestBytes::new(&caller, &array, offset, length)?;
                let mut start = 0;
                while start < bytes.len() {
                    let length = (bytes.len() - start).min(64 * 1024);
                    let mut chunk = vec![0; length];
                    bytes.copy_to(&mut caller, start, &mut chunk)?;
                    if !file.write(chunk) {
                        return Ok(abi::IO);
                    }
                    start += length;
                }
                Ok(abi::OK)
            } else {
                Ok(if file.write(vec![offset as u8]) {
                    abi::OK
                } else {
                    abi::IO
                })
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioOutputClose.name(),
        |caller: Caller<'_, T>, handle: Handle| {
            stream(&caller, &handle)?.lock().unwrap().take();
            Ok(())
        },
    )?;
    Ok(())
}

fn stream<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a Stream> {
    handle
        .data(caller)?
        .and_then(|data| data.downcast_ref())
        .context("invalid file output stream")
}

pub(super) fn write_new(location: Location, bytes: Vec<u8>) -> std::result::Result<(), ErrorCode> {
    let mut file = in_tokio(OutputFile::open(location.clone(), abi::EXCLUSIVE))?;
    if file.write(bytes) {
        Ok(())
    } else {
        location.mutate(None, 0, super::mutation::DELETE);
        Err(ErrorCode::Io)
    }
}

pub(super) fn write_bytes(
    location: Location,
    bytes: Vec<u8>,
) -> std::result::Result<(), ErrorCode> {
    let mut file = in_tokio(OutputFile::open(location, 0))?;
    if file.write(bytes) {
        Ok(())
    } else {
        Err(ErrorCode::Io)
    }
}

pub(super) fn write_from(
    location: Location,
    mut source: impl std::io::Read,
) -> std::result::Result<(), ErrorCode> {
    let mut file = in_tokio(OutputFile::open(location, 0))?;
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let count = source.read(&mut buffer).map_err(|_| ErrorCode::Io)?;
        if count == 0 {
            return Ok(());
        }
        if !file.write(buffer[..count].to_vec()) {
            return Err(ErrorCode::Io);
        }
    }
}

enum OutputFile {
    Writable {
        stream: DynOutputStream,
        sync: Option<(File, bool)>,
    },
    ReadOnly {
        _file: Descriptor,
    },
}

impl OutputFile {
    async fn open(location: Location, options: i32) -> std::result::Result<Self, ErrorCode> {
        let mut opened = OpenedFile::open(location, options).await?;
        if !opened.writable {
            let file = opened.take()?;
            return Ok(Self::ReadOnly { _file: file });
        }
        let mut view = opened.fs.view();
        let file_descriptor = match view.table.get(&opened.file).map_err(|_| ErrorCode::Io)? {
            Descriptor::File(file) => file,
            Descriptor::Dir(_) => return Err(ErrorCode::IsDirectory),
        };
        let sync = (options & (abi::SYNC | abi::DSYNC) != 0)
            .then(|| (file_descriptor.clone(), options & abi::SYNC != 0));
        let stream = if options & abi::APPEND != 0 {
            view.append_via_stream(copy(&opened.file))
        } else {
            view.write_via_stream(copy(&opened.file), 0)
        }
        .map_err(error_code)?;
        let stream = view.table.delete(stream).map_err(|_| ErrorCode::Io)?;
        opened.unlink_if_requested().await;
        Ok(Self::Writable { stream, sync })
    }

    fn write(&mut self, chunk: Vec<u8>) -> bool {
        let Self::Writable { stream, sync } = self else {
            return false;
        };
        in_tokio(async {
            if stream.blocking_write_and_flush(chunk.into()).await.is_err() {
                return false;
            }
            if let Some((file, metadata)) = sync {
                let file = file.file.clone();
                let metadata = *metadata;
                return tokio::task::spawn_blocking(move || {
                    if metadata {
                        file.sync_all()
                    } else {
                        file.sync_data()
                    }
                })
                .await
                .is_ok_and(|result| result.is_ok());
            }
            true
        })
    }
}

pub(super) struct OpenedFile {
    fs: Filesystem,
    dir: Resource<Descriptor>,
    path: String,
    file: Resource<Descriptor>,
    deleting: bool,
    writable: bool,
}

impl OpenedFile {
    pub(super) async fn open(
        location: Location,
        options: i32,
    ) -> std::result::Result<Self, ErrorCode> {
        let options = if options == 0 {
            abi::CREATE | abi::TRUNCATE
        } else {
            options
        };
        let deleting = options & abi::DELETE_ON_CLOSE != 0;
        let exclusive = options & abi::EXCLUSIVE != 0;
        let follow = exclusive || options & (abi::NOFOLLOW | abi::DELETE_ON_CLOSE) == 0;
        let path_flags = if follow {
            PathFlags::SYMLINK_FOLLOW
        } else {
            PathFlags::empty()
        };
        let mut flags = OpenFlags::empty();
        if options & (abi::CREATE | abi::EXCLUSIVE) != 0 {
            flags |= OpenFlags::CREATE;
        }
        if exclusive {
            flags |= OpenFlags::EXCLUSIVE;
        }
        if options & abi::TRUNCATE != 0 {
            flags |= OpenFlags::TRUNCATE;
        }
        let mut fs = Filesystem::default();
        let (dir, path) = fs.location(location).map_err(|_| ErrorCode::Io)?;
        let channel = options & (abi::FILE_CHANNEL | abi::NATIVE_CHANNEL) != 0;
        let writable = !channel || options & (abi::WRITE | abi::APPEND) != 0;
        let mode = if writable {
            if channel && options & abi::READ != 0 {
                DescriptorFlags::READ | DescriptorFlags::WRITE
            } else {
                DescriptorFlags::WRITE
            }
        } else {
            flags = OpenFlags::empty();
            DescriptorFlags::READ
        };
        let file = fs
            .view()
            .open_at(copy(&dir), path_flags, path.clone(), flags, mode)
            .await
            .map_err(error_code)?;
        Ok(Self {
            fs,
            dir,
            path,
            file,
            deleting,
            writable,
        })
    }

    pub(super) async fn unlink_if_requested(&mut self) {
        if self.deleting {
            self.unlink().await;
        }
    }

    pub(super) async fn unlink(&mut self) {
        // The Unix provider unlinks the name as soon as the handle is open.
        let _ = self
            .fs
            .view()
            .unlink_file_at(copy(&self.dir), self.path.clone())
            .await;
    }

    pub(super) fn take(mut self) -> std::result::Result<Descriptor, ErrorCode> {
        self.fs.table.delete(self.file).map_err(|_| ErrorCode::Io)
    }
}

fn error_code(error: FsError) -> ErrorCode {
    error.downcast_ref().copied().unwrap_or(ErrorCode::Io)
}

fn open_error(error: ErrorCode, options: i32) -> (i32, Option<&'static str>) {
    let reason = match error {
        ErrorCode::NoEntry if options & abi::FILE_OUTPUT_STREAM != 0 => {
            return (abi::MISSING, Some("No such file or directory"));
        }
        ErrorCode::NoEntry => return (abi::MISSING, None),
        ErrorCode::Exist => return (abi::EXISTS, None),
        ErrorCode::IsDirectory if options & abi::EXCLUSIVE != 0 => return (abi::EXISTS, None),
        ErrorCode::Access if options & abi::FILE_OUTPUT_STREAM != 0 => {
            return (abi::DENIED, Some("Permission denied"));
        }
        ErrorCode::Access => return (abi::DENIED, None),
        ErrorCode::NotPermitted => "Operation not permitted",
        ErrorCode::IsDirectory => "Is a directory",
        ErrorCode::NotDirectory => "Not a directory",
        ErrorCode::ReadOnly => "Read-only file system",
        ErrorCode::Loop if options & (abi::NOFOLLOW | abi::DELETE_ON_CLOSE) != 0 => {
            return (
                abi::IO,
                Some("Too many levels of symbolic links (NOFOLLOW_LINKS specified)"),
            );
        }
        ErrorCode::Loop => "Too many levels of symbolic links",
        ErrorCode::InsufficientSpace => "No space left on device",
        ErrorCode::NameTooLong => "File name too long",
        _ => "Input/output error",
    };
    (abi::FILESYSTEM, Some(reason))
}
