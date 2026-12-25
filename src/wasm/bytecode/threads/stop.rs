//! Legacy asynchronous ThreadDeath delivery at guest scheduling points.

use super::*;

const BEFORE_START: i32 = 1;
const PENDING: i32 = 2;
const RETAIN_BLOCKER: i32 = 4;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Delivery {
    Runnable,
    Blocking,
    Parked,
}

pub(super) fn legacy<R: Read + Seek>(linker: &Linker<R>) -> bool {
    linker.classes.target_release() < 21
}

pub(super) fn request<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    code.extend([
        W::LocalGet(0),
        W::Call(linker.current_thread()),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::ThreadDeath, linker, code);
    code.push(W::End);

    field(class, STATE, 0, code);
    code.extend([
        W::LocalTee(1),
        W::I32Const(TERMINATED),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(0),
        cast(class),
        W::I32Const(BEFORE_START),
        W::I32Const(PENDING),
        W::LocalGet(1),
        W::I32Eqz,
    ]);
    field(class, STOP_REQUEST, 0, code);
    code.extend([W::I32Const(BEFORE_START), W::I32And, W::I32Or, W::Select]);
    field(class, STOP_REQUEST, 0, code);
    code.extend([
        W::I32Const(RETAIN_BLOCKER),
        W::I32And,
        W::I32Or,
        set(class, STOP_REQUEST),
    ]);
    let tick_active = linker.thread_globals().tick_active;
    code.extend([
        W::GlobalGet(tick_active),
        W::I32Const(2),
        W::I32Or,
        W::GlobalSet(tick_active),
    ]);
    vec![ValType::I32]
}

pub(super) fn deliver<R: Read + Seek>(
    class: u32,
    delivery: Delivery,
    linker: &mut Linker<R>,
) -> Body {
    let mut code = Vec::new();
    field(class, STOP_REQUEST, 0, &mut code);
    code.extend([W::I32Const(PENDING), W::I32And, W::If(BlockType::Empty)]);
    if delivery == Delivery::Parked {
        store(
            class,
            0,
            STOP_REQUEST,
            W::I32Const(RETAIN_BLOCKER),
            &mut code,
        );
    } else {
        code.extend([W::LocalGet(0), cast(class)]);
        field(class, STOP_REQUEST, 0, &mut code);
        code.extend([
            W::I32Const(RETAIN_BLOCKER),
            W::I32And,
            set(class, STOP_REQUEST),
        ]);
    }
    if delivery != Delivery::Blocking {
        store(class, 0, INTERRUPTED, W::I32Const(1), &mut code);
    }
    throw(Builtin::ThreadDeath, linker, &mut code);
    code.extend([W::End, W::End]);
    Body::new([], code)
}

pub(super) fn poll<R: Read + Seek>(
    current: W<'static>,
    delivery: Delivery,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if legacy(linker) {
        code.extend([
            current,
            W::Call(linker.thread_op(Operation::DeliverStop(delivery))),
        ]);
    }
}

pub(super) fn worker_entry<R: Read + Seek>(
    class: u32,
    current: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if legacy(linker) {
        field(class, STOP_REQUEST, current, code);
        code.extend([
            W::I32Const(BEFORE_START),
            W::I32And,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
        poll(W::LocalGet(current), Delivery::Runnable, linker, code);
    }
}

pub(super) fn wake(thread: u32, current: u32, state: u32, code: &mut Vec<W<'static>>) {
    // Raw lock parks lack a Java cleanup point here. A blocked monitor
    // acquisition likewise must finish its normal path before delivery.
    field(thread, STOP_REQUEST, current, code);
    code.extend([W::I32Const(PENDING), W::I32And, W::If(BlockType::Empty)]);
    field(thread, WAIT_TARGET, current, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::LocalGet(state),
        W::I32Const(WAITING),
        W::I32Eq,
        W::I32And,
    ]);
    for waiting in [SLEEPING, JOINING, PARKED, WAITING_REFERENCE] {
        code.extend([W::LocalGet(state), W::I32Const(waiting), W::I32Eq, W::I32Or]);
    }
    code.extend([W::BrIf(2), W::End]);
}

pub(super) fn clear_blocker<R: Read + Seek>(
    thread: u32,
    current: u32,
    linker: &Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if legacy(linker) {
        field(thread, STOP_REQUEST, current, code);
        code.extend([
            W::I32Const(RETAIN_BLOCKER),
            W::I32And,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
    }
    store(thread, current, PARK_BLOCKER, W::RefNull(NULL_REF), code);
    if legacy(linker) {
        code.push(W::End);
        store(thread, current, STOP_REQUEST, W::I32Const(0), code);
    }
}
