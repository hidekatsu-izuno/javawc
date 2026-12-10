//! Per-thread one-bit park permits and blocker information.

use super::*;
use crate::wasm::{archive_runtime::Import, bytecode::concurrent::Class};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Timeout {
    None,
    Nanos,
    Until,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Park(Timeout, bool),
    Unpark,
    Blocker,
    SetBlocker,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode) fn] class, name, descriptor => Self;
        (Class::LockSupport, "park", "()V") => Self::Park(Timeout::None, false),
        (Class::LockSupport, "park", "(Ljava/lang/Object;)V") => Self::Park(Timeout::None, true),
        (Class::LockSupport, "parkNanos", "(J)V") => Self::Park(Timeout::Nanos, false),
        (Class::LockSupport, "parkNanos", "(Ljava/lang/Object;J)V") => Self::Park(Timeout::Nanos, true),
        (Class::LockSupport, "parkUntil", "(J)V") => Self::Park(Timeout::Until, false),
        (Class::LockSupport, "parkUntil", "(Ljava/lang/Object;J)V") => Self::Park(Timeout::Until, true),
        (Class::LockSupport, "unpark", "(Ljava/lang/Thread;)V") => Self::Unpark,
        (Class::LockSupport, "getBlocker", "(Ljava/lang/Thread;)Ljava/lang/Object;") => Self::Blocker,
        (Class::LockSupport, "setCurrentBlocker", "(Ljava/lang/Object;)V") => Self::SetBlocker,
    }

    pub(in crate::wasm::bytecode) fn signatures(
        class: Class,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    pub(in crate::wasm::bytecode) fn since(self) -> u16 {
        if matches!(self, Self::SetBlocker) {
            14
        } else {
            8
        }
    }

    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        let thread = linker.classes.load_builtin(Builtin::Thread);
        match self {
            Self::Park(timeout, blocker) => request(timeout, blocker, linker, code),
            Self::Unpark => {
                code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
                code.extend([W::Return, W::End]);
                alive(thread, 0, code);
                code.extend([W::If(BlockType::Empty)]);
                store(thread, 0, PARK_PERMIT, W::I32Const(1), code);
                field(thread, STATE, 0, code);
                code.extend([W::I32Const(PARKED), W::I32Eq, W::If(BlockType::Empty)]);
                store(thread, 0, STATE, W::I32Const(RUNNABLE), code);
                code.extend([W::End, W::End]);
                vec![]
            }
            Self::Blocker => {
                nonnull(0, linker, code);
                field(thread, PARK_BLOCKER, 0, code);
                vec![]
            }
            Self::SetBlocker => {
                code.extend([W::Call(linker.current_thread()), W::LocalSet(1)]);
                store(thread, 1, PARK_BLOCKER, W::LocalGet(0), code);
                vec![PAYLOAD]
            }
        }
    }
}

fn request<R: Read + Seek>(
    timeout: Timeout,
    blocker: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const NANOS_PER_MILLI: i64 = 1_000_000;
    let argument = u32::from(blocker);
    let mut locals = Vec::new();
    match timeout {
        Timeout::None => code.push(W::I64Const(0)),
        Timeout::Nanos => code.extend([
            W::LocalGet(argument),
            W::I64Const(0),
            W::I64LeS,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
            W::LocalGet(argument),
            W::I64Const(NANOS_PER_MILLI),
            W::I64DivS,
            W::LocalGet(argument),
            W::I64Const(NANOS_PER_MILLI),
            W::I64RemS,
            W::I32WrapI64,
            W::Call(linker.thread_op(Operation::Deadline)),
        ]),
        Timeout::Until => {
            let now = argument + 1;
            locals.push(ValType::I64);
            code.extend([
                W::LocalGet(argument),
                W::I32Const(0),
                W::Call(linker.import(Import::SystemTime)),
                W::LocalTee(now),
                W::I64LeS,
                W::If(BlockType::Result(ValType::I64)),
                W::I64Const(-1),
                W::Else,
                W::LocalGet(argument),
                W::LocalGet(now),
                W::I64Sub,
                W::I32Const(0),
                W::Call(linker.thread_op(Operation::Deadline)),
                W::End,
            ]);
        }
    }
    code.extend([
        if blocker {
            W::LocalGet(0)
        } else {
            W::RefNull(NULL_REF)
        },
        W::I32Const(i32::from(blocker)),
        W::Call(linker.thread_op(Operation::ParkPermit)),
    ]);
    locals
}

pub(super) fn park<R: Read + Seek>(thread: u32, linker: &mut Linker<R>) -> Body {
    const DEADLINE_LOCAL: u32 = 0;
    const BLOCKER: u32 = 1;
    const HAS_BLOCKER: u32 = 2;
    const CURRENT: u32 = 3;
    const RESUMED: u32 = 4;

    let mut code = vec![
        W::Call(linker.current_thread()),
        W::LocalSet(CURRENT),
        W::LocalGet(HAS_BLOCKER),
        W::If(BlockType::Empty),
    ];
    store(
        thread,
        CURRENT,
        PARK_BLOCKER,
        W::LocalGet(BLOCKER),
        &mut code,
    );
    code.push(W::End);
    contention::Event::Waited.start(CURRENT, linker, &mut code);
    code.push(W::Block(BlockType::Empty));
    field(thread, PARK_PERMIT, CURRENT, &mut code);
    code.push(W::If(BlockType::Empty));
    store(thread, CURRENT, PARK_PERMIT, W::I32Const(0), &mut code);
    code.extend([W::Br(1), W::End]);
    field(thread, INTERRUPTED, CURRENT, &mut code);
    code.extend([
        W::BrIf(0),
        W::LocalGet(DEADLINE_LOCAL),
        W::I64Const(0),
        W::I64LtS,
        W::BrIf(0),
        W::GlobalGet(linker.thread_globals().current),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(DEADLINE_LOCAL),
        W::I64Eqz,
        W::If(BlockType::Empty),
    ]);
    contention::Event::Waited.finish(CURRENT, linker, &mut code);
    clear_blocker(thread, CURRENT, HAS_BLOCKER, &mut code);
    throw(Builtin::UnsupportedOperationException, linker, &mut code);
    code.extend([
        W::End,
        W::LocalGet(DEADLINE_LOCAL),
        W::I32Const(1),
        W::Call(linker.import(Import::SystemTime)),
        W::I64Sub,
        W::Call(linker.import(Import::ThreadPark)),
        W::Br(1),
        W::End,
        W::LocalGet(CURRENT),
        cast(thread),
    ]);
    field(thread, PARK_BLOCKER, CURRENT, &mut code);
    code.push(set(thread, WAIT_TARGET));
    store(
        thread,
        CURRENT,
        DEADLINE,
        W::LocalGet(DEADLINE_LOCAL),
        &mut code,
    );
    store(thread, CURRENT, STATE, W::I32Const(PARKED), &mut code);
    code.push(W::Suspend(scheduler::PAUSE));
    store(thread, CURRENT, PARK_PERMIT, W::I32Const(0), &mut code);
    code.extend([W::I32Const(1), W::LocalSet(RESUMED), W::End]);
    contention::Event::Waited.finish(CURRENT, linker, &mut code);
    code.extend([W::LocalGet(RESUMED), W::If(BlockType::Empty)]);
    super::stop::poll(
        W::LocalGet(CURRENT),
        super::stop::Delivery::Parked,
        linker,
        &mut code,
    );
    code.push(W::End);
    clear_blocker(thread, CURRENT, HAS_BLOCKER, &mut code);
    code.push(W::End);
    Body::new([PAYLOAD, ValType::I32], code)
}

fn clear_blocker(thread: u32, current: u32, blocker: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(blocker), W::If(BlockType::Empty)]);
    store(thread, current, PARK_BLOCKER, W::RefNull(NULL_REF), code);
    code.push(W::End);
}
