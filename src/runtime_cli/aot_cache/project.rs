use anyhow::Result;
use std::path::Path;

#[cfg(not(target_os = "linux"))]
pub(crate) fn precompile(_: &Path, _: Option<&Path>) -> Result<()> {
    anyhow::bail!("persistent AOT cache is available on Linux only")
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn precompile_to_stderr(_: &Path, _: Option<&Path>) -> Result<()> {
    anyhow::bail!("persistent AOT cache is available on Linux only")
}

#[cfg(target_os = "linux")]
pub(crate) fn precompile(path: &Path, directory: Option<&Path>) -> Result<()> {
    precompile_inner(path, directory, false)
}

#[cfg(target_os = "linux")]
pub(crate) fn precompile_to_stderr(path: &Path, directory: Option<&Path>) -> Result<()> {
    precompile_inner(path, directory, true)
}

#[cfg(target_os = "linux")]
fn precompile_inner(path: &Path, directory: Option<&Path>, stderr: bool) -> Result<()> {
    use super::Cache;
    use crate::runtime_cli::{archive, archive_engine, split};
    use anyhow::Context;
    use std::cell::Cell;
    use wasmtime::{Module, component::Component};
    let cache = Cache::open(&[], directory).context("private AOT cache unavailable")?;
    let bytes = std::fs::read(path)?;
    let component = wasmparser::Parser::is_component(&bytes);
    let engine = archive_engine(
        unjw::wasm::uses_thread_scheduler(&bytes),
        !component && archive::stack_trace::section(&bytes).is_some(),
    )?;
    let populate = |name: &str, data: &[u8]| -> Result<()> {
        let created = Cell::new(false);
        cache.directory.load(
            &engine,
            data,
            if component { b"component" } else { b"module" },
            || {
                created.set(true);
                if component {
                    engine.precompile_component(data)
                } else {
                    engine.precompile_module(data)
                }
            },
            |file| {
                if component {
                    let path = super::linux::descriptor_path(&file);
                    // SAFETY: Same private-cache contract as aot_cache::component.
                    unsafe {
                        Component::deserialize_file(&engine, path)?;
                    }
                } else {
                    // SAFETY: Same private-cache contract as aot_cache::module.
                    unsafe {
                        Module::deserialize_open_file(&engine, file)?;
                    }
                }
                Ok(())
            },
            |_| {
                Err(wasmtime::format_err!(
                    "unable to persist AOT cache for {name}"
                ))
            },
        )?;
        let action = if created.get() { "created" } else { "reused" };
        if stderr {
            eprintln!("AOT {action} {name}");
        } else {
            println!("AOT {action} {name}");
        }
        Ok(())
    };
    populate(&path.display().to_string(), &bytes)?;
    if !component {
        for (name, module) in split::Libraries::open(&bytes, path, &[])?.modules {
            populate(&name, &module)?;
        }
    }
    Ok(())
}
