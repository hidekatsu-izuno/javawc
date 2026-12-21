//! Binding stores a fixed target and an immutable snapshot of inserted values.
//! A bound handle can itself be bound. Expand the chain iteratively at invoke.
use super::*;

pub(in crate::wasm::bytecode) const BIND: &str = "(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodHandle;";
pub(super) const BIND_TO: &str = "(Ljava/lang/Object;)Ljava/lang/invoke/MethodHandle;";
pub(super) const INSERT: &str =
    "(Ljava/lang/invoke/MethodHandle;I[Ljava/lang/Object;)Ljava/lang/invoke/MethodHandle;";

pub(super) const DROP: &str =
    "(Ljava/lang/invoke/MethodHandle;I[Ljava/lang/Class;)Ljava/lang/invoke/MethodHandle;";
pub(super) const DROP_LIST: &str =
    "(Ljava/lang/invoke/MethodHandle;ILjava/util/List;)Ljava/lang/invoke/MethodHandle;";

// Field reference kinds use -1 through -4. A binding at position p uses BASE - p.
const BASE: i32 = -5;

pub(in crate::wasm::bytecode) fn lookup<R: Read + Seek>(
    find: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let handle = linker.classes.load_builtin(HANDLE);
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(linker.object_class_function()),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(find),
        W::LocalTee(4),
        W::LocalGet(1),
        W::Call(virtual_call(HANDLE, "bindTo", BIND_TO, linker)?),
        W::LocalSet(5),
    ]);
    // Lookup.bind preserves the member's variable arity. bindTo alone does not.
    field(handle, VARARGS_FLAG, 4, code);
    code.push(W::If(BlockType::Result(PAYLOAD)));
    varargs::wrap(handle, 5, code);
    code.extend([W::Else, W::LocalGet(5), W::End]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

pub(super) fn bind_to<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, TYPE, 0, code);
    code.extend([
        W::LocalTee(2),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterCount",
            "()I",
            linker,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(2),
        W::I32Const(0),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterType",
            "(I)Ljava/lang/Class;",
            linker,
        )?),
        W::Call(virtual_call(Builtin::Class, "isPrimitive", "()Z", linker)?),
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(0),
        W::I32Const(0),
        W::LocalGet(1),
        W::ArrayNewFixed {
            array_type_index: linker.classes.load("[Ljava/lang/Object;")?,
            array_size: 1,
        },
        W::Call(static_call(
            class,
            FACTORY,
            "insertArguments",
            INSERT,
            linker,
        )?),
    ]);
    Ok(vec![PAYLOAD])
}

pub(super) fn insert<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.builtin_instance(HANDLE);
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let (ty, count, arity, snapshot, index, expected, argument) = (3, 4, 5, 6, 7, 8, 9);
    nonnull(2, linker, code);
    nonnull(0, linker, code);
    field(class, TYPE, 0, code);
    code.extend([
        W::LocalTee(ty),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterCount",
            "()I",
            linker,
        )?),
        W::LocalSet(arity),
        W::LocalGet(2),
        cast(array),
        W::ArrayLen,
        W::LocalTee(count),
        W::LocalGet(arity),
        W::I32GtU,
        W::LocalGet(1),
        W::LocalGet(arity),
        W::LocalGet(count),
        W::I32Sub,
        W::I32GtU,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(count),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
        W::LocalGet(count),
        W::ArrayNewDefault(array),
        W::LocalSet(snapshot),
        W::Loop(BlockType::Empty),
        W::LocalGet(ty),
        W::LocalGet(1),
        W::LocalGet(index),
        W::I32Add,
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterType",
            "(I)Ljava/lang/Class;",
            linker,
        )?),
        W::LocalSet(expected),
        W::LocalGet(2),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalSet(argument),
        W::LocalGet(snapshot),
        cast(array),
        W::LocalGet(index),
    ]);
    value(expected, Some(argument), linker, code)?;
    code.extend([
        W::ArraySet(array),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(index),
        W::LocalGet(count),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::LocalGet(ty),
        W::LocalGet(1),
        W::LocalGet(1),
        W::LocalGet(count),
        W::I32Add,
        W::Call(virtual_call(
            method_type::BUILTIN,
            "dropParameterTypes",
            "(II)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
    ]);
    varargs::fixed(class, code);
    code.extend([
        W::LocalGet(snapshot),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 2,
        },
        W::I32Const(BASE),
        W::LocalGet(1),
        W::I32Sub,
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(class),
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ])
}

// Positions and counts each fit in one byte under the JVM parameter slot limit.
// BASE - kind has a zero high byte for insertion, or the count to drop.
const POSITION_BITS: i32 = 8;

pub(super) fn drop_arguments<R: Read + Seek>(
    list: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.builtin_instance(HANDLE);
    let arity = virtual_call(method_type::BUILTIN, "parameterCount", "()I", linker)?;
    let descriptor = if list {
        "(ILjava/util/List;)Ljava/lang/invoke/MethodType;"
    } else {
        "(I[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;"
    };
    let insert = virtual_call(
        method_type::BUILTIN,
        "insertParameterTypes",
        descriptor,
        linker,
    )?;
    nonnull(0, linker, code);
    nonnull(2, linker, code);
    field(class, TYPE, 0, code);
    code.extend([
        W::LocalTee(3),
        W::Call(arity),
        W::LocalTee(4),
        W::LocalGet(1),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(3),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(insert),
        W::LocalTee(3),
        W::Call(arity),
        W::LocalGet(4),
        W::I32Sub,
        W::LocalTee(4),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
        W::LocalGet(3),
    ]);
    basic::check_slots(3, false, linker, code);
    varargs::fixed(class, code);
    code.extend([
        W::I32Const(BASE),
        W::LocalGet(1),
        W::I32Sub,
        W::LocalGet(4),
        W::I32Const(POSITION_BITS),
        W::I32Shl,
        W::I32Sub,
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(class),
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

pub(super) fn restore(class: u32, array: u32, code: &mut Vec<W<'static>>) {
    // Reuse the dispatcher's argument preparation locals.
    let (position, count, values, combined, added) = (4, 5, 6, 7, 8);
    let copy = W::ArrayCopy {
        array_type_index_dst: array,
        array_type_index_src: array,
    };
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::I32Const(BASE),
    ]);
    field(class, KIND, 0, code);
    code.extend([
        W::I32Sub,
        W::LocalTee(position),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
        W::LocalGet(position),
        W::I32Const(POSITION_BITS),
        W::I32ShrU,
        W::LocalTee(added),
        W::If(BlockType::Empty),
        W::LocalGet(position),
        W::I32Const((1 << POSITION_BITS) - 1),
        W::I32And,
        W::LocalSet(position),
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::LocalGet(added),
        W::I32Sub,
        W::LocalTee(count),
        W::ArrayNewDefault(array),
        W::LocalTee(combined),
        cast(array),
        W::I32Const(0),
        W::LocalGet(1),
        cast(array),
        W::I32Const(0),
        W::LocalGet(position),
        copy.clone(),
        W::LocalGet(combined),
        cast(array),
        W::LocalGet(position),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(position),
        W::LocalGet(added),
        W::I32Add,
        W::LocalGet(count),
        W::LocalGet(position),
        W::I32Sub,
        copy.clone(),
    ]);
    field(class, TARGET, 0, code);
    code.extend([W::LocalSet(0), W::Else]);
    field(class, TARGET, 0, code);
    code.extend([
        W::LocalTee(2),
        cast(array),
        W::I32Const(1),
        W::ArrayGet(array),
        W::LocalTee(values),
        cast(array),
        W::ArrayLen,
        W::LocalSet(added),
        W::LocalGet(2),
        cast(array),
        W::I32Const(0),
        W::ArrayGet(array),
        W::LocalSet(0),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::End,
        W::LocalTee(count),
        W::LocalGet(added),
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalTee(combined),
        cast(array),
        W::LocalGet(position),
        W::LocalGet(values),
        cast(array),
        W::I32Const(0),
        W::LocalGet(added),
        copy.clone(),
        W::LocalGet(count),
        W::If(BlockType::Empty),
        W::LocalGet(combined),
        cast(array),
        W::I32Const(0),
        W::LocalGet(1),
        cast(array),
        W::I32Const(0),
        W::LocalGet(position),
        copy.clone(),
        W::LocalGet(combined),
        cast(array),
        W::LocalGet(position),
        W::LocalGet(added),
        W::I32Add,
        W::LocalGet(1),
        cast(array),
        W::LocalGet(position),
        W::LocalGet(count),
        W::LocalGet(position),
        W::I32Sub,
        copy,
        W::End,
        W::End,
        W::LocalGet(combined),
        W::LocalSet(1),
    ]);
    field(class, TYPE, 0, code);
    code.extend([W::LocalSet(2), W::Br(0), W::End, W::End]);
}
