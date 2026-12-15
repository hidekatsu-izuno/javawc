//! Native backend compilation timing shared by archive module loaders.

use std::time::{Duration, Instant};

use wasmtime::{Engine, Module, Result};

use crate::runtime_cli::aot_cache;
#[cfg(test)]
mod measure_aot;

pub(in crate::runtime_cli) fn compile_module(
    engine: &Engine,
    bytes: &[u8],
    cache: Option<&aot_cache::Cache>,
) -> (Result<Module>, Duration) {
    let start = Instant::now();
    let module = aot_cache::module(engine, bytes, cache);
    #[cfg(test)]
    if let Ok(compiled) = &module {
        measure_aot::record(bytes, compiled);
    }
    (module, start.elapsed())
}
