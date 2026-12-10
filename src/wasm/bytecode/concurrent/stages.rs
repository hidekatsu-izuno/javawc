//! Built-in stage registration and the guest entry points for Rust completions.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::archive_runtime::{self as abi, Import, future::*},
};

use super::{
    super::{
        Body, Signature, Value,
        classes::OBJECT,
        exceptions::{self, Builtin},
        link::{Linker, NULL_REF},
    },
    Class, PAYLOAD, TASK, cast, get,
};

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Support {
    Watch,
    Invoke,
    Wrap,
    Cancel,
    Tick,
    HttpExecutor,
    Wait,
    WebSocketEvent,
}

impl Support {
    pub const EXPORTS: &'static [(Self, &'static str)] = &[
        (Self::Watch, abi::FUTURE_WATCH),
        (Self::Invoke, abi::FUTURE_ACTION),
        (Self::Wrap, abi::FUTURE_WRAP),
        (Self::Cancel, abi::FUTURE_CANCEL),
        (Self::Tick, abi::FUTURE_TICK),
        (Self::HttpExecutor, abi::FUTURE_HTTP_EXECUTOR),
    ];

    pub fn emit<R: Read + Seek>(self, linker: &mut Linker<R>) -> Result<(Signature, Body)> {
        let reference = Value::Ref(OBJECT);
        let mut code = Vec::new();
        let mut locals = Vec::new();
        let (params, result) = match self {
            Self::HttpExecutor => {
                let http = linker
                    .classes
                    .load_builtin(Builtin::Concurrent(Class::HttpFuture));
                code.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(HeapType::Concrete(http)),
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                code.extend(get(http, HTTP_EXECUTOR, 0));
                code.extend([W::Else, W::RefNull(NULL_REF), W::End]);
                (vec![reference], Some(reference))
            }
            Self::Wait => {
                locals = super::super::http::executor::wait_on_future(linker, &mut code)?;
                (vec![reference, Value::Long], None)
            }
            Self::WebSocketEvent => {
                locals = super::super::http::websocket::frames::event(linker, &mut code)?;
                (vec![Value::Int, reference, reference, Value::Int], None)
            }
            Self::Watch => {
                if linker.classes.target_release() >= 11 {
                    use super::super::http::Class::{WebSocketFuture, WebSocketSendFuture};
                    for class in [WebSocketFuture, WebSocketSendFuture] {
                        let websocket = linker.builtin_instance(Builtin::Http(class));
                        code.extend([
                            W::LocalGet(0),
                            W::RefTestNonNull(HeapType::Concrete(websocket)),
                            W::If(BlockType::Empty),
                            W::LocalGet(0),
                            cast(websocket),
                        ]);
                        code.extend(get(websocket, super::super::http::websocket::TASK, 0));
                        code.extend([
                            W::LocalGet(1),
                            W::Call(linker.import(Import::FutureWatch)),
                            W::I32Const(1),
                            W::Return,
                            W::End,
                        ]);
                    }
                }
                let future = linker
                    .classes
                    .load_builtin(Builtin::Concurrent(Class::Completable));
                let http = linker
                    .classes
                    .load_builtin(Builtin::Concurrent(Class::HttpFuture));
                let handled = linker
                    .classes
                    .load_builtin(Builtin::Concurrent(Class::HandledHttpFuture));
                code.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(HeapType::Concrete(http)),
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(0),
                    cast(future),
                ]);
                code.extend(get(http, TASK, 0));
                code.extend([
                    W::LocalGet(1),
                    W::Call(linker.import(Import::FutureWatch)),
                    W::I32Const(1),
                    W::Else,
                    W::LocalGet(0),
                    W::RefTestNonNull(HeapType::Concrete(handled)),
                    W::End,
                ]);
                (vec![reference, Value::Int], Some(Value::Int))
            }
            Self::Invoke => {
                action(linker, &mut code)?;
                (
                    vec![Value::Int, reference, reference, reference],
                    Some(reference),
                )
            }
            Self::Wrap => {
                let exception = linker.exception(Builtin::CompletionException);
                code.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(HeapType::Concrete(exception)),
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Return,
                    W::End,
                ]);
                exceptions::wrap_cause(exception, 0, linker, &mut code)?;
                (vec![reference], Some(reference))
            }
            Self::Cancel => {
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(1),
                    W::Call(method(
                        Class::Completable.name(),
                        "cancel",
                        "(Z)Z",
                        false,
                        linker,
                    )?),
                    W::Drop,
                ]);
                (vec![reference], None)
            }
            Self::Tick => {
                code.extend([
                    W::I64Const(0),
                    W::Call(linker.import(Import::FutureEvents)),
                    W::Drop,
                ]);
                (Vec::new(), None)
            }
        };
        code.push(W::End);
        Ok((Signature { params, result }, Body::new(locals, code)))
    }
}

pub(super) fn attach<R: Read + Seek>(
    kind: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    linker.future_refresh();
    for &(support, _) in Support::EXPORTS {
        linker.future_support(support);
    }
    let target = linker.builtin_instance(Builtin::Concurrent(Class::Completable));
    let node = linker.builtin_instance(Builtin::Concurrent(Class::Listener));
    code.extend([
        W::StructNewDefault(target),
        W::LocalSet(2),
        W::RefNull(NULL_REF),
        W::LocalGet(0),
        W::LocalGet(2),
        W::LocalGet(1),
        W::I32Const(kind),
        W::StructNew(node),
        W::Call(linker.import(Import::FutureAttach)),
        W::LocalGet(2),
    ]);
}

pub(in crate::wasm::bytecode) fn attach_http_handler<R: Read + Seek>(
    exchange: u32,
    handler: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    linker.future_refresh();
    for &(support, _) in Support::EXPORTS {
        linker.future_support(support);
    }
    let target = linker.builtin_instance(Builtin::Concurrent(Class::HandledHttpFuture));
    let listener = linker.builtin_instance(Builtin::Concurrent(Class::Listener));
    code.extend([
        W::RefNull(NULL_REF),
        W::LocalGet(exchange),
        W::StructNewDefault(target),
        W::LocalTee(exchange),
        W::LocalGet(handler),
        W::I32Const(HTTP_HANDLER),
        W::StructNew(listener),
        W::Call(linker.import(Import::FutureAttach)),
    ]);
}

fn action<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    if linker.classes.target_release() >= 11 {
        crate::wasm::bytecode::http::handled::stage_actions(linker, code)?;
    }
    let function = method(
        "java/util/function/Function",
        "apply",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        true,
        linker,
    )?;
    let stage = method(
        Class::Stage.name(),
        "toCompletableFuture",
        "()Ljava/util/concurrent/CompletableFuture;",
        true,
        linker,
    )?;
    let stage_type = linker
        .classes
        .load_builtin(Builtin::Concurrent(Class::Stage));
    let accept = method(
        "java/util/function/Consumer",
        "accept",
        "(Ljava/lang/Object;)V",
        true,
        linker,
    )?;
    let run = method("java/lang/Runnable", "run", "()V", true, linker)?;
    let handle = method(
        "java/util/function/BiFunction",
        "apply",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        true,
        linker,
    )?;
    let observe = method(
        "java/util/function/BiConsumer",
        "accept",
        "(Ljava/lang/Object;Ljava/lang/Object;)V",
        true,
        linker,
    )?;
    let suppress = method(
        "java/lang/Throwable",
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        false,
        linker,
    )?;
    for (kind, call, args, returns_object) in [
        (APPLY, function, &[1, 2][..], true),
        (COMPOSE, function, &[1, 2][..], true),
        (RECOVER, function, &[1, 3][..], true),
        (RECOVER_COMPOSE, function, &[1, 3][..], true),
        (ACCEPT, accept, &[1, 2][..], false),
        (RUN, run, &[1][..], false),
        (HANDLE, handle, &[1, 2, 3][..], true),
        (OBSERVE, observe, &[1, 2, 3][..], false),
        (SUPPRESS, suppress, &[1, 3][..], false),
    ] {
        code.extend([
            W::LocalGet(0),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        code.extend(args.iter().copied().map(W::LocalGet));
        code.push(W::Call(call));
        if matches!(kind, COMPOSE | RECOVER_COMPOSE) {
            linker.checked_cast(stage_type, 1, code);
            code.push(W::Call(stage));
            exceptions::check_nonnull(code, 1, linker.exception(Builtin::NullPointerException));
        }
        if !returns_object {
            code.push(W::RefNull(NULL_REF));
        }
        code.extend([W::Return, W::End]);
    }
    code.push(W::Unreachable);
    Ok(())
}

fn method<R: Read + Seek>(
    class: &str,
    name: &str,
    descriptor: &str,
    interface: bool,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let reference = MethodRef {
        class: class.into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(OBJECT, &reference, interface)?.0)
}
