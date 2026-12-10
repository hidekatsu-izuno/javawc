//! Concatenate request-body publishers with one active child subscription.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        Body, concat,
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::{Linker, NULL_REF},
    },
};

use super::{
    Class,
    emit::{cast, get, instance, nonnull},
    upload::virtual_call,
};

const ARRAY: &str = "[Ljava/net/http/HttpRequest$BodyPublisher;";
const FACTORY: &str =
    "([Ljava/net/http/HttpRequest$BodyPublisher;)Ljava/net/http/HttpRequest$BodyPublisher;";
const DRAIN: &str = "(Ljdk/internal/net/http/RequestPublishers$AggregateSubscription;)V";
const SUBSCRIBE: &str = "(Ljava/util/concurrent/Flow$Subscriber;)V";
const ON_SUBSCRIBE: &str = "(Ljava/util/concurrent/Flow$Subscription;)V";
const ON_NEXT: &str = "(Ljava/lang/Object;)V";
const ON_ERROR: &str = "(Ljava/lang/Throwable;)V";
const VOID: &str = "()V";
const REQUEST: &str = "(J)V";

const SUBSCRIBER: u32 = 0;
const PARTS: u32 = 1;
const CHILD: u32 = 2;
const FAILURE: u32 = 3;
const INDEX: u32 = 4;
const FLAGS: u32 = 5;
const DEMAND: u32 = 6;
const REQUESTED: u32 = 7;

const ACTIVE: i32 = 1;
const DRAINING: i32 = 2;
const ENDED: i32 = 4;

pub(super) const SUBSCRIPTION_FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I64,
    ValType::I64,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create,
    Length,
    Subscribe,
    Request,
    Cancel,
    ChildSubscribed,
    ChildNext,
    ChildError,
    ChildComplete,
    Drain,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Publishers, "concat", FACTORY) => Self::Create,
        (Class::AggregatePublisher, "contentLength", "()J") => Self::Length,
        (Class::AggregatePublisher, "subscribe", SUBSCRIBE) => Self::Subscribe,
        (Class::AggregateSubscription, "request", REQUEST) => Self::Request,
        (Class::AggregateSubscription, "cancel", VOID) => Self::Cancel,
        (Class::AggregateSubscription, "onSubscribe", ON_SUBSCRIBE) => Self::ChildSubscribed,
        (Class::AggregateSubscription, "onNext", ON_NEXT) => Self::ChildNext,
        (Class::AggregateSubscription, "onError", ON_ERROR) => Self::ChildError,
        (Class::AggregateSubscription, "onComplete", VOID) => Self::ChildComplete,
        (Class::AggregateSubscription, "drain", DRAIN) => Self::Drain,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Create => create(class, linker, &mut code)?,
            Self::Length => length(class, linker, &mut code)?,
            Self::Subscribe => {
                nonnull(1, linker, &mut code);
                code.extend([W::LocalGet(1), W::LocalGet(1)]);
                code.extend(get(class, 0, 0));
                code.extend([
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::I32Const(0),
                    W::I32Const(0),
                    W::I64Const(0),
                    W::I64Const(0),
                    W::StructNew(instance(Class::AggregateSubscription, linker)),
                    W::Call(subscriber(linker, "onSubscribe", ON_SUBSCRIBE)?),
                ]);
                Vec::new()
            }
            Self::Request => request(class, linker, &mut code)?,
            Self::Cancel => {
                flags(class, ENDED, &mut code);
                return_when(&mut code);
                stop(class, true, 1, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::ChildSubscribed => {
                nonnull(1, linker, &mut code);
                flags(class, ENDED, &mut code);
                flags(class, ACTIVE, &mut code);
                code.extend([W::I32Eqz, W::I32Or]);
                code.extend(get(class, CHILD, 0));
                code.extend([
                    W::RefIsNull,
                    W::I32Eqz,
                    W::I32Or,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(subscription(linker, "cancel", VOID)?),
                    W::Return,
                    W::End,
                ]);
                set(class, CHILD, W::LocalGet(1), &mut code);
                call_drain(linker, &mut code)?;
                Vec::new()
            }
            Self::ChildNext => child_next(class, linker, &mut code)?,
            Self::ChildError => {
                nonnull(1, linker, &mut code);
                flags(class, ENDED, &mut code);
                return_when(&mut code);
                set(class, CHILD, W::RefNull(NULL_REF), &mut code);
                set(class, FAILURE, W::LocalGet(1), &mut code);
                call_drain(linker, &mut code)?;
                Vec::new()
            }
            Self::ChildComplete => {
                flags(class, ENDED, &mut code);
                return_when(&mut code);
                set(class, CHILD, W::RefNull(NULL_REF), &mut code);
                set(class, REQUESTED, W::I64Const(0), &mut code);
                mark(class, 0, ACTIVE, &mut code);
                call_drain(linker, &mut code)?;
                Vec::new()
            }
            Self::Drain => drain(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn create<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LENGTH: u32 = 1;
    const OFFSET: u32 = 2;
    const VALUE: u32 = 3;
    let array = linker.classes.load(ARRAY)?;
    let empty = linker.call(
        class,
        &MethodRef {
            class: Class::Publishers.name().into(),
            name: "noBody".into(),
            descriptor: "()Ljava/net/http/HttpRequest$BodyPublisher;".into(),
        },
        false,
    )?;
    nonnull(0, linker, code);
    code.extend([
        W::LocalGet(0),
        cast(array),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(empty),
        W::Return,
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(OFFSET),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        cast(array),
        W::LocalGet(OFFSET),
        W::ArrayGet(array),
        W::LocalSet(VALUE),
    ]);
    nonnull(VALUE, linker, code);
    code.extend([
        W::LocalGet(LENGTH),
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        W::Return,
        W::End,
        W::LocalGet(OFFSET),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(OFFSET),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(LENGTH),
        W::ArrayNewDefault(array),
        W::LocalTee(VALUE),
        cast(array),
        W::I32Const(0),
        W::LocalGet(0),
        cast(array),
        W::I32Const(0),
        W::LocalGet(LENGTH),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(VALUE),
        W::StructNew(instance(Class::AggregatePublisher, linker)),
    ]);
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD])
}

fn length<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ARRAY_LOCAL: u32 = 1;
    const OFFSET: u32 = 2;
    const TOTAL: u32 = 3;
    const NEXT: u32 = 4;
    const SUM: u32 = 5;
    let array = linker.classes.load(ARRAY)?;
    let length = virtual_call(
        linker,
        Class::Publisher.name(),
        "contentLength",
        "()J",
        true,
    )?;
    code.extend(get(class, 0, 0));
    code.extend([
        W::LocalSet(ARRAY_LOCAL),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(OFFSET),
        W::LocalGet(ARRAY_LOCAL),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ARRAY_LOCAL),
        cast(array),
        W::LocalGet(OFFSET),
        W::ArrayGet(array),
        W::Call(length),
        W::LocalSet(NEXT),
        W::LocalGet(TOTAL),
        W::LocalGet(NEXT),
        W::I64Add,
        W::LocalSet(SUM),
        W::I64Const(-1),
        W::LocalGet(SUM),
        W::LocalGet(TOTAL),
        W::LocalGet(NEXT),
        W::I64Or,
        W::LocalGet(SUM),
        W::I64Or,
        W::I64Const(0),
        W::I64LtS,
        W::Select,
        W::LocalSet(TOTAL),
        W::LocalGet(OFFSET),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(OFFSET),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TOTAL),
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I64,
        ValType::I64,
        ValType::I64,
    ])
}

fn request<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TOTAL: u32 = 2;
    const MESSAGE: u32 = 3;
    flags(class, ENDED, code);
    return_when(code);
    code.extend([
        W::LocalGet(1),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
    ]);
    code.extend([W::LocalGet(0), cast(class)]);
    invalid_demand(1, MESSAGE, linker, code)?;
    code.extend([put(class, FAILURE), W::Else, W::LocalGet(0), cast(class)]);
    code.extend(get(class, DEMAND, 0));
    code.extend([
        W::LocalGet(1),
        W::I64Add,
        W::LocalSet(TOTAL),
        W::I64Const(i64::MAX),
        W::LocalGet(TOTAL),
        W::LocalGet(TOTAL),
        W::I64Const(0),
        W::I64LtS,
        W::Select,
        put(class, DEMAND),
        W::End,
    ]);
    call_drain(linker, code)?;
    Ok(vec![ValType::I64, PAYLOAD])
}

fn child_next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    flags(class, ENDED, code);
    return_when(code);
    nonnull(1, linker, code);
    code.extend(get(class, REQUESTED, 0));
    code.extend([
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
    ]);
    let error = linker.exception(Builtin::IllegalStateException);
    let message = concat::word("publisher sent a buffer without demand", linker);
    code.extend(exceptions::new_throwable(
        error,
        W::RefNull(NULL_REF),
        W::Call(message),
        false,
    ));
    code.push(put(class, FAILURE));
    call_drain(linker, code)?;
    code.extend([W::Return, W::End]);
    for field in [DEMAND, REQUESTED] {
        code.extend([W::LocalGet(0), cast(class)]);
        code.extend(get(class, field, 0));
        code.extend([W::I64Const(1), W::I64Sub, put(class, field)]);
    }
    flags(class, DRAINING, code);
    code.push(W::LocalSet(2));
    mark(class, DRAINING, 0, code);
    exceptions::open_catch(code);
    code.extend(get(class, SUBSCRIBER, 0));
    code.extend([
        W::LocalGet(1),
        W::Call(subscriber(linker, "onNext", ON_NEXT)?),
    ]);
    code.extend([W::LocalGet(2), W::I32Eqz, W::If(BlockType::Empty)]);
    mark(class, 0, DRAINING, code);
    call_drain(linker, code)?;
    code.extend([W::End, W::Return]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(1));
    flags(class, ENDED, code);
    return_when(code);
    set(class, FAILURE, W::LocalGet(1), code);
    code.extend([W::LocalGet(2), W::I32Eqz, W::If(BlockType::Empty)]);
    mark(class, 0, DRAINING, code);
    call_drain(linker, code)?;
    code.push(W::End);
    Ok(vec![ValType::I32])
}

fn drain<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const VALUE: u32 = 1;
    const ARRAY_LOCAL: u32 = 2;
    const OFFSET: u32 = 3;
    const AMOUNT: u32 = 4;
    const CANCELLING: u32 = 5;
    let array = linker.classes.load(ARRAY)?;
    let subscribe = virtual_call(
        linker,
        Class::FlowPublisher.name(),
        "subscribe",
        SUBSCRIBE,
        true,
    )?;
    let request = subscription(linker, "request", REQUEST)?;
    let on_error = subscriber(linker, "onError", ON_ERROR)?;
    let on_complete = subscriber(linker, "onComplete", VOID)?;
    flags(class, ENDED | DRAINING, code);
    return_when(code);
    mark(class, DRAINING, 0, code);
    exceptions::open_catch(code);
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    flags(class, ENDED, code);
    code.push(W::BrIf(1));
    code.extend(get(class, FAILURE, 0));
    code.extend([
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    stop(class, true, CANCELLING, linker, code)?;
    code.extend(get(class, SUBSCRIBER, 0));
    code.extend([W::LocalGet(VALUE), W::Call(on_error), W::Br(2), W::End]);

    flags(class, ACTIVE, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(get(class, PARTS, 0));
    code.extend([
        W::LocalSet(ARRAY_LOCAL),
        W::LocalGet(ARRAY_LOCAL),
        cast(array),
        W::ArrayLen,
    ]);
    code.extend(get(class, INDEX, 0));
    code.extend([W::LocalTee(OFFSET), W::I32Eq, W::If(BlockType::Empty)]);
    stop(class, false, CANCELLING, linker, code)?;
    code.extend(get(class, SUBSCRIBER, 0));
    code.extend([
        W::Call(on_complete),
        W::Br(3),
        W::End,
        W::LocalGet(0),
        cast(class),
    ]);
    code.extend([
        W::LocalGet(OFFSET),
        W::I32Const(1),
        W::I32Add,
        put(class, INDEX),
    ]);
    mark(class, ACTIVE, 0, code);
    code.extend([
        W::LocalGet(ARRAY_LOCAL),
        cast(array),
        W::LocalGet(OFFSET),
        W::ArrayGet(array),
        W::LocalGet(0),
        W::Call(subscribe),
        W::Br(1),
        W::End,
    ]);

    code.extend(get(class, CHILD, 0));
    code.extend([W::LocalTee(VALUE), W::RefIsNull, W::BrIf(1)]);
    code.extend(get(class, DEMAND, 0));
    code.extend(get(class, REQUESTED, 0));
    code.extend([
        W::I64Sub,
        W::LocalTee(AMOUNT),
        W::I64Eqz,
        W::BrIf(1),
        W::LocalGet(0),
        cast(class),
    ]);
    code.extend(get(class, DEMAND, 0));
    code.extend([
        put(class, REQUESTED),
        W::LocalGet(VALUE),
        W::LocalGet(AMOUNT),
        W::Call(request),
        W::Br(0),
        W::End,
        W::End,
    ]);
    mark(class, 0, DRAINING, code);
    code.push(W::Return);
    exceptions::close_catch(code);
    code.push(W::LocalSet(VALUE));
    flags(class, ENDED, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        W::Throw(TAG),
        W::End,
    ]);
    stop(class, true, CANCELLING, linker, code)?;
    code.extend(get(class, SUBSCRIBER, 0));
    code.extend([W::LocalGet(VALUE), W::Call(on_error)]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I64, PAYLOAD])
}

fn stop<R: Read + Seek>(
    class: u32,
    cancel: bool,
    child: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    mark(class, ENDED, ACTIVE | DRAINING, code);
    code.extend(get(class, CHILD, 0));
    code.push(W::LocalSet(child));
    for field in [CHILD, PARTS, FAILURE] {
        set(class, field, W::RefNull(NULL_REF), code);
    }
    if cancel {
        code.extend([
            W::LocalGet(child),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(child),
            W::Call(subscription(linker, "cancel", VOID)?),
            W::End,
        ]);
    }
    Ok(())
}

pub(super) fn invalid_demand<R: Read + Seek>(
    amount: u32,
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let prefix = concat::word("non-positive subscription request: ", linker);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend([
        W::Call(prefix),
        W::LocalGet(amount),
        W::Call(linker.integral_chars()),
        cast(chars),
        W::StructNew(string),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(message),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalArgumentException),
        W::RefNull(NULL_REF),
        W::LocalGet(message),
        false,
    ));
    Ok(())
}

fn call_drain<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let class = instance(Class::AggregateSubscription, linker);
    let method = MethodRef {
        class: Class::AggregateSubscription.name().into(),
        name: "drain".into(),
        descriptor: DRAIN.into(),
    };
    code.extend([W::LocalGet(0), W::Call(linker.call(class, &method, false)?)]);
    Ok(())
}

fn subscriber<R: Read + Seek>(linker: &mut Linker<R>, name: &str, descriptor: &str) -> Result<u32> {
    virtual_call(linker, Class::FlowSubscriber.name(), name, descriptor, true)
}

fn subscription<R: Read + Seek>(
    linker: &mut Linker<R>,
    name: &str,
    descriptor: &str,
) -> Result<u32> {
    virtual_call(
        linker,
        Class::FlowSubscription.name(),
        name,
        descriptor,
        true,
    )
}

fn flags(class: u32, mask: i32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, FLAGS, 0));
    code.extend([W::I32Const(mask), W::I32And, W::I32Eqz, W::I32Eqz]);
}

fn mark(class: u32, set: i32, clear: i32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(get(class, FLAGS, 0));
    code.extend([
        W::I32Const(!clear),
        W::I32And,
        W::I32Const(set),
        W::I32Or,
        put(class, FLAGS),
    ]);
}

fn return_when(code: &mut Vec<W<'static>>) {
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
}

fn set(class: u32, field: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(class), value, put(class, field)]);
}

fn put(class: u32, field: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: field,
    }
}
