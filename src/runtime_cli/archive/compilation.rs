//! Native backend compilation timing shared by archive module loaders.

use std::time::{Duration, Instant};

use wasmtime::{Engine, Module, Result};

pub(in crate::runtime_cli) fn compile_module(
    engine: &Engine,
    bytes: impl AsRef<[u8]>,
) -> (Result<Module>, Duration) {
    let start = Instant::now();
    let module = Module::new(engine, bytes);
    (module, start.elapsed())
}
