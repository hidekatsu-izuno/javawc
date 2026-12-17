//! Flow interfaces and the Java subscriber driven by the HTTP transport.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{self as abi, Import},
        bytecode::{
            Body, Signature, Value,
            classes::OBJECT,
            exceptions::{self, Builtin, PAYLOAD},
            link::{Linker, NULL_REF},
            nio,
        },
    },
};

use super::{Class, upload::virtual_call};

const SUBSCRIBE: &str = "(Ljava/util/concurrent/Flow$Subscriber;)V";
const ON_SUBSCRIBE: &str = "(Ljava/util/concurrent/Flow$Subscription;)V";
const TOKEN: u32 = 0;
const SUBSCRIPTION: u32 = 1;
const CANCELLED: u32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    DefaultBufferSize,
    Adapter(bool),
    SubscribeAdapter,
    SubscribeBytes,
    ByteDemand,
    ByteCancel,
    OnSubscribe,
    OnNext,
    OnError,
    OnComplete,
}

impl Method {
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    runtime_methods! {
        class, name, descriptor => Self;
        (Class::Flow, "defaultBufferSize", "()I") => Self::DefaultBufferSize,
        (Class::FlowPublisher, "subscribe", SUBSCRIBE) => Self::Abstract,
        (Class::FlowAdapter, "subscribe", SUBSCRIBE) => Self::SubscribeAdapter,
        (Class::BytePublisher | Class::EmptyPublisher, "subscribe", SUBSCRIBE) => Self::SubscribeBytes,
        (Class::ByteSubscription, "request", "(J)V") => Self::ByteDemand,
        (Class::ByteSubscription, "cancel", "()V") => Self::ByteCancel,
        (Class::FlowSubscription, "request", "(J)V") => Self::Abstract,
        (Class::FlowSubscription, "cancel", "()V") => Self::Abstract,
        (Class::FlowSubscriber, "onSubscribe", ON_SUBSCRIBE) => Self::Abstract,
        (Class::FlowSubscriber, "onNext", "(Ljava/lang/Object;)V") => Self::Abstract,
        (Class::FlowSubscriber, "onError", "(Ljava/lang/Throwable;)V") => Self::Abstract,
        (Class::FlowSubscriber, "onComplete", "()V") => Self::Abstract,
        (Class::UploadSubscriber, "onSubscribe", ON_SUBSCRIBE) => Self::OnSubscribe,
        (Class::UploadSubscriber, "onNext", "(Ljava/lang/Object;)V") => Self::OnNext,
        (Class::UploadSubscriber, "onError", "(Ljava/lang/Throwable;)V") => Self::OnError,
        (Class::UploadSubscriber, "onComplete", "()V") => Self::OnComplete,
        (Class::Publishers, "fromPublisher", "(Ljava/util/concurrent/Flow$Publisher;)Ljava/net/http/HttpRequest$BodyPublisher;") => Self::Adapter(false),
        (Class::Publishers, "fromPublisher", "(Ljava/util/concurrent/Flow$Publisher;J)Ljava/net/http/HttpRequest$BodyPublisher;") => Self::Adapter(true),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::DefaultBufferSize => code.push(W::I32Const(256)),
            Self::Adapter(fixed) => {
                if fixed {
                    code.extend([
                        W::LocalGet(1),
                        W::I64Const(0),
                        W::I64LeS,
                        W::If(BlockType::Empty),
                    ]);
                    let chars = linker.classes.load("[C")?;
                    let string = linker.runtime_string();
                    code.extend([
                        W::Call(super::super::concat::word(
                            "non-positive contentLength: ",
                            linker,
                        )),
                        W::LocalGet(1),
                        W::Call(linker.integral_chars()),
                        cast(chars),
                        W::StructNew(string),
                        W::Call(linker.concatenate_strings(2)),
                        W::LocalSet(2),
                    ]);
                    locals.push(PAYLOAD);
                    exceptions::throw_new_with_message(
                        linker.exception(Builtin::IllegalArgumentException),
                        W::LocalGet(2),
                        &mut code,
                    );
                    code.push(W::End);
                }
                nonnull(0, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    if fixed {
                        W::LocalGet(1)
                    } else {
                        W::I64Const(-1)
                    },
                    W::StructNew(linker.builtin_instance(Builtin::Http(Class::FlowAdapter))),
                ]);
            }
            Self::SubscribeAdapter => {
                code.extend(field(class, 0));
                code.extend([W::LocalGet(1), W::Call(subscribe(linker)?)]);
            }
            Self::SubscribeBytes => {
                subscribe_bytes(class, linker, &mut code)?;
                locals.extend([
                    PAYLOAD,
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                    PAYLOAD,
                    ValType::I32,
                ]);
            }
            Self::ByteDemand => {
                byte_demand(class, linker, &mut code)?;
                locals.extend([ValType::I32, ValType::I64]);
            }
            Self::ByteCancel => byte_phase(class, BYTE_ENDED, &mut code),
            Self::OnSubscribe => {
                nonnull(1, linker, &mut code);
                code.extend(field(class, CANCELLED));
                code.extend(field(class, SUBSCRIPTION));
                code.extend([W::RefIsNull, W::I32Eqz, W::I32Or, W::If(BlockType::Empty)]);
                code.extend([
                    W::LocalGet(1),
                    W::Call(subscription_call(linker, "cancel", "()V")?),
                    W::Return,
                    W::End,
                ]);
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: SUBSCRIPTION,
                    },
                ]);
                signal(
                    class,
                    abi::HTTP_FLOW_SUBSCRIBED,
                    W::RefNull(NULL_REF),
                    linker,
                    &mut code,
                );
            }
            Self::OnNext => {
                nonnull(1, linker, &mut code);
                let bytes = linker
                    .classes
                    .load_builtin(Builtin::Nio(nio::Class::ByteBuffer));
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(bytes)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::ClassCastException),
                ));
                code.push(W::End);
                let layout = nio::Layout::load(linker)?;
                // Pass the backing and selected range to the transport. A
                // mapped buffer needs no intermediate Java byte array.
                code.extend(field(class, TOKEN));
                layout.positioned_backing(1, &mut code);
                layout.remaining(1, &mut code);
                code.push(W::Call(linker.import(Import::HttpFlowBuffer)));
                nio::mapping::reject_status(linker, &mut code);
            }
            Self::OnError => {
                nonnull(1, linker, &mut code);
                signal(
                    class,
                    abi::HTTP_FLOW_FAILED,
                    W::LocalGet(1),
                    linker,
                    &mut code,
                );
            }
            Self::OnComplete => {
                signal(
                    class,
                    abi::HTTP_FLOW_COMPLETED,
                    W::RefNull(NULL_REF),
                    linker,
                    &mut code,
                );
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

// ByteSubscription stores the subscriber, its private chunks, the drain
// phase, the next chunk index, and the exclusive index requested so far.
const CHUNKS: u32 = 1;
const PHASE: u32 = 2;
const CURSOR: u32 = 3;
const LIMIT: u32 = 4;

fn subscribe_bytes<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const SNAPSHOT: u32 = 2;
    const OFFSET: u32 = 3;
    const LEFT: u32 = 4;
    const SIZE: u32 = 5;
    const COPY: u32 = 6;
    const CAPACITY: u32 = 7;
    code.extend(super::emit::buffer_size(linker));
    code.push(W::LocalSet(CAPACITY));
    nonnull(1, linker, code);
    let bytes = linker.classes.load("[B")?;
    let chunks = linker.classes.load("[[B")?;
    let subscription = linker.builtin_instance(Builtin::Http(Class::ByteSubscription));
    let on_subscribe = downstream(linker, "onSubscribe", ON_SUBSCRIBE)?;
    // Copy the selected range before any subscriber code can mutate the source.
    // Each ByteBuffer must expose only its own backing array.
    code.extend(field(class, 2));
    code.extend([
        W::LocalTee(LEFT),
        W::LocalGet(CAPACITY),
        W::I32Const(1),
        W::I32Sub,
        W::I32Add,
        W::LocalGet(CAPACITY),
        W::I32DivU,
        W::ArrayNewDefault(chunks),
        W::LocalSet(SNAPSHOT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(LEFT),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(LEFT),
        W::LocalGet(CAPACITY),
        W::LocalGet(LEFT),
        W::LocalGet(CAPACITY),
        W::I32LtU,
        W::Select,
        W::LocalTee(SIZE),
        W::ArrayNewDefault(bytes),
        W::LocalTee(COPY),
        cast(bytes),
        W::I32Const(0),
    ]);
    code.extend(field(class, 0));
    code.push(cast(bytes));
    code.extend(field(class, 1));
    code.extend([
        W::LocalGet(OFFSET),
        W::I32Add,
        W::LocalGet(SIZE),
        W::ArrayCopy {
            array_type_index_dst: bytes,
            array_type_index_src: bytes,
        },
        W::LocalGet(SNAPSHOT),
        cast(chunks),
        W::LocalGet(OFFSET),
        W::LocalGet(CAPACITY),
        W::I32DivU,
        W::LocalGet(COPY),
        W::ArraySet(chunks),
        W::LocalGet(OFFSET),
        W::LocalGet(SIZE),
        W::I32Add,
        W::LocalSet(OFFSET),
        W::LocalGet(LEFT),
        W::LocalGet(SIZE),
        W::I32Sub,
        W::LocalSet(LEFT),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
        W::LocalGet(1),
        W::LocalGet(SNAPSHOT),
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(0),
        W::StructNew(subscription),
        W::Call(on_subscribe),
    ]);
    Ok(())
}

const BYTE_DELIVERING: i32 = 1;
const BYTE_ENDED: i32 = 2;
const BYTE_BAD_DEMAND: i32 = 3;

fn byte_phase(class: u32, value: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::I32Const(value),
        W::StructSet {
            struct_type_index: class,
            field_index: PHASE,
        },
    ]);
    if value == BYTE_ENDED {
        // A cancelled subscription can outlive its publisher. Drop all
        // undelivered arrays immediately, including on invalid demand.
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::RefNull(NULL_REF),
            W::StructSet {
                struct_type_index: class,
                field_index: CHUNKS,
            },
        ]);
    }
}

fn byte_demand<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const COUNT: u32 = 2;
    const REQUESTED: u32 = 3;
    let chunks = linker.classes.load("[[B")?;
    let bytes = linker.classes.load("[B")?;
    let complete = downstream(linker, "onComplete", "()V")?;
    let next = downstream(linker, "onNext", "(Ljava/lang/Object;)V")?;
    let error = downstream(linker, "onError", "(Ljava/lang/Throwable;)V")?;
    let illegal = linker.exception(Builtin::IllegalArgumentException);
    let wrap = linker.call(
        OBJECT,
        &MethodRef {
            class: "java/nio/ByteBuffer".into(),
            name: "wrap".into(),
            descriptor: "([B)Ljava/nio/ByteBuffer;".into(),
        },
        false,
    )?;
    code.extend(field(class, PHASE));
    code.extend([
        W::I32Const(BYTE_ENDED),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::LocalGet(1),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
    ]);
    code.extend(field(class, PHASE));
    code.extend([W::If(BlockType::Empty)]);
    byte_phase(class, BYTE_BAD_DEMAND, code);
    code.push(W::Else);
    byte_phase(class, BYTE_ENDED, code);
    code.extend(field(class, 0));
    code.extend([
        W::StructNewDefault(illegal),
        W::Call(error),
        W::End,
        W::Return,
        W::End,
    ]);
    // Add demand to the previous limit, including during onNext. Compare as
    // unsigned so Long.MAX_VALUE plus any previous limit saturates at COUNT.
    code.extend(field(class, CHUNKS));
    code.extend([cast(chunks), W::ArrayLen, W::LocalSet(COUNT)]);
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(field(class, LIMIT));
    code.extend([
        W::I64ExtendI32U,
        W::LocalGet(1),
        W::I64Add,
        W::LocalTee(REQUESTED),
        W::I32WrapI64,
        W::LocalGet(COUNT),
        W::LocalGet(REQUESTED),
        W::LocalGet(COUNT),
        W::I64ExtendI32U,
        W::I64LtU,
        W::Select,
        W::StructSet {
            struct_type_index: class,
            field_index: LIMIT,
        },
    ]);
    code.extend(field(class, PHASE));
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    byte_phase(class, BYTE_DELIVERING, code);
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    code.extend(field(class, CURSOR));
    code.extend(field(class, LIMIT));
    code.extend([W::I32GeU, W::BrIf(1)]);
    code.extend(field(class, 0));
    code.extend(field(class, CHUNKS));
    code.push(cast(chunks));
    code.extend(field(class, CURSOR));
    code.extend([W::ArrayGet(chunks), cast(bytes), W::Call(wrap)]);
    code.extend(field(class, CHUNKS));
    code.push(cast(chunks));
    code.extend(field(class, CURSOR));
    code.extend([W::RefNull(NULL_REF), W::ArraySet(chunks)]);
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(field(class, CURSOR));
    code.extend([
        W::I32Const(1),
        W::I32Add,
        W::StructSet {
            struct_type_index: class,
            field_index: CURSOR,
        },
        W::Call(next),
    ]);
    code.extend(field(class, PHASE));
    code.extend([
        W::I32Const(BYTE_DELIVERING),
        W::I32Eq,
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    code.extend(field(class, PHASE));
    code.extend([
        W::I32Const(BYTE_BAD_DEMAND),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    byte_phase(class, BYTE_ENDED, code);
    code.extend(field(class, 0));
    code.extend([
        W::StructNewDefault(illegal),
        W::Call(error),
        W::Return,
        W::End,
    ]);
    code.extend(field(class, PHASE));
    code.extend([
        W::I32Const(BYTE_DELIVERING),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(field(class, CURSOR));
    code.extend([W::LocalGet(COUNT), W::I32Eq, W::If(BlockType::Empty)]);
    byte_phase(class, BYTE_ENDED, code);
    code.extend(field(class, 0));
    code.extend([W::Call(complete), W::Else]);
    byte_phase(class, 0, code);
    code.extend([W::End, W::End]);
    Ok(())
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Support {
    Template,
    Length,
    Subscribe,
    Request,
    Cancel,
}

impl Support {
    pub fn emit<R: Read + Seek>(self, linker: &mut Linker<R>) -> Result<(Signature, Body)> {
        let reference = Value::Ref(OBJECT);
        let class = linker.builtin_instance(Builtin::Http(Class::UploadSubscriber));
        let mut code = Vec::new();
        let mut locals = Vec::new();
        let (params, result) = match self {
            Self::Template => {
                code.push(W::StructNewDefault(class));
                (vec![], Some(reference))
            }
            Self::Length => {
                let length = virtual_call(
                    linker,
                    Class::Publisher.name(),
                    "contentLength",
                    "()J",
                    true,
                )?;
                code.extend([W::LocalGet(0), W::Call(length)]);
                (vec![reference], Some(Value::Long))
            }
            Self::Subscribe => {
                code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(subscribe(linker)?)]);
                (vec![reference, reference], None)
            }
            Self::Request => {
                code.extend(field(class, SUBSCRIPTION));
                code.extend([
                    W::I64Const(1),
                    W::Call(subscription_call(linker, "request", "(J)V")?),
                ]);
                (vec![reference], None)
            }
            Self::Cancel => {
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: CANCELLED,
                    },
                ]);
                code.extend(field(class, SUBSCRIPTION));
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    cast(class),
                    W::RefNull(NULL_REF),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: SUBSCRIPTION,
                    },
                    W::LocalGet(1),
                    W::Call(subscription_call(linker, "cancel", "()V")?),
                ]);
                locals.push(PAYLOAD);
                (vec![reference], None)
            }
        };
        code.push(W::End);
        Ok((Signature { params, result }, Body::new(locals, code)))
    }
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn field(class: u32, field_index: u32) -> [W<'static>; 3] {
    [
        W::LocalGet(0),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]
}

fn nonnull<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(local));
    exceptions::check_nonnull(code, local, linker.exception(Builtin::NullPointerException));
    code.push(W::Drop);
}

fn subscribe<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(
        linker,
        Class::FlowPublisher.name(),
        "subscribe",
        SUBSCRIBE,
        true,
    )
}

fn subscription_call<R: Read + Seek>(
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

fn downstream<R: Read + Seek>(linker: &mut Linker<R>, name: &str, descriptor: &str) -> Result<u32> {
    virtual_call(linker, Class::FlowSubscriber.name(), name, descriptor, true)
}

fn signal<R: Read + Seek>(
    class: u32,
    event: i32,
    detail: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(field(class, TOKEN));
    code.extend([
        W::I32Const(event),
        detail,
        W::Call(linker.import(Import::HttpFlowSignal)),
    ]);
}
