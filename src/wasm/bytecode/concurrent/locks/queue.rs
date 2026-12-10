//! Intrusive FIFO queues shared by lock acquisition and condition waits.

use std::io::{Read, Seek};

use wasm_encoder::{BlockType, Instruction as W};

use crate::wasm::bytecode::{Signature, Value, classes::OBJECT, threads};

use super::{
    Body, Builtin, Linker, LockQueue, LockWaiter, NULL_REF, PAYLOAD, cast, get, set, store,
};

pub(super) const HEAD: u32 = 0;
pub(super) const TAIL: u32 = 1;
pub(super) const COUNT: u32 = 2;
pub(super) const THREAD: u32 = 0;
pub(super) const QUEUE: u32 = 1;
pub(super) const PREVIOUS: u32 = 2;
pub(super) const NEXT: u32 = 3;
pub(super) const SHARED: u32 = 4;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Operation {
    Append,
    Detach,
    WakeFirst,
    TrackOwner,
}

impl Operation {
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
    ) -> (Signature, Body) {
        let queue = linker.builtin_instance(Builtin::Concurrent(LockQueue));
        let waiter = linker.builtin_instance(Builtin::Concurrent(LockWaiter));
        let mut code = Vec::new();
        let (arity, locals) = match self {
            Self::Append => {
                append(queue, waiter, &mut code);
                (2, vec![PAYLOAD])
            }
            Self::Detach => {
                detach(queue, waiter, &mut code);
                (1, vec![PAYLOAD; 3])
            }
            Self::WakeFirst => {
                let thread = linker.builtin_instance(Builtin::Thread);
                wake_first(queue, waiter, thread, &mut code);
                (1, vec![PAYLOAD])
            }
            Self::TrackOwner => {
                let thread = linker.builtin_instance(Builtin::Thread);
                code.extend([
                    W::GlobalGet(linker.synchronizer_tracking()),
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                ]);
                for owner in [1, 2] {
                    code.extend([
                        W::LocalGet(owner),
                        W::RefIsNull,
                        W::If(BlockType::Result(wasm_encoder::ValType::I64)),
                        W::I64Const(-1),
                        W::Else,
                    ]);
                    code.extend(get(thread, threads::ID, owner));
                    code.push(W::End);
                }
                code.extend([
                    W::Call(linker.import(super::Import::TrackSynchronizer)),
                    W::End,
                ]);
                (3, Vec::new())
            }
        };
        code.push(W::End);
        (
            Signature {
                params: vec![Value::Ref(OBJECT); arity],
                result: None,
            },
            Body::new(locals, code),
        )
    }
}

fn append(queue: u32, waiter: u32, code: &mut Vec<W<'static>>) {
    const LAST: u32 = 2;
    store(waiter, QUEUE, 1, W::LocalGet(0), code);
    code.extend(get(queue, TAIL, 0));
    code.extend([W::LocalTee(LAST), W::RefIsNull, W::If(BlockType::Empty)]);
    store(queue, HEAD, 0, W::LocalGet(1), code);
    code.push(W::Else);
    store(waiter, NEXT, LAST, W::LocalGet(1), code);
    code.push(W::End);
    store(waiter, PREVIOUS, 1, W::LocalGet(LAST), code);
    store(queue, TAIL, 0, W::LocalGet(1), code);
    change_count(queue, 0, 1, code);
}

fn detach(queue: u32, waiter: u32, code: &mut Vec<W<'static>>) {
    const OWNER: u32 = 1;
    const BEFORE: u32 = 2;
    const AFTER: u32 = 3;
    for (field, local) in [(QUEUE, OWNER), (PREVIOUS, BEFORE), (NEXT, AFTER)] {
        code.extend(get(waiter, field, 0));
        code.push(W::LocalSet(local));
    }
    code.extend([W::LocalGet(BEFORE), W::RefIsNull, W::If(BlockType::Empty)]);
    store(queue, HEAD, OWNER, W::LocalGet(AFTER), code);
    code.push(W::Else);
    store(waiter, NEXT, BEFORE, W::LocalGet(AFTER), code);
    code.push(W::End);
    code.extend([W::LocalGet(AFTER), W::RefIsNull, W::If(BlockType::Empty)]);
    store(queue, TAIL, OWNER, W::LocalGet(BEFORE), code);
    code.push(W::Else);
    store(waiter, PREVIOUS, AFTER, W::LocalGet(BEFORE), code);
    code.push(W::End);
    change_count(queue, OWNER, -1, code);
    for field in [QUEUE, PREVIOUS, NEXT] {
        store(waiter, field, 0, W::RefNull(NULL_REF), code);
    }
}

fn change_count(queue: u32, owner: u32, change: i32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(owner), cast(queue)]);
    code.extend(get(queue, COUNT, owner));
    code.extend([W::I32Const(change), W::I32Add, set(queue, COUNT)]);
}

fn wake_first(queue: u32, waiter: u32, thread: u32, code: &mut Vec<W<'static>>) {
    const FIRST: u32 = 1;
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    code.extend(get(queue, HEAD, 0));
    code.extend([
        W::LocalTee(FIRST),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    code.extend(get(waiter, THREAD, FIRST));
    code.push(W::LocalSet(FIRST));
    threads::store(
        thread,
        FIRST,
        threads::STATE,
        W::I32Const(threads::RUNNABLE),
        code,
    );
}
