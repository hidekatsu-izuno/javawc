//! A byte-array iterable used as a demand-driven HTTP request body.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        Body,
        documents::{field, nonnull},
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::{Linker, NULL_REF},
    },
};

use super::{Class, upload::virtual_call};

const SUBSCRIBER: u32 = 0;
const ITERATOR: u32 = 1;
const ARRAY: u32 = 2;
const OFFSET: u32 = 3;
const DEMAND: u32 = 4;
const PHASE: u32 = 5;
const ERROR: u32 = 6;

const IDLE: i32 = 0;
const DRAINING: i32 = 1;
const ENDED: i32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create,
    Length,
    Subscribe,
    Request,
    Cancel,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Publishers, "ofByteArrays", "(Ljava/lang/Iterable;)Ljava/net/http/HttpRequest$BodyPublisher;") => Self::Create,
        (Class::IterablePublisher, "contentLength", "()J") => Self::Length,
        (Class::IterablePublisher, "subscribe", "(Ljava/util/concurrent/Flow$Subscriber;)V") => Self::Subscribe,
        (Class::IterableSubscription, "request", "(J)V") => Self::Request,
        (Class::IterableSubscription, "cancel", "()V") => Self::Cancel,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Create => {
                nonnull(0, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::I64Const(0),
                    W::StructNew(linker.builtin_instance(Builtin::Http(Class::IterablePublisher))),
                ]);
                Vec::new()
            }
            Self::Length => length(class, linker, &mut code)?,
            Self::Subscribe => {
                nonnull(1, linker, &mut code);
                code.extend([W::LocalGet(1), W::LocalGet(1)]);
                iterator(class, linker, &mut code)?;
                subscription(linker, &mut code);
                code.push(W::Call(subscriber_call(
                    linker,
                    "onSubscribe",
                    "(Ljava/util/concurrent/Flow$Subscription;)V",
                )?));
                Vec::new()
            }
            Self::Request => request(class, linker, &mut code)?,
            Self::Cancel => {
                end(class, &mut code);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn subscription<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::I64Const(0),
        W::I32Const(IDLE),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(Builtin::Http(Class::IterableSubscription))),
    ]);
}

fn iterator<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, 0, 0, code);
    code.push(W::Call(virtual_call(
        linker,
        "java/lang/Iterable",
        "iterator",
        "()Ljava/util/Iterator;",
        true,
    )?));
    Ok(())
}

struct IteratorCalls {
    has_next: u32,
    next: u32,
    bytes: u32,
}

impl IteratorCalls {
    fn link<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        Ok(Self {
            has_next: virtual_call(linker, "java/util/Iterator", "hasNext", "()Z", true)?,
            next: virtual_call(
                linker,
                "java/util/Iterator",
                "next",
                "()Ljava/lang/Object;",
                true,
            )?,
            bytes: linker.classes.load("[B")?,
        })
    }

    fn take<R: Read + Seek>(
        &self,
        iter: u32,
        value: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend([W::LocalGet(iter), W::Call(self.next)]);
        exceptions::check_nonnull(code, value, linker.exception(Builtin::NullPointerException));
        code.extend([
            W::RefTestNonNull(HeapType::Concrete(self.bytes)),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ClassCastException),
        ));
        code.push(W::End);
    }
}

fn length<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if linker.classes.target_release() > 11 {
        code.push(W::I64Const(-1));
        return Ok(Vec::new());
    }

    // OpenJDK 11 computes and caches a positive length; zero is its cache sentinel.
    const TOTAL: u32 = 1;
    const ITER: u32 = 2;
    const VALUE: u32 = 3;
    let calls = IteratorCalls::link(linker)?;
    field(class, 1, 0, code);
    code.extend([W::LocalTee(TOTAL), W::I64Eqz, W::If(BlockType::Empty)]);
    iterator(class, linker, code)?;
    code.push(W::LocalSet(ITER));
    nonnull(ITER, linker, code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(calls.has_next),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    calls.take(ITER, VALUE, linker, code);
    code.extend([
        W::LocalGet(TOTAL),
        W::LocalGet(VALUE),
        W::RefCastNonNull(HeapType::Concrete(calls.bytes)),
        W::ArrayLen,
        W::I64ExtendI32U,
        W::I64Add,
        W::LocalTee(TOTAL),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ArithmeticException),
    ));
    code.extend([W::End, W::Br(0), W::End, W::End]);
    set(class, 1, [W::LocalGet(TOTAL)], code);
    code.extend([W::End, W::LocalGet(TOTAL)]);
    Ok(vec![ValType::I64, PAYLOAD, PAYLOAD])
}

fn request<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITER: u32 = 2;
    const VALUE: u32 = 3;
    const REMAINING: u32 = 4;
    const COUNT: u32 = 5;
    const COPY: u32 = 6;
    const TOTAL: u32 = 7;
    const MORE: u32 = 8;
    const BUFFER_SIZE: u32 = 9;
    const READING: u32 = 10;
    code.extend(super::emit::buffer_size(linker));
    code.push(W::LocalSet(BUFFER_SIZE));
    let calls = IteratorCalls::link(linker)?;
    let on_error = subscriber_call(linker, "onError", "(Ljava/lang/Throwable;)V")?;
    let on_complete = subscriber_call(linker, "onComplete", "()V")?;
    let on_next = subscriber_call(linker, "onNext", "(Ljava/lang/Object;)V")?;
    let wrap = linker.call(
        class,
        &MethodRef {
            class: "java/nio/ByteBuffer".into(),
            name: "wrap".into(),
            descriptor: "([BII)Ljava/nio/ByteBuffer;".into(),
        },
        false,
    )?;
    phase_is(class, ENDED, code);
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);

    // Add demand before starting the drain, so an onNext callback can request
    // another buffer without making a nested onNext call.
    demand_failed(class, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend([
        W::LocalGet(1),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
    ]);
    code.extend([W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))]);
    super::stream_publisher::invalid_demand(VALUE, linker, code)?;
    code.push(put(class, ERROR));
    code.push(W::Else);
    field(class, DEMAND, 0, code);
    code.extend([W::LocalGet(1), W::I64Add, W::LocalSet(TOTAL)]);
    set(
        class,
        DEMAND,
        [
            W::I64Const(i64::MAX),
            W::LocalGet(TOTAL),
            W::LocalGet(TOTAL),
            W::I64Const(0),
            W::I64LtS,
            W::Select,
        ],
        code,
    );
    code.extend([W::End, W::End]);
    phase_is(class, DRAINING, code);
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    set(class, PHASE, [W::I32Const(DRAINING)], code);
    field(class, ITERATOR, 0, code);
    code.push(W::LocalSet(ITER));

    exceptions::open_catch(code);
    // PullPublisher processes a scheduled error before starting a drain.
    // Reentrant demand is accumulated by request() while onNext is running.
    code.push(W::Loop(BlockType::Empty));
    demand_failed(class, code);
    code.push(W::If(BlockType::Empty));
    end(class, code);
    field(class, SUBSCRIBER, 0, code);
    field(class, ERROR, 0, code);
    code.extend([W::Call(on_error), W::Return, W::End]);

    let cast = || W::RefCastNonNull(HeapType::Concrete(calls.bytes));
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    field(class, DEMAND, 0, code);
    code.extend([W::I64Eqz, W::BrIf(1)]);
    code.extend([W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))]);
    field(class, DEMAND, 0, code);
    code.extend([W::I64Const(1), W::I64Sub, put(class, DEMAND)]);
    phase_is(class, ENDED, code);
    code.push(W::BrIf(1));
    field(class, ARRAY, 0, code);
    code.extend([W::LocalTee(VALUE), W::RefIsNull, W::If(BlockType::Empty)]);
    // Only the iterator accesses inside the demand loop report failures
    // via onError on Java 17+. Callbacks and the final probe propagate.
    if linker.classes.target_release() >= 17 {
        code.extend([W::I32Const(1), W::LocalSet(READING)]);
    }
    nonnull(ITER, linker, code);
    code.extend([
        W::LocalGet(ITER),
        W::Call(calls.has_next),
        W::I32Eqz,
        W::BrIf(2),
        // Empty arrays are skipped within a single next() operation.
        // The last empty array is delivered as a zero-length buffer.
        W::Loop(BlockType::Empty),
    ]);
    calls.take(ITER, VALUE, linker, code);
    code.extend([
        W::LocalGet(VALUE),
        cast(),
        W::ArrayLen,
        W::LocalTee(REMAINING),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(calls.has_next),
        W::BrIf(1),
        W::End,
        W::End,
        W::I32Const(0),
        W::LocalSet(READING),
    ]);
    // Snapshot multi-buffer arrays before the first callback. Later demand
    // continues from that snapshot even if the publisher's source is mutated.
    code.extend([
        W::LocalGet(REMAINING),
        W::LocalGet(BUFFER_SIZE),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(REMAINING),
        W::ArrayNewDefault(calls.bytes),
        W::LocalTee(COPY),
        cast(),
        W::I32Const(0),
        W::LocalGet(VALUE),
        cast(),
        W::I32Const(0),
        W::LocalGet(REMAINING),
        array_copy(calls.bytes),
        W::LocalGet(COPY),
        W::LocalSet(VALUE),
        W::End,
    ]);
    set(class, ARRAY, [W::LocalGet(VALUE)], code);
    set(class, OFFSET, [W::I32Const(0)], code);
    code.push(W::End);

    code.extend([W::LocalGet(VALUE), cast(), W::ArrayLen]);
    field(class, OFFSET, 0, code);
    code.extend([
        W::I32Sub,
        W::LocalSet(REMAINING),
        W::LocalGet(BUFFER_SIZE),
        W::LocalGet(REMAINING),
        W::LocalGet(REMAINING),
        W::LocalGet(BUFFER_SIZE),
        W::I32GtU,
        W::Select,
        W::LocalSet(COUNT),
        W::LocalGet(BUFFER_SIZE),
        W::ArrayNewDefault(calls.bytes),
        W::LocalTee(COPY),
        cast(),
        W::I32Const(0),
        W::LocalGet(VALUE),
        cast(),
    ]);
    field(class, OFFSET, 0, code);
    code.extend([
        W::LocalGet(COUNT),
        array_copy(calls.bytes),
        W::LocalGet(REMAINING),
        W::LocalGet(COUNT),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    set(class, ARRAY, [W::RefNull(NULL_REF)], code);
    code.push(W::Else);
    code.extend([W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))]);
    field(class, OFFSET, 0, code);
    code.extend([W::LocalGet(COUNT), W::I32Add, put(class, OFFSET), W::End]);
    field(class, SUBSCRIBER, 0, code);
    code.extend([
        W::LocalGet(COPY),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::Call(wrap),
        W::Call(on_next),
        W::Br(0),
        W::End,
        W::End,
        // PullTask checks hasNext again after the drain, even on cancel.
        // A queued buffer satisfies this check without polling the source.
        W::I32Const(0),
        W::LocalSet(READING),
        W::LocalGet(REMAINING),
        W::LocalGet(COUNT),
        W::I32GtU,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(ITER),
        W::Call(calls.has_next),
        W::End,
        W::LocalSet(MORE),
    ]);
    phase_is(class, ENDED, code);
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    code.extend([W::LocalGet(MORE), W::I32Eqz, W::If(BlockType::Empty)]);
    end(class, code);
    field(class, SUBSCRIBER, 0, code);
    code.extend([W::Call(on_complete), W::Return, W::End]);
    demand_failed(class, code);
    code.push(W::BrIf(0));
    set(class, PHASE, [W::I32Const(IDLE)], code);
    code.extend([W::Return, W::End]);
    exceptions::close_catch(code);

    code.push(W::LocalSet(VALUE));
    phase_is(class, ENDED, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        W::Throw(TAG),
        W::End,
    ]);
    code.extend([W::LocalGet(READING), W::I32Eqz, W::If(BlockType::Empty)]);
    set(class, PHASE, [W::I32Const(IDLE)], code);
    code.extend([W::LocalGet(VALUE), W::Throw(TAG), W::End]);
    end(class, code);
    field(class, SUBSCRIBER, 0, code);
    code.extend([W::LocalGet(VALUE), W::Call(on_error)]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I64,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn demand_failed(class: u32, code: &mut Vec<W<'static>>) {
    field(class, ERROR, 0, code);
    code.extend([W::RefIsNull, W::I32Eqz]);
}

fn phase_is(class: u32, phase: i32, code: &mut Vec<W<'static>>) {
    field(class, PHASE, 0, code);
    code.extend([W::I32Const(phase), W::I32Eq]);
}

fn end(class: u32, code: &mut Vec<W<'static>>) {
    set(class, PHASE, [W::I32Const(ENDED)], code);
    set(class, ITERATOR, [W::RefNull(NULL_REF)], code);
    set(class, ARRAY, [W::RefNull(NULL_REF)], code);
}

fn set<const N: usize>(class: u32, index: u32, value: [W<'static>; N], code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))]);
    code.extend(value);
    code.push(put(class, index));
}

fn put(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}

fn array_copy(bytes: u32) -> W<'static> {
    W::ArrayCopy {
        array_type_index_dst: bytes,
        array_type_index_src: bytes,
    }
}

fn subscriber_call<R: Read + Seek>(
    linker: &mut Linker<R>,
    name: &str,
    descriptor: &str,
) -> Result<u32> {
    virtual_call(linker, Class::FlowSubscriber.name(), name, descriptor, true)
}
