//! One-way and bidirectional handoffs for SynchronousQueue and Exchanger.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{MethodRef, PUBLIC},
    wasm::bytecode::{
        collections::Class as Collections,
        documents::{cast, field, nonnull, throw, virtual_call},
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::{Linker, NULL_REF},
    },
};

use super::{Class, blocking_queue::Wait, future_task::clock};

const DEQUE: Builtin = Builtin::Collections(Collections::Deque);
const ARRAY_DEQUE: Builtin = Builtin::Collections(Collections::ArrayDeque);
const COLLECTION: Builtin = Builtin::Collections(Collections::Collection);
const UNIT: Builtin = Builtin::Concurrent(Class::TimeUnit);
const SYNC_QUEUE: Builtin = Builtin::Concurrent(Class::SynchronousQueue);
const WAITER: Builtin = Builtin::Concurrent(Class::SynchronousWaiter);
const PUTTERS: u32 = 0;
const TAKERS: u32 = 1;
const FAIR: u32 = 2;
const LOCK: u32 = 3;
const SLOT: u32 = 0;
const EXCHANGE_LOCK: u32 = 1;
const ELEMENT: u32 = 0;
const DELIVERED: u32 = 1;
const OFFER: &str = "(Ljava/lang/Object;)Z";
const TAKE: &str = "()Ljava/lang/Object;";
const POLL_TIMED: &str = "(JLjava/util/concurrent/TimeUnit;)Ljava/lang/Object;";
const OFFER_TIMED: &str = "(Ljava/lang/Object;JLjava/util/concurrent/TimeUnit;)Z";
const DRAIN: &str = "(Ljava/util/Collection;)I";
const DRAIN_LIMIT: &str = "(Ljava/util/Collection;I)I";

pub(super) const EXCHANGER_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD];
pub(super) const QUEUE_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD];
pub(super) const WAITER_FIELDS: &[ValType] = &[PAYLOAD, ValType::I32];

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init(bool),
    InitExchanger,
    Exchange(Wait),
    Change(bool, Wait),
    Number(i32),
    Null,
    Clear,
    Iterator,
    Drain(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Exchanger, "<init>", "()V") => Self::InitExchanger,
        (Class::Exchanger, "exchange", "(Ljava/lang/Object;)Ljava/lang/Object;") => Self::Exchange(Wait::UntilReady),
        (Class::Exchanger, "exchange", "(Ljava/lang/Object;JLjava/util/concurrent/TimeUnit;)Ljava/lang/Object;") => Self::Exchange(Wait::Timed),
        (Class::SynchronousQueue, "<init>", "()V" | "(Z)V") => Self::Init(descriptor == "(Z)V"),
        (Class::SynchronousQueue, "offer", OFFER) => Self::Change(false, Wait::Never),
        (Class::SynchronousQueue, "offer", OFFER_TIMED) => Self::Change(false, Wait::Timed),
        (Class::SynchronousQueue, "put", "(Ljava/lang/Object;)V") => Self::Change(false, Wait::UntilReady),
        (Class::SynchronousQueue, "poll", TAKE) => Self::Change(true, Wait::Never),
        (Class::SynchronousQueue, "poll", POLL_TIMED) => Self::Change(true, Wait::Timed),
        (Class::SynchronousQueue, "take", TAKE) => Self::Change(true, Wait::UntilReady),
        (Class::SynchronousQueue, "remainingCapacity" | "size", "()I") => Self::Number(0),
        (Class::SynchronousQueue, "contains" | "remove", OFFER) => Self::Number(0),
        (Class::SynchronousQueue, "isEmpty", "()Z") => Self::Number(1),
        (Class::SynchronousQueue, "peek", TAKE) => Self::Null,
        (Class::SynchronousQueue, "clear", "()V") => Self::Clear,
        (Class::SynchronousQueue, "iterator", "()Ljava/util/Iterator;") => Self::Iterator,
        (Class::SynchronousQueue, "drainTo", DRAIN | DRAIN_LIMIT) => Self::Drain(descriptor == DRAIN_LIMIT),
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
    }

    pub(super) fn lock(self) -> Option<u32> {
        match self {
            Self::Change(..) | Self::Drain(_) => Some(LOCK),
            Self::Exchange(_) => Some(EXCHANGE_LOCK),
            _ => None,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::InitExchanger => {
                let lock = linker.builtin_instance(Builtin::Object);
                set(class, 0, EXCHANGE_LOCK, W::StructNewDefault(lock), code);
                Ok(Vec::new())
            }
            Self::Exchange(wait) => exchange(class, wait, linker, code),
            Self::Init(fair) => init(class, fair, linker, code),
            Self::Change(read, wait) => transfer(class, read, wait, linker, code),
            Self::Number(number) => {
                code.push(W::I32Const(number));
                Ok(Vec::new())
            }
            Self::Null => {
                code.push(W::RefNull(NULL_REF));
                Ok(Vec::new())
            }
            Self::Clear => Ok(Vec::new()),
            Self::Iterator => {
                let empty = call(
                    Builtin::Collections(Collections::Collections),
                    "emptyList",
                    "()Ljava/util/List;",
                    linker,
                )?;
                let iter = virtual_call(COLLECTION, "iterator", "()Ljava/util/Iterator;", linker)?;
                code.extend([W::Call(empty), W::Call(iter)]);
                Ok(Vec::new())
            }
            Self::Drain(limited) => drain(limited, linker, code),
        }
    }
}

fn init<R: Read + Seek>(
    queue: u32,
    fair: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let scratch = if fair { 2 } else { 1 };
    let deque = linker.builtin_instance(ARRAY_DEQUE);
    let init = linker
        .construct(
            queue,
            &MethodRef {
                class: ARRAY_DEQUE.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            deque,
            deque,
        )?
        .expect("ArrayDeque constructor");
    for index in [PUTTERS, TAKERS] {
        code.extend([
            W::LocalGet(0),
            cast(queue),
            W::StructNewDefault(deque),
            W::LocalTee(scratch),
            W::Call(init),
            W::LocalGet(scratch),
            W::StructSet {
                struct_type_index: queue,
                field_index: index,
            },
        ]);
    }
    if fair {
        set(queue, 0, FAIR, W::LocalGet(1), code);
    }
    let lock = linker.builtin_instance(Builtin::Object);
    set(queue, 0, LOCK, W::StructNewDefault(lock), code);
    Ok(vec![PAYLOAD])
}

#[derive(Clone, Copy)]
enum Location {
    Queue(u32),
    Exchange,
}

struct Attempt {
    queue: u32,
    node: u32,
    failure: u32,
    duration: u32,
    started: u32,
    left: u32,
    read: bool,
    wait: Wait,
}

fn transfer<R: Read + Seek>(
    queue: u32,
    read: bool,
    wait: Wait,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let timed = matches!(wait, Wait::Timed);
    let scratch = 1 + u32::from(!read) + if timed { 2 } else { 0 };
    let attempt = Attempt::new(queue, scratch, read, wait);
    if !read {
        nonnull(1, linker, code);
    }
    if timed {
        nonnull(scratch - 1, linker, code);
        let convert = virtual_call(UNIT, "toNanos", "(J)J", linker)?;
        code.extend([
            W::LocalGet(scratch - 1),
            W::LocalGet(scratch - 2),
            W::Call(convert),
            W::LocalSet(attempt.duration),
        ]);
    }
    let waiter = linker.builtin_instance(WAITER);
    let opposite = if read { PUTTERS } else { TAKERS };
    field(queue, FAIR, 0, code);
    code.push(W::If(BlockType::Result(PAYLOAD)));
    for (branch, name) in [(false, "pollFirst"), (true, "pollLast")] {
        if branch {
            code.push(W::Else);
        }
        field(queue, opposite, 0, code);
        code.push(W::Call(virtual_call(DEQUE, name, TAKE, linker)?));
    }
    code.extend([
        W::End,
        W::LocalTee(attempt.node),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    if !read {
        set(waiter, attempt.node, ELEMENT, W::LocalGet(1), code);
    }
    set(waiter, attempt.node, DELIVERED, W::I32Const(1), code);
    let signal = virtual_call(Builtin::Object, "notifyAll", "()V", linker)?;
    field(queue, LOCK, 0, code);
    code.push(W::Call(signal));
    attempt.success(waiter, code);
    code.extend([W::Return, W::End]);

    if matches!(wait, Wait::Never) {
        attempt.unavailable(code);
        return Ok(vec![PAYLOAD]);
    }
    let interrupt = call(Builtin::Thread, "interrupted", "()Z", linker)?;
    code.extend([W::Call(interrupt), W::If(BlockType::Empty)]);
    throw(Builtin::InterruptedException, linker, code);
    code.push(W::End);
    if timed {
        code.extend([
            W::LocalGet(attempt.duration),
            W::I64Const(0),
            W::I64LeS,
            W::If(BlockType::Empty),
        ]);
        attempt.unavailable(code);
        code.extend([W::Return, W::End]);
        clock(linker, code);
        code.push(W::LocalSet(attempt.started));
    }
    let own = if read { TAKERS } else { PUTTERS };
    field(queue, own, 0, code);
    code.extend([
        if read {
            W::RefNull(NULL_REF)
        } else {
            W::LocalGet(1)
        },
        W::I32Const(0),
        W::StructNew(waiter),
        W::LocalTee(attempt.node),
        W::Call(virtual_call(
            DEQUE,
            "addLast",
            "(Ljava/lang/Object;)V",
            linker,
        )?),
    ]);
    attempt.await_peer(waiter, Location::Queue(own), linker, code)?;
    attempt.success(waiter, code);
    Ok(attempt.locals())
}

// Each pair shares a private waiter. A fresh caller may occupy the slot
// immediately after a match, before the first participant has resumed.
fn exchange<R: Read + Seek>(
    class: u32,
    wait: Wait,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let timed = matches!(wait, Wait::Timed);
    let attempt = Attempt::new(class, if timed { 4 } else { 2 }, true, wait);
    if timed {
        nonnull(3, linker, code);
        let nanos = virtual_call(UNIT, "toNanos", "(J)J", linker)?;
        code.extend([
            W::LocalGet(3),
            W::LocalGet(2),
            W::Call(nanos),
            W::LocalSet(attempt.duration),
        ]);
    }
    let interrupt = call(Builtin::Thread, "interrupted", "()Z", linker)?;
    code.extend([W::Call(interrupt), W::If(BlockType::Empty)]);
    throw(Builtin::InterruptedException, linker, code);
    code.push(W::End);

    let waiter = linker.builtin_instance(WAITER);
    field(class, SLOT, 0, code);
    code.extend([
        W::LocalTee(attempt.node),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    set(class, 0, SLOT, W::RefNull(NULL_REF), code);
    // Keep the peer's offered value on the stack, including a possible null.
    field(waiter, ELEMENT, attempt.node, code);
    set(waiter, attempt.node, ELEMENT, W::LocalGet(1), code);
    set(waiter, attempt.node, DELIVERED, W::I32Const(1), code);
    field(class, EXCHANGE_LOCK, 0, code);
    code.extend([
        W::Call(virtual_call(Builtin::Object, "notifyAll", "()V", linker)?),
        W::Return,
        W::End,
    ]);

    if timed {
        code.extend([
            W::LocalGet(attempt.duration),
            W::I64Const(0),
            W::I64LeS,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::TimeoutException, linker, code);
        code.push(W::End);
        clock(linker, code);
        code.push(W::LocalSet(attempt.started));
    }
    code.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::StructNew(waiter),
        W::LocalSet(attempt.node),
    ]);
    set(class, 0, SLOT, W::LocalGet(attempt.node), code);
    attempt.await_peer(waiter, Location::Exchange, linker, code)?;
    field(waiter, ELEMENT, attempt.node, code);
    Ok(attempt.locals())
}

impl Attempt {
    fn new(queue: u32, scratch: u32, read: bool, wait: Wait) -> Self {
        Self {
            queue,
            node: scratch,
            failure: scratch + 1,
            duration: scratch + 2,
            started: scratch + 3,
            left: scratch + 4,
            read,
            wait,
        }
    }

    fn locals(&self) -> Vec<ValType> {
        if matches!(self.wait, Wait::Timed) {
            vec![PAYLOAD, PAYLOAD, ValType::I64, ValType::I64, ValType::I64]
        } else {
            vec![PAYLOAD; 2]
        }
    }

    fn success(&self, waiter: u32, code: &mut Vec<W<'static>>) {
        if self.read {
            field(waiter, ELEMENT, self.node, code);
        } else if !matches!(self.wait, Wait::UntilReady) {
            code.push(W::I32Const(1));
        }
    }

    fn unavailable(&self, code: &mut Vec<W<'static>>) {
        code.push(if self.read {
            W::RefNull(NULL_REF)
        } else {
            W::I32Const(0)
        });
    }

    fn await_peer<R: Read + Seek>(
        &self,
        waiter: u32,
        own: Location,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        code.push(W::Block(BlockType::Empty));
        exceptions::open_catch(code);
        code.push(W::Loop(BlockType::Empty));
        field(waiter, DELIVERED, self.node, code);
        code.push(W::BrIf(3));
        let (lock, removal) = match own {
            Location::Queue(index) => (
                LOCK,
                Some((index, virtual_call(COLLECTION, "remove", OFFER, linker)?)),
            ),
            Location::Exchange => (EXCHANGE_LOCK, None),
        };
        if matches!(self.wait, Wait::Timed) {
            code.push(W::LocalGet(self.duration));
            clock(linker, code);
            code.extend([
                W::LocalGet(self.started),
                W::I64Sub,
                W::I64Sub,
                W::LocalTee(self.left),
                W::I64Const(0),
                W::I64LeS,
                W::If(BlockType::Empty),
            ]);
            if matches!(own, Location::Exchange) {
                // The catch block unlinks our waiter before propagating the timeout.
                throw(Builtin::TimeoutException, linker, code);
            } else {
                self.unlink(removal, code);
                self.unavailable(code);
                code.push(W::Return);
            }
            code.push(W::End);
            let wait = virtual_call(Builtin::Object, "wait", "(JI)V", linker)?;
            field(self.queue, lock, 0, code);
            code.extend([
                W::LocalGet(self.left),
                W::I64Const(1_000_000),
                W::I64DivU,
                W::LocalGet(self.left),
                W::I64Const(1_000_000),
                W::I64RemU,
                W::I32WrapI64,
                W::Call(wait),
            ]);
        } else {
            let wait = virtual_call(Builtin::Object, "wait", "()V", linker)?;
            field(self.queue, lock, 0, code);
            code.push(W::Call(wait));
        }
        code.extend([W::Br(0), W::End]);
        exceptions::close_catch(code);
        code.push(W::LocalSet(self.failure));
        field(waiter, DELIVERED, self.node, code);
        let interrupted = linker.exception(Builtin::InterruptedException);
        code.extend([
            W::LocalGet(self.failure),
            W::RefTestNonNull(HeapType::Concrete(interrupted)),
            W::I32And,
            W::If(BlockType::Empty),
            W::Call(linker.current_thread()),
            W::Call(virtual_call(Builtin::Thread, "interrupt", "()V", linker)?),
            W::Else,
        ]);
        self.unlink(removal, code);
        code.extend([W::LocalGet(self.failure), W::Throw(TAG), W::End, W::End]);
        Ok(())
    }

    fn unlink(&self, removal: Option<(u32, u32)>, code: &mut Vec<W<'static>>) {
        if let Some((index, remove)) = removal {
            field(self.queue, index, 0, code);
            code.extend([W::LocalGet(self.node), W::Call(remove), W::Drop]);
        } else {
            field(self.queue, SLOT, 0, code);
            code.extend([W::LocalGet(self.node), W::RefEq, W::If(BlockType::Empty)]);
            set(self.queue, 0, SLOT, W::RefNull(NULL_REF), code);
            code.push(W::End);
        }
    }
}

fn drain<R: Read + Seek>(
    limited: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let count = if limited { 3 } else { 2 };
    let item = count + 1;
    let poll = virtual_call(SYNC_QUEUE, "poll", TAKE, linker)?;
    let add = virtual_call(COLLECTION, "add", OFFER, linker)?;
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
    code.extend([
        W::LocalGet(0),
        W::Call(poll),
        W::LocalTee(item),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(item),
        W::Call(add),
        W::Drop,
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

fn set(class: u32, local: u32, index: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: index,
        },
    ]);
}

fn call<R: Read + Seek>(
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        0,
        &MethodRef {
            class: owner.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}
