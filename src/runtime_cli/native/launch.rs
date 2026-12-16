//! Runtime for an immutable, trusted native image. There is no path-based
//! deserialization, cache lookup or fallback to a Wasm compiler.
use super::*;
use crate::runtime_cli::{self, archive, binary_servlet, core_host};
use anyhow::{Context, Result, ensure};
use std::{ffi::OsString, path::PathBuf, process::ExitCode};
use wasmtime::{Engine, Store};

type Services<T> = [Option<archive::Service<T>>; archive::SERVICE_COUNT];
type System = fn(&mut Linker<core_host::Host>, bool) -> Result<()>;
type Entry = fn(&'static Application) -> Result<ExitCode, String>;

// Evaluated in the tiny application-specific crate, before link-time garbage
// collection. No registration for an unused group appears in the static table.
const fn select<T: 'static>(selection: &[u8]) -> Services<T> {
    let services = archive::services();
    let mut selected = [None; archive::SERVICE_COUNT];
    let mut i = 0;
    while i < services.len() {
        if selection[SERVICES + i] != 0 {
            selected[i] = Some(services[i]);
        }
        i += 1;
    }
    selected
}

enum Bindings {
    Command(Services<core_host::Host>, Option<System>, bool),
    Servlet(Services<binary_servlet::Host>),
}

pub struct Application {
    metadata: &'static [u8],
    code: &'static [u8],
    bindings: Bindings,
    entry: Entry,
}

impl Application {
    /// # Safety
    /// The code stream must contain only unmodified Wasmtime serializations
    /// produced by the corresponding JavaWC packager.
    pub const unsafe fn new(
        metadata: &'static [u8],
        code: &'static [u8],
        selection: &[u8],
    ) -> Self {
        assert!(selection.len() == SERVICES + archive::SERVICE_COUNT);
        let (bindings, entry) = if selection[SERVLET] != 0 {
            (Bindings::Servlet(select(selection)), serve as Entry)
        } else {
            let system = if selection[SYSTEM] != 0 {
                Some(core_host::link_system as System)
            } else {
                None
            };
            (
                Bindings::Command(select(selection), system, selection[PROCESS_EXIT] != 0),
                command as Entry,
            )
        };
        Self {
            metadata,
            code,
            bindings,
            entry,
        }
    }

    pub fn run(&'static self) -> ExitCode {
        (self.entry)(self).unwrap_or_else(|error| {
            eprintln!("{error}");
            ExitCode::FAILURE
        })
    }
}

#[derive(Clone, Copy)]
pub(in crate::runtime_cli) struct Cache(&'static Application);

fn next_image<'a>(stream: &mut &'a [u8]) -> Option<&'a [u8]> {
    let size = u64::from_le_bytes(stream.split_off(..8)?.try_into().ok()?);
    stream.split_off(..usize::try_from(size).ok()?)
}

pub(in crate::runtime_cli) fn module(
    engine: &Engine,
    bytes: &[u8],
    cache: Option<&Cache>,
) -> wasmtime::Result<Module> {
    let Some(Cache(app)) = cache else {
        wasmtime::bail!("missing embedded application");
    };
    wasmtime::ensure!(
        std::ptr::eq(bytes, app.metadata),
        "runtime compilation is unavailable"
    );
    let mut stream = app.code;
    let image =
        next_image(&mut stream).ok_or_else(|| wasmtime::format_err!("missing application code"))?;
    // SAFETY: the constructor requires trusted, immutable Wasmtime output.
    unsafe { Module::deserialize(engine, image) }
}

pub(in crate::runtime_cli) fn component(
    _: &Engine,
    _: &[u8],
    _: Option<&Cache>,
) -> wasmtime::Result<wasmtime::component::Component> {
    wasmtime::bail!("native deployments use core modules")
}

impl Cache {
    pub(in crate::runtime_cli) fn bind_helpers<T: 'static>(
        &self,
        store: &mut Store<T>,
        linker: &mut Linker<T>,
        module: &Module,
    ) -> Result<()> {
        let mut stream = self.0.code;
        next_image(&mut stream).context("missing application code")?;
        for helper in helpers(module) {
            let image = next_image(&mut stream).context("missing native helper")?;
            // SAFETY: same provenance as the main image, with boundaries
            // written by the packager, never supplied by the guest.
            let compiled = unsafe { Module::deserialize(linker.engine(), image)? };
            let instance = wasmtime::Instance::new(&mut *store, &compiled, &[])?;
            match helper {
                Helper::Registry => {
                    linker.instance(&mut *store, foreign_upcalls::MODULE, instance)?;
                }
                Helper::Function { name, export } => {
                    let function = instance
                        .get_func(&mut *store, export)
                        .context("missing native helper export")?;
                    linker.define(&mut *store, MODULE, name, function)?;
                }
            }
        }
        ensure!(stream.is_empty(), "unexpected trailing native code");
        Ok(())
    }

    pub(in crate::runtime_cli) fn link_command(
        &self,
        linker: &mut Linker<core_host::Host>,
    ) -> Result<()> {
        let Bindings::Command(services, system, exit) = &self.0.bindings else {
            anyhow::bail!("expected a command image");
        };
        archive::link_base(linker, core_host::runtime)?;
        for register in services.iter().flatten() {
            register(linker, core_host::runtime, Some(core_host::wasi), |_| None)?;
        }
        if let Some(system) = system {
            system(linker, *exit)?;
        }
        Ok(())
    }

    pub(in crate::runtime_cli) fn link_servlet(
        &self,
        linker: &mut Linker<binary_servlet::Host>,
    ) -> Result<()> {
        let Bindings::Servlet(services) = &self.0.bindings else {
            anyhow::bail!("expected a Servlet image");
        };
        archive::link_base(linker, binary_servlet::runtime)?;
        for register in services.iter().flatten() {
            register(
                linker,
                binary_servlet::runtime,
                None,
                binary_servlet::exchange,
            )?;
        }
        Ok(())
    }
}

fn command(app: &'static Application) -> Result<ExitCode, String> {
    let mut args = std::env::args_os();
    let program = PathBuf::from(args.next().unwrap_or_default());
    let args: Vec<_> = args.collect();
    let mut env = vec![(
        format!(
            "{}java.class.path",
            javawc::wasm::SYSTEM_PROPERTY_ENV_PREFIX
        ),
        program.to_string_lossy().into_owned(),
    )];
    let command = std::iter::once(program.as_os_str())
        .chain(args.iter().map(OsString::as_os_str))
        .map(|s| s.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ");
    env.push((javawc::wasm::LAUNCH_COMMAND_ENV.into(), command));
    env.push((javawc::wasm::LAUNCH_VM_ARGUMENTS_ENV.into(), String::new()));
    runtime_cli::embedded_status(core_host::run(
        app.metadata,
        &program,
        None,
        &args,
        &[],
        &env,
        &Default::default(),
        Some(&Cache(app)),
    ))
}

fn serve(app: &'static Application) -> Result<ExitCode, String> {
    let mut args = std::env::args_os().skip(1);
    let mut addr = None;
    let mut context = String::new();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--addr") => addr = Some(args.next().ok_or("--addr requires an address")?),
            Some("--context-path") => {
                context = args
                    .next()
                    .and_then(|s| s.into_string().ok())
                    .ok_or("--context-path requires a path")?;
                if context == "/" {
                    context.clear();
                }
                if !runtime_cli::servlet_path::valid_context(&context) {
                    return Err("invalid context path".into());
                }
            }
            Some("--help" | "-h") => {
                println!("Usage: <server> [--addr ADDRESS] [--context-path PATH]");
                return Ok(ExitCode::SUCCESS);
            }
            _ => return Err(format!("unknown server option {}", arg.to_string_lossy())),
        }
    }
    runtime_cli::serve_embedded(
        app.metadata,
        Default::default(),
        addr.as_deref(),
        &context,
        &[],
        &[],
        None,
        None,
        None,
        Some(&Cache(app)),
    )
    .map(|()| ExitCode::SUCCESS)
}
