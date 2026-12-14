//! Object-stream traversal and reconstitution of Hashtable buckets.

use super::*;

const TABLE_KIND: table::Shape = table::Shape::Hashtable;
const CORRUPTED: Builtin = Builtin::IoException(exceptions::io::Class::StreamCorrupted);
const INDEX: u32 = 2;
const BUCKETS: u32 = 3;
const ENTRY: u32 = 4;
const COPY: u32 = 5;

pub(in crate::wasm::bytecode) const SNAPSHOT_LOCALS: [ValType; 4] =
    [ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD];

pub(in crate::wasm::bytecode) fn capacity<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    read(class, TABLE, 1, code);
    code.extend([cast(TABLE_KIND.array(linker)?), W::ArrayLen]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn snapshot<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = TABLE_KIND.array(linker)?;
    let node = linker.builtin_instance(Builtin::Collections(HashtableEntry));
    read(class, TABLE, 1, code);
    code.extend([
        W::LocalSet(BUCKETS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
    ]);
    receiver(array, BUCKETS, code);
    code.extend([W::ArrayLen, W::I32GeU, W::BrIf(1)]);
    receiver(array, BUCKETS, code);
    code.extend([
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(ENTRY),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ENTRY),
        W::RefIsNull,
        W::BrIf(1),
        W::I32Const(0),
    ]);
    read(node, NODE_KEY, ENTRY, code);
    read(node, NODE_VALUE, ENTRY, code);
    code.extend([W::LocalGet(COPY), W::StructNew(node), W::LocalSet(COPY)]);
    read(node, NODE_NEXT, ENTRY, code);
    code.extend([
        W::LocalSet(ENTRY),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn write_pairs<R: Read + Seek>(
    mut write: impl FnMut([W<'static>; 3], &mut Linker<R>, &mut Vec<W<'static>>),
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let node = linker.builtin_instance(Builtin::Collections(HashtableEntry));
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(COPY),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    for field_index in [NODE_KEY, NODE_VALUE] {
        write(
            [
                W::LocalGet(COPY),
                cast(node),
                W::StructGet {
                    struct_type_index: node,
                    field_index,
                },
            ],
            linker,
            code,
        );
    }
    read(node, NODE_NEXT, COPY, code);
    code.extend([W::LocalSet(COPY), W::Br(0), W::End, W::End]);
}

pub(in crate::wasm::bytecode) fn initialize<R: Read + Seek>(
    class: u32,
    owner: u32,
    original: u32,
    count: u32,
    factor: u32,
    capacity: u32,
    check: Vec<W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    // Restore the bucket count from the wire hint and the clamped load factor.
    code.extend([
        W::LocalGet(original),
        W::LocalGet(count),
        W::F32ConvertI32S,
        W::LocalGet(factor),
        W::F32Div,
        W::I32TruncSatF32S,
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(capacity),
        W::LocalGet(original),
        W::LocalGet(capacity),
        W::I32GtS,
        W::Select,
        W::LocalSet(original),
        W::LocalGet(count),
    ]);
    if linker.classes.target_release() >= 21 {
        code.extend([W::F32ConvertI32S, W::F32Const(1.05_f32.into()), W::F32Mul]);
    } else {
        code.extend([
            W::LocalGet(count),
            W::I32Const(20),
            W::I32DivS,
            W::I32Add,
            W::F32ConvertI32S,
        ]);
    }
    code.extend([
        W::LocalGet(factor),
        W::F32Div,
        W::I32TruncSatF32S,
        W::I32Const(3),
        W::I32Add,
        W::LocalTee(capacity),
        W::LocalGet(count),
        W::I32GtS,
        W::LocalGet(capacity),
        W::I32Const(1),
        W::I32And,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(capacity),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(capacity),
        W::End,
        W::LocalGet(capacity),
        W::LocalGet(original),
        W::LocalGet(capacity),
        W::LocalGet(original),
        W::I32LtS,
        W::Select,
        W::LocalTee(capacity),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(original),
        W::LocalSet(capacity),
        W::End,
    ]);
    code.extend(check);
    receiver(class, owner, code);
    code.extend([W::LocalGet(factor), set(class, LOAD_FACTOR)]);
    receiver(class, owner, code);
    code.extend([
        W::LocalGet(capacity),
        set(class, THRESHOLD),
        W::LocalGet(owner),
        W::Call(linker.map_helper(Helper::Hashtable(TableOperation::Resize))),
    ]);
}

pub(in crate::wasm::bytecode) const INSERT_LOCALS: [ValType; 4] =
    [PAYLOAD, PAYLOAD, ValType::I32, ValType::I32];

pub(in crate::wasm::bytecode) fn insert<R: Read + Seek>(
    class: u32,
    owner: u32,
    key: u32,
    value: u32,
    first: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (buckets, entry, hash, bucket) = (first, first + 1, first + 2, first + 3);
    let array = TABLE_KIND.array(linker)?;
    let node = linker.builtin_instance(Builtin::Collections(HashtableEntry));
    read(class, TABLE, owner, code);
    code.push(W::LocalSet(buckets));
    code.extend([W::LocalGet(value), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(linker.exception(CORRUPTED)));
    code.push(W::End);
    nonnull(key, linker, code);
    raw_hash(key, linker, code)?;
    code.push(W::LocalSet(hash));
    table::bucket(TABLE_KIND, buckets, array, hash, code);
    code.push(W::LocalSet(bucket));

    receiver(array, buckets, code);
    code.extend([
        W::LocalGet(bucket),
        W::ArrayGet(array),
        W::LocalSet(entry),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(entry),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    read(node, NODE_HASH, entry, code);
    code.extend([W::LocalGet(hash), W::I32Eq, W::If(BlockType::Empty)]);
    read(node, NODE_KEY, entry, code);
    code.extend([
        W::LocalGet(key),
        W::Call(object_equals(linker)?),
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(linker.exception(CORRUPTED)));
    code.extend([W::End, W::End]);
    read(node, NODE_NEXT, entry, code);
    code.extend([W::LocalSet(entry), W::Br(0), W::End, W::End]);

    receiver(array, buckets, code);
    code.extend([
        W::LocalGet(bucket),
        W::LocalGet(hash),
        W::LocalGet(key),
        W::LocalGet(value),
    ]);
    receiver(array, buckets, code);
    code.extend([
        W::LocalGet(bucket),
        W::ArrayGet(array),
        W::StructNew(node),
        W::ArraySet(array),
    ]);
    increment(class, SIZE, owner, code);
    Ok(())
}
