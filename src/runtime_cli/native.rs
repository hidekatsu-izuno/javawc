//! The compiler and the AOT-only host are built separately to keep Cranelift
//! out of the deployment. Both use the same archive service registry.

use super::{archive, binary_servlet, core_host};
use javawc::wasm::{
    archive_runtime::{Import, MODULE},
    foreign_upcalls,
};
use wasmtime::{Linker, Module};

#[cfg(feature = "compiler")]
mod build;
#[cfg(feature = "compiler")]
pub(crate) use build::build;
#[cfg(not(feature = "compiler"))]
pub(super) mod launch;
#[cfg(not(feature = "compiler"))]
pub use launch::Application;

// The first four bytes describe the entry point and optional core services.
// Each remaining byte selects one element of archive::services.
const SERVLET: usize = 0;
const SYSTEM: usize = 1;
const PROCESS_EXIT: usize = 2;
// Some archive imports need the command's inherited streams even if
// the module never imports a WASI function directly.
const COMMAND_HOST: usize = 3;
const SERVICES: usize = 4;

enum Helper<'a> {
    Registry,
    Function { name: &'a str, export: &'static str },
}

// The helper images are stored in import order. They are self-contained,
// with no dependencies on the application's Java state.
fn helpers(module: &Module) -> impl Iterator<Item = Helper<'_>> {
    let mut registry = false;
    module.imports().filter_map(move |import| {
        if import.module() == foreign_upcalls::MODULE && !registry {
            registry = true;
            return Some(Helper::Registry);
        }
        if import.module() != MODULE {
            return None;
        }
        let (key, _) = import.name().split_once('/')?;
        let export = if key == Import::ArrayListStep.name() {
            "step"
        } else if key == Import::CharacterLoop.name() {
            "property"
        } else {
            return None;
        };
        Some(Helper::Function {
            name: import.name(),
            export,
        })
    })
}
