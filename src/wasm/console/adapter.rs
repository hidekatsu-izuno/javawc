//! Component adapter for the resource and list types in WASI 0.2 standard I/O.

use wasm_encoder::{
    BlockType, CodeSection, ConstExpr, CustomSection, EntityType, ExportKind, ExportSection,
    Function, FunctionSection, GlobalSection, GlobalType, ImportSection, Instruction as W, Module,
    TypeSection, ValType,
};
use wit_parser::Resolve;

use super::{Host, mem};
use crate::wasm::{CompileError, Result, memory};

const STREAMS: &str = "wasi:io/streams@0.2.0";
const CLI: &str = r#"
package wasi:cli@0.2.0;

interface stdin {
    use wasi:io/streams@0.2.0.{input-stream};
    get-stdin: func() -> input-stream;
}

interface stdout {
    use wasi:io/streams@0.2.0.{output-stream};
    get-stdout: func() -> output-stream;
}

interface stderr {
    use wasi:io/streams@0.2.0.{output-stream};
    get-stderr: func() -> output-stream;
}
"#;
const WORLD: &str = r#"
package javawc:stdio;

world host {
    import wasi:cli/stdin@0.2.0;
    import wasi:cli/stdout@0.2.0;
    import wasi:cli/stderr@0.2.0;
    import wasi:io/streams@0.2.0;
    import wasi:io/error@0.2.0;

    export javawc-stdio-read: func(arg0: s32) -> s32;
    export javawc-stdio-read-byte: func(arg0: s32) -> s32;
    export javawc-stdio-write: func(arg0: s32, arg1: s32) -> s32;
    export javawc-stdio-write-byte: func(arg0: s32, arg1: s32);
}
"#;
const ARENA: u32 = 0;
// Use the aligned prefix of memory for the canonical result, before the arena.
const RESULT: i32 = 0;
const STREAM_ERROR: u64 = 4;
const READ_PTR: u64 = 4;
const READ_LEN: u64 = 8;

pub(super) fn build() -> Result<Vec<u8>> {
    use ValType::{I32, I64};

    let mut resolve = Resolve::default();
    resolve
        .push_str("io.wit", include_str!("../http/io.wit"))
        .map_err(error)?;
    resolve.push_str("cli.wit", CLI).map_err(error)?;
    let package = resolve.push_str("stdio.wit", WORLD).map_err(error)?;
    let world = resolve
        .select_world(&[package], Some("host"))
        .map_err(error)?;
    let metadata = wit_component::metadata::encode(
        &resolve,
        world,
        wit_component::StringEncoding::UTF8,
        None,
        false,
    )
    .map_err(error)?;

    let mut types = TypeSection::new();
    let mut imports = ImportSection::new();
    let mut import = |module, name, params: &[ValType], results: &[ValType]| {
        let index = imports.len();
        let ty = types.len();
        types
            .ty()
            .function(params.iter().copied(), results.iter().copied());
        imports.import(module, name, EntityType::Function(ty));
        index
    };
    let stdin = import("wasi:cli/stdin@0.2.0", "get-stdin", &[], &[I32]);
    let stdout = import("wasi:cli/stdout@0.2.0", "get-stdout", &[], &[I32]);
    let stderr = import("wasi:cli/stderr@0.2.0", "get-stderr", &[], &[I32]);
    let read = import(
        STREAMS,
        "[method]input-stream.blocking-read",
        &[I32, I64, I32],
        &[],
    );
    let write = import(
        STREAMS,
        "[method]output-stream.blocking-write-and-flush",
        &[I32; 4],
        &[],
    );
    let drop_input = import(STREAMS, "[resource-drop]input-stream", &[I32], &[]);
    let drop_output = import(STREAMS, "[resource-drop]output-stream", &[I32], &[]);
    let drop_error = import("wasi:io/error@0.2.0", "[resource-drop]error", &[I32], &[]);

    let mut functions = FunctionSection::new();
    let mut exports = ExportSection::new();
    let mut code = CodeSection::new();
    let mut add = |host: Host, body: Function| {
        let (params, results) = host.signature();
        exports.export(
            host.name(),
            ExportKind::Func,
            imports.len() + functions.len(),
        );
        functions.function(types.len());
        types
            .ty()
            .function(params.iter().copied(), results.iter().copied());
        code.function(&body);
    };

    let mut read_stream = Function::new_with_locals_types([I32]);
    memory::reset(&mut read_stream, ARENA);
    memory::emit(
        &mut read_stream,
        &[
            W::Loop(BlockType::Result(I32)),
            W::Call(stdin),
            W::LocalTee(1),
            W::LocalGet(0),
            W::I64ExtendI32U,
            W::I32Const(RESULT),
            W::Call(read),
            W::LocalGet(1),
            W::Call(drop_input),
        ],
    );
    stream_error(&mut read_stream, drop_error, -1);
    memory::emit(
        &mut read_stream,
        &[
            W::I32Const(RESULT),
            W::I32Load(mem(READ_LEN, 2)),
            W::I32Eqz,
            W::BrIf(0),
            W::I32Const(RESULT),
            W::I32Load(mem(READ_LEN, 2)),
            W::End,
            W::End,
        ],
    );
    add(Host::Read, read_stream);

    let mut read_byte = Function::new([]);
    memory::emit(
        &mut read_byte,
        &[
            W::I32Const(RESULT),
            W::I32Load(mem(READ_PTR, 2)),
            W::LocalGet(0),
            W::I32Add,
            W::I32Load8U(mem(0, 0)),
            W::End,
        ],
    );
    add(Host::ReadByte, read_byte);

    let mut write_stream = Function::new_with_locals_types([I32]);
    memory::emit(
        &mut write_stream,
        &[
            W::LocalGet(0),
            W::I32Const(2),
            W::I32Eq,
            W::If(BlockType::Result(I32)),
            W::Call(stderr),
            W::Else,
            W::Call(stdout),
            W::End,
            W::LocalTee(2),
            W::I32Const(memory::START),
            W::LocalGet(1),
            W::I32Const(RESULT),
            W::Call(write),
            W::LocalGet(2),
            W::Call(drop_output),
        ],
    );
    stream_error(&mut write_stream, drop_error, -2);
    memory::emit(&mut write_stream, &[W::LocalGet(1), W::End]);
    add(Host::Write, write_stream);

    let mut write_byte = Function::new([]);
    memory::emit(
        &mut write_byte,
        &[
            W::I32Const(memory::START),
            W::LocalGet(0),
            W::I32Add,
            W::LocalGet(1),
            W::I32Store8(mem(0, 0)),
            W::End,
        ],
    );
    add(Host::WriteByte, write_byte);

    exports.export(
        "cabi_realloc",
        ExportKind::Func,
        imports.len() + functions.len(),
    );
    functions.function(types.len());
    types.ty().function([I32; 4], [I32]);
    code.function(&memory::realloc(ARENA));
    let mut globals = GlobalSection::new();
    globals.global(
        GlobalType {
            val_type: I32,
            mutable: true,
            shared: false,
        },
        &ConstExpr::i32_const(memory::START),
    );
    let mut module = Module::new();
    module.section(&types).section(&imports).section(&functions);
    memory::growable(&mut module, &mut exports);
    module
        .section(&globals)
        .section(&exports)
        .section(&code)
        .section(&CustomSection {
            name: "component-type".into(),
            data: metadata.into(),
        });
    wit_component::ComponentEncoder::default()
        .module(&module.finish())
        .and_then(|encoder| encoder.validate(true).encode())
        .map_err(error)
}

fn stream_error(function: &mut Function, drop_error: u32, closed: i32) {
    memory::emit(
        function,
        &[
            W::I32Const(RESULT),
            W::I32Load8U(mem(0, 0)),
            W::If(BlockType::Empty),
            W::I32Const(RESULT),
            W::I32Load8U(mem(STREAM_ERROR, 0)),
            W::If(BlockType::Empty),
            W::I32Const(closed),
            W::Return,
            W::End,
            W::I32Const(RESULT),
            W::I32Load(mem(STREAM_ERROR + 4, 2)),
            W::Call(drop_error),
            W::I32Const(-2),
            W::Return,
            W::End,
        ],
    );
}

fn error(cause: impl std::fmt::Display) -> CompileError {
    CompileError::Input(format!(
        "unable to build the WASI standard-stream adapter: {cause}"
    ))
}
