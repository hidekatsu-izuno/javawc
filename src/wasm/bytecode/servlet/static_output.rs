//! Dispatches embedded file output through the application's response wrapper.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::wasm::{
    archive_runtime::{self as abi, Import, web},
    bytecode::{
        Body,
        arrays::ARRAY_HEAP,
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::Linker,
    },
};

use super::{Class, emit, output};

const RESPONSE: u32 = 2;
const ENTRY: u32 = 3;
const FLAGS: u32 = 4;
const POSITION: u32 = 5;
const LENGTH: u32 = 6;
const STREAM: u32 = 7;
const SCRATCH: u32 = 8;
const BUFFER: u32 = 9;
const REMAINING: u32 = 10;
const CHUNK: u32 = 11;
const PLAN: u32 = 12;
const STATUS: u32 = 13;
const TOTAL: u32 = 14;
const INDEX: u32 = 15;
const PART: u32 = 16;
const CHARS: u32 = 17;
const NAME: u32 = 18;
const HEADER: u32 = 19;
const BUFFER_SIZE: i32 = 8192;

pub(super) fn service<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let implementation = linker
        .classes
        .load_builtin(Builtin::Servlet(Class::ResponseImpl));
    let segment = linker
        .web_payload
        .context("missing embedded Servlet deployment payload")?;
    code.extend(emit::get(class, 0, 0));
    code.extend([
        W::LocalGet(RESPONSE),
        W::RefTestNonNull(HeapType::Concrete(implementation)),
        W::Call(linker.import(Import::ServletStaticRedispatch)),
        W::LocalSet(PLAN),
        W::LocalSet(TOTAL),
        W::LocalSet(STATUS),
        W::LocalSet(FLAGS),
        W::LocalTee(ENTRY),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    report_missing(class, linker, &mut code)?;
    code.extend([W::Return, W::End]);
    apply_headers(class, linker, &mut code)?;
    code.extend([
        W::LocalGet(STATUS),
        W::I32Const(400),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::LocalGet(RESPONSE),
        W::LocalGet(STATUS),
        W::Call(emit::virtual_method(
            class,
            Class::HttpResponse,
            "sendError",
            "(I)V",
            linker,
        )?),
        W::Return,
        W::End,
        W::LocalGet(STATUS),
        W::If(BlockType::Empty),
        W::LocalGet(RESPONSE),
        W::LocalGet(STATUS),
        W::Call(emit::virtual_method(
            class,
            Class::HttpResponse,
            "setStatus",
            "(I)V",
            linker,
        )?),
        W::End,
        W::LocalGet(STATUS),
        W::I32Const(304),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    code.extend(flag(abi::SERVLET_STATIC_HEAD));
    code.extend([
        W::LocalGet(TOTAL),
        W::I64Eqz,
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    select_stream(class, linker, &mut code)?;
    code.push(W::End);
    set_content_type(class, linker, &mut code)?;

    code.extend(flag(abi::SERVLET_STATIC_LENGTH));
    code.extend(flag(abi::SERVLET_STATIC_HEAD));
    code.extend(flag(abi::SERVLET_STATIC_WRITER_LENGTH));
    code.extend([
        W::I32Or,
        W::LocalGet(TOTAL),
        W::I64Eqz,
        W::I32Or,
        W::LocalGet(STREAM),
        W::RefIsNull,
        W::I32Eqz,
        W::I32Or,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(RESPONSE),
        W::LocalGet(TOTAL),
        W::Call(response_method(
            class,
            "setContentLengthLong",
            "(J)V",
            linker,
        )?),
        W::End,
    ]);
    code.extend(flag(abi::SERVLET_STATIC_HEAD));
    code.extend([
        W::LocalGet(TOTAL),
        W::I64Eqz,
        W::I32Or,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(STREAM),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    write_text(class, linker, &mut code)?;
    code.push(W::Else);
    write_parts(segment, linker, &mut code)?;
    code.extend([W::End, W::End]);
    Ok(Body::new(
        [
            ValType::I32,
            ValType::I32,
            ValType::I32,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            ValType::Ref(RefType::EXTERNREF),
            ValType::I32,
            ValType::I64,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
        ],
        code,
    ))
}

fn report_missing<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend([
        W::LocalGet(STATUS),
        W::If(BlockType::Empty),
        W::LocalGet(PLAN),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(RESPONSE),
        W::LocalGet(STATUS),
        W::Call(emit::virtual_method(
            class,
            Class::HttpResponse,
            "sendError",
            "(I)V",
            linker,
        )?),
        W::Return,
        W::End,
        W::LocalGet(PLAN),
        W::RefAsNonNull,
        W::I32Const(abi::SERVLET_STATIC_ERROR_MESSAGE),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::ServletStaticHeader)),
        W::LocalSet(HEADER),
        W::Drop,
        W::LocalGet(HEADER),
        W::RefCastNonNull(ARRAY_HEAP),
        W::StructNew(string),
        W::LocalSet(HEADER),
        W::LocalGet(STATUS),
        W::I32Const(abi::SERVLET_STATIC_INCLUDE_MISSING),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::FileNotFoundException),
        W::LocalGet(HEADER),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(RESPONSE),
        W::LocalGet(STATUS),
        W::LocalGet(HEADER),
        W::Call(emit::virtual_method(
            class,
            Class::HttpResponse,
            "sendError",
            "(ILjava/lang/String;)V",
            linker,
        )?),
        W::End,
    ]);
    Ok(())
}

fn apply_headers<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::LocalSet(CHARS),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(PLAN),
        W::RefAsNonNull,
        W::LocalGet(INDEX),
        W::LocalGet(CHARS),
        emit::cast(chars),
        W::Call(linker.import(Import::ServletStaticHeader)),
        W::LocalSet(HEADER),
        W::LocalTee(NAME),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(RESPONSE),
        W::LocalGet(NAME),
        W::RefCastNonNull(ARRAY_HEAP),
        W::StructNew(string),
        W::LocalGet(HEADER),
        W::RefCastNonNull(ARRAY_HEAP),
        W::StructNew(string),
        W::Call(emit::virtual_method(
            class,
            Class::HttpResponse,
            "setHeader",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            linker,
        )?),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn select_stream<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let illegal_state = linker.exception(Builtin::IllegalStateException);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(RESPONSE),
        W::Call(response_method(
            class,
            "getOutputStream",
            "()Ljakarta/servlet/ServletOutputStream;",
            linker,
        )?),
        W::LocalSet(STREAM),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(SCRATCH),
        W::RefTestNonNull(HeapType::Concrete(illegal_state)),
    ]);
    code.extend(flag(abi::SERVLET_STATIC_TEXT));
    code.extend([
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(SCRATCH),
        W::Throw(TAG),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn set_content_type<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend([
        W::LocalGet(RESPONSE),
        W::Call(response_method(
            class,
            "getContentType",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::RefIsNull,
    ]);
    code.extend(flag(abi::SERVLET_STATIC_MULTIPART));
    code.extend([W::I32Or, W::If(BlockType::Empty)]);
    code.extend(flag(abi::SERVLET_STATIC_MULTIPART));
    code.extend([
        W::If(BlockType::Result(ValType::Ref(RefType {
            nullable: true,
            heap_type: ARRAY_HEAP,
        }))),
        W::LocalGet(PLAN),
        W::RefAsNonNull,
        W::I32Const(-1),
        W::LocalGet(CHARS),
        emit::cast(chars),
        W::Call(linker.import(Import::ServletStaticHeader)),
        W::LocalSet(SCRATCH),
        W::Drop,
        W::LocalGet(SCRATCH),
        W::RefCastNullable(ARRAY_HEAP),
        W::Else,
        W::LocalGet(ENTRY),
        W::I32Const(web::MIME_TYPE),
        W::RefNull(ARRAY_HEAP),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::ServletResourceText)),
        W::End,
        W::LocalTee(SCRATCH),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(RESPONSE),
        W::LocalGet(SCRATCH),
        W::StructNew(string),
        W::Call(response_method(
            class,
            "setContentType",
            "(Ljava/lang/String;)V",
            linker,
        )?),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn write_parts<R: Read + Seek>(
    segment: i64,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let bytes = linker.classes.load("[B")?;
    let write = output::call("write", "([BII)V", linker)?;
    code.extend([
        W::I32Const(BUFFER_SIZE),
        W::ArrayNewDefault(bytes),
        W::LocalSet(BUFFER),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(PLAN),
        W::RefAsNonNull,
        W::LocalGet(INDEX),
        W::LocalGet(BUFFER),
        emit::cast(bytes),
        W::Call(linker.import(Import::ServletStaticPart)),
        W::LocalSet(PART),
        W::LocalSet(LENGTH),
        W::LocalSet(POSITION),
        W::LocalGet(LENGTH),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(PART),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    write_bytes(segment, linker, code)?;
    code.extend([
        W::Else,
        W::LocalGet(STREAM),
        W::LocalGet(PART),
        W::I32Const(0),
        W::LocalGet(LENGTH),
        W::Call(write),
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn write_text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend([
        W::LocalGet(RESPONSE),
        W::Call(response_method(
            class,
            "getWriter",
            "()Ljava/io/PrintWriter;",
            linker,
        )?),
        W::LocalSet(STREAM),
        W::I32Const(0),
        W::LocalSet(POSITION),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::LocalSet(CHARS),
        W::Loop(BlockType::Empty),
        W::LocalGet(STREAM),
        W::LocalGet(ENTRY),
        W::LocalGet(POSITION),
        W::LocalGet(CHARS),
        emit::cast(chars),
        W::Call(linker.import(Import::ServletStaticTextChunk)),
        W::LocalSet(POSITION),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::Call(super::super::writers::call(
            class,
            Builtin::Writer(super::super::writers::Class::PrintWriter),
            "write",
            "(Ljava/lang/String;)V",
            linker,
        )?),
        W::LocalGet(POSITION),
        W::BrIf(0),
        W::End,
    ]);
    Ok(())
}

fn write_bytes<R: Read + Seek>(
    segment: i64,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let bytes = linker.classes.load("[B")?;
    let write = output::call("write", "([BII)V", linker)?;
    code.extend([
        W::LocalGet(LENGTH),
        W::LocalSet(REMAINING),
        W::Loop(BlockType::Empty),
        W::LocalGet(REMAINING),
        W::I32Const(BUFFER_SIZE),
        W::LocalGet(REMAINING),
        W::I32Const(BUFFER_SIZE),
        W::I32LtU,
        W::Select,
        W::LocalSet(CHUNK),
        W::LocalGet(BUFFER),
        emit::cast(bytes),
        W::I32Const(0),
        W::LocalGet(POSITION),
        W::LocalGet(CHUNK),
        W::I64Const(segment),
        W::Call(linker.import(Import::ResourceCopy)),
        W::LocalGet(STREAM),
        W::LocalGet(BUFFER),
        W::I32Const(0),
        W::LocalGet(CHUNK),
        W::Call(write),
        W::LocalGet(POSITION),
        W::LocalGet(CHUNK),
        W::I32Add,
        W::LocalSet(POSITION),
        W::LocalGet(REMAINING),
        W::LocalGet(CHUNK),
        W::I32Sub,
        W::LocalTee(REMAINING),
        W::BrIf(0),
        W::End,
    ]);
    Ok(())
}

fn response_method<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    emit::virtual_method(class, Class::Response, name, descriptor, linker)
}

fn flag(mask: i32) -> [W<'static>; 5] {
    [
        W::LocalGet(FLAGS),
        W::I32Const(mask),
        W::I32And,
        W::I32Eqz,
        W::I32Eqz,
    ]
}
