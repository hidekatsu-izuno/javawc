//! MethodHandle.asType checks the signature eagerly, then applies casts and
//! unboxing at invocation. Keep intermediate conversion boundaries intact.
use super::*;

pub(super) const AS_TYPE: &str = "(Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodHandle;";
pub(super) const KIND_ID: i32 = member::CONSTRUCTOR + 1;

pub(super) fn create<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    field(class, TYPE, 0, code);
    code.extend([
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    field(class, AS_TYPE_CACHE, 0, code);
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(class, TYPE, 2, code);
    code.extend([
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Return,
        W::End,
        W::End,
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterCount",
            "()I",
            linker,
        )?),
        W::LocalGet(1),
        W::Call(linker.handle_conversion()),
        W::RefIsNull,
    ]);
    // A compatible trailing array uses the fixed target's adaptation cache.
    field(class, VARARGS_FLAG, 0, code);
    code.extend([W::I32And, W::If(BlockType::Empty)]);
    field(class, TARGET, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(HANDLE, "asType", AS_TYPE, linker)?),
        W::Return,
        W::End,
    ]);
    basic::check_slots(1, false, linker, code);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::LocalGet(0),
        W::I32Const(KIND_ID),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(class),
        W::LocalTee(2),
        W::StructSet {
            struct_type_index: class,
            field_index: AS_TYPE_CACHE,
        },
        W::LocalGet(2),
    ]);
    Ok(vec![PAYLOAD])
}

pub(super) fn invoke<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    // Dispatch local 2 holds this adapter's type, including after binding.
    let (target, result, destination) = (3, 6, 7);
    let returns = virtual_call(
        method_type::BUILTIN,
        "returnType",
        "()Ljava/lang/Class;",
        linker,
    )?;
    field(class, KIND, 0, code);
    code.extend([W::I32Const(KIND_ID), W::I32Eq, W::If(BlockType::Empty)]);
    field(class, TARGET, 0, code);
    code.extend([
        W::LocalTee(target),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(linker.handle_dispatch()),
        W::LocalSet(result),
        W::LocalGet(2),
        W::Call(returns),
        W::LocalTee(destination),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    field(class, TYPE, target, code);
    code.extend([
        W::Call(returns),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    value(destination, None, linker, code)?;
    code.push(W::Else);
    value(destination, Some(result), linker, code)?;
    code.extend([W::End, W::Return, W::End]);
    Ok(())
}

pub(super) fn drop_return<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let handle = linker.builtin_instance(HANDLE);
    nonnull(0, linker, code);
    field(handle, TYPE, 0, code);
    code.extend([
        W::Call(VOID.mirror(linker)),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "changeReturnType",
            "(Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalTee(1),
    ]);
    field(handle, TYPE, 0, code);
    code.extend([
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
        W::LocalGet(1),
    ]);
    varargs::fixed(handle, code);
    code.extend([
        W::I32Const(KIND_ID),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(handle),
    ]);
    Ok(vec![PAYLOAD])
}
