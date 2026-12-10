//! Native subprocess capabilities for embedded CLI launches.

mod exec_options;

use std::{
    collections::{HashMap, VecDeque},
    io::{Read, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, ExitStatus, Stdio},
    sync::{Arc, Condvar, Mutex},
};

use javawc::wasm::archive_runtime::{Import, MODULE, process as abi};
use wasmtime::{AsContextMut, Caller, ExternRef, Linker, Result, Rooted, Val, error::Context};

use super::{
    Runtime,
    http::{GuestArray, array, char_array, string},
};
use crate::runtime_cli::http_io::GuestBytes;

const PIPE_CAPACITY: usize = 64 * 1024;
type Handle = Rooted<ExternRef>;

#[derive(Clone, Default)]
pub(in crate::runtime_cli) struct Capabilities {
    pub(crate) programs: HashMap<String, PathBuf>,
    pub(crate) directory: Option<PathBuf>,
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ProcessEnvironment.name(),
        move |mut caller: Caller<'_, T>, result: GuestArray, chars: GuestArray| {
            let values = child_environment(runtime(caller.data_mut()));
            let mut entries = Vec::with_capacity(values.len() * 2);
            for (name, value) in values {
                for text in [name, value] {
                    let value = char_array(&mut caller, &chars, text.encode_utf16())?;
                    entries.push(Val::AnyRef(Some(value.into())));
                }
            }
            array(&mut caller, &result, &entries)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ProcessStart.name(),
        move |mut caller: Caller<'_, T>,
              argv: GuestArray,
              env: Option<GuestArray>,
              chars: GuestArray| {
            let arguments = strings(&mut caller, &argv)?;
            let environment = env.map(|env| strings(&mut caller, &env)).transpose()?;
            let name = arguments
                .first()
                .context("process command has no program")?;
            match spawn(
                runtime(caller.data_mut()),
                name,
                &arguments[1..],
                environment,
                None,
            ) {
                Ok(child) => Ok((Some(ExternRef::new(&mut caller, child)?), None)),
                Err(error) => {
                    let message = format!("Cannot run program \"{name}\": {error}");
                    Ok((
                        None,
                        Some(char_array(&mut caller, &chars, message.encode_utf16())?),
                    ))
                }
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ProcessStartWithDirectory.name(),
        move |mut caller: Caller<'_, T>,
              argv: GuestArray,
              env: Option<GuestArray>,
              directory: Option<GuestArray>,
              chars: GuestArray,
              release: i32| {
            let arguments = strings(&mut caller, &argv)?;
            let environment = env.map(|env| strings(&mut caller, &env)).transpose()?;
            let directory = directory.map(|dir| string(&mut caller, &dir)).transpose()?;
            let name = arguments
                .first()
                .context("process command has no program")?;
            if arguments.iter().any(|argument| argument.contains('\0')) {
                let message = "invalid null character in command".encode_utf16();
                return Ok((None, Some(char_array(&mut caller, &chars, message)?), None));
            }
            match spawn(
                runtime(caller.data_mut()),
                name,
                &arguments[1..],
                environment,
                directory.as_deref(),
            ) {
                Ok(child) => Ok((Some(ExternRef::new(&mut caller, child)?), None, None)),
                Err(error) => {
                    let cause = exec_options::launch_error(error, release);
                    let location = directory.map_or_else(String::new, |directory| {
                        format!(" (in directory \"{directory}\")")
                    });
                    let message = format!("Cannot run program \"{name}\"{location}: {cause}");
                    Ok((
                        None,
                        Some(char_array(&mut caller, &chars, message.encode_utf16())?),
                        Some(char_array(&mut caller, &chars, cause.encode_utf16())?),
                    ))
                }
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ProcessStatus.name(),
        |caller: Caller<'_, T>, handle: Handle| -> Result<(i32, i32)> {
            let process = process(&caller, &handle)?;
            let result = process.child.lock().unwrap().try_wait();
            Ok(match result {
                Ok(Some(exit)) => (abi::DONE, status(exit)),
                Ok(None) => (abi::PENDING, 0),
                Err(_) => (abi::IO, 0),
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ProcessAction.name(),
        |caller: Caller<'_, T>, handle: Handle, action: i32| {
            let process = process(&caller, &handle)?;
            match action {
                abi::STDIN => {
                    process.stdin.lock().unwrap().take();
                }
                abi::STDOUT => process.stdout.close(),
                abi::STDERR => process.stderr.close(),
                abi::DESTROY | abi::DESTROY_FORCIBLY => {
                    process.stdin.lock().unwrap().take();
                    let mut child = process.child.lock().unwrap();
                    terminate(&mut child, action == abi::DESTROY_FORCIBLY);
                    process.stdout.close();
                    process.stderr.close();
                }
                _ => return Err(wasmtime::Error::msg("invalid subprocess action")),
            }
            Ok(())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ProcessAvailable.name(),
        |caller: Caller<'_, T>, handle: Handle, stream: i32| {
            Ok(process(&caller, &handle)?.pipe(stream)?.available())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ProcessRead.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         stream: i32,
         destination: Option<GuestArray>,
         offset: i32,
         length: i32| {
            let destination = destination
                .as_ref()
                .map(|array| GuestBytes::new(&caller, array, offset, length))
                .transpose()?;
            let size = destination
                .as_ref()
                .map_or(1, GuestBytes::len)
                .min(PIPE_CAPACITY);
            let read = process(&caller, &handle)?.pipe(stream)?.read(size);
            match read {
                ReadResult::Bytes(data) => {
                    if let Some(destination) = destination {
                        destination.copy_from(&mut caller, 0, &data)?;
                        Ok(data.len() as i32)
                    } else {
                        Ok(i32::from(data[0]))
                    }
                }
                ReadResult::Status(status) => Ok(status),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ProcessWrite.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         source: Option<GuestArray>,
         offset: i32,
         length: i32| {
            let source = source
                .as_ref()
                .map(|array| GuestBytes::new(&caller, array, offset, length))
                .transpose()?;
            let process = process(&caller, &handle)?.stdin.clone();
            let mut stdin = process.lock().unwrap();
            let Some(stdin) = &mut *stdin else {
                return Ok(abi::IO);
            };
            let mut buffer = [0; 8192];
            let length = if let Some(source) = source {
                let length = buffer.len().min(source.len());
                source.copy_to(&mut caller, 0, &mut buffer[..length])?;
                length
            } else {
                buffer[0] = offset as u8;
                1
            };
            Ok(match stdin.write(&buffer[..length]) {
                Ok(0) if length != 0 => abi::IO,
                Ok(count) => count as i32,
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                    ) =>
                {
                    abi::PENDING
                }
                Err(_) => abi::IO,
            })
        },
    )?;
    Ok(())
}

fn strings(caller: &mut impl AsContextMut, input: &GuestArray) -> Result<Vec<String>> {
    let entries = input.elems(caller.as_context_mut())?.collect::<Vec<_>>();
    entries
        .iter()
        .map(|entry| {
            let chars = entry
                .unwrap_anyref()
                .context("null child process argument")?
                .as_array(caller.as_context())?
                .context("expected process text")?;
            string(caller, &chars)
        })
        .collect()
}

fn child_environment(runtime: &Runtime) -> HashMap<String, String> {
    runtime
        .environment
        .iter()
        .filter(|(key, _)| {
            !key.starts_with(javawc::wasm::SYSTEM_PROPERTY_ENV_PREFIX)
                && key.as_str() != javawc::wasm::archive_runtime::ASSERTION_OPTIONS_ENV
        })
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

fn spawn(
    runtime: &Runtime,
    name: &str,
    argv: &[String],
    env: Option<Vec<String>>,
    directory: Option<&str>,
) -> std::io::Result<HostProcess> {
    use std::io::{Error, ErrorKind};
    let program = runtime.processes.programs.get(name).ok_or_else(|| {
        Error::new(
            ErrorKind::PermissionDenied,
            "subprocess capability not granted",
        )
    })?;
    let authorized = child_environment(runtime);
    let env = if let Some(env) = &env {
        let pairs = env.chunks_exact(2);
        if !pairs.remainder().is_empty()
            || pairs
                .clone()
                .any(|pair| authorized.get(&pair[0]) != Some(&pair[1]))
        {
            return Err(Error::new(
                ErrorKind::PermissionDenied,
                "subprocess environment capability not granted",
            ));
        }
        pairs
            .map(|pair| (pair[0].clone(), pair[1].clone()))
            .collect()
    } else {
        authorized
    };
    let mut command = Command::new(program);
    command
        .args(argv)
        .env_clear()
        .envs(env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    exec_options::directory(&mut command, runtime, directory)?;
    let mut child = command.spawn()?;
    if let Err(error) = configure_stdin(child.stdin.as_ref().expect("piped stdin")) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    let stdin = Arc::new(Mutex::new(child.stdin.take()));
    let stdout = Pipe::new(child.stdout.take().expect("piped stdout"));
    let stderr = Pipe::new(child.stderr.take().expect("piped stderr"));
    Ok(HostProcess {
        child: Mutex::new(child),
        stdin,
        stdout,
        stderr,
    })
}

#[cfg(unix)]
fn configure_stdin(stdin: &ChildStdin) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    let fd = stdin.as_raw_fd();
    // The ChildStdin owns this descriptor for both calls.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags == -1 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } == -1 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(unix))]
fn configure_stdin(_: &ChildStdin) -> std::io::Result<()> {
    Ok(())
}

fn terminate(child: &mut Child, force: bool) {
    #[cfg(unix)]
    if !force {
        if matches!(child.try_wait(), Ok(None)) {
            // The child remains owned and unreaped while the process mutex is held.
            unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) };
        }
        return;
    }
    #[cfg(not(unix))]
    let _ = force;
    let _ = child.kill();
}

fn process<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a HostProcess> {
    handle
        .data(caller)?
        .and_then(|data| data.downcast_ref())
        .context("invalid subprocess handle")
}

fn status(exit: ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        return exit
            .code()
            .unwrap_or_else(|| 128 + exit.signal().unwrap_or_default());
    }
    #[cfg(not(unix))]
    exit.code().unwrap_or(-1)
}

struct HostProcess {
    child: Mutex<Child>,
    stdin: Arc<Mutex<Option<ChildStdin>>>,
    stdout: Pipe,
    stderr: Pipe,
}

impl HostProcess {
    fn pipe(&self, stream: i32) -> Result<&Pipe> {
        match stream {
            abi::STDOUT => Ok(&self.stdout),
            abi::STDERR => Ok(&self.stderr),
            _ => Err(wasmtime::Error::msg("invalid subprocess pipe")),
        }
    }
}

impl Drop for HostProcess {
    fn drop(&mut self) {
        self.stdout.close();
        self.stderr.close();
        let child = self.child.get_mut().unwrap();
        let _ = child.kill();
        let _ = child.wait();
    }
}

enum ReadResult {
    Bytes(Vec<u8>),
    Status(i32),
}

#[derive(Default)]
struct PipeBuffer {
    data: VecDeque<u8>,
    closed: bool,
    end: Option<i32>,
}

#[derive(Clone, Default)]
struct Pipe(Arc<(Mutex<PipeBuffer>, Condvar)>);

impl Pipe {
    fn new(mut source: impl Read + Send + 'static) -> Self {
        let pipe = Self::default();
        let Self(state) = pipe.clone();
        std::thread::spawn(move || {
            let (lock, notify) = state.as_ref();
            let mut bytes = [0; 8192];
            loop {
                let result = source.read(&mut bytes);
                let mut pipe = lock.lock().unwrap();
                match result {
                    Ok(0) => {
                        pipe.end = Some(abi::EOF);
                        break;
                    }
                    Ok(count) => {
                        pipe = notify
                            .wait_while(pipe, |pipe| {
                                !pipe.closed && pipe.data.len() + count > PIPE_CAPACITY
                            })
                            .unwrap();
                        if pipe.closed {
                            break;
                        }
                        pipe.data.extend(&bytes[..count]);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => {
                        pipe.end = Some(abi::IO);
                        break;
                    }
                }
            }
        });
        pipe
    }

    fn available(&self) -> i32 {
        let pipe = self.0.0.lock().unwrap();
        if pipe.closed {
            abi::IO
        } else {
            pipe.data.len() as i32
        }
    }

    fn read(&self, size: usize) -> ReadResult {
        let mut pipe = self.0.0.lock().unwrap();
        if pipe.closed {
            return ReadResult::Status(abi::IO);
        }
        if pipe.data.is_empty() {
            return ReadResult::Status(pipe.end.unwrap_or(abi::PENDING));
        }
        let size = size.min(pipe.data.len());
        let bytes = pipe.data.drain(..size).collect();
        self.0.1.notify_one();
        ReadResult::Bytes(bytes)
    }

    fn close(&self) {
        let mut pipe = self.0.0.lock().unwrap();
        pipe.closed = true;
        pipe.data.clear();
        self.0.1.notify_one();
    }
}
