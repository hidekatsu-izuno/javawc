//! Build request headers from pairs and copy requests through their public API.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        concat,
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
    },
};

use super::{
    Class, HEADERS, OPTIONAL, REQUEST_BUILDER, REQUEST_HEADER, REQUEST_METHOD, REQUEST_TIMEOUT,
    REQUEST_URI, STRING, URI,
    emit::{cast, get, instance, nonnull},
    upload::virtual_call,
};

const FILTER: &str = "(Ljava/util/Map;Ljava/util/function/BiPredicate;)Ljava/net/http/HttpHeaders;";
const SET_VERSION: &str = "(Ljava/net/http/HttpClient$Version;)Ljava/net/http/HttpRequest$Builder;";
const BYTE_BODY: &str = "()Ljava/net/http/HttpRequest$BodyPublisher;";

// Materialize the wire pairs and immutable Java view together. The builder
// keeps original String references, so each build performs its own trim.
pub(super) fn snapshot_headers<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::{
        archive_runtime::{Import, http_layout::*},
        bytecode::collections::{self, Class as Collection},
    };
    use super::emit::empty_array;

    const WIRE: u32 = 1;
    const ENTRIES: u32 = 2;
    const VIEWS: u32 = 3;
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let pairs = linker.classes.load("[[C")?;
    let list = linker.builtin_instance(Builtin::Collections(Collection::ImmutableList));
    code.extend(get(class, REQUEST_HEADERS, 0));
    code.extend([
        cast(objects),
        W::ArrayLen,
        W::If(BlockType::Empty),
    ]);
    code.extend(get(class, REQUEST_HEADERS, 0));
    code.extend([cast(objects), empty_array(pairs)]);
    collections::snapshot_list(linker, code, |_, code| {
        code.push(empty_array(objects));
        Ok(())
    })?;
    code.extend([
        cast(list),
        W::Call(linker.import(Import::BuildHttpRequestHeaders)),
        W::LocalSet(ENTRIES),
        W::LocalSet(WIRE),
        W::I32Const((REQUEST_VERSION - REQUEST_PUBLISHER + 1) as i32),
        W::ArrayNewDefault(objects),
        W::LocalTee(VIEWS),
        cast(objects),
        W::I32Const((REQUEST_HEADERS - REQUEST_PUBLISHER) as i32),
        W::LocalGet(WIRE),
        W::LocalGet(ENTRIES),
        W::StructNew(instance(Class::Headers, linker)),
        W::ArraySet(objects),
        W::Else,
        empty_array(pairs),
        W::LocalSet(WIRE),
        W::End,
    ]);
    Ok(())
}

pub(super) fn copy<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BUILDER: u32 = 2;
    const FIELDS: u32 = 3;
    const INDEX: u32 = 4;
    const VALUE: u32 = 5;
    const METHOD: u32 = 6;
    const ITEM: u32 = 7;
    let request = Class::Request.name();
    let headers = Class::Headers.name();
    let address = virtual_call(linker, request, "uri", URI, false)?;
    let create = linker.call(class, &method(request, "newBuilder", REQUEST_URI), false)?;
    let expect = virtual_call(linker, request, "expectContinue", "()Z", false)?;
    let set_expect = builder_call(
        linker,
        "expectContinue",
        "(Z)Ljava/net/http/HttpRequest$Builder;",
    )?;
    let fields = virtual_call(linker, request, "headers", HEADERS, false)?;
    let map = virtual_call(linker, headers, "map", "()Ljava/util/Map;", false)?;
    let filter = linker.call(class, &method(headers, "of", FILTER), false)?;
    let header = builder_call(linker, "header", REQUEST_HEADER)?;
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let size = virtual_call(linker, "java/util/List", "size", "()I", true)?;
    let item = virtual_call(linker, "java/util/List", "get", "(I)Ljava/lang/Object;", true)?;
    let fields_type = instance(Class::Headers, linker);
    let optional = instance(Class::Optional, linker);

    nonnull(0, linker, code);
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(0),
        W::Call(address),
        W::Call(create),
        W::LocalTee(BUILDER),
        W::LocalGet(0),
        W::Call(expect),
        W::Call(set_expect),
        W::Drop,
        W::LocalGet(0),
        W::Call(fields),
        W::Call(map),
        W::LocalGet(1),
        W::Call(filter),
        W::LocalSet(FIELDS),
    ]);
    // HttpHeaders.of just created this snapshot. Its view slot still holds
    // the sorted String/List entries, or null for the shared empty headers.
    code.extend(get(fields_type, 1, FIELDS));
    code.extend([
        W::LocalTee(FIELDS),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    iterate(FIELDS, objects, INDEX, code);
    array_value(FIELDS, objects, INDEX, 1, code);
    code.extend([
        W::LocalSet(VALUE),
        W::I32Const(0),
        W::LocalSet(ITEM),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITEM),
        W::LocalGet(VALUE),
        W::Call(size),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(BUILDER),
    ]);
    array_value(FIELDS, objects, INDEX, 0, code);
    code.extend([
        W::LocalGet(VALUE),
        W::LocalGet(ITEM),
        W::Call(item),
        W::Call(header),
        W::Drop,
        W::LocalGet(ITEM),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(ITEM),
        W::Br(0),
        W::End,
        W::End,
    ]);
    step(INDEX, code);
    code.push(W::End);

    for (getter, setter) in [("version", SET_VERSION), ("timeout", REQUEST_TIMEOUT)] {
        let read = virtual_call(linker, request, getter, OPTIONAL, false)?;
        let write = builder_call(linker, getter, setter)?;
        code.extend([W::LocalGet(0), W::Call(read), W::LocalSet(VALUE)]);
        nonnull(VALUE, linker, code);
        code.extend(get(optional, 0, VALUE));
        code.extend([
            W::LocalTee(VALUE),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(BUILDER),
            W::LocalGet(VALUE),
            W::Call(write),
            W::Drop,
            W::End,
        ]);
    }

    let request_method = virtual_call(linker, request, "method", STRING, false)?;
    let publisher = virtual_call(linker, request, "bodyPublisher", OPTIONAL, false)?;
    let set_method = builder_call(linker, "method", REQUEST_METHOD)?;
    code.extend([
        W::LocalGet(0),
        W::Call(request_method),
        W::LocalSet(METHOD),
        W::LocalGet(0),
        W::Call(publisher),
        W::LocalSet(VALUE),
    ]);
    nonnull(VALUE, linker, code);
    code.extend(get(optional, 0, VALUE));
    code.extend([W::LocalTee(VALUE), W::RefIsNull, W::If(BlockType::Empty)]);
    nonnull(METHOD, linker, code);
    let equals = virtual_call(
        linker,
        Builtin::String.name(),
        "equals",
        "(Ljava/lang/Object;)Z",
        false,
    )?;
    for name in ["GET", "DELETE", "HEAD"] {
        if name == "HEAD" && linker.classes.target_release() < 18 {
            continue;
        }
        code.extend([
            W::LocalGet(METHOD),
            W::Call(concat::word(name, linker)),
            W::Call(equals),
            W::If(BlockType::Empty),
            W::LocalGet(BUILDER),
            W::Call(builder_call(linker, name, REQUEST_BUILDER)?),
            W::Return,
            W::End,
        ]);
    }
    let empty = linker.call(
        class,
        &method(Class::Publishers.name(), "noBody", BYTE_BODY),
        false,
    )?;
    code.extend([
        W::Call(empty),
        W::LocalSet(VALUE),
        W::End,
        W::LocalGet(BUILDER),
        W::LocalGet(METHOD),
        W::LocalGet(VALUE),
        W::Call(set_method),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, ValType::I32])
}

pub(super) fn add_pairs<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PAIRS: u32 = 1;
    const LENGTH: u32 = 2;
    const INDEX: u32 = 3;
    const MESSAGE: u32 = 4;
    let array = linker.classes.load("[Ljava/lang/String;")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let add = builder_call(linker, "header", REQUEST_HEADER)?;
    nonnull(PAIRS, linker, code);
    code.extend([
        W::LocalGet(PAIRS),
        cast(array),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::I32Eqz,
        W::LocalGet(LENGTH),
        W::I32Const(1),
        W::I32And,
        W::I32Or,
        W::If(BlockType::Empty),
        W::Call(concat::word("wrong number, ", linker)),
        W::LocalGet(LENGTH),
        W::I64ExtendI32U,
        W::Call(linker.integral_chars()),
        cast(chars),
        W::StructNew(string),
        W::Call(concat::word(", of parameters", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(MESSAGE),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(MESSAGE),
        code,
    );
    code.push(W::End);
    iterate(PAIRS, array, INDEX, code);
    code.push(W::LocalGet(0));
    for offset in [0, 1] {
        array_value(PAIRS, array, INDEX, offset, code);
    }
    code.extend([W::Call(add), W::Drop]);
    step(INDEX, code);
    code.push(W::LocalGet(0));
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD])
}

fn iterate(array: u32, class: u32, index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(array),
        cast(class),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
    ]);
}

fn array_value(array: u32, class: u32, index: u32, offset: i32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(array), cast(class), W::LocalGet(index)]);
    if offset != 0 {
        code.extend([W::I32Const(offset), W::I32Add]);
    }
    code.push(W::ArrayGet(class));
}

fn step(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

fn builder_call<R: Read + Seek>(
    linker: &mut Linker<R>,
    name: &str,
    descriptor: &str,
) -> Result<u32> {
    virtual_call(linker, Class::RequestBuilder.name(), name, descriptor, true)
}

fn method(class: &str, name: &str, descriptor: &str) -> MethodRef {
    MethodRef {
        class: class.into(),
        name: name.into(),
        descriptor: descriptor.into(),
    }
}
