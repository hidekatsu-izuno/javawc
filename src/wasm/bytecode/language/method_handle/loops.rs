//! Loop combinators normalize prefix signatures once, then reuse the loop
//! arguments for each iteration. Only the state and current element slots are mutable.
use super::*;

pub(super) const MATCH_DESC: &str =
    "(Ljava/lang/invoke/MethodHandle;ILjava/util/List;I)Ljava/lang/invoke/MethodHandle;";
const WHILE: i32 = unwind::END;
const DO_WHILE: i32 = WHILE + 1;
const COUNTED: i32 = DO_WHILE + 1;
const ITERATED: i32 = COUNTED + 1;
pub(super) const END: i32 = ITERATED + 1;
use crate::wasm::bytecode::collections::Class as Collection;
const ITERABLE: Builtin = Builtin::Collections(Collection::Iterable);
const ITERATOR: Builtin = Builtin::Collections(Collection::Iterator);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Kind {
    While,
    DoWhile,
    Counted,
    Iterated,
}

pub(super) const RANGE: &str = "(Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodHandle;)Ljava/lang/invoke/MethodHandle;";

pub(super) fn from_zero<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([
        W::Call(Type::Primitive(Primitive::Int).mirror(linker)),
        W::Call(static_call(caller, FACTORY, "zero", FROM_CLASS, linker)?),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(static_call(caller, FACTORY, "countedLoop", RANGE, linker)?),
    ]);
    Ok(vec![])
}

fn reject<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    throw(Builtin::IllegalArgumentException, linker, code);
    code.push(W::End);
}

pub(super) fn create<R: Read + Seek>(
    mode: Kind,
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let handle = linker.builtin_instance(HANDLE);
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    // Map the different factory signatures to a common adapter layout.
    let (init, control, body, kind) = match mode {
        Kind::While => (0, 1, 2, WHILE),
        Kind::DoWhile => (0, 2, 1, DO_WHILE),
        Kind::Counted => (2, 1, 3, COUNTED),
        Kind::Iterated => (1, 0, 2, ITERATED),
    };
    let counted = kind == COUNTED;
    let iterated = kind == ITERATED;
    let inner = if counted { 4 } else { 3 };
    let (result, outer) = (inner + 1, inner + 2);
    let ty = method_type::BUILTIN;
    let returns = virtual_call(ty, "returnType", "()Ljava/lang/Class;", linker)?;
    let params = virtual_call(ty, "parameterList", "()Ljava/util/List;", linker)?;
    let fixed = virtual_call(
        HANDLE,
        "asFixedArity",
        "()Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;
    let extend = static_call(caller, FACTORY, "dropArgumentsToMatch", MATCH_DESC, linker)?;
    let empty = static_call(
        caller,
        FACTORY,
        "empty",
        "(Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;
    if counted {
        nonnull(0, linker, code);
    }
    if !iterated {
        nonnull(control, linker, code);
    }
    nonnull(body, linker, code);
    field(handle, TYPE, body, code);
    code.extend([
        W::LocalTee(inner),
        W::Call(returns),
        W::LocalTee(result),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(inner),
        W::Else,
        W::LocalGet(inner),
        W::Call(virtual_call(ty, "parameterCount", "()I", linker)?),
        W::I32Eqz,
    ]);
    reject(linker, code);
    code.extend([
        W::LocalGet(inner),
        W::I32Const(0),
        W::Call(virtual_call(
            ty,
            "parameterType",
            "(I)Ljava/lang/Class;",
            linker,
        )?),
        W::LocalGet(result),
        W::RefEq,
        W::I32Eqz,
    ]);
    reject(linker, code);
    code.extend([
        W::LocalGet(inner),
        W::I32Const(0),
        W::I32Const(1),
        W::Call(virtual_call(
            ty,
            "dropParameterTypes",
            "(II)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::End,
        W::LocalSet(outer),
    ]);
    if counted {
        let int = Type::Primitive(Primitive::Int).mirror(linker);
        let count = virtual_call(ty, "parameterCount", "()I", linker)?;
        for bound in [0, control] {
            field(handle, TYPE, bound, code);
            code.extend([W::Call(returns), W::Call(int), W::RefEq, W::I32Eqz]);
            reject(linker, code);
        }
        // After removing the optional state, the first parameter is the index.
        code.extend([W::LocalGet(outer), W::Call(count), W::I32Eqz]);
        reject(linker, code);
        code.extend([
            W::LocalGet(outer),
            W::I32Const(0),
            W::Call(virtual_call(
                ty,
                "parameterType",
                "(I)Ljava/lang/Class;",
                linker,
            )?),
            W::Call(int),
            W::RefEq,
            W::I32Eqz,
        ]);
        reject(linker, code);
        code.extend([
            W::LocalGet(outer),
            W::Call(count),
            W::I32Const(1),
            W::I32Eq,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        // With no external parameters on the body, infer them from end.
        field(handle, TYPE, control, code);
        code.extend([
            W::LocalGet(result),
            W::Call(virtual_call(
                ty,
                "changeReturnType",
                "(Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
                linker,
            )?),
            W::Else,
            W::LocalGet(outer),
            W::I32Const(0),
            W::I32Const(1),
            W::Call(virtual_call(
                ty,
                "dropParameterTypes",
                "(II)Ljava/lang/invoke/MethodType;",
                linker,
            )?),
            W::End,
            W::LocalSet(outer),
        ]);
    } else if iterated {
        // Strip the element parameter. A short body inherits its external
        // parameters from the iterator factory, or just Iterable by default.
        let iterable = Type::Reference(linker.classes.load_builtin(ITERABLE)).mirror(linker);
        let iterator = Type::Reference(linker.classes.load_builtin(ITERATOR)).mirror(linker);
        let assignable = virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            linker,
        )?;
        let count = virtual_call(ty, "parameterCount", "()I", linker)?;
        code.extend([W::LocalGet(outer), W::Call(count), W::I32Eqz]);
        reject(linker, code);
        code.extend([
            W::LocalGet(outer),
            W::I32Const(0),
            W::I32Const(1),
            W::Call(virtual_call(
                ty,
                "dropParameterTypes",
                "(II)Ljava/lang/invoke/MethodType;",
                linker,
            )?),
            W::LocalSet(outer),
            W::LocalGet(control),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(outer),
            W::Call(count),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(result),
            W::Call(iterable),
            W::Call(static_call(
                caller,
                ty,
                "methodType",
                "(Ljava/lang/Class;Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
                linker,
            )?),
            W::LocalSet(outer),
            W::Else,
            W::Call(iterable),
            W::LocalGet(outer),
            W::I32Const(0),
            W::Call(virtual_call(
                ty,
                "parameterType",
                "(I)Ljava/lang/Class;",
                linker,
            )?),
            W::Call(assignable),
            W::I32Eqz,
        ]);
        reject(linker, code);
        code.extend([W::End, W::Else, W::Call(iterator)]);
        field(handle, TYPE, control, code);
        code.extend([W::Call(returns), W::Call(assignable), W::I32Eqz]);
        reject(linker, code);
        code.extend([
            W::LocalGet(outer),
            W::Call(count),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        field(handle, TYPE, control, code);
        code.extend([
            W::LocalGet(result),
            W::Call(virtual_call(
                ty,
                "changeReturnType",
                "(Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
                linker,
            )?),
            W::LocalSet(outer),
            W::End,
            W::End,
        ]);
    } else {
        field(handle, TYPE, control, code);
        code.extend([
            W::Call(returns),
            W::Call(Type::Primitive(Primitive::Boolean).mirror(linker)),
            W::RefEq,
            W::I32Eqz,
        ]);
        reject(linker, code);
    }
    code.extend([
        W::LocalGet(init),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(outer),
        W::Call(empty),
        W::LocalSet(init),
        W::Else,
    ]);
    field(handle, TYPE, init, code);
    code.extend([W::Call(returns), W::LocalGet(result), W::RefEq, W::I32Eqz]);
    reject(linker, code);
    code.extend([W::End, W::LocalGet(outer)]);
    let extend_prefix = |code: &mut Vec<W<'static>>, target, signature| {
        code.extend([
            W::LocalGet(target),
            W::Call(fixed),
            W::I32Const(0),
            W::LocalGet(signature),
            W::Call(params),
            W::I32Const(0),
            W::Call(extend),
        ]);
    };
    extend_prefix(code, init, outer);
    if counted || iterated {
        if counted {
            extend_prefix(code, control, outer);
            extend_prefix(code, 0, outer);
        } else {
            code.extend([
                W::LocalGet(control),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::RefNull(NULL_REF),
                W::Else,
            ]);
            extend_prefix(code, control, outer);
            code.push(W::End);
        }
        // Retain the element and optional state when padding a short body.
        code.extend([
            W::LocalGet(body),
            W::Call(fixed),
            W::I32Const(1),
            W::LocalGet(result),
            W::Call(VOID.mirror(linker)),
            W::RefEq,
            W::I32Eqz,
            W::I32Add,
            W::LocalGet(outer),
            W::Call(params),
            W::I32Const(0),
            W::Call(extend),
        ]);
    } else {
        extend_prefix(code, control, inner);
        code.extend([W::LocalGet(body), W::Call(fixed)]);
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: if counted { 4 } else { 3 },
        },
        W::I32Const(kind),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(handle),
    ]);
    Ok(vec![PAYLOAD; 3])
}

pub(super) fn dispatch<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (data, skip_test, stateful, init, pred, len, body, state, args) =
        (3, 4, 5, 6, 7, 8, 9, 10, 11);
    let call = linker.handle_dispatch();
    field(class, KIND, 0, code);
    code.extend([
        W::I32Const(WHILE),
        W::I32Sub,
        W::LocalTee(skip_test),
        W::I32Const(2),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    field(class, TARGET, 0, code);
    code.push(W::LocalSet(data));
    for (slot, local) in [(0, init), (1, pred), (2, body)] {
        code.extend([
            W::LocalGet(data),
            cast(array),
            W::I32Const(slot),
            W::ArrayGet(array),
            W::LocalSet(local),
        ]);
    }
    code.extend([
        W::LocalGet(init),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(call),
        W::LocalSet(state),
        W::LocalGet(2),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "returnType",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::I32Eqz,
        W::LocalTee(stateful),
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterCount",
            "()I",
            linker,
        )?),
        W::LocalTee(len),
        W::I32Const(1),
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalSet(args),
        W::LocalGet(len),
        W::If(BlockType::Empty),
        W::LocalGet(args),
        cast(array),
        W::I32Const(1),
        W::LocalGet(1),
        cast(array),
        W::I32Const(0),
        W::LocalGet(len),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::End,
        W::Else,
        W::LocalGet(1),
        W::LocalSet(args),
        W::End,
        W::Loop(BlockType::Empty),
        W::LocalGet(stateful),
        W::If(BlockType::Empty),
        W::LocalGet(args),
        cast(array),
        W::I32Const(0),
        W::LocalGet(state),
        W::ArraySet(array),
        W::End,
        W::LocalGet(skip_test),
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(skip_test),
        W::Else,
        W::LocalGet(pred),
        W::LocalGet(args),
    ]);
    field(class, TYPE, pred, code);
    code.extend([
        W::Call(call),
        W::Call(
            linker.reflect_helper(InvokeHelper::HandleArgument(Type::Primitive(
                Primitive::Boolean,
            ))),
        ),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(state),
        W::Return,
        W::End,
        W::End,
        W::LocalGet(body),
        W::LocalGet(args),
    ]);
    field(class, TYPE, body, code);
    code.extend([W::Call(call), W::LocalSet(state), W::Br(0), W::End, W::End]);
    Ok(())
}

pub(super) fn sequence_dispatch<R: Read + Seek>(
    iterated: bool,
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (data, limit, stateful, target, index, body, state, args) = (3, 4, 5, 6, 8, 9, 10, 11);
    let call = linker.handle_dispatch();
    let (cursor, element_type, element) = (7, 12, 13);
    field(class, KIND, 0, code);
    code.extend([
        W::I32Const(if iterated { ITERATED } else { COUNTED }),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(class, TARGET, 0, code);
    code.push(W::LocalSet(data));
    if iterated {
        // Obtain the iterator before running init, even for an empty sequence.
        code.extend([
            W::LocalGet(data),
            cast(array),
            W::I32Const(1),
            W::ArrayGet(array),
            W::LocalTee(target),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(1),
            cast(array),
            W::I32Const(0),
            W::ArrayGet(array),
            W::LocalSet(cursor),
        ]);
        nonnull(cursor, linker, code);
        code.extend([
            W::LocalGet(cursor),
            W::Call(virtual_call(
                ITERABLE,
                "iterator",
                "()Ljava/util/Iterator;",
                linker,
            )?),
            W::Else,
            W::LocalGet(target),
            W::LocalGet(1),
        ]);
        field(class, TYPE, target, code);
        code.extend([
            W::Call(call),
            W::End,
            W::LocalSet(cursor),
            W::LocalGet(data),
            cast(array),
            W::I32Const(0),
            W::ArrayGet(array),
            W::LocalTee(target),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(call),
            W::LocalSet(state),
        ]);
        nonnull(cursor, linker, code);
    } else {
        let unbox = linker.reflect_helper(InvokeHelper::HandleArgument(Type::Primitive(
            Primitive::Int,
        )));
        // OpenJDK evaluates end, init, start once in that order, even for empty ranges.
        for (slot, dest) in [(1, limit), (0, state), (2, index)] {
            code.extend([
                W::LocalGet(data),
                cast(array),
                W::I32Const(slot),
                W::ArrayGet(array),
                W::LocalTee(target),
                W::LocalGet(1),
            ]);
            field(class, TYPE, target, code);
            code.push(W::Call(call));
            if dest != state {
                code.push(W::Call(unbox));
            }
            code.push(W::LocalSet(dest));
        }
    }
    code.extend([
        W::LocalGet(data),
        cast(array),
        W::I32Const(if iterated { 2 } else { 3 }),
        W::ArrayGet(array),
        W::LocalSet(body),
        W::LocalGet(2),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "returnType",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::I32Eqz,
        W::LocalSet(stateful),
    ]);
    if iterated {
        field(class, TYPE, body, code);
        code.extend([
            W::LocalGet(stateful),
            W::Call(virtual_call(
                method_type::BUILTIN,
                "parameterType",
                "(I)Ljava/lang/Class;",
                linker,
            )?),
            W::LocalSet(element_type),
        ]);
    }
    field(class, TYPE, body, code);
    code.extend([
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterCount",
            "()I",
            linker,
        )?),
        W::ArrayNewDefault(array),
        W::LocalSet(args),
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(args),
        cast(array),
        W::LocalGet(stateful),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(1),
        cast(array),
        W::I32Const(0),
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    if iterated {
        code.extend([
            W::LocalGet(cursor),
            W::Call(virtual_call(ITERATOR, "hasNext", "()Z", linker)?),
            W::I32Eqz,
        ]);
    } else {
        code.extend([W::LocalGet(index), W::LocalGet(limit), W::I32GeS]);
    }
    code.extend([
        W::BrIf(1),
        W::LocalGet(stateful),
        W::If(BlockType::Empty),
        W::LocalGet(args),
        cast(array),
        W::I32Const(0),
        W::LocalGet(state),
        W::ArraySet(array),
        W::End,
        W::LocalGet(args),
        cast(array),
        W::LocalGet(stateful),
    ]);
    if iterated {
        code.extend([
            W::LocalGet(cursor),
            W::Call(virtual_call(
                ITERATOR,
                "next",
                "()Ljava/lang/Object;",
                linker,
            )?),
            W::LocalSet(element),
        ]);
        value(element_type, Some(element), linker, code)?;
    } else {
        code.extend([
            W::LocalGet(index),
            W::Call(linker.wrapper_factory(Primitive::Int)),
        ]);
    }
    code.extend([W::ArraySet(array), W::LocalGet(body), W::LocalGet(args)]);
    field(class, TYPE, body, code);
    code.extend([W::Call(call), W::LocalSet(state)]);
    if !iterated {
        code.extend([
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(index),
        ]);
    }
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(state),
        W::Return,
        W::End,
    ]);
    Ok(())
}
