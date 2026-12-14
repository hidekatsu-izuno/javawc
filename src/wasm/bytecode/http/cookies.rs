//! CookieHandler callbacks invoked on the Java store for each HTTP exchange.

#[path = "cookies_legacy.rs"]
mod legacy;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W};

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        Body, Signature, Value,
        classes::OBJECT,
        concat,
        exceptions::{self, Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
        standard,
    },
};

use super::{
    Class,
    emit::{cast, empty_array, instance, nonnull},
    headers::factory::new_collection,
    upload::virtual_call,
};

pub(super) const GET: &str = "(Ljava/net/URI;Ljava/util/Map;)Ljava/util/Map;";
pub(super) const PUT: &str = "(Ljava/net/URI;Ljava/util/Map;)V";

pub(super) fn callback<R: Read + Seek>(
    is_legacy: bool,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const URI: u32 = 4;
    const MAP: u32 = 5;
    const PAIRS: u32 = 6;
    const ENTRIES: u32 = 7;
    const ENTRY: u32 = 8;
    const NAME: u32 = 9;
    const VALUES: u32 = 10;
    const VALUE: u32 = 11;
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let pairs = linker.classes.load("[[C")?;
    let headers = if is_legacy {
        OBJECT
    } else {
        instance(Class::Headers, linker)
    };
    let uri = linker.call(
        0,
        &MethodRef {
            class: Class::Uri.name().into(),
            name: "create".into(),
            descriptor: "(Ljava/lang/String;)Ljava/net/URI;".into(),
        },
        false,
    )?;
    let handler = Class::CookieHandler.name();
    let get = virtual_call(linker, handler, "get", GET, false)?;
    let put = virtual_call(linker, handler, "put", PUT, false)?;
    let entries = virtual_call(
        linker,
        "java/util/Map",
        "entrySet",
        "()Ljava/util/Set;",
        true,
    )?;
    let iterator = virtual_call(
        linker,
        "java/util/Collection",
        "iterator",
        "()Ljava/util/Iterator;",
        true,
    )?;
    let has_next = virtual_call(linker, "java/util/Iterator", "hasNext", "()Z", true)?;
    let next = virtual_call(
        linker,
        "java/util/Iterator",
        "next",
        "()Ljava/lang/Object;",
        true,
    )?;
    let key = virtual_call(
        linker,
        "java/util/Map$Entry",
        "getKey",
        "()Ljava/lang/Object;",
        true,
    )?;
    let value = virtual_call(
        linker,
        "java/util/Map$Entry",
        "getValue",
        "()Ljava/lang/Object;",
        true,
    )?;
    let add = virtual_call(
        linker,
        "java/util/ArrayList",
        "add",
        "(Ljava/lang/Object;)Z",
        false,
    )?;
    let to_array = virtual_call(
        linker,
        "java/util/ArrayList",
        "toArray",
        "([Ljava/lang/Object;)[Ljava/lang/Object;",
        false,
    )?;
    let equals = virtual_call(
        linker,
        "java/lang/String",
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        false,
    )?;
    let (list, constructor) = new_collection(
        headers,
        crate::wasm::bytecode::collections::Class::ArrayList,
        linker,
    )?;

    let mut code = vec![
        W::LocalGet(1),
        cast(chars),
        W::StructNew(string),
        W::Call(uri),
        W::LocalSet(URI),
    ];
    if is_legacy {
        legacy::map(linker, &mut code)?;
    } else {
        let map = virtual_call(
            linker,
            Class::Headers.name(),
            "map",
            "()Ljava/util/Map;",
            false,
        )?;
        code.extend([
            W::LocalGet(2),
            W::RefNull(NULL_REF),
            W::StructNew(headers),
            W::Call(map),
        ]);
    }
    code.extend([W::LocalSet(MAP), W::LocalGet(3), W::If(BlockType::Empty)]);
    let wrap = !is_legacy && linker.classes.target_release() >= 25;
    if wrap {
        exceptions::open_catch(&mut code);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(URI),
        W::LocalGet(MAP),
        W::Call(put),
        W::RefNull(NULL_REF),
        W::Return,
    ]);
    if wrap {
        response_filter_failure(MAP, linker, &mut code)?;
    }
    code.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(URI),
        W::LocalGet(MAP),
        W::Call(get),
        W::LocalSet(MAP),
    ]);
    nonnull(MAP, linker, &mut code);
    code.extend([
        W::StructNewDefault(list),
        W::LocalTee(PAIRS),
        W::Call(constructor),
        W::LocalGet(MAP),
        W::Call(entries),
        W::Call(iterator),
        W::LocalSet(ENTRIES),
    ]);
    iterate(ENTRIES, has_next, next, &mut code);
    code.extend([W::LocalSet(ENTRY), W::LocalGet(ENTRY), W::Call(key)]);
    linker.checked_cast(string, NAME, &mut code);
    code.push(W::LocalSet(NAME));
    nonnull(NAME, linker, &mut code);

    for name in ["Cookie", "Cookie2"] {
        code.extend([
            W::LocalGet(NAME),
            W::Call(concat::word(name, linker)),
            W::Call(equals),
        ]);
    }
    code.extend([
        W::I32Or,
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(ENTRY),
        W::Call(value),
        W::LocalTee(VALUES),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(VALUES),
        W::Call(iterator),
        W::LocalSet(VALUES),
    ]);
    iterate(VALUES, has_next, next, &mut code);
    linker.checked_cast(string, VALUE, &mut code);
    code.push(W::LocalSet(VALUE));
    nonnull(VALUE, linker, &mut code);
    for field in [NAME, VALUE] {
        code.push(W::LocalGet(PAIRS));
        code.extend(standard::text(field, string, chars));
        code.extend([W::Call(add), W::Drop]);
    }
    for _ in 0..2 {
        code.extend([W::Br(0), W::End, W::End]);
    }
    code.extend([
        W::LocalGet(PAIRS),
        empty_array(pairs),
        W::Call(to_array),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![
                Value::Ref(OBJECT),
                Value::Ref(OBJECT),
                Value::Ref(OBJECT),
                Value::Int,
            ],
            result: Some(Value::Ref(OBJECT)),
        },
        Body::new(
            [PAYLOAD; 8]
                .into_iter()
                .chain(is_legacy.then_some(wasm_encoder::ValType::I32)),
            code,
        ),
    ))
}

// OpenJDK 25 MultiExchange wraps non-I/O failures from response filters
// in IOException(Throwable) before completing the exchange future.
pub(super) fn response_filter_failure<R: Read + Seek>(
    cause: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    exceptions::close_catch(code);
    let io = linker.exception(Builtin::IOException);
    code.extend([
        W::LocalTee(cause),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(io)),
        W::If(BlockType::Empty),
        W::LocalGet(cause),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    exceptions::wrap_cause(io, cause, linker, code)?;
    code.push(W::Throw(exceptions::TAG));
    Ok(())
}

pub(super) fn io_error<R: Read + Seek>(linker: &mut Linker<R>) -> (Signature, Body) {
    let io = linker.exception(Builtin::IOException);
    (
        Signature {
            params: vec![Value::Ref(OBJECT)],
            result: Some(Value::Int),
        },
        Body::new(
            [],
            vec![
                W::LocalGet(0),
                W::RefTestNonNull(wasm_encoder::HeapType::Concrete(io)),
                W::End,
            ],
        ),
    )
}

fn iterate(local: u32, has_next: u32, next: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(local),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(local),
        W::Call(next),
    ]);
}
