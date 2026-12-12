//! Map-backed HttpResponse.PushPromiseHandler.
use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use super::{Class, emit::nonnull, upload::virtual_call};
use crate::wasm::bytecode::{concat, documents::field, exceptions::PAYLOAD, link::Linker};

pub(super) fn apply<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let uri = virtual_call(
        linker,
        Class::Request.name(),
        "uri",
        "()Ljava/net/URI;",
        false,
    )?;
    let host = virtual_call(
        linker,
        Class::Uri.name(),
        "getHost",
        "()Ljava/lang/String;",
        false,
    )?;
    let scheme = virtual_call(
        linker,
        Class::Uri.name(),
        "getScheme",
        "()Ljava/lang/String;",
        false,
    )?;
    let port = virtual_call(linker, Class::Uri.name(), "getPort", "()I", false)?;
    let equals = virtual_call(
        linker,
        "java/lang/String",
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        false,
    )?;
    for request in [1, 2] {
        nonnull(request, linker, code);
        code.extend([W::LocalGet(request), W::Call(uri), W::LocalSet(request + 3)]);
    }
    // Reuse the host slots for the schemes needed to resolve implicit ports.
    const PART: u32 = 6;
    for getter in [host, scheme] {
        for i in 0..2 {
            nonnull(4 + i, linker, code);
            code.extend([W::LocalGet(4 + i), W::Call(getter), W::LocalSet(PART + i)]);
        }
        nonnull(PART, linker, code);
        code.extend([
            W::LocalGet(PART),
            W::LocalGet(PART + 1),
            W::Call(equals),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
    }
    for i in 0..2 {
        code.extend([
            W::LocalGet(4 + i),
            W::Call(port),
            W::LocalTee(8 + i),
            W::I32Const(-1),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(443),
            W::I32Const(80),
            W::Call(concat::word("https", linker)),
            W::LocalGet(PART + i),
            W::Call(equals),
            W::Select,
            W::LocalSet(8 + i),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(8),
        W::LocalGet(9),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);

    // Run both callbacks before touching the map, preserving Java exception order.
    let apply = virtual_call(
        linker,
        "java/util/function/Function",
        "apply",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        true,
    )?;
    field(class, 0, 0, code);
    code.push(W::LocalSet(4));
    for (callback, argument, result) in [
        (4, 2, Class::Handler.name()),
        (3, 5, "java/util/concurrent/CompletableFuture"),
    ] {
        nonnull(callback, linker, code);
        code.extend([W::LocalGet(callback), W::LocalGet(argument), W::Call(apply)]);
        let target = linker.classes.load(result)?;
        linker.checked_cast(target, 5, code);
        code.push(W::LocalSet(5));
    }
    field(class, 1, 0, code);
    code.push(W::LocalSet(4));
    nonnull(4, linker, code);
    code.extend([
        W::LocalGet(4),
        W::LocalGet(2),
        W::LocalGet(5),
        W::Call(virtual_call(
            linker,
            "java/util/concurrent/ConcurrentMap",
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            true,
        )?),
        W::Drop,
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}

pub(super) fn callback<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(
    crate::wasm::bytecode::Signature,
    crate::wasm::bytecode::Body,
)> {
    use crate::wasm::bytecode::{Body, Signature, Value, classes::OBJECT};
    let apply = virtual_call(
        linker,
        Class::PushPromiseHandler.name(),
        "applyPushPromise",
        "(Ljava/net/http/HttpRequest;Ljava/net/http/HttpRequest;Ljava/util/function/Function;)V",
        true,
    )?;
    Ok((
        Signature {
            params: vec![Value::Ref(OBJECT); 4],
            result: None,
        },
        Body::new(
            [],
            vec![
                W::LocalGet(0),
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(3),
                W::Call(apply),
                W::End,
            ],
        ),
    ))
}
