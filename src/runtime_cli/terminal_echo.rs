//! Terminal echo state owned by a CLI invocation.

use std::io;

use wasmtime::Caller;

use super::http_host::HostState;

pub(super) const CORE_MODULE: &str = "javawc:runtime/terminal-echo";
pub(super) const COMPONENT_INTERFACE: &str = "javawc:runtime/terminal-echo@0.1.0";
const ECHO: &str = "set-echo";

#[derive(Default)]
pub(super) struct Echo {
    inherited_stdin: bool,
    restore: Option<bool>,
}

impl Echo {
    pub(super) fn for_inherited_stdin() -> Self {
        Self {
            inherited_stdin: true,
            restore: None,
        }
    }

    fn set(&mut self, on: i32) -> i32 {
        if !self.inherited_stdin || !matches!(on, 0 | 1) {
            return -1;
        }
        let on = on != 0;
        let Ok(previous) = set_stdin_echo(on) else {
            return -1;
        };
        let initial = self.restore.unwrap_or(previous);
        self.restore = (initial != on).then_some(initial);
        i32::from(previous)
    }
}

impl Drop for Echo {
    fn drop(&mut self) {
        if let Some(on) = self.restore {
            let _ = set_stdin_echo(on);
        }
    }
}

pub(super) fn link_core<T: 'static>(
    linker: &mut wasmtime::Linker<T>,
    echo: fn(&mut T) -> &mut Echo,
) -> anyhow::Result<()> {
    linker.func_wrap(
        CORE_MODULE,
        ECHO,
        move |mut caller: Caller<'_, T>, on: i32| echo(caller.data_mut()).set(on),
    )?;
    Ok(())
}

pub(super) fn link(linker: &mut wasmtime::component::Linker<HostState>) -> anyhow::Result<()> {
    linker
        .instance(COMPONENT_INTERFACE)?
        .func_wrap(ECHO, |mut store, (on,): (i32,)| {
            Ok((store.data_mut().terminal_echo.set(on),))
        })?;
    Ok(())
}

#[cfg(unix)]
fn set_stdin_echo(on: bool) -> io::Result<bool> {
    use libc::{ECHO, STDIN_FILENO, TCSANOW, tcgetattr, tcsetattr, termios};
    use std::mem::MaybeUninit;

    let mut mode = MaybeUninit::<termios>::uninit();
    // tcgetattr initializes mode on success.
    if unsafe { tcgetattr(STDIN_FILENO, mode.as_mut_ptr()) } == -1 {
        return Err(io::Error::last_os_error());
    }
    let mut mode = unsafe { mode.assume_init() };
    let previous = mode.c_lflag & ECHO != 0;
    if previous != on {
        mode.c_lflag ^= ECHO;
        while unsafe { tcsetattr(STDIN_FILENO, TCSANOW, &mode) } == -1 {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }
    Ok(previous)
}

#[cfg(windows)]
fn set_stdin_echo(on: bool) -> io::Result<bool> {
    use windows_sys::Win32::System::Console::{
        ENABLE_ECHO_INPUT, GetConsoleMode, GetStdHandle, STD_INPUT_HANDLE, SetConsoleMode,
    };

    let handle = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
    let mut mode = 0;
    if unsafe { GetConsoleMode(handle, &mut mode) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let previous = mode & ENABLE_ECHO_INPUT != 0;
    if previous != on && unsafe { SetConsoleMode(handle, mode ^ ENABLE_ECHO_INPUT) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(previous)
}

#[cfg(not(any(unix, windows)))]
fn set_stdin_echo(_on: bool) -> io::Result<bool> {
    Err(io::ErrorKind::Unsupported.into())
}
