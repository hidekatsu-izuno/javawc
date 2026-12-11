//! Ahead-of-time compilation from Java application archives.

mod archive;
pub mod archive_runtime;
mod bytecode;
mod checksum;
mod component;
mod console;
pub mod datagram_address;
pub mod dynamic_class;
mod environment;
pub mod epoll_abi;
mod file_descriptor;
pub mod foreign_upcalls;
mod heap;
mod http;
mod jdk_internal;
mod launch;
mod memory;
mod network;
pub mod nio_file_abi;
mod process;
mod process_handle;
mod random;
mod shared;
pub mod signals;
mod strings;
mod time;
mod timezone;
mod zip_stream;

pub(crate) use bytecode::declarations::{
    PlatformClass, platform_class, platform_class_names, platform_class_signature,
    platform_classes, platform_method_exceptions, platform_method_signature,
};
pub use bytecode::{
    compile_binary_archive, compile_binary_archive_with_namespace, compile_binary_command,
    compile_binary_command_with_namespace, compile_binary_entry, compile_binary_servlet,
    compile_binary_web_archive,
};
pub use component::link_components;
pub use http::{
    BINARY_SERVLET_RUNTIME, binary_servlet_component, binary_servlet_component_core,
    http_component, is_servlet_component, link_servlet_runtime,
};
pub use shared::{is_shared_component, link_shared_components};

pub const SYSTEM_PROPERTY_ENV_PREFIX: &str = "JAVAWC_PROPERTY_";
pub const LAUNCH_COMMAND_ENV: &str = "JAVAWC_LAUNCH_COMMAND";
pub const LAUNCH_VM_ARGUMENTS_ENV: &str = "JAVAWC_LAUNCH_VM_ARGUMENTS";
const LAUNCH_PROPERTIES_MARKER: &str = "javawc.vm-launch-properties";
pub(crate) const THREAD_SCHEDULER_MARKER: &str = "javawc.thread-scheduler";

/// An error while inspecting or composing a WebAssembly artifact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileError {
    Input(String),
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Input(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for CompileError {}

type Result<T> = std::result::Result<T, CompileError>;

fn package_name(name: &str, remap_javax: bool) -> std::borrow::Cow<'_, str> {
    if remap_javax && let Some(suffix) = crate::java::classfile::jakarta_suffix(name, '.') {
        return format!("jakarta.{suffix}").into();
    }
    name.into()
}

/// Reports whether a compiled module or component needs Wasm stack switching.
pub fn uses_thread_scheduler(bytes: &[u8]) -> bool {
    wasmparser::Parser::new(0).parse_all(bytes).map_while(std::result::Result::ok).any(|payload| {
        matches!(payload, wasmparser::Payload::CustomSection(section) if section.name() == THREAD_SCHEDULER_MARKER)
    })
}

/// Reports whether a compiled artifact reads Java launch properties.
pub fn uses_vm_launch_properties(bytes: &[u8]) -> bool {
    wasmparser::Parser::new(0).parse_all(bytes).map_while(std::result::Result::ok).any(|payload| {
        matches!(payload, wasmparser::Payload::CustomSection(section) if section.name() == LAUNCH_PROPERTIES_MARKER)
    })
}

/// Reports whether a core module uses the full eight-bit Java exit status.
pub fn uses_core_process_exit(bytes: &[u8]) -> bool {
    wasmparser::Parser::is_core_wasm(bytes)
        && wasmparser::Parser::new(0).parse_all(bytes).map_while(std::result::Result::ok).any(|payload| {
            matches!(payload, wasmparser::Payload::CustomSection(section) if section.name() == process::CORE_EXIT_MARKER)
        })
}

fn component_validator() -> wasmparser::Validator {
    wasmparser::Validator::new_with_features(
        wasmparser::WasmFeatures::default() | wasmparser::WasmFeatures::STACK_SWITCHING,
    )
}
