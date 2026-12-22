//! InputStream reads over a Flow response subscriber in the owning Wasm store.

use wasm_encoder::ValType;

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{collections, concat, nio, resource},
};

use super::*;

const HANDLER: &str = "()Ljava/net/http/HttpResponse$BodyHandler;";
const FACTORY: &str = "()Ljava/net/http/HttpResponse$BodySubscriber;";
const CURRENT: &str =
    "(Ljdk/internal/net/http/ResponseSubscribers$HttpResponseInputStream;)Ljava/nio/ByteBuffer;";
const REQUEST: &str = "(J)V";

const UPSTREAM: u32 = 0;
const PENDING: u32 = 1;
const CURSOR: u32 = 2;
const BUFFER: u32 = 3;
const FAILURE: u32 = 4;
const WAITING: u32 = 5;
const FLAGS: u32 = 6;

const SUBSCRIBED: i32 = 1;
const ENDED: i32 = 2;
const CLOSED: i32 = 4;
const EOF: i32 = 8;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Handler,
    Apply,
    Create,
    Body,
    Subscribe,
    Next,
    End(bool),
    Read(bool),
    Available,
    Close,
    Current,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Handlers, "ofInputStream", HANDLER) => Self::Handler,
        (InputStreamHandler, "apply", APPLY) => Self::Apply,
        (BodySubscribers, "ofInputStream", FACTORY) => Self::Create,
        (SubscriberInputStream, "getBody", BODY) => Self::Body,
        (SubscriberInputStream, "onSubscribe", SUBSCRIBE) => Self::Subscribe,
        (SubscriberInputStream, "onNext", NEXT) => Self::Next,
        (SubscriberInputStream, "onError", ERROR) => Self::End(true),
        (SubscriberInputStream, "onComplete", COMPLETE) => Self::End(false),
        (SubscriberInputStream, "read", "()I") => Self::Read(false),
        (SubscriberInputStream, "read", "([BII)I") => Self::Read(true),
        (SubscriberInputStream, "available", "()I") => Self::Available,
        (SubscriberInputStream, "close", COMPLETE) => Self::Close,
        (SubscriberInputStream, "current", CURRENT) => Self::Current,
    }

    pub(super) fn is_static(self) -> bool {
        matches!(self, Self::Handler | Self::Create | Self::Current)
    }

    pub(super) fn is_internal(self) -> bool {
        matches!(self, Self::Current)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Handler => {
                // Even an unwrapped stream must use the managed exchange.
                // Blocking in a host read would prevent a Java interrupter
                // from running while the next body chunk is outstanding.
                code.push(W::StructNewDefault(instance(InputStreamHandler, linker)));
                Vec::new()
            }
            Self::Apply | Self::Create => {
                create(linker, &mut code);
                Vec::new()
            }
            Self::Body => {
                let completed = linker.call(
                    class,
                    &MethodRef {
                        class: concurrent::Class::Completable.name().into(),
                        name: "completedFuture".into(),
                        descriptor: "(Ljava/lang/Object;)Ljava/util/concurrent/CompletableFuture;"
                            .into(),
                    },
                    false,
                )?;
                code.extend([W::LocalGet(0), W::Call(completed)]);
                Vec::new()
            }
            Self::Subscribe => {
                nonnull(1, linker, &mut code);
                exceptions::open_catch(&mut code);
                has_flag(class, SUBSCRIBED | CLOSED, &mut code);
                code.extend([
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(upstream(linker, "cancel", COMPLETE)?),
                    W::Return,
                    W::End,
                ]);
                mark(class, SUBSCRIBED, &mut code);
                set(class, UPSTREAM, W::LocalGet(1), &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::I64Const(1),
                    W::Call(upstream(linker, "request", REQUEST)?),
                    W::Return,
                ]);
                exceptions::close_catch(&mut code);
                // A failing request or duplicate subscription cancellation is
                // reported by the stream, not thrown from onSubscribe.
                code.push(W::LocalSet(2));
                set(class, FAILURE, W::LocalGet(2), &mut code);
                mark(class, ENDED, &mut code);
                close(class, 2, 3, linker, &mut code)?;
                vec![PAYLOAD; 2]
            }
            Self::Next => {
                nonnull(1, linker, &mut code);
                has_flag(class, ENDED | CLOSED, &mut code);
                code.extend([W::If(BlockType::Empty), W::Return, W::End]);
                code.extend(get(class, 0, PENDING));
                code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                let bad = linker.exception(Builtin::IllegalStateException);
                let text = concat::word("queue is full", linker);
                code.extend([W::LocalGet(0), cast(class)]);
                code.extend(exceptions::new_throwable(
                    bad,
                    W::RefNull(NULL_REF),
                    W::Call(text),
                    false,
                ));
                code.push(put(class, FAILURE));
                close(class, 2, 3, linker, &mut code)?;
                code.extend([W::Return, W::End]);
                set(class, PENDING, W::LocalGet(1), &mut code);
                wake(class, 2, linker, &mut code)?;
                vec![PAYLOAD; 2]
            }
            Self::End(failed) => {
                let waiting = if failed { 2 } else { 1 };
                if failed {
                    nonnull(1, linker, &mut code);
                }
                has_flag(class, ENDED, &mut code);
                code.extend([W::If(BlockType::Empty), W::Return, W::End]);
                mark(class, ENDED, &mut code);
                set(class, UPSTREAM, W::RefNull(NULL_REF), &mut code);
                if failed {
                    set(class, FAILURE, W::LocalGet(1), &mut code);
                }
                wake(class, waiting, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::Read(bulk) => read(class, bulk, linker, &mut code)?,
            Self::Available if linker.classes.target_release() == 11 => {
                // Java 11 inherits InputStream.available().
                code.push(W::I32Const(0));
                Vec::new()
            }
            Self::Available => available(class, linker, &mut code)?,
            Self::Close => {
                has_flag(class, CLOSED, &mut code);
                code.extend([W::If(BlockType::Empty), W::Return, W::End]);
                close(class, 1, 2, linker, &mut code)?;
                vec![PAYLOAD; 2]
            }
            Self::Current => current(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn create<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend((0..6).map(|_| W::RefNull(NULL_REF)));
    code.extend([
        W::I32Const(0),
        W::StructNew(instance(SubscriberInputStream, linker)),
    ]);
}

fn close<R: Read + Seek>(
    class: u32,
    source: u32,
    waiting: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    mark(class, CLOSED, code);
    code.extend(get(class, 0, UPSTREAM));
    code.push(W::LocalSet(source));
    for field in [UPSTREAM, PENDING, CURSOR] {
        set(class, field, W::RefNull(NULL_REF), code);
    }
    wake(class, waiting, linker, code)?;
    code.extend([
        W::LocalGet(source),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(source),
        W::Call(upstream(linker, "cancel", COMPLETE)?),
    ]);
    // Only a direct transport subscription reports the incomplete body's
    // framing error back to the closed stream. Decorators own their errors.
    let subscription = linker
        .classes
        .load_builtin(Builtin::Http(ResponseSubscription));
    code.extend(get(class, 0, FAILURE));
    code.extend([
        W::RefIsNull,
        W::LocalGet(source),
        W::RefTestNonNull(HeapType::Concrete(subscription)),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
    ]);
    code.extend(get(subscription, source, 0));
    code.extend([
        W::Call(linker.import(Import::HttpBodyFailure)),
        put(class, FAILURE),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn wake<R: Read + Seek>(
    class: u32,
    waiting: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(class, 0, WAITING));
    code.extend([
        W::LocalTee(waiting),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    set(class, WAITING, W::RefNull(NULL_REF), code);
    code.extend([
        W::LocalGet(waiting),
        W::RefNull(NULL_REF),
        W::Call(complete(false, linker)?),
        W::Drop,
        W::End,
    ]);
    Ok(())
}

fn current<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const VALUE: u32 = 1;
    const SAVED: u32 = 2;
    let layout = nio::Layout::load(linker)?;
    let byte_buffer = linker
        .classes
        .load_builtin(Builtin::Nio(nio::Class::ByteBuffer));
    let iter = collections::Class::Iterator.name();
    let iterator = virtual_call(
        linker,
        collections::Class::List.name(),
        "iterator",
        "()Ljava/util/Iterator;",
        true,
    )?;
    let has_next = virtual_call(linker, iter, "hasNext", "()Z", true)?;
    let next = virtual_call(linker, iter, "next", "()Ljava/lang/Object;", true)?;
    let request = upstream(linker, "request", REQUEST)?;
    code.push(W::Loop(BlockType::Empty));

    code.extend(get(class, 0, BUFFER));
    code.extend([
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    layout.remaining(VALUE, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        W::Return,
        W::End,
        W::End,
    ]);

    has_flag(class, CLOSED, code);
    code.extend(get(class, 0, FAILURE));
    code.extend([
        W::LocalTee(SAVED),
        W::RefIsNull,
        W::I32Eqz,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    let io = linker.exception(Builtin::IOException);
    let closed = concat::word("closed", linker);
    code.extend(exceptions::new_throwable(
        io,
        W::LocalGet(SAVED),
        W::Call(closed),
        true,
    ));
    code.extend([W::Throw(TAG), W::End]);

    code.extend(get(class, 0, CURSOR));
    code.extend([
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(VALUE),
        W::Call(has_next),
        W::If(BlockType::Empty),
    ]);
    code.extend([W::LocalGet(VALUE), W::Call(next)]);
    linker.checked_cast(byte_buffer, SAVED, code);
    code.push(W::Drop);
    set(class, BUFFER, W::LocalGet(SAVED), code);
    code.extend([W::Br(2), W::End, W::End]);

    // BlockingQueue.take checks interruption even when a list is queued.
    // Reads within the current list and repeated EOF never take the queue.
    has_flag(class, EOF, code);
    code.extend([
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::Call(super::super::lifecycle::interrupted(class, linker)?),
    ]);
    if linker.classes.target_release() < 21 {
        // OpenJDK 11 and 17 catch InterruptedException and retry take().
        // Thread.interrupted() has already cleared the status.
        code.push(W::Drop);
    } else {
        code.push(W::If(BlockType::Empty));
        close(class, VALUE, SAVED, linker, code)?;
        code.extend([
            W::Call(linker.current_thread()),
            W::Call(virtual_call(
                linker,
                Builtin::Thread.name(),
                "interrupt",
                COMPLETE,
                false,
            )?),
            W::StructNewDefault(linker.exception(Builtin::InterruptedException)),
            W::LocalSet(SAVED),
        ]);
        exceptions::wrap_cause(io, SAVED, linker, code)?;
        code.extend([W::Throw(TAG), W::End]);
    }

    code.extend(get(class, 0, PENDING));
    code.extend([
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    set(class, PENDING, W::RefNull(NULL_REF), code);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(VALUE),
        W::Call(iterator),
        put(class, CURSOR),
    ]);
    code.extend(get(class, 0, UPSTREAM));
    code.extend([
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        W::I64Const(1),
        W::Call(request),
        W::End,
        W::Br(1),
        W::End,
    ]);

    has_flag(class, ENDED, code);
    code.push(W::If(BlockType::Empty));
    mark(class, EOF, code);
    code.extend([W::RefNull(NULL_REF), W::Return, W::End]);
    code.extend(get(class, 0, WAITING));
    code.extend([
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(future(linker)),
        W::LocalSet(VALUE),
    ]);
    set(class, WAITING, W::LocalGet(VALUE), code);
    // Service completions in bounded intervals, just like send(), so a
    // Java thread can interrupt this read without waiting for body data.
    code.extend([
        W::End,
        W::LocalGet(VALUE),
        cast(linker.builtin_instance(Builtin::Concurrent(concurrent::Class::Completable))),
        W::I64Const(5_000_000),
        W::Call(concurrent::drive(linker)),
        W::Br(0),
        W::End,
        W::Unreachable,
    ]);
    Ok(vec![PAYLOAD; 2])
}

fn read<R: Read + Seek>(
    class: u32,
    bulk: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const COUNT: u32 = 4;
    let buffer = if bulk { 5 } else { 1 };
    // Java 11 asks for a buffer before checking the destination range.
    // ByteBuffer.get validates only the number actually transferred.
    if bulk && linker.classes.target_release() != 11 {
        resource::buffer_capacity(COUNT, linker.exception(Builtin::NullPointerException), code);
        resource::check_buffer(
            2,
            3,
            COUNT,
            linker.exception(Builtin::IndexOutOfBoundsException),
            code,
        );
        code.extend([
            W::LocalGet(3),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }
    let current = linker.call(
        class,
        &MethodRef {
            class: SubscriberInputStream.name().into(),
            name: "current".into(),
            descriptor: CURRENT.into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(current),
        W::LocalTee(buffer),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::Return,
        W::End,
    ]);
    if !bulk {
        let read = virtual_call(linker, nio::Class::ByteBuffer.name(), "get", "()B", false)?;
        code.extend([
            W::LocalGet(buffer),
            W::Call(read),
            W::I32Const(255),
            W::I32And,
        ]);
        return Ok(vec![PAYLOAD]);
    }

    let layout = nio::Layout::load(linker)?;
    layout.remaining(buffer, code);
    code.extend([
        W::LocalSet(COUNT),
        W::LocalGet(COUNT),
        W::LocalGet(3),
        W::LocalGet(COUNT),
        W::LocalGet(3),
        W::I32LtS,
        W::Select,
        W::LocalSet(COUNT),
        W::LocalGet(buffer),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(COUNT),
        W::Call(read_bytes(linker)?),
        W::Drop,
        W::LocalGet(COUNT),
    ]);
    Ok(vec![ValType::I32, PAYLOAD])
}

fn available<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let layout = nio::Layout::load(linker)?;
    has_flag(class, CLOSED, code);
    code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
    code.extend(get(class, 0, BUFFER));
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    layout.remaining(1, code);
    code.extend([
        W::LocalTee(2),
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Return,
        W::End,
        W::End,
    ]);
    code.extend(get(class, 0, CURSOR));
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
    ]);
    let has_next = virtual_call(
        linker,
        collections::Class::Iterator.name(),
        "hasNext",
        "()Z",
        true,
    )?;
    code.extend([
        W::Call(has_next),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::End,
    ]);
    code.extend(get(class, 0, PENDING));
    code.extend([W::RefIsNull, W::I32Eqz]);
    Ok(vec![PAYLOAD, ValType::I32])
}

fn upstream<R: Read + Seek>(linker: &mut Linker<R>, name: &str, descriptor: &str) -> Result<u32> {
    virtual_call(linker, FlowSubscription.name(), name, descriptor, true)
}

fn has_flag(class: u32, bit: i32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, 0, FLAGS));
    code.extend([W::I32Const(bit), W::I32And, W::I32Eqz, W::I32Eqz]);
}

fn mark(class: u32, bit: i32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(get(class, 0, FLAGS));
    code.extend([W::I32Const(bit), W::I32Or, put(class, FLAGS)]);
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
