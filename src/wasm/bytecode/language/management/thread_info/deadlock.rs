//! Capture monitor and ownable-synchronizer waits for ThreadMXBean.

use super::*;
use crate::wasm::bytecode::concurrent;

pub(super) fn all_ids<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CURSOR: u32 = 1;
    const OTHER: u32 = 2;
    const CURRENT: u32 = 3;
    const IDS: u32 = 4;
    const INDEX: u32 = 5;
    let thread = linker.classes.load_builtin(THREAD);
    let array = linker.classes.load("[J")?;
    code.extend([W::Call(linker.current_thread()), W::LocalSet(CURRENT)]);
    threads::platform_alive(thread, CURRENT, linker, code);
    code.push(W::LocalSet(INDEX));
    loop_threads(CURSOR, OTHER, linker, code, |linker, code| {
        if_other_alive(thread, OTHER, CURRENT, linker, code);
        code.extend([
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::End,
        ]);
    });
    code.extend([
        W::LocalGet(INDEX),
        W::ArrayNewDefault(array),
        W::LocalSet(IDS),
        W::I32Const(0),
        W::LocalSet(INDEX),
    ]);
    threads::platform_alive(thread, CURRENT, linker, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(IDS),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::I32Const(0),
    ]);
    field(thread, threads::ID, CURRENT, code);
    code.extend([
        W::ArraySet(array),
        W::I32Const(1),
        W::LocalSet(INDEX),
        W::End,
    ]);
    loop_threads(CURSOR, OTHER, linker, code, |linker, code| {
        if_other_alive(thread, OTHER, CURRENT, linker, code);
        code.extend([
            W::LocalGet(IDS),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::LocalGet(INDEX),
        ]);
        field(thread, threads::ID, OTHER, code);
        code.extend([
            W::ArraySet(array),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::End,
        ]);
    });
    code.push(W::LocalGet(IDS));
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}

fn if_other_alive<R: Read + Seek>(
    thread: u32,
    other: u32,
    current: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    threads::platform_alive(thread, other, linker, code);
    code.extend([
        W::LocalGet(other),
        W::LocalGet(current),
        W::RefEq,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
}

pub(super) fn emit<R: Read + Seek>(
    synchronizers: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CURSOR: u32 = 1;
    const THREAD_VALUE: u32 = 2;
    const WAITING_ON: u32 = 3;
    const OWNER: u32 = 4;
    const GRAPH: u32 = 5;
    const LENGTH: u32 = 6;
    let legacy = linker.classes.target_release() == 8;
    let thread = linker.classes.load_builtin(THREAD);
    let array = linker.classes.load("[J")?;
    loop_threads(CURSOR, THREAD_VALUE, linker, code, |_, code| {
        code.extend([
            W::LocalGet(LENGTH),
            W::I32Const(if legacy { 3 } else { 2 }),
            W::I32Add,
            W::LocalSet(LENGTH),
        ]);
    });
    code.extend([
        W::LocalGet(LENGTH),
        W::ArrayNewDefault(array),
        W::LocalSet(GRAPH),
        W::I32Const(0),
        W::LocalSet(LENGTH),
    ]);
    loop_threads(CURSOR, THREAD_VALUE, linker, code, |linker, code| {
        threads::platform_alive(thread, THREAD_VALUE, linker, code);
        code.push(W::If(BlockType::Empty));
        field(thread, threads::STATE, THREAD_VALUE, code);
        code.extend([
            W::I32Const(threads::BLOCKED),
            W::I32Eq,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        field(thread, threads::WAIT_TARGET, THREAD_VALUE, code);
        code.extend([W::Call(linker.monitor(Monitor::Owner)), W::Else]);
        if synchronizers {
            field(thread, threads::WAITING_SYNCHRONIZER, THREAD_VALUE, code);
            code.push(W::LocalSet(WAITING_ON));
            synchronizer_owner(WAITING_ON, linker, code);
        } else {
            code.push(W::RefNull(NULL_REF));
        }
        code.extend([
            W::End,
            W::LocalTee(OWNER),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        let edge = [(THREAD_VALUE, threads::ID), (OWNER, threads::ID)];
        let order = legacy.then_some((THREAD_VALUE, threads::START_ORDER));
        for (local, slot) in edge.into_iter().chain(order) {
            code.extend([
                W::LocalGet(GRAPH),
                W::RefCastNonNull(HeapType::Concrete(array)),
                W::LocalGet(LENGTH),
            ]);
            field(thread, slot, local, code);
            code.extend([
                W::ArraySet(array),
                W::LocalGet(LENGTH),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(LENGTH),
            ]);
        }
        code.extend([W::End, W::End]);
    });
    code.extend([
        W::LocalGet(GRAPH),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::LocalGet(LENGTH),
        W::Call(linker.import(if legacy {
            Import::FindLegacyDeadlockedThreads
        } else {
            Import::FindDeadlockedThreads
        })),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

fn loop_threads<R: Read + Seek>(
    cursor: u32,
    thread: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    body: impl FnOnce(&mut Linker<R>, &mut Vec<W<'static>>),
) {
    scheduler::first_group_member(linker, cursor, code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    scheduler::next_group_member(cursor, thread, code);
    body(linker, code);
    code.extend([W::Br(0), W::End, W::End]);
}

pub(super) fn synchronizer_owner<R: Read + Seek>(
    lock: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    for class in [
        concurrent::Class::ReentrantLock,
        concurrent::Class::ReentrantReadWriteLock,
        concurrent::Class::OwnableSynchronizer,
    ] {
        let class = linker.classes.load_builtin(Builtin::Concurrent(class));
        code.extend([
            W::LocalGet(lock),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        field(class, concurrent::locks::OWNER, lock, code);
        code.push(W::Else);
    }
    code.extend([W::RefNull(NULL_REF), W::End, W::End, W::End]);
}
