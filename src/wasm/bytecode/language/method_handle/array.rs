//! Fixed-arity array adapters. The method type records the transformed
//! signature. The target stores the fixed handle, component, position and length.
use super::*;
use crate::wasm::bytecode::arrays::ARRAY_HEAP;

pub(super) const TRAILING: &str = "(Ljava/lang/Class;I)Ljava/lang/invoke/MethodHandle;";
pub(super) const POSITIONAL: &str = "(ILjava/lang/Class;I)Ljava/lang/invoke/MethodHandle;";
const COLLECT: i32 = adapt::KIND_ID + 1;
pub(super) const SPREAD: i32 = COLLECT + 1;

fn reject<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    throw(Builtin::IllegalArgumentException, linker, code);
    code.push(W::End);
}

pub(super) fn create<R: Read + Seek>(
    spread: bool,
    positional: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (pos, array, length) = if positional { (1, 2, 3) } else { (3, 1, 2) };
    let (ty, arity, component, target) = (4, 5, 6, 7);
    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let drop = virtual_call(
        method_type::BUILTIN,
        "dropParameterTypes",
        "(II)Ljava/lang/invoke/MethodType;",
        linker,
    )?;
    let insert = virtual_call(
        method_type::BUILTIN,
        "insertParameterTypes",
        "(I[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
        linker,
    )?;
    nonnull(array, linker, code);
    code.extend([
        W::LocalGet(array),
        W::Call(virtual_call(
            Builtin::Class,
            "getComponentType",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::LocalSet(component),
        W::LocalGet(length),
        W::I32Const(254),
        W::I32GtU,
    ]);
    reject(linker, code);
    if !spread && !positional {
        // OpenJDK's identity intrinsic constructs the array factory signature
        // first. A missing component is a null parameter for non-empty arrays.
        field(class, KIND, 0, code);
        code.extend([
            W::I32Const(IDENTITY),
            W::I32Eq,
            W::LocalGet(length),
            W::I32Eqz,
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        nonnull(component, linker, code);
        code.push(W::End);
    }
    code.extend([W::LocalGet(component), W::RefIsNull]);
    reject(linker, code);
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
    ]);
    let removed = if spread {
        W::LocalGet(length)
    } else {
        W::I32Const(1)
    };
    if !positional {
        code.extend([
            W::LocalGet(arity),
            removed.clone(),
            W::I32Sub,
            W::LocalSet(pos),
        ]);
    }
    code.extend([
        W::LocalGet(pos),
        W::LocalGet(arity),
        W::I32GtU,
        W::LocalGet(pos),
        removed.clone(),
        W::I32Add,
        W::LocalGet(arity),
        W::I32GtU,
        W::I32Or,
    ]);
    reject(linker, code);
    if !spread {
        code.extend([
            W::LocalGet(ty),
            W::LocalGet(pos),
            W::Call(virtual_call(
                method_type::BUILTIN,
                "parameterType",
                "(I)Ljava/lang/Class;",
                linker,
            )?),
            W::LocalGet(array),
            W::Call(virtual_call(
                Builtin::Class,
                "isAssignableFrom",
                "(Ljava/lang/Class;)Z",
                linker,
            )?),
            W::I32Eqz,
        ]);
        if !positional {
            // The trailing identity collector adapts the newly created
            // array to its return type. Reference casts can fail at invocation.
            field(class, KIND, 0, code);
            code.extend([
                W::I32Const(IDENTITY),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(ty),
                W::Call(virtual_call(
                    method_type::BUILTIN,
                    "returnType",
                    "()Ljava/lang/Class;",
                    linker,
                )?),
                W::Call(virtual_call(Builtin::Class, "isPrimitive", "()Z", linker)?),
                W::If(BlockType::Empty),
            ]);
            throw(WRONG, linker, code);
            code.extend([W::End, W::End]);
            field(class, KIND, 0, code);
            code.extend([W::I32Const(IDENTITY), W::I32Ne, W::I32And]);
        }
        reject(linker, code);
    }
    // Remove the replaced range. The expanded signature contains length
    // copies of the array component type at the same position.
    code.extend([
        W::LocalGet(ty),
        W::LocalGet(pos),
        W::LocalGet(pos),
        removed,
        W::I32Add,
        W::Call(drop),
        W::LocalSet(ty),
    ]);
    varargs::fixed(class, code);
    code.extend([
        W::LocalSet(target),
        W::LocalGet(ty),
        W::LocalGet(pos),
        W::LocalGet(component),
        W::LocalGet(length),
        W::ArrayNew(classes),
        W::Call(insert),
    ]);
    if spread {
        // Convert spread elements with the same checks as asType. Keep
        // arguments on both sides of the spread range in their original types.
        code.extend([
            W::LocalSet(component),
            W::LocalGet(target),
            W::LocalGet(component),
            W::Call(virtual_call(HANDLE, "asType", adapt::AS_TYPE, linker)?),
            W::LocalSet(target),
            W::LocalGet(ty),
            W::LocalGet(pos),
            W::LocalGet(array),
            W::ArrayNewFixed {
                array_type_index: classes,
                array_size: 1,
            },
            W::Call(insert),
        ]);
    }
    code.push(W::LocalTee(ty));
    basic::check_slots(ty, false, linker, code);
    let box_int = linker.wrapper_factory(Primitive::Int);
    code.extend([
        W::LocalGet(target),
        if spread {
            W::RefNull(NULL_REF)
        } else {
            W::LocalGet(component)
        },
        W::LocalGet(pos),
        W::Call(box_int),
        W::LocalGet(length),
        W::Call(box_int),
        W::ArrayNewFixed {
            array_type_index: objects,
            array_size: 4,
        },
        W::I32Const(if spread { SPREAD } else { COLLECT }),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(class),
    ]);
    let mut locals = Vec::new();
    if !positional {
        locals.push(ValType::I32);
    }
    locals.extend([PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD]);
    Ok(locals)
}

pub(super) fn invoke<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (data, pos, length, expanded, values, index, target) = (3, 4, 5, 6, 7, 8, 9);
    // Locals 10..13 in the dispatcher hold references. Use locals 4,5,8
    // and additional integer locals for the argument ranges.
    let (tail, spread, width, start) = (14, 15, 16, 17);
    field(class, KIND, 0, code);
    code.extend([
        W::I32Const(COLLECT),
        W::I32Sub,
        W::LocalTee(spread),
        W::I32Const(1),
        W::I32LeU,
        W::If(BlockType::Empty),
    ]);
    field(class, TARGET, 0, code);
    code.push(W::LocalSet(data));
    let unbox = linker.reflect_helper(InvokeHelper::HandleArgument(Type::Primitive(
        Primitive::Int,
    )));
    for (slot, local) in [(0, target), (2, pos), (3, length)] {
        code.extend([
            W::LocalGet(data),
            cast(array),
            W::I32Const(slot),
            W::ArrayGet(array),
        ]);
        if slot != 0 {
            code.push(W::Call(unbox));
        }
        code.push(W::LocalSet(local));
    }
    // The incoming range starts at pos and has width elements. The
    // replacement ends at start. The suffix retains its length.
    code.extend([
        W::I32Const(1),
        W::LocalGet(length),
        W::LocalGet(spread),
        W::Select,
        W::LocalSet(width),
        W::LocalGet(pos),
        W::LocalGet(length),
        W::I32Const(1),
        W::LocalGet(spread),
        W::Select,
        W::I32Add,
        W::LocalSet(start),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::End,
        W::LocalGet(pos),
        W::I32Sub,
        W::LocalGet(width),
        W::I32Sub,
        W::LocalTee(tail),
        W::LocalGet(start),
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalSet(expanded),
    ]);
    let copy = W::ArrayCopy {
        array_type_index_dst: array,
        array_type_index_src: array,
    };
    code.extend([
        W::LocalGet(pos),
        W::If(BlockType::Empty),
        W::LocalGet(expanded),
        cast(array),
        W::I32Const(0),
        W::LocalGet(1),
        cast(array),
        W::I32Const(0),
        W::LocalGet(pos),
        copy.clone(),
        W::End,
        W::LocalGet(tail),
        W::If(BlockType::Empty),
        W::LocalGet(expanded),
        cast(array),
        W::LocalGet(start),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(pos),
        W::LocalGet(width),
        W::I32Add,
        W::LocalGet(tail),
        copy,
        W::End,
        W::LocalGet(spread),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(pos),
        W::ArrayGet(array),
        W::LocalSet(values),
    ]);
    check_spread(values, length, linker, code);
    code.extend([
        W::Else,
        W::LocalGet(expanded),
        cast(array),
        W::LocalGet(pos),
        W::LocalGet(data),
        cast(array),
        W::I32Const(1),
        W::ArrayGet(array),
        W::LocalGet(length),
        W::Call(static_call(
            class,
            Builtin::ReflectArray,
            "newInstance",
            "(Ljava/lang/Class;I)Ljava/lang/Object;",
            linker,
        )?),
        W::LocalTee(values),
        W::ArraySet(array),
        W::End,
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(spread),
        W::If(BlockType::Empty),
        W::LocalGet(expanded),
        cast(array),
        W::LocalGet(pos),
        W::LocalGet(index),
        W::I32Add,
        W::LocalGet(values),
        W::LocalGet(index),
        W::Call(static_call(
            class,
            Builtin::ReflectArray,
            "get",
            "(Ljava/lang/Object;I)Ljava/lang/Object;",
            linker,
        )?),
        W::ArraySet(array),
        W::Else,
        W::LocalGet(values),
        W::LocalGet(index),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(pos),
        W::LocalGet(index),
        W::I32Add,
        W::ArrayGet(array),
        W::Call(static_call(
            class,
            Builtin::ReflectArray,
            "set",
            "(Ljava/lang/Object;ILjava/lang/Object;)V",
            linker,
        )?),
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(target),
        W::LocalGet(expanded),
    ]);
    field(class, TYPE, target, code);
    code.extend([W::Call(linker.handle_dispatch()), W::Return, W::End]);
    Ok(())
}

pub(super) fn check_spread<R: Read + Seek>(
    values: u32,
    length: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(values),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(length),
        W::If(BlockType::Empty),
    ]);
    let null_spread = if linker.classes.target_release() == 8 {
        Builtin::IllegalArgumentException
    } else {
        Builtin::NullPointerException
    };
    throw(null_spread, linker, code);
    code.extend([
        W::End,
        W::Else,
        W::LocalGet(values),
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
        W::LocalGet(length),
        W::I32Ne,
    ]);
    reject(linker, code);
    code.extend([W::End]);
}
