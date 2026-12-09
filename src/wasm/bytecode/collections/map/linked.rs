//! Encounter order for linked hash maps.

use super::*;
mod sequence;
pub(super) use sequence::{delegate, end_entry, position, reverse, reverse_view, traverse};

const HEAD: u32 = super::FIELDS.len() as u32;
const TAIL: u32 = HEAD + 1;
pub(super) const ACCESS_ORDER: u32 = HEAD + 2;
const POSITION: u32 = HEAD + 3;
pub(super) const BEFORE: u32 = NODE_FIELDS.len() as u32;
pub(super) const AFTER: u32 = BEFORE + 1;

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, ValType::I32, ValType::I32];

pub(super) fn map_type<R: Read + Seek>(linker: &mut Linker<R>) -> u32 {
    linker
        .classes
        .load_builtin(Builtin::Collections(LinkedHashMap))
}

pub(super) fn entry_type<R: Read + Seek>(linker: &mut Linker<R>) -> u32 {
    linker
        .classes
        .load_builtin(Builtin::Collections(LinkedHashEntry))
}

pub(super) fn test(map: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::RefTestNonNull(HeapType::Concrete(map)),
    ]);
}

fn write(map: u32, field: u32, local: u32, value: u32, code: &mut Vec<W<'static>>) {
    receiver(map, local, code);
    code.extend([W::LocalGet(value), set(map, field)]);
}

pub(super) fn edge(map: u32, local: u32, last: bool, code: &mut Vec<W<'static>>) {
    read(map, if last { TAIL } else { HEAD }, local, code);
}

fn first(map: u32, code: &mut Vec<W<'static>>) {
    read(map, POSITION, 0, code);
    code.extend([W::I32Const(-1), W::I32Eq]);
}

pub(super) fn attach(map: u32, entry: u32, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    const EDGE: u32 = 2;
    first(map, code);
    code.push(W::If(BlockType::Empty));
    for at_front in [true, false] {
        if !at_front {
            code.push(W::Else);
        }
        let (near, far, next, previous) = if at_front {
            (HEAD, TAIL, AFTER, BEFORE)
        } else {
            (TAIL, HEAD, BEFORE, AFTER)
        };
        read(map, near, 0, code);
        code.push(W::LocalSet(EDGE));
        write(map, near, 0, 1, code);
        write(entry, next, 1, EDGE, code);
        code.extend([W::LocalGet(EDGE), W::RefIsNull, W::If(BlockType::Empty)]);
        write(map, far, 0, 1, code);
        code.push(W::Else);
        write(entry, previous, EDGE, 1, code);
        code.push(W::End);
    }
    code.push(W::End);
    vec![PAYLOAD]
}

pub(super) fn detach(map: u32, entry: u32, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    const PREVIOUS: u32 = 2;
    const NEXT: u32 = 3;
    read(entry, BEFORE, 1, code);
    code.push(W::LocalSet(PREVIOUS));
    read(entry, AFTER, 1, code);
    code.push(W::LocalSet(NEXT));
    for (neighbor, other, edge, link) in [
        (PREVIOUS, NEXT, HEAD, AFTER),
        (NEXT, PREVIOUS, TAIL, BEFORE),
    ] {
        code.extend([W::LocalGet(neighbor), W::RefIsNull, W::If(BlockType::Empty)]);
        write(map, edge, 0, other, code);
        code.push(W::Else);
        write(entry, link, neighbor, other, code);
        code.push(W::End);
    }
    for field in [BEFORE, AFTER] {
        receiver(entry, 1, code);
        code.extend([W::RefNull(NULL_REF), set(entry, field)]);
    }
    vec![PAYLOAD; 2]
}

pub(super) fn access<R: Read + Seek>(
    map: u32,
    read_only: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    test(map, 0, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty), W::Return, W::End]);
    read(map, ACCESS_ORDER, 0, code);
    if !read_only {
        read(map, POSITION, 0, code);
        code.push(W::I32Or);
    }
    code.extend([W::I32Eqz, W::If(BlockType::Empty), W::Return, W::End]);
    first(map, code);
    code.push(W::If(BlockType::Result(PAYLOAD)));
    edge(map, 0, false, code);
    code.push(W::Else);
    edge(map, 0, true, code);
    code.extend([
        W::End,
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    for operation in [Helper::Detach, Helper::Attach] {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(linker.map_helper(operation)),
        ]);
    }
    increment(map, MOD_COUNT, 0, code);
}

pub(super) fn touch<R: Read + Seek>(
    entry: u32,
    read_only: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(0),
        W::LocalGet(entry),
        W::Call(linker.map_helper(Helper::Access(read_only))),
    ]);
}

pub(super) fn evict<R: Read + Seek>(
    map: u32,
    node: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let should_evict = virtual_method(
        map,
        LinkedHashMap,
        "removeEldestEntry",
        "(Ljava/util/Map$Entry;)Z",
        linker,
    )?;
    code.push(W::LocalGet(0));
    edge(map, 0, false, code);
    code.extend([
        W::LocalTee(1),
        W::Call(should_evict),
        W::If(BlockType::Empty),
    ]);
    read(node, NODE_KEY, 1, code);
    code.push(W::LocalSet(1));
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(1),
        W::Call(linker.map_helper(Helper::Hash)),
        W::Call(linker.map_helper(Helper::Lookup)),
        W::LocalTee(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(linker.map_helper(Helper::Unlink)),
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

pub(super) fn clear<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let map = map_type(linker);
    test(map, 0, code);
    code.push(W::If(BlockType::Empty));
    for field in [HEAD, TAIL] {
        receiver(map, 0, code);
        code.extend([W::RefNull(NULL_REF), set(map, field)]);
    }
    code.push(W::End);
}
