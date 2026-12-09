//! Forward and descending deque cursors use physical array positions.

use super::*;

const OWNER: u32 = 0;
const CURSOR: u32 = 1;
const FENCE: u32 = 2;
const REMAINING: u32 = 3;
const LAST: u32 = 4;

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    HasNext,
    Next(bool),
    Remove(bool),
    ForEach(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ArrayDequeIterator | ArrayDequeDescendingIterator, "hasNext", HAS_NEXT) => Self::HasNext,
        (ArrayDequeIterator | ArrayDequeDescendingIterator, "next", NEXT) => Self::Next(class == ArrayDequeDescendingIterator),
        (ArrayDequeIterator | ArrayDequeDescendingIterator, "remove", "()V") => Self::Remove(class == ArrayDequeDescendingIterator),
        (ArrayDequeIterator | ArrayDequeDescendingIterator, "forEachRemaining", EACH) => Self::ForEach(class == ArrayDequeDescendingIterator),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let legacy = linker.classes.target_release() == 8;
        match self {
            Self::HasNext => {
                has_next(class, legacy, code);
                Ok(Vec::new())
            }
            Self::Next(descending) => Ok(next(layout, class, descending, legacy, linker, code)),
            Self::Remove(descending) => Ok(remove(layout, class, descending, legacy, linker, code)),
            Self::ForEach(true) if legacy => each_legacy_descending(class, linker, code),
            Self::ForEach(descending) => each(layout, class, descending, legacy, linker, code),
        }
    }
}

pub(super) fn create<R: Read + Seek>(
    layout: Layout,
    descending: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let iterator = linker.builtin_instance(Builtin::Collections(if descending {
        ArrayDequeDescendingIterator
    } else {
        ArrayDequeIterator
    }));
    let state = State::at(1);
    state.read(layout, 0, code);
    code.push(W::LocalGet(0));
    if descending && linker.classes.target_release() > 8 {
        step(state.tail, state.length, true, code);
    } else {
        code.push(W::LocalGet(if descending {
            state.tail
        } else {
            state.head
        }));
    }
    code.push(W::LocalGet(if descending {
        state.head
    } else {
        state.tail
    }));
    state.size(code);
    code.extend([W::I32Const(-1), W::StructNew(iterator)]);
    Ok(STATE_LOCALS.to_vec())
}

fn has_next(class: u32, legacy: bool, code: &mut Vec<W<'static>>) {
    if legacy {
        read(class, CURSOR, 0, code);
        read(class, FENCE, 0, code);
        code.push(W::I32Ne);
    } else {
        read(class, REMAINING, 0, code);
        code.extend([W::I32Const(0), W::I32GtS]);
    }
}

fn next<R: Read + Seek>(
    layout: Layout,
    class: u32,
    descending: bool,
    legacy: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const OWNER_LOCAL: u32 = 1;
    const INDEX: u32 = 6;
    const VALUE: u32 = 7;
    let state = State::at(2);
    has_next(class, legacy, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NoSuchElementException),
    ));
    code.push(W::End);
    read(class, OWNER, 0, code);
    code.push(W::LocalSet(OWNER_LOCAL));
    state.read(layout, OWNER_LOCAL, code);
    read(class, CURSOR, 0, code);
    code.push(W::LocalSet(INDEX));
    if legacy && descending {
        step(INDEX, state.length, true, code);
        code.push(W::LocalSet(INDEX));
        put(class, 0, CURSOR, W::LocalGet(INDEX), code);
    }
    state.element(layout, INDEX, code);
    code.extend([W::LocalTee(VALUE), W::RefIsNull]);
    if legacy {
        read(class, FENCE, 0, code);
        code.extend([
            W::LocalGet(if descending { state.head } else { state.tail }),
            W::I32Ne,
            W::I32Or,
        ]);
    }
    code.push(W::If(BlockType::Empty));
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ConcurrentModificationException),
    ));
    code.push(W::End);
    put(class, 0, LAST, W::LocalGet(INDEX), code);
    if !legacy || !descending {
        receiver(class, 0, code);
        step(INDEX, state.length, descending, code);
        code.push(set(class, CURSOR));
    }
    if !legacy {
        receiver(class, 0, code);
        read(class, REMAINING, 0, code);
        code.extend([W::I32Const(1), W::I32Sub, set(class, REMAINING)]);
    }
    code.push(W::LocalGet(VALUE));
    [PAYLOAD]
        .into_iter()
        .chain(STATE_LOCALS)
        .chain([ValType::I32, PAYLOAD])
        .collect()
}

fn remove<R: Read + Seek>(
    layout: Layout,
    class: u32,
    descending: bool,
    legacy: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const OWNER_LOCAL: u32 = 1;
    const INDEX: u32 = 6;
    let state = State::at(2);
    read(class, LAST, 0, code);
    code.extend([
        W::LocalTee(INDEX),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalStateException),
    ));
    code.push(W::End);
    read(class, OWNER, 0, code);
    code.extend([
        W::LocalTee(OWNER_LOCAL),
        W::LocalGet(INDEX),
        W::Call(linker.deque_helper(Helper::Delete)),
    ]);
    if descending {
        code.push(W::I32Eqz);
    }
    code.push(W::If(BlockType::Empty));
    state.read(layout, OWNER_LOCAL, code);
    read(class, CURSOR, 0, code);
    code.push(W::LocalSet(INDEX));
    receiver(class, 0, code);
    step(INDEX, state.length, !descending, code);
    code.push(set(class, CURSOR));
    if legacy {
        put(
            class,
            0,
            FENCE,
            W::LocalGet(if descending { state.head } else { state.tail }),
            code,
        );
    }
    code.push(W::End);
    put(class, 0, LAST, W::I32Const(-1), code);
    [PAYLOAD]
        .into_iter()
        .chain(STATE_LOCALS)
        .chain([ValType::I32])
        .collect()
}

fn each_legacy_descending<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    let consumer = consumer(linker)?;
    let next = virtual_method(class, Iterator, "next", NEXT, linker)?;
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    has_next(class, true, code);
    code.extend([
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(0),
        W::Call(next),
        W::Call(consumer),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(Vec::new())
}

fn each<R: Read + Seek>(
    layout: Layout,
    class: u32,
    descending: bool,
    legacy: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OWNER_LOCAL: u32 = 2;
    const INDEX: u32 = 7;
    const REMAIN: u32 = 8;
    const LIMIT: u32 = 9;
    const VALUE: u32 = 10;
    let state = State::at(3);
    let accept = consumer(linker)?;
    nonnull(1, linker, code);
    has_next(class, legacy, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty), W::Return, W::End]);
    read(class, OWNER, 0, code);
    code.push(W::LocalSet(OWNER_LOCAL));
    state.read(layout, OWNER_LOCAL, code);
    read(class, CURSOR, 0, code);
    code.push(W::LocalSet(INDEX));
    if legacy {
        read(class, FENCE, 0, code);
        code.push(W::LocalSet(LIMIT));
        put(class, 0, CURSOR, W::LocalGet(LIMIT), code);
        ring::distance(LIMIT, INDEX, state.length, code);
        code.push(W::LocalSet(REMAIN));
    } else {
        read(class, REMAINING, 0, code);
        code.push(W::LocalSet(REMAIN));
        put(class, 0, REMAINING, W::I32Const(0), code);
        if descending {
            ring::distance(INDEX, state.head, state.length, code);
            code.extend([W::I32Const(1), W::I32Add]);
        } else {
            ring::distance(state.tail, INDEX, state.length, code);
        }
        code.extend([W::LocalGet(REMAIN), W::I32Ne]);
        state.element(layout, INDEX, code);
        code.extend([W::RefIsNull, W::I32Or, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ConcurrentModificationException),
        ));
        code.push(W::End);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(REMAIN),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    state.element(layout, INDEX, code);
    code.push(W::LocalSet(VALUE));
    if legacy {
        code.extend([W::LocalGet(VALUE), W::RefIsNull, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ConcurrentModificationException),
        ));
        code.push(W::End);
    }
    code.extend([W::LocalGet(1), W::LocalGet(VALUE), W::Call(accept)]);
    step(INDEX, state.length, descending, code);
    code.extend([
        W::LocalSet(INDEX),
        W::LocalGet(REMAIN),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(REMAIN),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if !legacy {
        read(
            layout.deque,
            if descending { HEAD } else { TAIL },
            OWNER_LOCAL,
            code,
        );
        code.extend([
            W::LocalGet(if descending { state.head } else { state.tail }),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ConcurrentModificationException),
        ));
        code.push(W::End);
        receiver(class, 0, code);
        step(INDEX, state.length, !descending, code);
        code.push(set(class, LAST));
    }
    Ok([PAYLOAD]
        .into_iter()
        .chain(STATE_LOCALS)
        .chain([ValType::I32; 3])
        .chain([PAYLOAD])
        .collect())
}

pub(super) fn consumer<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    let method = MethodRef {
        class: CONSUMER.into(),
        name: "accept".into(),
        descriptor: PUSH.into(),
    };
    Ok(linker.virtual_call(0, &method, true)?.0)
}
