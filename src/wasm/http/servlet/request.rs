//! Keeps the WASI input stream live while Java consumes the request.

use wasm_encoder::{
    BlockType, CodeSection, ConstExpr, CustomSection, EntityType, ExportKind, ExportSection,
    Function, FunctionSection, GlobalSection, GlobalType, ImportSection, Instruction as W, Module,
    TypeSection, ValType,
};
use wit_parser::{
    Int, Resolve, SizeAlign, Type, TypeDefKind, WorldId,
    abi::{AbiVariant, WasmType},
};

use crate::wasm::Result;

use super::super::{HTTP_TYPES, POLL, STREAM_ERROR, STREAMS, fields, http_error, mem, memory};
use memory::emit;

const ARM: &str = "javawc-request-arm";
const CLEANUP: &str = "javawc-request-cleanup";
const READ: &str = "javawc-request-read";
const WORD: &str = "javawc-request-word";
const TRAILERS: &str = "javawc-request-trailers";
const TRAILER_PART: &str = "javawc-request-trailer-part";
pub(in crate::wasm::http) const SUBSCRIBE: &str = "javawc-request-subscribe";

pub(in crate::wasm::http) const BRIDGE_EXPORTS: [&str; 2] = [ARM, CLEANUP];
pub(in crate::wasm::http) const JAVA_EXPORTS: [&str; 5] =
    [READ, WORD, TRAILERS, TRAILER_PART, CLEANUP];

const ARENA: u32 = 0;
const STATE: u32 = 1;
const BODY: u32 = 2;
const STREAM: u32 = 3;
const FUTURE: u32 = 4;
const SLICE: u32 = 5;
const LENGTH: u32 = 6;
const ENTRIES: u32 = 7;
const COUNT: u32 = 8;
const IDLE: i32 = 0;
const READING: i32 = 1;
const WAITING_TRAILERS: i32 = 2;
const GOT_TRAILERS: i32 = 3;
const FAILED: i32 = 4;
const RESULT: i32 = 0;

struct Imports {
    consume: u32,
    stream: u32,
    read: u32,
    blocking_read: u32,
    finish: u32,
    subscribe_trailers: u32,
    subscribe_stream: u32,
    ready: u32,
    block: u32,
    trailers: u32,
    entries: u32,
    drop_request: u32,
    drop_body: u32,
    drop_stream: u32,
    drop_future: u32,
    drop_pollable: u32,
    drop_fields: u32,
    drop_error: u32,
    trailer_layout: [u64; 5],
}

pub(in crate::wasm::http) fn component() -> Result<Vec<u8>> {
    let mut resolve = Resolve::default();
    let io = resolve
        .push_str("io.wit", include_str!("../io.wit"))
        .map_err(http_error)?;
    let http = resolve
        .push_str("types.wit", include_str!("../types.wit"))
        .map_err(http_error)?;
    let package = resolve
        .push_str("request.wit", include_str!("request.wit"))
        .map_err(http_error)?;
    let world = resolve
        .select_world(&[package], Some("request"))
        .map_err(http_error)?;
    let metadata = wit_component::metadata::encode(
        &resolve,
        world,
        wit_component::StringEncoding::UTF8,
        None,
        false,
    )
    .map_err(http_error)?;
    let http = resolve.packages[http].interfaces["types"];
    let streams = resolve.packages[io].interfaces["streams"];
    let poll = resolve.packages[io].interfaces["poll"];
    let mut types = TypeSection::new();
    let mut imports = ImportSection::new();
    let mut import = |module, name, params: Vec<WasmType>, results: Vec<WasmType>| {
        let index = types.len();
        types.ty().function(
            params.into_iter().map(super::response::core_type),
            results.into_iter().map(super::response::core_type),
        );
        imports.import(module, name, EntityType::Function(index));
        index
    };
    let mut wit = |interface, module, name| {
        let spec = &resolve.interfaces[interface].functions[name];
        let abi = resolve.wasm_signature(world, AbiVariant::GuestImport, spec);
        import(module, name, abi.params, abi.results)
    };
    let consume = wit(http, HTTP_TYPES, "[method]incoming-request.consume");
    let stream = wit(http, HTTP_TYPES, "[method]incoming-body.stream");
    let read = wit(streams, STREAMS, "[method]input-stream.read");
    let blocking_read = wit(streams, STREAMS, "[method]input-stream.blocking-read");
    let finish = wit(http, HTTP_TYPES, "[static]incoming-body.finish");
    let subscribe_trailers = wit(http, HTTP_TYPES, "[method]future-trailers.subscribe");
    let subscribe_stream = wit(streams, STREAMS, "[method]input-stream.subscribe");
    let ready = wit(poll, POLL, "[method]pollable.ready");
    let block = wit(poll, POLL, "[method]pollable.block");
    let trailers = wit(http, HTTP_TYPES, "[method]future-trailers.get");
    let entries = wit(http, HTTP_TYPES, "[method]fields.entries");
    let mut drop = |module, name| import(module, name, vec![WasmType::I32], vec![]);
    let api = Imports {
        consume,
        stream,
        read,
        blocking_read,
        finish,
        subscribe_trailers,
        subscribe_stream,
        ready,
        block,
        trailers,
        entries,
        drop_request: drop(HTTP_TYPES, "[resource-drop]incoming-request"),
        drop_body: drop(HTTP_TYPES, "[resource-drop]incoming-body"),
        drop_stream: drop(STREAMS, "[resource-drop]input-stream"),
        drop_future: drop(HTTP_TYPES, "[resource-drop]future-trailers"),
        drop_pollable: drop(POLL, "[resource-drop]pollable"),
        drop_fields: drop(HTTP_TYPES, "[resource-drop]fields"),
        drop_error: drop(STREAM_ERROR, "[resource-drop]error"),
        trailer_layout: trailer_layout(
            &resolve,
            world,
            resolve.interfaces[http].functions["[method]future-trailers.get"].result,
        )?,
    };

    let mut functions = FunctionSection::new();
    let mut exports = ExportSection::new();
    let mut declare = |name, params: &[ValType], results: &[ValType]| {
        let index = types.len();
        types
            .ty()
            .function(params.iter().copied(), results.iter().copied());
        functions.function(index);
        exports.export(name, ExportKind::Func, index);
    };
    let i32 = ValType::I32;
    declare("cabi_realloc", &[i32; 4], &[i32]);
    declare(ARM, &[i32], &[i32]);
    declare(CLEANUP, &[], &[]);
    declare(READ, &[i32; 2], &[i32]);
    declare(WORD, &[i32], &[ValType::I64]);
    declare(TRAILERS, &[i32], &[i32]);
    declare(TRAILER_PART, &[i32; 2], &[i32]);
    declare(SUBSCRIBE, &[], &[i32]);

    let mut globals = GlobalSection::new();
    for initial in [memory::START, IDLE, 0, 0, 0, 0, 0, 0, 0] {
        globals.global(
            GlobalType {
                val_type: i32,
                mutable: true,
                shared: false,
            },
            &ConstExpr::i32_const(initial),
        );
    }
    let mut code = CodeSection::new();
    code.function(&memory::realloc(ARENA))
        .function(&arm(&api))
        .function(&cleanup(&api))
        .function(&read_chunk(&api))
        .function(&slice_word())
        .function(&read_trailers(&api))
        .function(&trailer_part())
        .function(&subscribe_input(&api));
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
        .map_err(http_error)
}

fn arm(api: &Imports) -> Function {
    let mut function = Function::new_with_locals_types([ValType::I32]);
    let (request, body) = (0, 1);
    emit(
        &mut function,
        &[
            W::I32Const(IDLE),
            W::GlobalSet(STATE),
            W::LocalGet(request),
            W::I32Const(RESULT),
            W::Call(api.consume),
            W::LocalGet(request),
            W::Call(api.drop_request),
            W::I32Const(RESULT),
            W::I32Load8U(mem(0, 0)),
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
            W::I32Const(RESULT),
            W::I32Load(mem(4, 2)),
            W::LocalTee(body),
            W::I32Const(RESULT),
            W::Call(api.stream),
            W::I32Const(RESULT),
            W::I32Load8U(mem(0, 0)),
            W::If(BlockType::Empty),
            W::LocalGet(body),
            W::Call(api.drop_body),
            W::I32Const(-1),
            W::Return,
            W::End,
            W::LocalGet(body),
            W::GlobalSet(BODY),
            W::I32Const(RESULT),
            W::I32Load(mem(4, 2)),
            W::GlobalSet(STREAM),
            W::I32Const(READING),
            W::GlobalSet(STATE),
            W::I32Const(0),
            W::End,
        ],
    );
    function
}

fn drop_body(function: &mut Function, api: &Imports) {
    emit(
        function,
        &[
            W::GlobalGet(STREAM),
            W::Call(api.drop_stream),
            W::GlobalGet(BODY),
            W::Call(api.drop_body),
        ],
    );
}

fn cleanup(api: &Imports) -> Function {
    let mut function = Function::new([]);
    emit(
        &mut function,
        &[
            W::GlobalGet(STATE),
            W::I32Const(READING),
            W::I32Eq,
            W::If(BlockType::Empty),
        ],
    );
    drop_body(&mut function, api);
    emit(
        &mut function,
        &[
            W::Else,
            W::GlobalGet(STATE),
            W::I32Const(WAITING_TRAILERS),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::GlobalGet(FUTURE),
            W::Call(api.drop_future),
            W::End,
            W::End,
            W::I32Const(IDLE),
            W::GlobalSet(STATE),
            W::I32Const(0),
            W::GlobalSet(LENGTH),
            W::End,
        ],
    );
    function
}

fn read_chunk(api: &Imports) -> Function {
    let (len, blocking) = (0, 1);
    let mut function = Function::new([]);
    emit(
        &mut function,
        &[
            W::GlobalGet(STATE),
            W::I32Const(READING),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::GlobalGet(STATE),
            W::I32Const(FAILED),
            W::I32Eq,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(-2),
            W::Else,
            W::I32Const(-1),
            W::End,
            W::Return,
            W::End,
            W::LocalGet(len),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ],
    );
    emit(&mut function, &[W::Loop(BlockType::Empty)]);
    memory::reset(&mut function, ARENA);
    emit(
        &mut function,
        &[
            W::GlobalGet(STREAM),
            W::LocalGet(len),
            W::I64ExtendI32U,
            W::I32Const(RESULT),
            W::LocalGet(blocking),
            W::If(BlockType::FunctionType(api.read)),
            W::Call(api.blocking_read),
            W::Else,
            W::Call(api.read),
            W::End,
            W::I32Const(RESULT),
            W::I32Load8U(mem(0, 0)),
            W::If(BlockType::Empty),
            W::I32Const(RESULT),
            W::I32Load8U(mem(4, 0)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(RESULT),
            W::I32Load(mem(8, 2)),
            W::Call(api.drop_error),
        ],
    );
    drop_body(&mut function, api);
    emit(
        &mut function,
        &[
            W::I32Const(FAILED),
            W::GlobalSet(STATE),
            W::I32Const(-2),
            W::Return,
            W::End,
            W::GlobalGet(STREAM),
            W::Call(api.drop_stream),
            W::GlobalGet(BODY),
            W::Call(api.finish),
            W::GlobalSet(FUTURE),
            W::I32Const(WAITING_TRAILERS),
            W::GlobalSet(STATE),
            W::I32Const(-1),
            W::Return,
            W::End,
            W::I32Const(RESULT),
            W::I32Load(mem(4, 2)),
            W::GlobalSet(SLICE),
            W::I32Const(RESULT),
            W::I32Load(mem(8, 2)),
            W::GlobalSet(LENGTH),
            W::GlobalGet(LENGTH),
            W::I32Eqz,
            W::LocalGet(blocking),
            W::I32And,
            W::BrIf(0),
            W::End,
            W::GlobalGet(LENGTH),
            W::End,
        ],
    );
    function
}

fn slice_word() -> Function {
    let mut function = Function::new_with_locals_types([ValType::I64, ValType::I32]);
    let (offset, word, shift) = (0, 1, 2);
    emit(
        &mut function,
        &[
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(offset),
            W::GlobalGet(LENGTH),
            W::I32GeU,
            W::LocalGet(shift),
            W::I32Const(64),
            W::I32GeU,
            W::I32Or,
            W::BrIf(1),
            W::LocalGet(word),
            W::GlobalGet(SLICE),
            W::LocalGet(offset),
            W::I32Add,
            W::I64Load8U(mem(0, 0)),
            W::LocalGet(shift),
            W::I64ExtendI32U,
            W::I64Shl,
            W::I64Or,
            W::LocalSet(word),
            W::LocalGet(offset),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(offset),
            W::LocalGet(shift),
            W::I32Const(8),
            W::I32Add,
            W::LocalSet(shift),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(word),
            W::End,
        ],
    );
    function
}

fn read_trailers(api: &Imports) -> Function {
    let mut function = Function::new_with_locals_types([ValType::I32; 2]);
    let (blocking, pollable, fields) = (0, 1, 2);
    let [ready, retrieved, ok, present, handle] = api.trailer_layout;
    emit(
        &mut function,
        &[
            W::GlobalGet(STATE),
            W::I32Const(GOT_TRAILERS),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::GlobalGet(COUNT),
            W::Return,
            W::End,
            W::GlobalGet(STATE),
            W::I32Const(FAILED),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(-2),
            W::Return,
            W::End,
            W::GlobalGet(STATE),
            W::I32Const(WAITING_TRAILERS),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
            W::GlobalGet(FUTURE),
            W::Call(api.subscribe_trailers),
            W::LocalSet(pollable),
            W::LocalGet(blocking),
            W::If(BlockType::Empty),
            W::LocalGet(pollable),
            W::Call(api.block),
            W::Else,
            W::LocalGet(pollable),
            W::Call(api.ready),
            W::Drop,
            W::End,
            W::LocalGet(pollable),
            W::Call(api.drop_pollable),
        ],
    );
    memory::reset(&mut function, ARENA);
    emit(
        &mut function,
        &[
            W::GlobalGet(FUTURE),
            W::I32Const(RESULT),
            W::Call(api.trailers),
            W::I32Const(RESULT),
            W::I32Load8U(mem(ready, 0)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
            W::GlobalGet(FUTURE),
            W::Call(api.drop_future),
            W::I32Const(RESULT),
            W::I32Load8U(mem(retrieved, 0)),
            W::I32Const(RESULT),
            W::I32Load8U(mem(ok, 0)),
            W::I32Or,
            W::If(BlockType::Empty),
            W::I32Const(FAILED),
            W::GlobalSet(STATE),
            W::I32Const(-2),
            W::Return,
            W::End,
            W::I32Const(0),
            W::GlobalSet(COUNT),
            W::I32Const(RESULT),
            W::I32Load8U(mem(present, 0)),
            W::If(BlockType::Empty),
            W::I32Const(RESULT),
            W::I32Load(mem(handle, 2)),
            W::LocalTee(fields),
            W::I32Const(RESULT),
            W::Call(api.entries),
            W::LocalGet(fields),
            W::Call(api.drop_fields),
            W::I32Const(RESULT),
            W::I32Load(mem(0, 2)),
            W::GlobalSet(ENTRIES),
            W::I32Const(RESULT),
            W::I32Load(mem(4, 2)),
            W::GlobalSet(COUNT),
            W::End,
            W::I32Const(GOT_TRAILERS),
            W::GlobalSet(STATE),
            W::GlobalGet(COUNT),
            W::End,
        ],
    );
    function
}

fn trailer_part() -> Function {
    let mut function = Function::new_with_locals_types([ValType::I32]);
    let (index, part, pair) = (0, 1, 2);
    emit(
        &mut function,
        &[
            W::LocalGet(index),
            W::GlobalGet(COUNT),
            W::I32GeU,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
            W::GlobalGet(ENTRIES),
            W::LocalGet(index),
            W::I32Const(fields::ENTRY_SIZE),
            W::I32Mul,
            W::I32Add,
            W::LocalGet(part),
            W::I32Const(1),
            W::I32And,
            W::I32Const(8),
            W::I32Mul,
            W::I32Add,
            W::LocalTee(pair),
            W::I32Load(mem(0, 2)),
            W::GlobalSet(SLICE),
            W::LocalGet(pair),
            W::I32Load(mem(4, 2)),
            W::GlobalSet(LENGTH),
            W::GlobalGet(LENGTH),
            W::End,
        ],
    );
    function
}

fn subscribe_input(api: &Imports) -> Function {
    let mut function = Function::new([]);
    emit(
        &mut function,
        &[
            W::GlobalGet(STATE),
            W::I32Const(READING),
            W::I32Eq,
            W::If(BlockType::Result(ValType::I32)),
            W::GlobalGet(STREAM),
            W::Call(api.subscribe_stream),
            W::Else,
            W::GlobalGet(STATE),
            W::I32Const(WAITING_TRAILERS),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::Unreachable,
            W::End,
            W::GlobalGet(FUTURE),
            W::Call(api.subscribe_trailers),
            W::End,
            W::End,
        ],
    );
    function
}

fn trailer_layout(resolve: &Resolve, world: WorldId, mut ty: Option<Type>) -> Result<[u64; 5]> {
    let mut layout = SizeAlign::default();
    layout.fill(resolve, world).map_err(http_error)?;
    let mut offsets = [0; 5];
    for i in 0..4 {
        let Some(Type::Id(id)) = ty else {
            return Err(http_error("unexpected trailer result type"));
        };
        let (ok, error) = match (&resolve.types[id].kind, i) {
            (TypeDefKind::Option(value), 0 | 3) => (Some(value), None),
            (TypeDefKind::Result(result), 1 | 2) => (result.ok.as_ref(), result.err.as_ref()),
            _ => return Err(http_error("unexpected trailer result variant")),
        };
        offsets[i + 1] =
            offsets[i] + layout.payload_offset(Int::U8, [ok, error]).size_wasm32() as u64;
        ty = ok.copied();
    }
    Ok(offsets)
}
