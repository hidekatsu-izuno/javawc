//! Embedded Wasmtime execution for components that select an HTTP proxy.

use std::{
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, from_value, json};
use wasmtime::{
    Store,
    component::{Linker, Type, Val},
};
use wasmtime_wasi::{FsPerms, WasiCtx, p2::bindings::Command};

use super::http_host::HostState;

pub(super) fn run(
    bytes: &[u8],
    path: &Path,
    invoke: Option<&OsStr>,
    arguments: &[OsString],
    directories: &[(PathBuf, String)],
    environment: &[(String, String)],
    cache: Option<&super::aot_cache::Cache>,
) -> Result<()> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let engine = super::engine(javawc::wasm::uses_thread_scheduler(bytes))?;
            let component = super::aot_cache::component(&engine, bytes, cache)?;
            let mut linker = Linker::new(&engine);
            HostState::link(&mut linker)?;
            let mut wasi = WasiCtx::builder();
            let argv: Vec<_> = std::iter::once(path.as_os_str())
                .chain(arguments.iter().map(OsString::as_os_str))
                .map(OsStr::to_string_lossy)
                .collect();
            wasi.inherit_stdio().args(&argv).envs(environment);
            for (host, guest) in directories {
                wasi.preopened_dir(host, guest, FsPerms::ReadWrite)
                    .map_err(|error| {
                        error.context(format!("preopening {} for {guest}", host.display()))
                    })?;
            }
            let datagrams = super::datagrams::Datagrams::for_command(&mut wasi);
            let mut host = HostState::new(wasi.build());
            host.datagrams = datagrams;
            host.terminal_echo = super::terminal_echo::Echo::for_inherited_stdin();
            host.signals = super::signals::Signals::for_command();
            let mut store = Store::new(&engine, host);
            if let Some(spec) = invoke {
                let instance = linker.instantiate_async(&mut store, &component).await?;
                let spec = spec.to_str().context("export invocation requires UTF-8")?;
                let (name, args) = match spec.split_once('(') {
                    Some((name, args)) => (
                        name.trim(),
                        args.strip_suffix(')')
                            .context("missing closing parenthesis")?,
                    ),
                    None => (spec.trim(), ""),
                };
                let args: Vec<Value> = serde_json::from_str(&format!("[{args}]"))
                    .context("expected JSON values as export arguments")?;
                let function = instance
                    .get_func(&mut store, name)
                    .ok_or_else(|| anyhow!("no component function named {name}"))?;
                let ty = function.ty(&store);
                if args.len() != ty.params().len() {
                    bail!("{name} expects {} arguments", ty.params().len());
                }
                let params = args
                    .into_iter()
                    .zip(ty.params())
                    .map(|(value, (_, ty))| argument(value, ty))
                    .collect::<Result<Vec<_>>>()?;
                let mut results = vec![Val::Bool(false); ty.results().len()];
                function
                    .call_async(&mut store, &params, &mut results)
                    .await?;
                for value in results {
                    println!("{}", result(value)?);
                }
            } else {
                let command = Command::instantiate_async(&mut store, &component, &linker).await?;
                command
                    .wasi_cli_run()
                    .call_run(&mut store)
                    .await?
                    .map_err(|()| anyhow!("guest command returned failure"))?;
            }
            Ok(())
        })
}

fn argument(value: Value, ty: Type) -> Result<Val> {
    Ok(match ty {
        Type::Bool => Val::Bool(from_value(value)?),
        Type::S8 => Val::S8(from_value(value)?),
        Type::U8 => Val::U8(from_value(value)?),
        Type::S16 => Val::S16(from_value(value)?),
        Type::U16 => Val::U16(from_value(value)?),
        Type::S32 => Val::S32(from_value(value)?),
        Type::U32 => Val::U32(from_value(value)?),
        Type::S64 => Val::S64(from_value(value)?),
        Type::U64 => Val::U64(from_value(value)?),
        Type::Float32 => Val::Float32(from_value(value)?),
        Type::Float64 => Val::Float64(from_value(value)?),
        Type::String => Val::String(from_value(value)?),
        Type::List(list) => Val::List(
            from_value::<Vec<Value>>(value)?
                .into_iter()
                .map(|value| argument(value, list.ty()))
                .collect::<Result<Vec<_>>>()?,
        ),
        _ => bail!("unsupported argument type {ty:?}"),
    })
}

fn result(value: Val) -> Result<Value> {
    Ok(match value {
        Val::Bool(value) => json!(value),
        Val::S8(value) => json!(value),
        Val::U8(value) => json!(value),
        Val::S16(value) => json!(value),
        Val::U16(value) => json!(value),
        Val::S32(value) => json!(value),
        Val::U32(value) => json!(value),
        Val::S64(value) => json!(value),
        Val::U64(value) => json!(value),
        Val::Float32(value) => json!(value),
        Val::Float64(value) => json!(value),
        Val::String(value) => json!(value),
        Val::List(list) => Value::Array(list.into_iter().map(result).collect::<Result<Vec<_>>>()?),
        _ => bail!("unsupported result type"),
    })
}
