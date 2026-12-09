//! Portable implementations of the Servlet runtime's host functions.

use wasm_encoder::{
    CodeSection, CustomSection, EntityType, ExportKind, ExportSection, Function, FunctionSection,
    ImportSection, Instruction as W, MemorySection, MemoryType, Module, TypeSection, ValType,
};
use wit_parser::Resolve;

use crate::wasm::Result;

use super::super::{http_error, memory::emit};
use crate::wasm::time;

pub(in crate::wasm::http) const EXPORTS: [&str; 5] = [
    "javawc-servlet-wall-millis",
    "javawc-servlet-monotonic-nanos",
    "javawc-servlet-random",
    "javawc-servlet-connection-current",
    "javawc-servlet-connection-word",
];

pub(in crate::wasm::http) fn component() -> Result<Vec<u8>> {
    let mut resolve = Resolve::default();
    resolve
        .push_str("io.wit", include_str!("../io.wit"))
        .map_err(http_error)?;
    resolve
        .push_str("clocks.wit", include_str!("../clock.wit"))
        .map_err(http_error)?;
    resolve
        .push_str(
            "random.wit",
            "
        package wasi:random@0.2.0;
        interface random { get-random-u64: func() -> u64; }
    ",
        )
        .map_err(http_error)?;
    let package = resolve
        .push_str(
            "session.wit",
            "
        package javawc:servlet-runtime;
        world sessions {
            import wasi:clocks/wall-clock@0.2.0;
            import wasi:clocks/monotonic-clock@0.2.0;
            import wasi:random/random@0.2.0;
            export javawc-servlet-wall-millis: func() -> s64;
            export javawc-servlet-monotonic-nanos: func() -> s64;
            export javawc-servlet-random: func() -> s64;
            export javawc-servlet-connection-current: func() -> s64;
            export javawc-servlet-connection-word: func(arg0: s64, arg1: s32, arg2: s32) -> s64;
        }
    ",
        )
        .map_err(http_error)?;
    let world = resolve
        .select_world(&[package], Some("sessions"))
        .map_err(http_error)?;
    let metadata = wit_component::metadata::encode(
        &resolve,
        world,
        wit_component::StringEncoding::UTF8,
        None,
        false,
    )
    .map_err(http_error)?;

    let mut types = TypeSection::new();
    types.ty().function([ValType::I32], []);
    types.ty().function([], [ValType::I64]);
    types
        .ty()
        .function([ValType::I64, ValType::I32, ValType::I32], [ValType::I64]);
    let mut imports = ImportSection::new();
    imports.import(
        "wasi:clocks/wall-clock@0.2.0",
        "now",
        EntityType::Function(0),
    );
    imports.import(
        "wasi:clocks/monotonic-clock@0.2.0",
        "now",
        EntityType::Function(1),
    );
    imports.import(
        "wasi:random/random@0.2.0",
        "get-random-u64",
        EntityType::Function(1),
    );
    let mut functions = FunctionSection::new();
    let mut exports = ExportSection::new();
    for (index, name) in EXPORTS.into_iter().enumerate() {
        let ty = if name == "javawc-servlet-connection-word" {
            2
        } else {
            1
        };
        functions.function(ty);
        exports.export(name, ExportKind::Func, 3 + index as u32);
    }
    let mut memories = MemorySection::new();
    memories.memory(MemoryType {
        minimum: 1,
        maximum: None,
        memory64: false,
        shared: false,
        page_size_log2: None,
    });
    exports.export("memory", ExportKind::Memory, 0);
    let mut code = CodeSection::new();
    let mut wall = Function::new([]);
    for instruction in time::wall_millis(0) {
        wall.instruction(&instruction);
    }
    code.function(&wall);
    for index in [1, 2] {
        let mut scalar = Function::new([]);
        emit(&mut scalar, &[W::Call(index), W::End]);
        code.function(&scalar);
    }
    let mut unavailable = Function::new([]);
    emit(&mut unavailable, &[W::I64Const(0), W::End]);
    code.function(&unavailable);
    code.function(&unavailable);
    let mut module = Module::new();
    module
        .section(&types)
        .section(&imports)
        .section(&functions)
        .section(&memories)
        .section(&exports)
        .section(&code)
        .section(&CustomSection {
            name: "component-type".into(),
            data: metadata.into(),
        });
    wit_component::ComponentEncoder::default()
        .module(&module.finish())
        .and_then(|encoder| encoder.validate(true).encode())
        .map_err(http_error)
}
