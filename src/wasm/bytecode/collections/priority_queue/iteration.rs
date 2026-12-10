//! PriorityQueue cursors track entries that move before the current position.

use super::*;

const OWNER: u32 = 0;
const CURSOR: u32 = 1;
const LAST_INDEX: u32 = 2;
const EXPECTED: u32 = 3;
const PENDING: u32 = 4;
const LAST_PENDING: u32 = 5;

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
];

pub(super) fn create<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let class = linker.builtin_instance(Builtin::Collections(PriorityQueueIterator));
    code.extend([W::LocalGet(0), W::I32Const(0), W::I32Const(-1)]);
    read(layout.queue, MOD_COUNT, 0, code);
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(class),
    ]);
    Vec::new()
}

pub(super) fn has_next<R: Read + Seek>(
    layout: Layout,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OWNER_LOCAL: u32 = 1;
    const PENDING_LOCAL: u32 = 2;
    let empty = virtual_call(Builtin::Collections(ArrayDeque), "isEmpty", "()Z", linker)?;
    read(class, OWNER, 0, code);
    code.push(W::LocalSet(OWNER_LOCAL));
    read(class, CURSOR, 0, code);
    read(layout.queue, SIZE, OWNER_LOCAL, code);
    code.extend([
        W::I32LtU,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    read(class, PENDING, 0, code);
    code.extend([
        W::LocalTee(PENDING_LOCAL),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(PENDING_LOCAL),
        W::Call(empty),
        W::I32Eqz,
        W::End,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

pub(super) fn next<R: Read + Seek>(
    layout: Layout,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OWNER_LOCAL: u32 = 1;
    const INDEX: u32 = 2;
    const PENDING_LOCAL: u32 = 3;
    const ELEMENT: u32 = 4;
    let poll = virtual_call(Builtin::Collections(ArrayDeque), "poll", NEXT, linker)?;
    read(class, OWNER, 0, code);
    code.push(W::LocalSet(OWNER_LOCAL));
    check_version(layout, class, OWNER_LOCAL, linker, code);
    read(class, CURSOR, 0, code);
    code.push(W::LocalTee(INDEX));
    read(layout.queue, SIZE, OWNER_LOCAL, code);
    code.extend([W::I32LtU, W::If(BlockType::Empty)]);
    put(class, LAST_INDEX, 0, W::LocalGet(INDEX), code);
    increment(class, CURSOR, 0, code);
    layout.heap(OWNER_LOCAL, code);
    code.extend([
        W::LocalGet(INDEX),
        W::ArrayGet(layout.array),
        W::Return,
        W::End,
    ]);
    read(class, PENDING, 0, code);
    code.extend([
        W::LocalTee(PENDING_LOCAL),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(PENDING_LOCAL),
        W::Call(poll),
        W::LocalTee(ELEMENT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    put(class, LAST_INDEX, 0, W::I32Const(-1), code);
    put(class, LAST_PENDING, 0, W::LocalGet(ELEMENT), code);
    code.extend([W::LocalGet(ELEMENT), W::Return, W::End, W::End]);
    throw(Builtin::NoSuchElementException, linker, code);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}

pub(super) fn remove<R: Read + Seek>(
    layout: Layout,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OWNER_LOCAL: u32 = 1;
    const INDEX: u32 = 2;
    const MOVED: u32 = 3;
    const PENDING_LOCAL: u32 = 4;
    let remove_at = layout.internal(linker, "removeAt", REMOVE_AT)?;
    let remove_eq = layout.internal(linker, "removeEq", REMOVE_EQ)?;
    let (deque, initialize) =
        super::super::constructor(class, Builtin::Collections(ArrayDeque), "()V", linker)?;
    let enqueue = virtual_call(Builtin::Collections(ArrayDeque), "add", INSERT, linker)?;
    read(class, OWNER, 0, code);
    code.push(W::LocalSet(OWNER_LOCAL));
    check_version(layout, class, OWNER_LOCAL, linker, code);
    read(class, LAST_INDEX, 0, code);
    code.extend([
        W::LocalTee(INDEX),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(OWNER_LOCAL),
        W::LocalGet(INDEX),
        W::Call(remove_at),
        W::LocalSet(MOVED),
    ]);
    put(class, LAST_INDEX, 0, W::I32Const(-1), code);
    code.extend([W::LocalGet(MOVED), W::RefIsNull, W::If(BlockType::Empty)]);
    receiver(class, 0, code);
    read(class, CURSOR, 0, code);
    code.extend([W::I32Const(1), W::I32Sub, set(class, CURSOR), W::Else]);
    read(class, PENDING, 0, code);
    code.extend([
        W::LocalTee(PENDING_LOCAL),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(deque),
        W::LocalTee(PENDING_LOCAL),
        W::Call(initialize),
    ]);
    put(class, PENDING, 0, W::LocalGet(PENDING_LOCAL), code);
    code.extend([
        W::End,
        W::LocalGet(PENDING_LOCAL),
        W::LocalGet(MOVED),
        W::Call(enqueue),
        W::Drop,
        W::End,
        W::Else,
    ]);
    read(class, LAST_PENDING, 0, code);
    code.extend([W::LocalTee(MOVED), W::RefIsNull, W::If(BlockType::Empty)]);
    throw(Builtin::IllegalStateException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(OWNER_LOCAL),
        W::LocalGet(MOVED),
        W::Call(remove_eq),
    ]);
    put(class, LAST_PENDING, 0, W::RefNull(NULL_REF), code);
    code.push(W::End);
    receiver(class, 0, code);
    read(layout.queue, MOD_COUNT, OWNER_LOCAL, code);
    code.push(set(class, EXPECTED));
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}

fn check_version<R: Read + Seek>(
    layout: Layout,
    class: u32,
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    read(layout.queue, MOD_COUNT, owner, code);
    read(class, EXPECTED, 0, code);
    code.extend([W::I32Ne, W::If(BlockType::Empty)]);
    throw(Builtin::ConcurrentModificationException, linker, code);
    code.push(W::End);
}
