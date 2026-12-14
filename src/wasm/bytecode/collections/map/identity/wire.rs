//! Access the identity table without invoking application overrides.

use super::*;

const MAX_EXPECTED_CAPACITY: i32 = 1 << 29;

pub(in crate::wasm::bytecode) fn initialize<R: Read + Seek>(
    class: u32,
    owner: u32,
    count: u32,
    scratch: u32,
    check: Vec<W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    receiver(class, owner, code);
    code.extend([W::F32Const((2.0f32 / 3.0).into()), set(class, LOAD_FACTOR)]);
    receiver(class, owner, code);
    code.extend([
        W::LocalGet(count),
        W::I32Const(2),
        W::I32LeU,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(4),
        W::Else,
        W::LocalGet(count),
        W::I32Const(MAX_EXPECTED_CAPACITY / 3),
        W::I32GtU,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(MAX_EXPECTED_CAPACITY),
        W::Else,
        W::I32Const(1),
        W::I32Const(31),
        W::LocalGet(count),
        W::I32Const(3),
        W::I32Mul,
        W::I32Clz,
        W::I32Sub,
        W::I32Shl,
        W::End,
        W::End,
        W::LocalTee(scratch),
    ]);
    code.extend(check);
    code.extend([
        set(class, THRESHOLD),
        W::LocalGet(owner),
        W::Call(linker.map_helper(Helper::Identity(TableOperation::Resize))),
    ]);
    receiver(class, owner, code);
    code.extend([W::LocalGet(count), set(class, SIZE)]);
}

pub(in crate::wasm::bytecode) fn insert<R: Read + Seek>(
    owner: u32,
    key: u32,
    value: u32,
    hash: u32,
    duplicate: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(key),
        W::Call(linker.map_helper(Helper::Identity(TableOperation::Hash))),
        W::LocalSet(hash),
        W::LocalGet(owner),
        W::LocalGet(key),
        W::LocalGet(hash),
        W::Call(linker.map_helper(Helper::Identity(TableOperation::Lookup))),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(linker.exception(duplicate)));
    code.extend([
        W::End,
        W::LocalGet(owner),
        W::LocalGet(key),
        W::LocalGet(value),
        W::LocalGet(hash),
        W::Call(linker.map_helper(Helper::IdentityInsertForRead)),
    ]);
}

pub(in crate::wasm::bytecode) fn write_entries<R: Read + Seek>(
    class: u32,
    owner: u32,
    mut write_object: impl FnMut([W<'static>; 3], &mut Linker<R>, &mut Vec<W<'static>>),
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let walk = Walk::new(class, owner, 2, linker, code)?;
    for field_index in [NODE_KEY, NODE_VALUE] {
        write_object(
            [
                W::LocalGet(walk.node),
                cast(walk.entry),
                W::StructGet {
                    struct_type_index: walk.entry,
                    field_index,
                },
            ],
            linker,
            code,
        );
    }
    walk.finish(code);
    Ok(Walk::LOCALS.to_vec())
}
