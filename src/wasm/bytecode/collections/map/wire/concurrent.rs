//! Object-stream reconstruction for ConcurrentHashMap. The compatibility
//! segments are never part of the live hash table.

use super::*;

pub(in crate::wasm::bytecode) fn restore<R: Read + Seek>(
    class: u32,
    owner: u32,
    read_object: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let shape = table::Shape::Concurrent;
    let array = shape.array(linker)?;
    let node = linker.builtin_instance(Builtin::Collections(shape.node()));
    let (key, value, head, count, fresh, buckets, next, hash, index) = (3, 4, 5, 6, 7, 8, 9, 10, 11);
    // readObject assigns a handle before calling us. A back-reference can
    // therefore see the map, but must not observe a partially populated table.
    receiver(class, owner, code);
    code.extend([
        W::F32Const(DEFAULT_LOAD.into()),
        set(class, LOAD_FACTOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::Call(read_object),
        W::LocalSet(key),
        W::LocalGet(0),
        W::Call(read_object),
        W::LocalSet(value),
        W::LocalGet(key),
        W::RefIsNull,
        W::LocalGet(value),
        W::RefIsNull,
        W::I32Or,
        W::BrIf(1),
        W::LocalGet(key),
        W::Call(linker.map_helper(Helper::Hash)),
        W::LocalGet(key),
        W::LocalGet(value),
        W::LocalGet(head),
        W::StructNew(node),
        W::LocalSet(head),
        W::LocalGet(count),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(count),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(count),
        W::If(BlockType::Empty),
        W::StructNewDefault(class),
        W::LocalSet(fresh),
        W::LocalGet(count),
        W::F32ConvertI32U,
        W::F32Const(DEFAULT_LOAD.into()),
        W::F32Div,
        W::F64PromoteF32,
        W::F64Const(1.0.into()),
        W::F64Add,
        W::I32TruncSatF64S,
        W::LocalSet(count),
    ]);
    receiver(class, fresh, code);
    code.extend([W::F32Const(DEFAULT_LOAD.into()), set(class, LOAD_FACTOR)]);
    receiver(class, fresh, code);
    table::capacity(count, code);
    code.extend([
        set(class, THRESHOLD),
        W::LocalGet(fresh),
        W::Call(linker.map_helper(Helper::Concurrent(ConcurrentOperation::Resize))),
    ]);
    read(class, TABLE, fresh, code);
    code.push(W::LocalSet(buckets));

    // Reuse the pending nodes in reverse order. The last occurrence of
    // a duplicate key wins and no key's hashCode needs to run twice.
    loop_entries(head, code);
    read(node, NODE_NEXT, head, code);
    code.extend([W::LocalSet(next), W::LocalGet(fresh)]);
    read(node, NODE_KEY, head, code);
    read(node, NODE_HASH, head, code);
    code.extend([
        W::LocalTee(hash),
        W::Call(linker.map_helper(Helper::Concurrent(ConcurrentOperation::Lookup))),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    table::bucket(shape, buckets, array, hash, code);
    code.push(W::LocalSet(index));
    receiver(node, head, code);
    receiver(array, buckets, code);
    code.extend([W::LocalGet(index), W::ArrayGet(array), set(node, NODE_NEXT)]);
    receiver(array, buckets, code);
    code.extend([W::LocalGet(index), W::LocalGet(head), W::ArraySet(array)]);
    increment(class, SIZE, fresh, code);
    code.extend([W::End, W::LocalGet(next)]);
    end_entries(head, code);
    for slot in [TABLE, SIZE, THRESHOLD] {
        receiver(class, owner, code);
        read(class, slot, fresh, code);
        code.push(set(class, slot));
    }
    code.push(W::End);
    Ok(vec![
        PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD,
        ValType::I32, ValType::I32,
    ])
}
