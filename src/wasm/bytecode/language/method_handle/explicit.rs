//! Explicit casts are allowed to narrow primitives and use zero for a
//! null unboxing. The target must still have exactly the requested arity.
use super::*;
use crate::wasm::bytecode::{classes::OBJECT, constant_dynamic};

pub(super) const KIND_ID: i32 = array::SPREAD + 1;
pub(super) const CAST: &str =
    "(Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodHandle;";

pub(super) fn create<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(HANDLE);
    nonnull(0, linker, code);
    nonnull(1, linker, code);
    let count = virtual_call(method_type::BUILTIN, "parameterCount", "()I", linker)?;
    field(class, TYPE, 0, code);
    code.extend([
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    field(class, TYPE, 0, code);
    code.extend([
        W::Call(count),
        W::LocalGet(1),
        W::Call(count),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    throw(WRONG, linker, code);
    code.extend([W::End, W::LocalGet(1)]);
    basic::check_slots(1, false, linker, code);
    varargs::fixed(class, code);
    code.extend([
        W::I32Const(KIND_ID),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(class),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn convert<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let signature = Signature {
        params: vec![
            Value::Ref(OBJECT),
            Value::Ref(linker.classes.load_builtin(Builtin::Class)),
        ],
        result: Some(Value::Ref(OBJECT)),
    };
    let mut code = Vec::new();
    for p in Primitive::VALUES {
        code.extend([
            W::LocalGet(1),
            W::Call(Type::Primitive(p).mirror(linker)),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(0),
        ]);
        constant_dynamic::cast::primitive(Type::Reference(OBJECT), p, linker, &mut code);
        code.extend([W::Call(linker.wrapper_factory(p)), W::Return, W::End]);
    }
    // Explicit reference conversions to interfaces do not check the
    // implementation until an interface method is actually called.
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Class, "isInterface", "()Z", linker)?),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Class,
            "cast",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?),
        W::End,
    ]);
    Ok((signature, Body::new([], code)))
}

pub(super) fn invoke<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (target, index, count, converted, ty, result, dest) = (3, 4, 5, 6, 7, 9, 10);
    let convert = linker.explicit_handle_conversion();
    field(class, KIND, 0, code);
    code.extend([W::I32Const(KIND_ID), W::I32Eq, W::If(BlockType::Empty)]);
    field(class, TARGET, 0, code);
    code.push(W::LocalSet(target));
    field(class, TYPE, target, code);
    code.extend([
        W::LocalTee(ty),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterCount",
            "()I",
            linker,
        )?),
        W::LocalTee(count),
        W::ArrayNewDefault(array),
        W::LocalSet(converted),
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(count),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(converted),
        cast(array),
        W::LocalGet(index),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalGet(ty),
        W::LocalGet(index),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterType",
            "(I)Ljava/lang/Class;",
            linker,
        )?),
        W::Call(convert),
        W::ArraySet(array),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(target),
        W::LocalGet(converted),
        W::LocalGet(ty),
        W::Call(linker.handle_dispatch()),
        W::LocalSet(result),
        W::LocalGet(2),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "returnType",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::LocalTee(dest),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(result),
        W::LocalGet(dest),
        W::Call(convert),
        W::Return,
        W::End,
    ]);
    Ok(())
}
