//! Argument selection and conditional dispatch. The chosen target takes over
//! the current dispatch frame. Only a guard's predicate needs a nested call.
use super::*;

pub(super) const PERMUTE_DESC: &str = "(Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodType;[I)Ljava/lang/invoke/MethodHandle;";
pub(super) const GUARD_DESC: &str = "(Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodHandle;)Ljava/lang/invoke/MethodHandle;";
const PERMUTE: i32 = explicit::KIND_ID + 1;
const GUARD: i32 = PERMUTE + 1;
const SWITCH: i32 = GUARD + 1;
pub(super) const TABLE: i32 = SWITCH + 1;

fn reject<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    throw(Builtin::IllegalArgumentException, linker, code);
    code.push(W::End);
}

fn finish(class: u32, array: u32, kind: i32, size: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: size,
        },
        W::I32Const(kind),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(class),
    ]);
}

pub(super) fn permute<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.builtin_instance(HANDLE);
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let ints = linker.classes.load("[I")?;
    let count = virtual_call(method_type::BUILTIN, "parameterCount", "()I", linker)?;
    let result = virtual_call(
        method_type::BUILTIN,
        "returnType",
        "()Ljava/lang/Class;",
        linker,
    )?;
    let parameter = virtual_call(
        method_type::BUILTIN,
        "parameterType",
        "(I)Ljava/lang/Class;",
        linker,
    )?;
    let (ty, len, arity, index, source, map) = (3, 4, 5, 6, 7, 8);
    for local in [2, 0, 1] {
        nonnull(local, linker, code);
    }
    field(class, TYPE, 0, code);
    code.extend([
        W::LocalTee(ty),
        W::Call(result),
        W::LocalGet(1),
        W::Call(result),
        W::RefEq,
        W::I32Eqz,
        W::LocalGet(ty),
        W::Call(count),
        W::LocalGet(2),
        cast(ints),
        W::ArrayLen,
        W::LocalTee(len),
        W::I32Ne,
        W::I32Or,
    ]);
    reject(linker, code);
    // Validate the same snapshot that will be used by the adapter.
    code.extend([
        W::LocalGet(1),
        W::Call(count),
        W::LocalSet(arity),
        W::LocalGet(len),
        W::ArrayNewDefault(ints),
        W::LocalTee(map),
        cast(ints),
        W::I32Const(0),
        W::LocalGet(2),
        cast(ints),
        W::I32Const(0),
        W::LocalGet(len),
        W::ArrayCopy {
            array_type_index_dst: ints,
            array_type_index_src: ints,
        },
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(len),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(map),
        cast(ints),
        W::LocalGet(index),
        W::ArrayGet(ints),
        W::LocalTee(source),
        W::LocalGet(arity),
        W::I32GeU,
    ]);
    reject(linker, code);
    code.extend([
        W::LocalGet(ty),
        W::LocalGet(index),
        W::Call(parameter),
        W::LocalGet(1),
        W::LocalGet(source),
        W::Call(parameter),
        W::RefEq,
        W::I32Eqz,
    ]);
    reject(linker, code);
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
    ]);
    basic::check_slots(1, false, linker, code);
    varargs::fixed(class, code);
    code.push(W::LocalGet(map));
    finish(class, array, PERMUTE, 2, code);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

pub(super) fn guard<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.builtin_instance(HANDLE);
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let count = virtual_call(method_type::BUILTIN, "parameterCount", "()I", linker)?;
    let parameter = virtual_call(
        method_type::BUILTIN,
        "parameterType",
        "(I)Ljava/lang/Class;",
        linker,
    )?;
    let fixed = virtual_call(
        HANDLE,
        "asFixedArity",
        "()Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;
    let (test, ty, len, index) = (3, 4, 5, 6);
    for local in [0, 1, 2] {
        nonnull(local, linker, code);
    }
    field(class, TYPE, 1, code);
    code.push(W::LocalTee(ty));
    field(class, TYPE, 2, code);
    code.extend([W::RefEq, W::I32Eqz]);
    reject(linker, code);
    field(class, TYPE, 0, code);
    code.extend([
        W::LocalTee(test),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "returnType",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(Type::Primitive(Primitive::Boolean).mirror(linker)),
        W::RefEq,
        W::I32Eqz,
        W::LocalGet(test),
        W::Call(count),
        W::LocalTee(len),
        W::LocalGet(ty),
        W::Call(count),
        W::I32GtU,
        W::I32Or,
    ]);
    reject(linker, code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(len),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(test),
        W::LocalGet(index),
        W::Call(parameter),
        W::LocalGet(ty),
        W::LocalGet(index),
        W::Call(parameter),
        W::RefEq,
        W::I32Eqz,
    ]);
    reject(linker, code);
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(ty),
    ]);
    for local in 0..3 {
        code.extend([W::LocalGet(local), W::Call(fixed)]);
    }
    finish(class, array, GUARD, 3, code);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}

/// A SwitchPoint guard shares its invalidation flag with every other guard
/// made from the same point. No predicate invocation or argument copy is needed.
pub(in crate::wasm::bytecode::language) fn switch_guard<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    linker.handle_features.switch_point = true;
    let point = linker
        .classes
        .load_builtin(super::super::call_site::SWITCH_POINT);
    let class = linker.builtin_instance(HANDLE);
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    // Once invalidated, OpenJDK returns the fallback without inspecting the target.
    field(point, 0, 0, code);
    code.extend([W::If(BlockType::Empty), W::LocalGet(2), W::Return, W::End]);
    nonnull(1, linker, code);
    nonnull(2, linker, code);
    field(class, TYPE, 1, code);
    code.push(W::LocalTee(3));
    field(class, TYPE, 2, code);
    code.extend([W::RefEq, W::I32Eqz]);
    reject(linker, code);
    let fixed = virtual_call(
        HANDLE,
        "asFixedArity",
        "()Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;
    code.extend([
        W::LocalGet(3),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(fixed),
        W::LocalGet(2),
        W::Call(fixed),
    ]);
    finish(class, array, SWITCH, 3, code);
    Ok(vec![PAYLOAD])
}

/// Store the fallback at index zero and fixed-arity cases in the following
/// slots. The caller can mutate its array after the factory returns.
pub(super) fn table_switch<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.builtin_instance(HANDLE);
    let handles = linker.classes.load("[Ljava/lang/invoke/MethodHandle;")?;
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let count = virtual_call(method_type::BUILTIN, "parameterCount", "()I", linker)?;
    let parameter = virtual_call(
        method_type::BUILTIN,
        "parameterType",
        "(I)Ljava/lang/Class;",
        linker,
    )?;
    let fixed = virtual_call(
        HANDLE,
        "asFixedArity",
        "()Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;
    let (ty, len, table, index, case) = (2, 3, 4, 5, 6);
    nonnull(0, linker, code);
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        cast(handles),
        W::ArrayLen,
        W::LocalTee(len),
        W::I32Eqz,
    ]);
    reject(linker, code);
    field(class, TYPE, 0, code);
    code.extend([W::LocalTee(ty), W::Call(count), W::I32Eqz]);
    reject(linker, code);
    code.extend([
        W::LocalGet(ty),
        W::I32Const(0),
        W::Call(parameter),
        W::Call(Type::Primitive(Primitive::Int).mirror(linker)),
        W::RefEq,
        W::I32Eqz,
    ]);
    reject(linker, code);
    code.extend([
        W::LocalGet(len),
        W::I32Const(1),
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalTee(table),
        cast(array),
        W::I32Const(0),
        W::LocalGet(0),
        W::Call(fixed),
        W::ArraySet(array),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        cast(handles),
        W::LocalGet(index),
        W::ArrayGet(handles),
        W::LocalSet(case),
    ]);
    nonnull(case, linker, code);
    field(class, TYPE, case, code);
    code.extend([W::LocalGet(ty), W::RefEq, W::I32Eqz]);
    reject(linker, code);
    code.extend([
        W::LocalGet(table),
        cast(array),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(index),
        W::LocalGet(case),
        W::Call(fixed),
        W::ArraySet(array),
        W::LocalGet(index),
        W::LocalGet(len),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::LocalGet(ty),
        W::LocalGet(table),
        W::I32Const(TABLE),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(class),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, ValType::I32, PAYLOAD])
}

pub(super) fn dispatch<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (data, index, len, args, map, test) = (3, 4, 5, 6, 7, 9);
    let entry = |slot| {
        [
            W::LocalGet(data),
            cast(array),
            W::I32Const(slot),
            W::ArrayGet(array),
        ]
    };
    if linker.handle_features.permute {
        let ints = linker.classes.load("[I")?;
        field(class, KIND, 0, code);
        code.extend([W::I32Const(PERMUTE), W::I32Eq, W::If(BlockType::Empty)]);
        field(class, TARGET, 0, code);
        code.push(W::LocalSet(data));
        code.extend(entry(1));
        code.extend([
            W::LocalTee(map),
            cast(ints),
            W::ArrayLen,
            W::LocalTee(len),
            W::ArrayNewDefault(array),
            W::LocalSet(args),
            W::I32Const(0),
            W::LocalSet(index),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(index),
            W::LocalGet(len),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(args),
            cast(array),
            W::LocalGet(index),
            W::LocalGet(1),
            cast(array),
            W::LocalGet(map),
            cast(ints),
            W::LocalGet(index),
            W::ArrayGet(ints),
            W::ArrayGet(array),
            W::ArraySet(array),
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(index),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(args),
            W::LocalSet(1),
        ]);
        code.extend(entry(0));
        code.push(W::LocalSet(0));
        field(class, TYPE, 0, code);
        code.extend([W::LocalSet(2), W::Br(1), W::End]);
    }
    if linker.handle_features.table_switch {
        field(class, KIND, 0, code);
        code.extend([W::I32Const(TABLE), W::I32Eq, W::If(BlockType::Empty)]);
        field(class, TARGET, 0, code);
        code.extend([
            W::LocalTee(data),
            cast(array),
            W::LocalGet(1),
            cast(array),
            W::I32Const(0),
            W::ArrayGet(array),
            W::Call(
                linker.reflect_helper(InvokeHelper::HandleArgument(Type::Primitive(
                    Primitive::Int,
                ))),
            ),
            // Adding one maps -1 to the fallback. Other negative selectors
            // and i32::MAX land outside the table under unsigned comparison.
            W::I32Const(1),
            W::I32Add,
            W::LocalTee(index),
            W::I32Const(0),
            W::LocalGet(index),
            W::LocalGet(data),
            cast(array),
            W::ArrayLen,
            W::I32LtU,
            W::Select,
            W::ArrayGet(array),
            W::LocalSet(0),
            W::Br(1),
            W::End,
        ]);
    }
    if linker.handle_features.switch_point {
        let point = linker
            .classes
            .load_builtin(super::super::call_site::SWITCH_POINT);
        field(class, KIND, 0, code);
        code.extend([W::I32Const(SWITCH), W::I32Eq, W::If(BlockType::Empty)]);
        field(class, TARGET, 0, code);
        code.push(W::LocalSet(data));
        code.extend(entry(0));
        code.extend([
            cast(point),
            W::StructGet {
                struct_type_index: point,
                field_index: 0,
            },
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        code.extend(entry(2));
        code.push(W::Else);
        code.extend(entry(1));
        code.extend([W::End, W::LocalSet(0), W::Br(1), W::End]);
    }
    if linker.handle_features.guard {
        field(class, KIND, 0, code);
        code.extend([W::I32Const(GUARD), W::I32Eq, W::If(BlockType::Empty)]);
        field(class, TARGET, 0, code);
        code.push(W::LocalSet(data));
        code.extend(entry(0));
        code.push(W::LocalSet(test));
        field(class, TYPE, test, code);
        code.extend([
            W::Call(virtual_call(
                method_type::BUILTIN,
                "parameterCount",
                "()I",
                linker,
            )?),
            W::LocalTee(len),
            W::ArrayNewDefault(array),
            W::LocalSet(args),
            W::LocalGet(len),
            W::If(BlockType::Empty),
            W::LocalGet(args),
            cast(array),
            W::I32Const(0),
            W::LocalGet(1),
            cast(array),
            W::I32Const(0),
            W::LocalGet(len),
            W::ArrayCopy {
                array_type_index_dst: array,
                array_type_index_src: array,
            },
            W::End,
            W::LocalGet(test),
            W::LocalGet(args),
        ]);
        field(class, TYPE, test, code);
        code.extend([
            W::Call(linker.handle_dispatch()),
            W::Call(
                linker.reflect_helper(InvokeHelper::HandleArgument(Type::Primitive(
                    Primitive::Boolean,
                ))),
            ),
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        code.extend(entry(1));
        code.push(W::Else);
        code.extend(entry(2));
        // Both branches have the exact signature already in local 2.
        code.extend([W::End, W::LocalSet(0), W::Br(1), W::End]);
    }
    Ok(())
}

// Keep the first skip parameters. The rest must match the slice of newTypes
// starting at pos. The permutation is private, so it needs no defensive copy.
pub(super) fn drop_to_match<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let handle = linker.builtin_instance(HANDLE);
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let ints = linker.classes.load("[I")?;
    let count = virtual_call(method_type::BUILTIN, "parameterCount", "()I", linker)?;
    let parameter = virtual_call(
        method_type::BUILTIN,
        "parameterType",
        "(I)Ljava/lang/Class;",
        linker,
    )?;
    let (old, arity, new_ty, new_arity, map, index, source) = (4, 5, 6, 7, 8, 9, 10);
    nonnull(0, linker, code);
    nonnull(2, linker, code);
    field(handle, TYPE, 0, code);
    code.extend([
        W::LocalTee(old),
        W::Call(count),
        W::LocalSet(arity),
        W::LocalGet(1),
        W::LocalGet(arity),
        W::I32GtU,
    ]);
    reject(linker, code);
    code.extend([
        W::LocalGet(old),
        W::LocalGet(1),
        W::LocalGet(arity),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "dropParameterTypes",
            "(II)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalGet(2),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "appendParameterTypes",
            "(Ljava/util/List;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalTee(new_ty),
        W::Call(count),
        W::LocalTee(new_arity),
        W::LocalGet(arity),
        W::I32LtU,
        W::LocalGet(3),
        W::LocalGet(new_arity),
        W::LocalGet(arity),
        W::I32Sub,
        W::I32GtU,
        W::I32Or,
    ]);
    reject(linker, code);
    // Equal interned types imply pos == 0 after the bounds check.
    code.extend([
        W::LocalGet(new_ty),
        W::LocalGet(old),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
        W::LocalGet(arity),
        W::ArrayNewDefault(ints),
        W::LocalSet(map),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(arity),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(map),
        cast(ints),
        W::LocalGet(index),
        W::LocalGet(index),
        W::LocalGet(3),
        W::I32Const(0),
        W::LocalGet(index),
        W::LocalGet(1),
        W::I32GeU,
        W::Select,
        W::I32Add,
        W::LocalTee(source),
        W::ArraySet(ints),
        W::LocalGet(old),
        W::LocalGet(index),
        W::Call(parameter),
        W::LocalGet(new_ty),
        W::LocalGet(source),
        W::Call(parameter),
        W::RefEq,
        W::I32Eqz,
    ]);
    reject(linker, code);
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(new_ty),
    ]);
    varargs::fixed(handle, code);
    code.push(W::LocalGet(map));
    finish(handle, array, PERMUTE, 2, code);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}
