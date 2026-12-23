//! Direct Flow subscriptions to an input-stream request body.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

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
    emit::{assign, cast, get, instance, nonnull},
    upload::{Support, virtual_call},
};

const SUBSCRIBE: &str = "(Ljava/util/concurrent/Flow$Subscriber;)V";
const ON_SUBSCRIBE: &str = "(Ljava/util/concurrent/Flow$Subscription;)V";
const REQUEST: &str = "(J)V";
const VOID: &str = "()V";
const READ: &str = "()Ljava/nio/ByteBuffer;";

const SUBSCRIBER: u32 = 0;
const SOURCE: u32 = 1;
const LOOKAHEAD: u32 = 2;
const ERROR: u32 = 3;
const DEMAND: u32 = 4;
const PHASE: u32 = 5;
const READ_STATE: u32 = 6;

const IDLE: i32 = 0;
const DELIVERING: i32 = 1;
const CANCELLED: i32 = 2;
const COMPLETED: i32 = 3;

const UNREAD: i32 = 0;
const READ_CHUNK: i32 = 1;
const EOF: i32 = 2;
const READ_FAILED: i32 = 3;

pub(super) const SUBSCRIPTION_FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I64,
    ValType::I32,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Subscribe,
    Request,
    Cancel,
    Drain,
    Read,
    Close,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::StreamPublisher, "subscribe", SUBSCRIBE) => Self::Subscribe,
        (Class::StreamSubscription, "request", REQUEST) => Self::Request,
        (Class::StreamSubscription, "cancel", VOID) => Self::Cancel,
        (Class::StreamSubscription, "drain", VOID) => Self::Drain,
        (Class::StreamSubscription, "readChunk", READ) => Self::Read,
        (Class::StreamSubscription, "closeSource", VOID) => Self::Close,
    }

    pub(super) fn is_internal(self) -> bool {
        matches!(self, Self::Drain | Self::Read | Self::Close)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Subscribe => subscribe(class, linker, &mut code)?,
            Self::Request => request(class, linker, &mut code)?,
            Self::Drain => drain(class, linker, &mut code)?,
            Self::Read => read(class, linker, &mut code)?,
            Self::Close => close(class, linker, &mut code)?,
            Self::Cancel => {
                assign(class, PHASE, W::I32Const(CANCELLED), &mut code);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn subscribe<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INPUT: u32 = 2;
    const FAILURE: u32 = 3;
    const SUBSCRIPTION: u32 = 4;
    let supplier = virtual_call(
        linker,
        "java/util/function/Supplier",
        "get",
        "()Ljava/lang/Object;",
        true,
    )?;
    let input = linker.classes.load_builtin(Builtin::InputStream);
    let subscribed = subscriber_call(linker, "onSubscribe", ON_SUBSCRIBE)?;
    let request = virtual_call(
        linker,
        Class::FlowSubscription.name(),
        "request",
        REQUEST,
        true,
    )?;
    let subscription = instance(Class::StreamSubscription, linker);
    code.extend(get(class, 0, 0));
    code.push(W::Call(supplier));
    linker.checked_cast(input, INPUT, code);
    code.push(W::Drop);
    nonnull(1, linker, code);

    code.extend([W::LocalGet(INPUT), W::RefIsNull, W::If(BlockType::Empty)]);
    let message = concat::word("streamSupplier returned null", linker);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IOException),
        W::RefNull(NULL_REF),
        W::Call(message),
        false,
    ));
    code.extend([W::LocalSet(FAILURE), W::End]);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(INPUT),
        W::RefNull(NULL_REF),
        W::LocalGet(FAILURE),
        W::I64Const(0),
        W::I32Const(IDLE),
        W::I32Const(UNREAD),
        W::StructNew(subscription),
        W::LocalSet(SUBSCRIPTION),
        W::LocalGet(1),
        W::LocalGet(SUBSCRIPTION),
        W::Call(subscribed),
        W::LocalGet(FAILURE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(SUBSCRIPTION),
        W::I64Const(1),
        W::Call(request),
        W::End,
    ]);
    Ok(vec![PAYLOAD; 3])
}

// Both InputStream and Iterable publishers use the JDK PullPublisher
// subscription. Local 1 holds the original signed request count.
pub(super) fn invalid_demand<R: Read + Seek>(
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let prefix = if linker.classes.target_release() <= 11 {
        "illegal non-positive request:"
    } else {
        "non-positive subscription request: "
    };
    let prefix = concat::word(prefix, linker);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend([
        W::Call(prefix),
        W::LocalGet(1),
        W::Call(linker.integral_chars()),
        cast(chars),
        W::StructNew(string),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(scratch),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalArgumentException),
        W::RefNull(NULL_REF),
        W::LocalGet(scratch),
        false,
    ));
    Ok(())
}

fn request<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FAILURE: u32 = 2;
    const TOTAL: u32 = 3;
    let drain = internal(class, "drain", VOID, linker)?;
    code.extend(get(class, PHASE, 0));
    code.extend([
        W::I32Const(CANCELLED),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
    ]);
    code.extend([W::LocalGet(0), cast(class)]);
    invalid_demand(FAILURE, linker, code)?;
    code.extend([put(class, ERROR), W::Else, W::LocalGet(0), cast(class)]);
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
    is_phase(class, DELIVERING, code);
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    assign(class, PHASE, W::I32Const(DELIVERING), code);
    exceptions::open_catch(code);
    code.extend([W::LocalGet(0), W::Call(drain)]);
    resume(class, code);
    code.push(W::Return);
    exceptions::close_catch(code);
    code.push(W::LocalSet(FAILURE));
    resume(class, code);
    code.extend([W::LocalGet(FAILURE), W::Throw(TAG)]);
    Ok(vec![PAYLOAD, ValType::I64])
}

fn drain<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CHUNK: u32 = 1;
    const FAILURE: u32 = 2;
    let on_error = subscriber_call(linker, "onError", "(Ljava/lang/Throwable;)V")?;
    let on_next = subscriber_call(linker, "onNext", "(Ljava/lang/Object;)V")?;
    let on_complete = subscriber_call(linker, "onComplete", VOID)?;
    let read = internal(class, "readChunk", READ, linker)?;

    code.push(W::Loop(BlockType::Empty));
    code.extend(get(class, ERROR, 0));
    code.extend([
        W::LocalTee(FAILURE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    complete(class, code);
    code.extend(get(class, SUBSCRIBER, 0));
    code.extend([W::LocalGet(FAILURE), W::Call(on_error), W::Return, W::End]);

    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    code.extend(get(class, DEMAND, 0));
    code.push(W::I64Eqz);
    is_phase(class, CANCELLED, code);
    code.extend([W::I32Or, W::BrIf(1), W::LocalGet(0), cast(class)]);
    code.extend(get(class, DEMAND, 0));
    code.extend([W::I64Const(1), W::I64Sub, put(class, DEMAND)]);

    code.extend(get(class, LOOKAHEAD, 0));
    code.extend([W::LocalTee(CHUNK), W::RefIsNull, W::If(BlockType::Empty)]);
    if linker.classes.target_release() <= 11 {
        code.extend([W::LocalGet(0), W::Call(read), W::LocalSet(CHUNK)]);
    } else {
        code.push(W::Block(BlockType::Empty));
        exceptions::open_catch(code);
        code.extend([W::LocalGet(0), W::Call(read), W::LocalSet(CHUNK), W::Br(2)]);
        exceptions::close_catch(code);
        code.push(W::LocalSet(FAILURE));
        complete(class, code);
        code.extend(get(class, SUBSCRIBER, 0));
        code.extend([W::LocalGet(FAILURE), W::Call(on_error), W::Return, W::End]);
    }
    code.extend([W::End, W::LocalGet(CHUNK), W::RefIsNull, W::BrIf(1)]);

    assign(class, LOOKAHEAD, W::RefNull(NULL_REF), code);
    code.extend(get(class, SUBSCRIBER, 0));
    code.extend([
        W::LocalGet(CHUNK),
        W::Call(on_next),
        W::Br(0),
        W::End,
        W::End,
    ]);

    // Prefetch once after draining demand. Errors here are visible to request().
    code.extend(get(class, LOOKAHEAD, 0));
    code.extend([
        W::LocalTee(CHUNK),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(read),
        W::LocalSet(CHUNK),
    ]);
    assign(class, LOOKAHEAD, W::LocalGet(CHUNK), code);
    code.push(W::End);

    is_phase(class, CANCELLED, code);
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    code.extend([W::LocalGet(CHUNK), W::RefIsNull, W::If(BlockType::Empty)]);
    complete(class, code);
    code.extend(get(class, SUBSCRIBER, 0));
    code.extend([W::Call(on_complete), W::Return, W::End]);
    code.extend(get(class, DEMAND, 0));
    code.push(W::I64Eqz);
    code.extend(get(class, ERROR, 0));
    code.extend([W::RefIsNull, W::I32And, W::I32Eqz, W::BrIf(0), W::End]);
    Ok(vec![PAYLOAD; 2])
}

fn read<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BYTES: u32 = 1;
    const LENGTH: u32 = 2;
    const FAILURE: u32 = 3;
    let legacy = linker.classes.target_release() <= 11;
    let array = linker.classes.load("[B")?;
    let stream = Builtin::InputStream.name();
    let read = virtual_call(linker, stream, "read", "([BII)I", false)?;
    let close = internal(class, "closeSource", VOID, linker)?;
    let wrap = linker.call(
        class,
        &MethodRef {
            class: "java/nio/ByteBuffer".into(),
            name: "wrap".into(),
            descriptor: "([B)Ljava/nio/ByteBuffer;".into(),
        },
        false,
    )?;
    let limit = virtual_call(
        linker,
        "java/nio/ByteBuffer",
        "limit",
        "(I)Ljava/nio/ByteBuffer;",
        false,
    )?;
    let io = linker.exception(Builtin::IOException);

    if !legacy {
        code.extend(get(class, READ_STATE, 0));
        code.extend([
            W::I32Const(READ_FAILED),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
        code.extend(get(class, READ_STATE, 0));
        code.extend([W::I32Const(EOF), W::I32Eq, W::If(BlockType::Empty)]);
        code.extend([
            W::LocalGet(0),
            W::Call(close),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
    }

    code.extend(super::emit::buffer_size(linker));
    code.extend([
        W::ArrayNewDefault(array),
        W::LocalSet(BYTES),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend(get(class, SOURCE, 0));
    code.extend([
        W::LocalGet(BYTES),
        W::I32Const(0),
        W::LocalGet(BYTES),
        cast(array),
        W::ArrayLen,
        W::Call(read),
        W::LocalSet(LENGTH),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(io)),
        W::If(BlockType::Empty),
    ]);
    if legacy {
        code.extend([
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
            W::LocalGet(FAILURE),
            W::Throw(TAG),
        ]);
    } else {
        assign(class, READ_STATE, W::I32Const(READ_FAILED), code);
        code.extend([
            W::LocalGet(0),
            W::Call(close),
            W::LocalGet(FAILURE),
            W::Call(linker.http_upload(Support::Wrap)),
            W::Throw(TAG),
            W::End,
        ]);
        code.extend(get(class, READ_STATE, 0));
        code.extend([
            W::I32Const(UNREAD),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(close),
            W::End,
            W::LocalGet(FAILURE),
            W::Throw(TAG),
        ]);
    }
    code.extend([
        W::End,
        W::LocalGet(LENGTH),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    if !legacy {
        assign(class, READ_STATE, W::I32Const(EOF), code);
    }
    code.extend([
        W::LocalGet(0),
        W::Call(close),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::LocalGet(BYTES),
        W::Call(wrap),
        W::LocalGet(LENGTH),
        W::Call(limit),
    ]);
    if !legacy {
        assign(class, READ_STATE, W::I32Const(READ_CHUNK), code);
    }
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}

fn close<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let close = virtual_call(linker, Builtin::InputStream.name(), "close", VOID, false)?;
    exceptions::open_catch(code);
    code.extend(get(class, SOURCE, 0));
    code.extend([W::Call(close), W::Return]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(1));
    if linker.classes.target_release() <= 11 {
        let io = linker.exception(Builtin::IOException);
        code.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(io)),
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
    }
    code.push(W::LocalGet(1));
    if linker.classes.target_release() > 11 {
        code.push(W::Call(linker.http_upload(Support::Wrap)));
    }
    code.push(W::Throw(TAG));
    Ok(vec![PAYLOAD])
}

fn complete(class: u32, code: &mut Vec<W<'static>>) {
    assign(class, PHASE, W::I32Const(COMPLETED), code);
    assign(class, SOURCE, W::RefNull(NULL_REF), code);
    assign(class, LOOKAHEAD, W::RefNull(NULL_REF), code);
    assign(class, ERROR, W::RefNull(NULL_REF), code);
}

fn resume(class: u32, code: &mut Vec<W<'static>>) {
    is_phase(class, DELIVERING, code);
    code.push(W::If(BlockType::Empty));
    assign(class, PHASE, W::I32Const(IDLE), code);
    code.push(W::End);
}

fn is_phase(class: u32, phase: i32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, PHASE, 0));
    code.extend([W::I32Const(phase), W::I32Eq]);
}

fn put(class: u32, field: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: field,
    }
}

fn subscriber_call<R: Read + Seek>(
    linker: &mut Linker<R>,
    name: &str,
    descriptor: &str,
) -> Result<u32> {
    virtual_call(linker, Class::FlowSubscriber.name(), name, descriptor, true)
}

fn internal<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let (function, _) = linker.special_call(
        class,
        &MethodRef {
            class: Class::StreamSubscription.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )?;
    Ok(function)
}
