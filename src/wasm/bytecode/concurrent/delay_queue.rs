//! Delayed elements ordered by their Java Comparable implementation.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, BRIDGE, MethodRef, PUBLIC, SYNTHETIC},
    wasm::bytecode::{
        collections::Class as Collections,
        documents::{cast, field, nonnull, throw, virtual_call},
        exceptions::{Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
    },
};

use super::{Class, blocking_queue::Wait, future_task::clock};

const HEAP: u32 = 0;
const LOCK: u32 = 1;
const DELAY: &str = "(Ljava/util/concurrent/TimeUnit;)J";
const DELAYED_RESULT: &str = "()Ljava/util/concurrent/Delayed;";
const DELAYED_POLL: &str = "(JLjava/util/concurrent/TimeUnit;)Ljava/util/concurrent/Delayed;";
const DELAYED_INSERT: &str = "(Ljava/util/concurrent/Delayed;)Z";
const DELAYED_OFFER: &str = "(Ljava/util/concurrent/Delayed;JLjava/util/concurrent/TimeUnit;)Z";
const DELAYED_PUT: &str = "(Ljava/util/concurrent/Delayed;)V";
const REF: &str = "()Ljava/lang/Object;";
const INSERT: &str = "(Ljava/lang/Object;)Z";
const POLL_TIMED: &str = "(JLjava/util/concurrent/TimeUnit;)Ljava/lang/Object;";
const OFFER_TIMED: &str = "(Ljava/lang/Object;JLjava/util/concurrent/TimeUnit;)Z";
const PUT: &str = "(Ljava/lang/Object;)V";
const DRAIN: &str = "(Ljava/util/Collection;)I";
const DRAIN_LIMIT: &str = "(Ljava/util/Collection;I)I";

const QUEUE: Builtin = Builtin::Collections(Collections::Queue);
const PRIORITY: Builtin = Builtin::Collections(Collections::PriorityQueue);
const COLLECTION: Builtin = Builtin::Collections(Collections::Collection);
const UNIT: Builtin = Builtin::Concurrent(Class::TimeUnit);
const DELAYED: Builtin = Builtin::Concurrent(Class::Delayed);
const DELAY_QUEUE: Builtin = Builtin::Concurrent(Class::DelayQueue);

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD];

#[derive(Clone, Copy)]
pub(super) enum Method {
    Abstract,
    Init(bool),
    Add(bool),
    Take(Wait),
    Delegate(&'static str, &'static str),
    Capacity,
    Remove,
    Clear,
    Drain(bool),
    Bridge(&'static str, &'static str, u32, bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Delayed, "getDelay", DELAY) => Self::Abstract,
        (Class::DelayQueue, "<init>", "()V" | "(Ljava/util/Collection;)V") => Self::Init(descriptor != "()V"),
        (Class::DelayQueue, "add" | "offer", DELAYED_INSERT) => Self::Add(false),
        (Class::DelayQueue, "offer", DELAYED_OFFER) => Self::Add(false),
        (Class::DelayQueue, "put", DELAYED_PUT) => Self::Add(true),
        (Class::DelayQueue, "poll", DELAYED_RESULT) => Self::Take(Wait::Never),
        (Class::DelayQueue, "take", DELAYED_RESULT) => Self::Take(Wait::UntilReady),
        (Class::DelayQueue, "poll", DELAYED_POLL) => Self::Take(Wait::Timed),
        (Class::DelayQueue, "peek", DELAYED_RESULT) => Self::Delegate("peek", REF),
        (Class::DelayQueue, "size", "()I") => Self::Delegate("size", "()I"),
        (Class::DelayQueue, "iterator", "()Ljava/util/Iterator;") => Self::Delegate("iterator", "()Ljava/util/Iterator;"),
        (Class::DelayQueue, "remainingCapacity", "()I") => Self::Capacity,
        (Class::DelayQueue, "remove", INSERT) => Self::Remove,
        (Class::DelayQueue, "clear", "()V") => Self::Clear,
        (Class::DelayQueue, "drainTo", DRAIN | DRAIN_LIMIT) => Self::Drain(descriptor == DRAIN_LIMIT),
        (Class::DelayQueue, "add", INSERT) => Self::Bridge("add", DELAYED_INSERT, 1, true),
        (Class::DelayQueue, "offer", INSERT) => Self::Bridge("offer", DELAYED_INSERT, 1, true),
        (Class::DelayQueue, "offer", OFFER_TIMED) => Self::Bridge("offer", DELAYED_OFFER, 3, true),
        (Class::DelayQueue, "put", PUT) => Self::Bridge("put", DELAYED_PUT, 1, true),
        (Class::DelayQueue, "peek", REF) => Self::Bridge("peek", DELAYED_RESULT, 0, false),
        (Class::DelayQueue, "poll", REF) => Self::Bridge("poll", DELAYED_RESULT, 0, false),
        (Class::DelayQueue, "poll", POLL_TIMED) => Self::Bridge("poll", DELAYED_POLL, 2, false),
        (Class::DelayQueue, "take", REF) => Self::Bridge("take", DELAYED_RESULT, 0, false),
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Bridge(..) => SYNTHETIC | BRIDGE,
                _ => 0,
            }
    }

    pub(super) fn lock(self) -> Option<u32> {
        matches!(
            self,
            Self::Add(_)
                | Self::Take(_)
                | Self::Delegate(..)
                | Self::Remove
                | Self::Clear
                | Self::Drain(_)
        )
        .then_some(LOCK)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        queue: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => unreachable!("abstract delay operation"),
            Self::Init(collection) => init(queue, collection, linker, code),
            Self::Add(discard) => {
                field(queue, HEAP, 0, code);
                let insert = virtual_call(QUEUE, "offer", INSERT, linker)?;
                code.extend([W::LocalGet(1), W::Call(insert), W::Drop]);
                signal(queue, linker, code)?;
                if !discard {
                    code.push(W::I32Const(1));
                }
                Ok(Vec::new())
            }
            Self::Take(wait) => take(queue, wait, true, linker, code),
            Self::Delegate(name, descriptor) => {
                field(queue, HEAP, 0, code);
                let contract = if name == "peek" { QUEUE } else { COLLECTION };
                code.push(W::Call(virtual_call(contract, name, descriptor, linker)?));
                Ok(Vec::new())
            }
            Self::Capacity => {
                code.push(W::I32Const(i32::MAX));
                Ok(Vec::new())
            }
            Self::Remove => {
                let remove = virtual_call(COLLECTION, "remove", INSERT, linker)?;
                field(queue, HEAP, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(remove),
                    W::LocalTee(2),
                    W::If(BlockType::Empty),
                ]);
                signal(queue, linker, code)?;
                code.extend([W::End, W::LocalGet(2)]);
                Ok(vec![ValType::I32])
            }
            Self::Clear => {
                field(queue, HEAP, 0, code);
                code.push(W::Call(virtual_call(COLLECTION, "clear", "()V", linker)?));
                signal(queue, linker, code)?;
                Ok(Vec::new())
            }
            Self::Drain(limited) => drain(queue, limited, true, linker, code),
            Self::Bridge(name, descriptor, args, cast_item) => {
                let call = virtual_call(DELAY_QUEUE, name, descriptor, linker)?;
                code.push(W::LocalGet(0));
                for arg in 1..=args {
                    code.push(W::LocalGet(arg));
                    if arg == 1 && cast_item {
                        let delayed = linker.classes.load_builtin(DELAYED);
                        linker.checked_cast(delayed, args + 1, code);
                    }
                }
                code.push(W::Call(call));
                Ok(if cast_item { vec![PAYLOAD] } else { Vec::new() })
            }
        }
    }
}

fn init<R: Read + Seek>(
    queue: u32,
    collection: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let scratch = if collection { 2 } else { 1 };
    let heap = linker.builtin_instance(PRIORITY);
    let lock = linker.builtin_instance(Builtin::Object);
    let init = linker
        .construct(
            queue,
            &MethodRef {
                class: PRIORITY.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            heap,
            heap,
        )?
        .expect("PriorityQueue constructor");
    code.extend([
        W::LocalGet(0),
        cast(queue),
        W::StructNewDefault(heap),
        W::LocalTee(scratch),
        W::Call(init),
        W::LocalGet(scratch),
        W::StructSet {
            struct_type_index: queue,
            field_index: HEAP,
        },
        W::LocalGet(0),
        cast(queue),
        W::StructNewDefault(lock),
        W::StructSet {
            struct_type_index: queue,
            field_index: LOCK,
        },
    ]);
    if collection {
        let add = virtual_call(COLLECTION, "addAll", "(Ljava/util/Collection;)Z", linker)?;
        code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(add), W::Drop]);
    }
    Ok(vec![PAYLOAD])
}

fn peek<R: Read + Seek>(
    queue: u32,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(queue, HEAP, 0, code);
    code.extend([
        W::Call(virtual_call(QUEUE, "peek", REF, linker)?),
        W::LocalSet(result),
    ]);
    Ok(())
}

fn delay<R: Read + Seek>(
    first: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let nanos = linker.object_constant(UNIT, "NANOSECONDS");
    let get = virtual_call(DELAYED, "getDelay", DELAY, linker)?;
    code.extend([
        W::LocalGet(first),
        W::Call(linker.initialize(nanos.owner)),
        W::GlobalGet(nanos.index),
        W::Call(get),
    ]);
    Ok(())
}

pub(super) fn take<R: Read + Seek>(
    queue: u32,
    wait: Wait,
    delayed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let timed = matches!(wait, Wait::Timed);
    let blocking = !matches!(wait, Wait::Never);
    let first = if timed { 3 } else { 1 };
    let due = first + 1;
    let timeout = first + 2;
    let started = first + 3;
    let remaining = first + 4;
    if timed {
        nonnull(2, linker, code);
        let to_nanos = virtual_call(UNIT, "toNanos", "(J)J", linker)?;
        code.extend([
            W::LocalGet(2),
            W::LocalGet(1),
            W::Call(to_nanos),
            W::LocalSet(timeout),
        ]);
        clock(linker, code);
        code.push(W::LocalSet(started));
    }
    if blocking {
        let interrupted = linker.call(
            0,
            &MethodRef {
                class: Builtin::Thread.name().into(),
                name: "interrupted".into(),
                descriptor: "()Z".into(),
            },
            false,
        )?;
        code.extend([W::Call(interrupted), W::If(BlockType::Empty)]);
        throw(Builtin::InterruptedException, linker, code);
        code.extend([W::End, W::Loop(BlockType::Empty)]);
    }
    peek(queue, first, linker, code)?;
    code.extend([
        W::LocalGet(first),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(i64::MAX),
        W::Else,
    ]);
    if delayed {
        delay(first, linker, code)?;
    } else {
        code.push(W::I64Const(0));
    }
    code.extend([
        W::End,
        W::LocalTee(due),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
    ]);
    remove_head(queue, linker, code)?;
    code.extend([W::LocalSet(first)]);
    if delayed {
        signal(queue, linker, code)?;
    }
    code.extend([W::LocalGet(first), W::Return, W::End]);
    if !blocking {
        code.push(W::RefNull(NULL_REF));
        return Ok(vec![PAYLOAD, ValType::I64]);
    }
    if timed {
        code.extend([
            W::LocalGet(timeout),
            W::I64Const(0),
            W::I64LeS,
            W::If(BlockType::Empty),
        ]);
        code.extend([
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
            W::LocalGet(timeout),
        ]);
        clock(linker, code);
        code.extend([
            W::LocalGet(started),
            W::I64Sub,
            W::I64Sub,
            W::LocalTee(remaining),
            W::I64Const(0),
            W::I64LeS,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
            W::LocalGet(remaining),
            W::LocalGet(due),
            W::LocalGet(remaining),
            W::LocalGet(due),
            W::I64LtS,
            W::Select,
            W::LocalSet(due),
        ]);
        wait_nanos(queue, due, linker, code)?;
    } else {
        code.extend([W::LocalGet(first), W::RefIsNull, W::If(BlockType::Empty)]);
        field(queue, LOCK, 0, code);
        code.extend([
            W::Call(virtual_call(Builtin::Object, "wait", "()V", linker)?),
            W::Else,
        ]);
        wait_nanos(queue, due, linker, code)?;
        code.push(W::End);
    }
    code.extend([W::Br(0), W::End, W::RefNull(NULL_REF)]);
    Ok(if timed {
        vec![
            PAYLOAD,
            ValType::I64,
            ValType::I64,
            ValType::I64,
            ValType::I64,
        ]
    } else {
        vec![PAYLOAD, ValType::I64]
    })
}

fn wait_nanos<R: Read + Seek>(
    queue: u32,
    timeout: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let wait = virtual_call(Builtin::Object, "wait", "(JI)V", linker)?;
    field(queue, LOCK, 0, code);
    code.extend([
        W::LocalGet(timeout),
        W::I64Const(1_000_000),
        W::I64DivU,
        W::LocalGet(timeout),
        W::I64Const(1_000_000),
        W::I64RemU,
        W::I32WrapI64,
        W::Call(wait),
    ]);
    Ok(())
}

pub(super) fn drain<R: Read + Seek>(
    queue: u32,
    limited: bool,
    delayed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let count = if limited { 3 } else { 2 };
    let first = count + 1;
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    if limited {
        code.extend([W::LocalGet(count), W::LocalGet(2), W::I32GeS, W::BrIf(1)]);
    }
    peek(queue, first, linker, code)?;
    code.extend([W::LocalGet(first), W::RefIsNull, W::BrIf(1)]);
    if delayed {
        delay(first, linker, code)?;
        code.extend([W::I64Const(0), W::I64GtS, W::BrIf(1)]);
    }
    let add = virtual_call(COLLECTION, "add", INSERT, linker)?;
    code.extend([W::LocalGet(1), W::LocalGet(first), W::Call(add), W::Drop]);
    remove_head(queue, linker, code)?;
    code.push(W::Drop);
    if delayed {
        signal(queue, linker, code)?;
    }
    code.extend([
        W::LocalGet(count),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(count),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(count),
    ]);
    Ok(vec![ValType::I32, PAYLOAD])
}

fn remove_head<R: Read + Seek>(
    queue: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(queue, HEAP, 0, code);
    code.push(W::Call(virtual_call(QUEUE, "poll", REF, linker)?));
    Ok(())
}

fn signal<R: Read + Seek>(
    queue: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(queue, LOCK, 0, code);
    code.push(W::Call(virtual_call(
        Builtin::Object,
        "notifyAll",
        "()V",
        linker,
    )?));
    Ok(())
}
