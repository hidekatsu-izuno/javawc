//! Owns the WASI response resources while the Servlet component is executing.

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

const ARM: &str = "javawc-response-arm";
const COMPLETE: &str = "javawc-response-complete";
const STAGE: &str = "javawc-response-stage";
const START: &str = "javawc-response-start";
const WRITE: &str = "javawc-response-write";
const FINISH: &str = "javawc-response-finish";
const PERMIT: &str = "javawc-response-permit";
const OFFER: &str = "javawc-response-offer";
const FLUSH: &str = "javawc-response-flush";
const AWAIT_IO: &str = "javawc-servlet-await-io";
const CLOCK: &str = "wasi:clocks/monotonic-clock@0.2.0";

pub(in crate::wasm::http) const BRIDGE_EXPORTS: [&str; 2] = [ARM, COMPLETE];
pub(in crate::wasm::http) const JAVA_EXPORTS: [&str; 8] =
    [STAGE, START, WRITE, FINISH, PERMIT, OFFER, FLUSH, AWAIT_IO];

const ARENA: u32 = 0;
const STATE: u32 = 1;
const PARAM: u32 = 2;
const BODY: u32 = 3;
const STREAM: u32 = 4;
const IDLE: i32 = 0;
const PENDING: i32 = 1;
const STREAMING: i32 = 2;
const DONE: i32 = 3;
const FAILED: i32 = 4;
const STAGING: i32 = 1024;
const RESULT: i32 = 0;

struct Imports {
    fields: u32,
    response: u32,
    status: u32,
    body: u32,
    stream: u32,
    send: u32,
    send_padding: Vec<WasmType>,
    blocking_write: u32,
    write: u32,
    check_write: u32,
    flush: u32,
    subscribe_input: u32,
    subscribe_output: u32,
    subscribe_duration: u32,
    poll: u32,
    finish: u32,
    drop_response: u32,
    drop_body: u32,
    drop_stream: u32,
    drop_error: u32,
    drop_pollable: u32,
    stream_error_payload: u64,
    permit_payload: u64,
}

pub(in crate::wasm::http) fn component() -> Result<Vec<u8>> {
    let mut resolve = Resolve::default();
    let io = resolve
        .push_str("io.wit", include_str!("../io.wit"))
        .map_err(http_error)?;
    let clock = resolve
        .push_str("clock.wit", include_str!("../clock.wit"))
        .map_err(http_error)?;
    let http = resolve
        .push_str("types.wit", include_str!("../types.wit"))
        .map_err(http_error)?;
    let package = resolve
        .push_str("response.wit", include_str!("response.wit"))
        .map_err(http_error)?;
    let world = resolve
        .select_world(&[package], Some("response"))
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
    let clock = resolve.packages[clock].interfaces["monotonic-clock"];

    let mut types = TypeSection::new();
    let mut imports = ImportSection::new();
    let mut import = |module, name, params: Vec<WasmType>, results: Vec<WasmType>| {
        let index = types.len();
        types.ty().function(
            params.into_iter().map(core_type),
            results.into_iter().map(core_type),
        );
        imports.import(module, name, EntityType::Function(index));
        index
    };
    let mut wit = |interface, module, name| {
        let spec = &resolve.interfaces[interface].functions[name];
        let abi = resolve.wasm_signature(world, AbiVariant::GuestImport, spec);
        import(module, name, abi.params, abi.results)
    };
    let fields = wit(http, HTTP_TYPES, "[constructor]fields");
    let append = wit(http, HTTP_TYPES, "[method]fields.append");
    let response = wit(http, HTTP_TYPES, "[constructor]outgoing-response");
    let status = wit(
        http,
        HTTP_TYPES,
        "[method]outgoing-response.set-status-code",
    );
    let body = wit(http, HTTP_TYPES, "[method]outgoing-response.body");
    let stream = wit(http, HTTP_TYPES, "[method]outgoing-body.write");
    let send = wit(http, HTTP_TYPES, "[static]response-outparam.set");
    let write_name = "[method]output-stream.write";
    let check_name = "[method]output-stream.check-write";
    let blocking_write = wit(
        streams,
        STREAMS,
        "[method]output-stream.blocking-write-and-flush",
    );
    let write = wit(streams, STREAMS, write_name);
    let check_write = wit(streams, STREAMS, check_name);
    let flush = wit(streams, STREAMS, "[method]output-stream.flush");
    let subscribe_output = wit(streams, STREAMS, "[method]output-stream.subscribe");
    let subscribe_duration = wit(clock, CLOCK, "subscribe-duration");
    let poll = wit(poll, POLL, "poll");
    let finish = wit(http, HTTP_TYPES, "[static]outgoing-body.finish");
    let send_sig = resolve.wasm_signature(
        world,
        AbiVariant::GuestImport,
        &resolve.interfaces[http].functions["[static]response-outparam.set"],
    );
    if send_sig.indirect_params
        || !send_sig.results.is_empty()
        || !send_sig.params.starts_with(&[WasmType::I32; 3])
    {
        return Err(http_error("unexpected response-outparam.set signature"));
    }
    let subscribe_input = import(
        "$root",
        super::request::SUBSCRIBE,
        vec![],
        vec![WasmType::I32],
    );
    let mut drop = |module, name| import(module, name, vec![WasmType::I32], vec![]);
    let api = Imports {
        fields,
        response,
        status,
        body,
        stream,
        send,
        blocking_write,
        write,
        check_write,
        flush,
        subscribe_input,
        subscribe_output,
        subscribe_duration,
        poll,
        finish,
        send_padding: send_sig.params[3..].to_vec(),
        drop_response: drop(HTTP_TYPES, "[resource-drop]outgoing-response"),
        drop_body: drop(HTTP_TYPES, "[resource-drop]outgoing-body"),
        drop_stream: drop(STREAMS, "[resource-drop]output-stream"),
        drop_error: drop(STREAM_ERROR, "[resource-drop]error"),
        drop_pollable: drop(POLL, "[resource-drop]pollable"),
        stream_error_payload: stream_error_payload(
            &resolve,
            world,
            resolve.interfaces[streams].functions[write_name].result,
        )?,
        permit_payload: stream_error_payload(
            &resolve,
            world,
            resolve.interfaces[streams].functions[check_name].result,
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
        if let Some(name) = name {
            exports.export(name, ExportKind::Func, index);
        }
        index
    };
    let i32 = ValType::I32;
    declare(Some("cabi_realloc"), &[i32; 4], &[i32]);
    let append_function = declare(None, &[i32; 4], &[i32]);
    declare(Some(ARM), &[i32], &[]);
    declare(Some(STAGE), &[i32, ValType::I64], &[]);
    let start = declare(Some(START), &[i32; 3], &[i32]);
    declare(Some(WRITE), &[i32], &[i32]);
    let finish = declare(Some(FINISH), &[i32], &[i32]);
    declare(Some(COMPLETE), &[i32], &[]);
    declare(Some(PERMIT), &[], &[i32]);
    declare(Some(OFFER), &[i32], &[i32]);
    declare(Some(FLUSH), &[], &[i32]);
    declare(Some(AWAIT_IO), &[i32, ValType::I64], &[]);

    let mut globals = GlobalSection::new();
    for initial in [memory::START, IDLE, 0, 0, 0] {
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
        .function(&fields::append(append))
        .function(&arm())
        .function(&stage())
        .function(&start_response(&api, append_function))
        .function(&write_response(&api))
        .function(&finish_response(&api, append_function))
        .function(&complete(start, finish))
        .function(&write_permit(&api))
        .function(&offer_response(&api))
        .function(&flush_output(&api))
        .function(&await_io(&api));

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

pub(super) fn core_type(ty: WasmType) -> ValType {
    match ty {
        WasmType::I32 | WasmType::Pointer | WasmType::Length => ValType::I32,
        WasmType::I64 | WasmType::PointerOrI64 => ValType::I64,
        WasmType::F32 => ValType::F32,
        WasmType::F64 => ValType::F64,
    }
}

fn stream_error_payload(resolve: &Resolve, world: WorldId, ty: Option<Type>) -> Result<u64> {
    if let Some(Type::Id(id)) = ty
        && let TypeDefKind::Result(result) = &resolve.types[id].kind
    {
        let mut sizes = SizeAlign::default();
        sizes.fill(resolve, world).map_err(http_error)?;
        return Ok(sizes
            .payload_offset(Int::U8, [result.ok.as_ref(), result.err.as_ref()])
            .size_wasm32() as u64);
    }
    Err(http_error("unexpected output stream result"))
}

fn arm() -> Function {
    let mut function = Function::new([]);
    emit(
        &mut function,
        &[
            W::LocalGet(0),
            W::GlobalSet(PARAM),
            W::I32Const(PENDING),
            W::GlobalSet(STATE),
            W::End,
        ],
    );
    function
}

fn stage() -> Function {
    let mut function = Function::new_with_locals_types([ValType::I32]);
    emit(
        &mut function,
        &[
            W::I32Const(STAGING + 7),
            W::LocalGet(0),
            W::I32Add,
            W::LocalSet(2),
        ],
    );
    memory::grow_to(&mut function, 2);
    emit(
        &mut function,
        &[
            W::I32Const(STAGING),
            W::LocalGet(0),
            W::I32Add,
            W::LocalGet(1),
            W::I64Store(mem(0, 0)),
            W::End,
        ],
    );
    function
}

fn start_response(api: &Imports, append: u32) -> Function {
    let mut function = Function::new_with_locals_types([ValType::I32; 3]);
    let (status, header_len, suppress) = (0, 1, 2);
    let (fields, response, body) = (3, 4, 5);
    emit(
        &mut function,
        &[
            W::GlobalGet(STATE),
            W::I32Const(PENDING),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
            W::LocalGet(status),
            W::I32Const(200),
            W::I32LtU,
            W::LocalGet(status),
            W::I32Const(599),
            W::I32GtU,
            W::I32Or,
            W::If(BlockType::Empty),
            W::I32Const(500),
            W::LocalSet(status),
            W::End,
            W::Call(api.fields),
            W::LocalTee(fields),
            W::I32Const(STAGING),
            W::LocalGet(header_len),
            W::I32Const(0),
            W::Call(append),
            W::Drop,
            W::LocalGet(fields),
            W::Call(api.response),
            W::LocalTee(response),
            W::LocalGet(status),
            W::Call(api.status),
            W::Drop,
            W::LocalGet(suppress),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(response),
            W::I32Const(RESULT),
            W::Call(api.body),
        ],
    );
    return_if_error(
        &mut function,
        &[W::LocalGet(response), W::Call(api.drop_response)],
    );
    emit(
        &mut function,
        &[
            W::I32Const(RESULT),
            W::I32Load(mem(4, 2)),
            W::LocalTee(body),
            W::I32Const(RESULT),
            W::Call(api.stream),
        ],
    );
    return_if_error(
        &mut function,
        &[
            W::LocalGet(body),
            W::Call(api.drop_body),
            W::LocalGet(response),
            W::Call(api.drop_response),
        ],
    );
    emit(
        &mut function,
        &[
            W::I32Const(RESULT),
            W::I32Load(mem(4, 2)),
            W::GlobalSet(STREAM),
            W::LocalGet(body),
            W::GlobalSet(BODY),
            W::I32Const(STREAMING),
            W::GlobalSet(STATE),
            W::Else,
            W::I32Const(DONE),
            W::GlobalSet(STATE),
            W::End,
            W::GlobalGet(PARAM),
            W::I32Const(0),
            W::LocalGet(response),
        ],
    );
    for ty in api.send_padding.iter().copied().map(core_type) {
        function.instruction(&match ty {
            ValType::I32 => W::I32Const(0),
            ValType::I64 => W::I64Const(0),
            ValType::F32 => W::F32Const(0.0.into()),
            ValType::F64 => W::F64Const(0.0.into()),
            _ => unreachable!("canonical ABI returns scalar values"),
        });
    }
    emit(&mut function, &[W::Call(api.send), W::I32Const(0), W::End]);
    function
}

fn return_if_error(function: &mut Function, cleanup: &[W<'_>]) {
    emit(
        function,
        &[
            W::I32Const(RESULT),
            W::I32Load8U(mem(0, 0)),
            W::If(BlockType::Empty),
        ],
    );
    emit(function, cleanup);
    emit(function, &[W::I32Const(-1), W::Return, W::End]);
}

fn write_response(api: &Imports) -> Function {
    let mut function = Function::new_with_locals_types([ValType::I32; 2]);
    let (len, offset, count) = (0, 1, 2);
    let chunk = 1024;
    emit(
        &mut function,
        &[
            W::GlobalGet(STATE),
            W::I32Const(DONE),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
            W::GlobalGet(STATE),
            W::I32Const(STREAMING),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(offset),
            W::LocalGet(len),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(len),
            W::LocalGet(offset),
            W::I32Sub,
            W::LocalTee(count),
            W::I32Const(chunk),
            W::I32GtU,
            W::If(BlockType::Empty),
            W::I32Const(chunk),
            W::LocalSet(count),
            W::End,
            W::GlobalGet(STREAM),
            W::I32Const(STAGING),
            W::LocalGet(offset),
            W::I32Add,
            W::LocalGet(count),
            W::I32Const(RESULT),
            W::Call(api.blocking_write),
        ],
    );
    return_if_stream_error(&mut function, api, api.stream_error_payload);
    emit(
        &mut function,
        &[
            W::LocalGet(offset),
            W::LocalGet(count),
            W::I32Add,
            W::LocalSet(offset),
            W::Br(0),
            W::End,
            W::End,
            W::I32Const(0),
            W::End,
        ],
    );
    function
}

fn return_if_stream_error(function: &mut Function, api: &Imports, error: u64) {
    return_if_error(
        function,
        &[
            W::I32Const(RESULT),
            W::I32Load8U(mem(error, 0)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(RESULT),
            W::I32Load(mem(error + 4, 2)),
            W::Call(api.drop_error),
            W::End,
            W::GlobalGet(STREAM),
            W::Call(api.drop_stream),
            W::GlobalGet(BODY),
            W::Call(api.drop_body),
            W::I32Const(FAILED),
            W::GlobalSet(STATE),
        ],
    );
}

fn require_stream(function: &mut Function) {
    emit(
        function,
        &[
            W::GlobalGet(STATE),
            W::I32Const(STREAMING),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
        ],
    );
}

fn write_permit(api: &Imports) -> Function {
    let mut function = Function::new_with_locals_types([ValType::I64]);
    let max_chunk = 8192;
    require_stream(&mut function);
    emit(
        &mut function,
        &[
            W::GlobalGet(STREAM),
            W::I32Const(RESULT),
            W::Call(api.check_write),
        ],
    );
    return_if_stream_error(&mut function, api, api.permit_payload);
    emit(
        &mut function,
        &[
            W::I32Const(RESULT),
            W::I64Load(mem(api.permit_payload, 3)),
            W::LocalTee(0),
            W::I32WrapI64,
            W::I32Const(max_chunk),
            W::LocalGet(0),
            W::I64Const(i64::from(max_chunk)),
            W::I64LeU,
            W::Select,
            W::End,
        ],
    );
    function
}

fn offer_response(api: &Imports) -> Function {
    let mut function = Function::new([]);
    require_stream(&mut function);
    emit(
        &mut function,
        &[
            W::GlobalGet(STREAM),
            W::I32Const(STAGING),
            W::LocalGet(0),
            W::I32Const(RESULT),
            W::Call(api.write),
        ],
    );
    return_if_stream_error(&mut function, api, api.stream_error_payload);
    emit(&mut function, &[W::I32Const(0), W::End]);
    function
}

fn flush_output(api: &Imports) -> Function {
    let mut function = Function::new([]);
    require_stream(&mut function);
    emit(
        &mut function,
        &[
            W::GlobalGet(STREAM),
            W::I32Const(RESULT),
            W::Call(api.flush),
        ],
    );
    return_if_stream_error(&mut function, api, api.stream_error_payload);
    emit(&mut function, &[W::I32Const(0), W::End]);
    function
}

fn await_io(api: &Imports) -> Function {
    let (interests, timeout, len, cursor, previous_arena) = (0, 1, 2, 3, 4);
    // Three borrowed pollables and their ready indices fit below the arena.
    let (signals, result, indices) = (32, 48, 56);
    let mut function = Function::new_with_locals_types([ValType::I32; 3]);
    for (condition, subscribe) in [
        (
            vec![W::LocalGet(interests), W::I32Const(1), W::I32And],
            vec![W::Call(api.subscribe_input)],
        ),
        (
            vec![W::LocalGet(interests), W::I32Const(2), W::I32And],
            vec![W::GlobalGet(STREAM), W::Call(api.subscribe_output)],
        ),
        (
            vec![W::LocalGet(timeout), W::I64Eqz, W::I32Eqz],
            vec![W::LocalGet(timeout), W::Call(api.subscribe_duration)],
        ),
    ] {
        emit(&mut function, &condition);
        emit(
            &mut function,
            &[
                W::If(BlockType::Empty),
                W::I32Const(signals),
                W::LocalGet(len),
                W::I32Add,
            ],
        );
        emit(&mut function, &subscribe);
        emit(
            &mut function,
            &[
                W::I32Store(mem(0, 2)),
                W::LocalGet(len),
                W::I32Const(4),
                W::I32Add,
                W::LocalSet(len),
                W::End,
            ],
        );
    }
    emit(
        &mut function,
        &[
            W::LocalGet(len),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
            W::GlobalGet(ARENA),
            W::LocalSet(previous_arena),
            W::I32Const(indices),
            W::GlobalSet(ARENA),
            W::I32Const(signals),
            W::LocalGet(len),
            W::I32Const(2),
            W::I32ShrU,
            W::I32Const(result),
            W::Call(api.poll),
            W::LocalGet(previous_arena),
            W::GlobalSet(ARENA),
            W::Loop(BlockType::Empty),
            W::I32Const(signals),
            W::LocalGet(cursor),
            W::I32Add,
            W::I32Load(mem(0, 2)),
            W::Call(api.drop_pollable),
            W::LocalGet(cursor),
            W::I32Const(4),
            W::I32Add,
            W::LocalTee(cursor),
            W::LocalGet(len),
            W::I32LtU,
            W::BrIf(0),
            W::End,
            W::End,
        ],
    );
    function
}

fn finish_response(api: &Imports, append: u32) -> Function {
    let mut function = Function::new_with_locals_types([ValType::I32]);
    let (len, trailers) = (0, 1);
    emit(
        &mut function,
        &[
            W::GlobalGet(STATE),
            W::I32Const(DONE),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
            W::GlobalGet(STATE),
            W::I32Const(STREAMING),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
            W::GlobalGet(STREAM),
            W::Call(api.drop_stream),
            W::LocalGet(len),
            W::If(BlockType::Empty),
            W::Call(api.fields),
            W::LocalTee(trailers),
            W::I32Const(STAGING),
            W::LocalGet(len),
            W::I32Const(0),
            W::Call(append),
            W::Drop,
            W::End,
            W::GlobalGet(BODY),
            W::LocalGet(len),
            W::I32Eqz,
            W::I32Eqz,
            W::LocalGet(trailers),
            W::I32Const(RESULT),
            W::Call(api.finish),
            W::I32Const(DONE),
            W::GlobalSet(STATE),
            W::I32Const(RESULT),
            W::I32Load8U(mem(0, 0)),
            W::I32Const(-1),
            W::I32Mul,
            W::End,
        ],
    );
    function
}

fn complete(start: u32, finish: u32) -> Function {
    let mut function = Function::new([]);
    emit(
        &mut function,
        &[
            W::GlobalGet(STATE),
            W::I32Const(PENDING),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::I32Const(0),
            W::I32Const(1),
            W::Call(start),
            W::Drop,
            W::Else,
            W::GlobalGet(STATE),
            W::I32Const(STREAMING),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Call(finish),
            W::Drop,
            W::End,
            W::End,
            W::I32Const(IDLE),
            W::GlobalSet(STATE),
            W::End,
        ],
    );
    function
}
