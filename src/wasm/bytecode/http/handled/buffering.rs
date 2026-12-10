//! Demand-driven batching for the standard HTTP buffering adapters.

use wasm_encoder::ValType;

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{collections, concat, nio},
};

use super::*;

const HANDLER: &str =
    "(Ljava/net/http/HttpResponse$BodyHandler;I)Ljava/net/http/HttpResponse$BodyHandler;";
const SUBSCRIBER: &str =
    "(Ljava/net/http/HttpResponse$BodySubscriber;I)Ljava/net/http/HttpResponse$BodySubscriber;";
const DRAIN: &str = "(Ljdk/internal/net/http/BufferingSubscriber;)V";
const BATCH: &str = "(Ljdk/internal/net/http/BufferingSubscriber;)Ljava/util/List;";
const OBJECT: &str = "()Ljava/lang/Object;";
const OBJECT_VOID: &str = "(Ljava/lang/Object;)V";
const REQUEST: &str = "(J)V";

const DELEGATE: u32 = 0;
const SIZE: u32 = 1;
const UPSTREAM: u32 = 2;
const QUEUE: u32 = 3;
const BYTES: u32 = 4;
const DEMAND: u32 = 5;
const FAILURE: u32 = 6;
const FLAGS: u32 = 7;

const SUBSCRIBED: i32 = 1;
const DRAINING: i32 = 2;
const REQUESTED: i32 = 4;
const INPUT_ENDED: i32 = 8;
const TERMINATED: i32 = 16;
const BAD_DEMAND: i32 = 32;

pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    ValType::I64,
    ValType::I64,
    PAYLOAD,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory(bool),
    Apply,
    Body,
    Subscribe,
    Next,
    End(bool),
    Request,
    Cancel,
    Drain,
    Batch,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Handlers, "buffering", HANDLER) => Self::Factory(true),
        (BodySubscribers, "buffering", SUBSCRIBER) => Self::Factory(false),
        (BufferingHandler, "apply", APPLY) => Self::Apply,
        (BufferingSubscriber, "getBody", BODY) => Self::Body,
        (BufferingSubscriber, "onSubscribe", SUBSCRIBE) => Self::Subscribe,
        (BufferingSubscriber, "onNext", NEXT) => Self::Next,
        (BufferingSubscriber, "onError", ERROR) => Self::End(true),
        (BufferingSubscriber, "onComplete", COMPLETE) => Self::End(false),
        (BufferingSubscription, "request", REQUEST) => Self::Request,
        (BufferingSubscription, "cancel", COMPLETE) => Self::Cancel,
        (BufferingSubscriber, "pushDemanded", DRAIN) => Self::Drain,
        (BufferingSubscriber, "fromInternalBuffers", BATCH) => Self::Batch,
    }

    pub(super) fn is_static(self) -> bool {
        matches!(self, Self::Factory(_) | Self::Drain | Self::Batch)
    }

    pub(super) fn is_internal(self) -> bool {
        matches!(self, Self::Drain | Self::Batch)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Factory(handler) => {
                if handler {
                    nonnull(0, linker, &mut code);
                }
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::I32LeS,
                    W::If(BlockType::Empty),
                ]);
                let invalid = linker.exception(Builtin::IllegalArgumentException);
                let message = concat::word("must be greater than 0", linker);
                exceptions::throw_new_with_message(invalid, W::Call(message), &mut code);
                code.push(W::End);
                if !handler {
                    nonnull(0, linker, &mut code);
                }
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                if handler {
                    code.push(W::StructNew(instance(BufferingHandler, linker)));
                    Vec::new()
                } else {
                    create(2, linker, &mut code)?;
                    vec![PAYLOAD]
                }
            }
            Self::Apply => {
                code.extend(get(class, 0, DELEGATE));
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(linker, Handler.name(), "apply", APPLY, true)?),
                    W::LocalSet(2),
                ]);
                nonnull(2, linker, &mut code);
                code.push(W::LocalGet(2));
                code.extend(get(class, 0, SIZE));
                create(2, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::Body => {
                code.extend(get(class, 0, DELEGATE));
                code.push(W::Call(virtual_call(
                    linker,
                    BodySubscriber.name(),
                    "getBody",
                    BODY,
                    true,
                )?));
                Vec::new()
            }
            Self::Subscribe => {
                nonnull(1, linker, &mut code);
                has_flags(class, 0, SUBSCRIBED | TERMINATED, &mut code);
                code.extend([
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(upstream_call(linker, "cancel", COMPLETE)?),
                    W::Return,
                    W::End,
                ]);
                set(class, 0, UPSTREAM, [W::LocalGet(1)], &mut code);
                flags(class, 0, SUBSCRIBED, 0, &mut code);
                code.extend(get(class, 0, DELEGATE));
                code.extend([
                    W::LocalGet(0),
                    W::StructNew(instance(BufferingSubscription, linker)),
                    W::Call(downstream(linker, "onSubscribe", SUBSCRIBE)?),
                ]);
                Vec::new()
            }
            Self::Next => enqueue(class, linker, &mut code)?,
            Self::End(failed) => {
                if failed {
                    nonnull(1, linker, &mut code);
                }
                has_flags(class, 0, TERMINATED | INPUT_ENDED, &mut code);
                return_if(&mut code);
                flags(class, 0, INPUT_ENDED, REQUESTED, &mut code);
                if failed {
                    set(class, 0, FAILURE, [W::LocalGet(1)], &mut code);
                }
                call_drain(0, linker, &mut code)?;
                Vec::new()
            }
            Self::Request => request(class, linker, &mut code)?,
            Self::Cancel => {
                let subscriber = instance(BufferingSubscriber, linker);
                code.extend(get(class, 0, 0));
                code.push(W::LocalSet(1));
                cancel(subscriber, 1, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::Drain => drain(class, linker, &mut code)?,
            Self::Batch => batch(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn create<R: Read + Seek>(
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = collections::Class::ArrayDeque;
    let queue = linker.builtin_instance(Builtin::Collections(class));
    let init = linker
        .construct(
            queue,
            &method(class.name(), "<init>", COMPLETE),
            queue,
            queue,
        )?
        .expect("ArrayDeque constructor");
    code.extend([
        W::RefNull(NULL_REF),
        W::StructNewDefault(queue),
        W::LocalTee(scratch),
        W::Call(init),
        W::LocalGet(scratch),
        W::I64Const(0),
        W::I64Const(0),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::StructNew(instance(BufferingSubscriber, linker)),
    ]);
    Ok(())
}

fn enqueue<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITERATOR: u32 = 2;
    const BUFFER: u32 = 3;
    let list = collections::Class::List.name();
    let iterator = collections::Class::Iterator.name();
    let iterate = virtual_call(linker, list, "iterator", "()Ljava/util/Iterator;", true)?;
    let has_next = virtual_call(linker, iterator, "hasNext", "()Z", true)?;
    let next = virtual_call(linker, iterator, "next", OBJECT, true)?;
    let add = deque_call(linker, "addLast", OBJECT_VOID)?;
    let buffer = linker
        .classes
        .load_builtin(Builtin::Nio(nio::Class::ByteBuffer));
    let layout = nio::Layout::load(linker)?;
    nonnull(1, linker, code);
    has_flags(class, 0, TERMINATED, code);
    return_if(code);
    has_flags(class, 0, SUBSCRIBED, code);
    has_flags(class, 0, INPUT_ENDED, code);
    code.extend([W::I32Eqz, W::I32And, W::I32Eqz, W::If(BlockType::Empty)]);
    let error = linker.exception(Builtin::InternalError);
    let message = concat::word("onNext on inactive subscriber", linker);
    exceptions::throw_new_with_message(error, W::Call(message), code);
    code.push(W::End);
    flags(class, 0, 0, REQUESTED, code);
    code.extend([
        W::LocalGet(1),
        W::Call(iterate),
        W::LocalSet(ITERATOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITERATOR),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITERATOR),
        W::Call(next),
    ]);
    linker.checked_cast(buffer, BUFFER, code);
    code.push(W::Drop);
    nonnull(BUFFER, linker, code);
    code.extend(get(class, 0, QUEUE));
    code.extend([
        W::LocalGet(BUFFER),
        W::Call(add),
        W::LocalGet(0),
        cast(class),
    ]);
    code.extend(get(class, 0, BYTES));
    layout.remaining(BUFFER, code);
    code.extend([
        W::I64ExtendI32U,
        W::I64Add,
        put(class, BYTES),
        W::Br(0),
        W::End,
        W::End,
    ]);
    call_drain(0, linker, code)?;
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn request<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OWNER: u32 = 2;
    const TOTAL: u32 = 3;
    let subscriber = instance(BufferingSubscriber, linker);
    code.extend(get(class, 0, 0));
    code.push(W::LocalSet(OWNER));
    has_flags(subscriber, OWNER, TERMINATED | BAD_DEMAND, code);
    return_if(code);
    code.extend([
        W::LocalGet(1),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
    ]);
    flags(subscriber, OWNER, BAD_DEMAND, 0, code);
    code.extend(get(subscriber, OWNER, UPSTREAM));
    code.extend([
        W::LocalGet(1),
        W::Call(upstream_call(linker, "request", REQUEST)?),
        W::Return,
        W::End,
        W::LocalGet(OWNER),
        cast(subscriber),
    ]);
    code.extend(get(subscriber, OWNER, DEMAND));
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
        put(subscriber, DEMAND),
    ]);
    call_drain(OWNER, linker, code)?;
    Ok(vec![PAYLOAD, ValType::I64])
}

fn drain<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FAILURE_LOCAL: u32 = 1;
    let batch = internal("fromInternalBuffers", BATCH, linker)?;
    let on_next = downstream(linker, "onNext", NEXT)?;
    let on_complete = downstream(linker, "onComplete", COMPLETE)?;
    let on_error = downstream(linker, "onError", ERROR)?;
    let request = upstream_call(linker, "request", REQUEST)?;
    has_flags(class, 0, DRAINING | TERMINATED, code);
    return_if(code);
    has_flags(class, 0, SUBSCRIBED, code);
    code.push(W::I32Eqz);
    return_if(code);
    flags(class, 0, DRAINING, 0, code);

    exceptions::open_catch(code);
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    has_flags(class, 0, TERMINATED, code);
    code.push(W::BrIf(1));
    code.extend(get(class, 0, FAILURE));
    code.extend([
        W::LocalTee(FAILURE_LOCAL),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    terminate(class, 0, code);
    code.extend(get(class, 0, DELEGATE));
    code.extend([
        W::LocalGet(FAILURE_LOCAL),
        W::Call(on_error),
        W::Br(2),
        W::End,
    ]);

    has_flags(class, 0, INPUT_ENDED, code);
    code.extend(get(class, 0, BYTES));
    code.extend([W::I64Eqz, W::I32And, W::If(BlockType::Empty)]);
    terminate(class, 0, code);
    code.extend(get(class, 0, DELEGATE));
    code.extend([W::Call(on_complete), W::Br(2), W::End]);

    code.extend(get(class, 0, DEMAND));
    code.extend([W::I64Eqz, W::BrIf(1)]);
    has_flags(class, 0, INPUT_ENDED, code);
    code.extend(get(class, 0, BYTES));
    code.extend(get(class, 0, SIZE));
    code.extend([
        W::I64ExtendI32U,
        W::I64GeS,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(get(class, 0, DEMAND));
    code.extend([W::I64Const(1), W::I64Sub, put(class, DEMAND)]);
    code.extend(get(class, 0, DELEGATE));
    code.extend([
        W::LocalGet(0),
        W::Call(batch),
        W::Call(on_next),
        W::Br(1),
        W::End,
    ]);

    // Keep exactly one request in flight. Reentrant upstream callbacks update
    // the state and the outer drain continues after request() returns.
    has_flags(class, 0, REQUESTED | BAD_DEMAND, code);
    code.push(W::BrIf(1));
    flags(class, 0, REQUESTED, 0, code);
    code.extend(get(class, 0, UPSTREAM));
    code.extend([W::I64Const(1), W::Call(request), W::Br(0), W::End, W::End]);
    flags(class, 0, 0, DRAINING, code);
    code.push(W::Return);
    exceptions::close_catch(code);
    code.push(W::LocalSet(FAILURE_LOCAL));
    cancel(class, 0, linker, code)?;
    code.extend([W::LocalGet(FAILURE_LOCAL), W::Throw(TAG)]);
    Ok(vec![PAYLOAD])
}

fn batch<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LIST: u32 = 1;
    const BUFFER: u32 = 2;
    const LEFT: u32 = 3;
    const COUNT: u32 = 4;
    const LIMIT: u32 = 5;
    const END: u32 = 6;
    const SLICE: u32 = 7;
    let list = collections::Class::ArrayList;
    let new = linker.builtin_instance(Builtin::Collections(list));
    let add = virtual_call(linker, list.name(), "add", "(Ljava/lang/Object;)Z", false)?;
    let peek = deque_call(linker, "peekFirst", OBJECT)?;
    let pop = deque_call(linker, "pollFirst", OBJECT)?;
    let buffer = nio::Class::ByteBuffer.name();
    let slice = virtual_call(linker, buffer, "slice", "()Ljava/nio/ByteBuffer;", false)?;
    let layout = nio::Layout::load(linker)?;
    let unmodifiable = linker.call(
        class,
        &method(
            collections::Class::Collections.name(),
            "unmodifiableList",
            "(Ljava/util/List;)Ljava/util/List;",
        ),
        false,
    )?;
    code.extend([W::StructNewDefault(new), W::LocalSet(LIST)]);
    code.extend(get(class, 0, SIZE));
    code.extend([
        W::LocalSet(LEFT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    code.extend(get(class, 0, QUEUE));
    code.extend([W::Call(peek), W::LocalTee(BUFFER), W::RefIsNull, W::BrIf(1)]);
    layout.remaining(BUFFER, code);
    code.extend([
        W::LocalTee(COUNT),
        W::LocalGet(LEFT),
        W::I32LeU,
        W::If(BlockType::Empty),
    ]);
    code.extend(get(class, 0, QUEUE));
    code.extend([W::Call(pop), W::Drop]);
    layout.get(BUFFER, nio::POSITION, code);
    code.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(BUFFER),
        W::Call(slice),
        W::Else,
        W::LocalGet(BUFFER),
        W::End,
        W::LocalSet(SLICE),
    ]);
    code.push(W::Else);
    layout.get(BUFFER, nio::LIMIT, code);
    code.push(W::LocalSet(LIMIT));
    layout.get(BUFFER, nio::POSITION, code);
    code.extend([W::LocalGet(LEFT), W::I32Add, W::LocalSet(END)]);
    layout.set(BUFFER, nio::LIMIT, code, |code| code.push(W::LocalGet(END)));
    code.extend([W::LocalGet(BUFFER), W::Call(slice), W::LocalSet(SLICE)]);
    layout.set(BUFFER, nio::LIMIT, code, |code| {
        code.push(W::LocalGet(LIMIT))
    });
    layout.set(BUFFER, nio::POSITION, code, |code| {
        code.push(W::LocalGet(END))
    });
    code.extend([W::LocalGet(LEFT), W::LocalSet(COUNT), W::End]);

    code.extend([
        W::LocalGet(LIST),
        W::LocalGet(SLICE),
        W::Call(add),
        W::Drop,
        W::LocalGet(0),
        cast(class),
    ]);
    code.extend(get(class, 0, BYTES));
    code.extend([
        W::LocalGet(COUNT),
        W::I64ExtendI32U,
        W::I64Sub,
        put(class, BYTES),
        W::LocalGet(LEFT),
        W::LocalGet(COUNT),
        W::I32Sub,
        W::LocalTee(LEFT),
        W::BrIf(0),
        W::End,
        W::End,
        W::LocalGet(LIST),
        W::Call(unmodifiable),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

fn terminate(class: u32, owner: u32, code: &mut Vec<W<'static>>) {
    flags(class, owner, TERMINATED, DRAINING | REQUESTED, code);
    set(class, owner, QUEUE, [W::RefNull(NULL_REF)], code);
    set(class, owner, FAILURE, [W::RefNull(NULL_REF)], code);
}

fn cancel<R: Read + Seek>(
    class: u32,
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    has_flags(class, owner, TERMINATED, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    terminate(class, owner, code);
    code.extend(get(class, owner, UPSTREAM));
    code.extend([W::Call(upstream_call(linker, "cancel", COMPLETE)?), W::End]);
    Ok(())
}

fn call_drain<R: Read + Seek>(
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(owner),
        W::Call(internal("pushDemanded", DRAIN, linker)?),
    ]);
    Ok(())
}

fn internal<R: Read + Seek>(name: &str, descriptor: &str, linker: &mut Linker<R>) -> Result<u32> {
    let class = instance(BufferingSubscriber, linker);
    linker.call(
        class,
        &method(BufferingSubscriber.name(), name, descriptor),
        false,
    )
}

fn method(class: &str, name: &str, descriptor: &str) -> MethodRef {
    MethodRef {
        class: class.into(),
        name: name.into(),
        descriptor: descriptor.into(),
    }
}

fn upstream_call<R: Read + Seek>(
    linker: &mut Linker<R>,
    name: &str,
    descriptor: &str,
) -> Result<u32> {
    virtual_call(linker, FlowSubscription.name(), name, descriptor, true)
}

fn deque_call<R: Read + Seek>(linker: &mut Linker<R>, name: &str, descriptor: &str) -> Result<u32> {
    virtual_call(
        linker,
        collections::Class::ArrayDeque.name(),
        name,
        descriptor,
        false,
    )
}

fn return_if(code: &mut Vec<W<'static>>) {
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
}

fn has_flags(class: u32, owner: u32, mask: i32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, owner, FLAGS));
    code.extend([W::I32Const(mask), W::I32And, W::I32Eqz, W::I32Eqz]);
}

fn flags(class: u32, owner: u32, set: i32, clear: i32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(owner), cast(class)]);
    code.extend(get(class, owner, FLAGS));
    code.extend([
        W::I32Const(!clear),
        W::I32And,
        W::I32Const(set),
        W::I32Or,
        put(class, FLAGS),
    ]);
}

fn set<const N: usize>(
    class: u32,
    owner: u32,
    field: u32,
    value: [W<'static>; N],
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(owner), cast(class)]);
    code.extend(value);
    code.push(put(class, field));
}

fn put(class: u32, field: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: field,
    }
}
