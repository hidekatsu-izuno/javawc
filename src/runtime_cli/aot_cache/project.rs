use anyhow::Result;
use std::path::Path;

#[cfg(not(target_os = "linux"))]
pub(crate) fn precompile(_: &Path, _: Option<&Path>) -> Result<()> {
    anyhow::bail!("persistent AOT cache is available on Linux only")
}

#[cfg(target_os = "linux")]
pub(crate) fn precompile(path: &Path, directory: Option<&Path>) -> Result<()> {
    use super::Cache;
    use crate::runtime_cli::{archive, archive_engine, split};
    use anyhow::Context;
    use std::cell::Cell;
    use wasmtime::{Module, component::Component};
    let cache = Cache::open(&[], directory).context("private AOT cache unavailable")?;
    let bytes = std::fs::read(path)?;
    let component = wasmparser::Parser::is_component(&bytes);
    let engine = archive_engine(
        javawc::wasm::uses_thread_scheduler(&bytes),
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
        println!(
            "AOT {} {name}",
            if created.get() { "created" } else { "reused" }
        );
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
