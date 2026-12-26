//! Java object-stream access to the hash table and encounter order.

pub(in crate::wasm::bytecode) mod concurrent;

use super::*;

pub(in crate::wasm::bytecode) const WIRE_LOAD_FACTOR: u32 = LOAD_FACTOR;
pub(in crate::wasm::bytecode) const WIRE_THRESHOLD: u32 = THRESHOLD;
pub(in crate::wasm::bytecode) const WIRE_SIZE: u32 = SIZE;
pub(in crate::wasm::bytecode) const WIRE_ACCESS_ORDER: u32 = linked::ACCESS_ORDER;
pub(in crate::wasm::bytecode) const WIRE_DEFAULT_LOAD: f32 = DEFAULT_LOAD;

pub(in crate::wasm::bytecode) fn rounded_capacity(local: u32, code: &mut Vec<W<'static>>) {
    table::capacity(local, code);
}

pub(in crate::wasm::bytecode) fn capacity<R: Read + Seek>(
    class: u32,
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = nodes(linker)?;
    read(class, TABLE, owner, code);
    code.extend([W::RefIsNull, W::If(BlockType::Result(ValType::I32))]);
    read(class, THRESHOLD, owner, code);
    code.extend([
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    read(class, THRESHOLD, owner, code);
    code.extend([W::Else, W::I32Const(16), W::End, W::Else]);
    read(class, TABLE, owner, code);
    code.extend([cast(array), W::ArrayLen, W::End]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn prepare_read<R: Read + Seek>(
    class: u32,
    owner: u32,
    factor: u32,
    count: u32,
    capacity: u32,
    check: Vec<W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    receiver(class, owner, code);
    code.extend([W::LocalGet(factor), set(class, LOAD_FACTOR)]);
    code.extend([
        W::LocalGet(count),
        W::If(BlockType::Empty),
        W::LocalGet(count),
    ]);
    if linker.classes.target_release() >= 21 {
        code.extend([
            W::F64ConvertI32S,
            W::LocalGet(factor),
            W::F64PromoteF32,
            W::F64Div,
            W::F64Ceil,
            W::I32TruncSatF64S,
        ]);
    } else {
        code.extend([
            W::F32ConvertI32S,
            W::LocalGet(factor),
            W::F32Div,
            W::F32Const(1.0.into()),
            W::F32Add,
            W::I32TruncSatF32S,
        ]);
    }
    code.extend([
        W::LocalTee(capacity),
        W::I32Const(16),
        W::I32LtS,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(16),
        W::Else,
    ]);
    table::capacity(capacity, code);
    code.extend([W::End, W::LocalSet(capacity)]);
    code.extend(check);
    receiver(class, owner, code);
    code.extend([
        W::LocalGet(capacity),
        set(class, THRESHOLD),
        W::LocalGet(owner),
        W::Call(linker.map_helper(Helper::Resize)),
        W::End,
    ]);
}

pub(in crate::wasm::bytecode) fn insert_without_eviction<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> u32 {
    linker.map_helper(Helper::Put(false))
}

pub(in crate::wasm::bytecode) fn write_entries<R: Read + Seek>(
    class: u32,
    owner: u32,
    mut write_pair: impl FnMut([W<'static>; 3], [W<'static>; 3], &mut Linker<R>, &mut Vec<W<'static>>),
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (bucket, array_ref, entry) = (2, 3, 4);
    let shape = if linker.classes.builtin(class) == Some(Builtin::Collections(ConcurrentHashMap)) {
        table::Shape::Concurrent
    } else {
        table::Shape::Hash
    };
    let node = linker.classes.load_builtin(Builtin::Collections(shape.node()));
    let array = shape.array(linker)?;
    let member = |field_index| {
        [
            W::LocalGet(entry),
            cast(node),
            W::StructGet {
                struct_type_index: node,
                field_index,
            },
        ]
    };

    if shape == table::Shape::Hash {
        let linked = linked::map_type(linker);
        let linked_entry = linked::entry_type(linker);
        linked::test(linked, owner, code);
        code.push(W::If(BlockType::Empty));
        linked::edge(linked, owner, false, code);
        code.push(W::LocalSet(entry));
        loop_entries(entry, code);
        write_pair(member(NODE_KEY), member(NODE_VALUE), linker, code);
        read(linked_entry, linked::AFTER, entry, code);
        end_entries(entry, code);
        code.push(W::Else);
    }

    read(class, TABLE, owner, code);
    code.extend([
        W::LocalTee(array_ref),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(bucket),
    ]);
    receiver(array, array_ref, code);
    code.extend([W::ArrayLen, W::I32GeU, W::BrIf(1)]);
    receiver(array, array_ref, code);
    code.extend([W::LocalGet(bucket), W::ArrayGet(array), W::LocalSet(entry)]);
    loop_entries(entry, code);
    write_pair(member(NODE_KEY), member(NODE_VALUE), linker, code);
    read(node, NODE_NEXT, entry, code);
    end_entries(entry, code);
    code.extend([
        W::LocalGet(bucket),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(bucket),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    if shape == table::Shape::Hash {
        code.push(W::End);
    }
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}

fn loop_entries(entry: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(entry),
        W::RefIsNull,
        W::BrIf(1),
    ]);
}

fn end_entries(entry: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalSet(entry), W::Br(0), W::End, W::End]);
}
