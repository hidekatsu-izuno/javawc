//! MethodHandles.loop. Each private row stores four fixed-arity handles and
//! an optional state class. Table slot zero stores the shared inner signature.
use super::*;

pub(super) const KIND_ID: i32 = loops::END;
const INIT: i32 = 0;
const STEP: i32 = 1;
const PRED: i32 = 2;
const FINI: i32 = 3;
const STATE: i32 = 4;

fn reject<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    throw(Builtin::IllegalArgumentException, linker, code);
    code.push(W::End);
}

fn slot(array: u32, row: u32, position: i32) -> [W<'static>; 4] {
    [
        W::LocalGet(row),
        cast(array),
        W::I32Const(position),
        W::ArrayGet(array),
    ]
}

fn begin(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Const(1),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
}

fn advance(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

pub(super) fn create<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let handle = linker.builtin_instance(HANDLE);
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let rows = linker.classes.load("[[Ljava/lang/invoke/MethodHandle;")?;
    let handles = linker.classes.load("[Ljava/lang/invoke/MethodHandle;")?;
    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    let ty = method_type::BUILTIN;
    let count = virtual_call(ty, "parameterCount", "()I", linker)?;
    let returns = virtual_call(ty, "returnType", "()Ljava/lang/Class;", linker)?;
    let params = virtual_call(ty, "parameterList", "()Ljava/util/List;", linker)?;
    let fixed = virtual_call(
        HANDLE,
        "asFixedArity",
        "()Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;
    let extend = static_call(
        caller,
        FACTORY,
        "dropArgumentsToMatch",
        loops::MATCH_DESC,
        linker,
    )?;
    let (table, input, row, target, sig, ret, variable, result, prefix, outer, inner) =
        (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);
    let (index, len, has_pred) = (12, 13, 14);
    code.extend([W::LocalGet(0), W::RefIsNull]);
    reject(linker, code);
    code.extend([
        W::LocalGet(0),
        cast(rows),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(len),
        W::ArrayNewDefault(array),
        W::LocalSet(table),
        W::Call(VOID.mirror(linker)),
        W::Call(static_call(
            caller,
            ty,
            "methodType",
            "(Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalTee(prefix),
        W::LocalTee(outer),
        W::LocalSet(inner),
    ]);
    // Snapshot each handle once. Track the longest initializer and non-init
    // signatures separately until the number of state variables is known.
    begin(index, code);
    code.extend([
        W::LocalGet(index),
        W::LocalGet(len),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        cast(rows),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Sub,
        W::ArrayGet(rows),
        W::LocalTee(input),
        W::RefIsNull,
    ]);
    reject(linker, code);
    code.extend([
        W::LocalGet(input),
        cast(handles),
        W::ArrayLen,
        W::I32Const(4),
        W::I32GtU,
    ]);
    reject(linker, code);
    code.extend([
        W::RefNull(NULL_REF),
        W::LocalSet(variable),
        W::LocalGet(table),
        cast(array),
        W::LocalGet(index),
        W::I32Const(5),
        W::ArrayNewDefault(array),
        W::LocalTee(row),
        W::ArraySet(array),
    ]);
    for part in INIT..=FINI {
        let longest = if part == INIT { outer } else { inner };
        code.extend([
            W::Block(BlockType::Empty),
            W::LocalGet(input),
            cast(handles),
            W::ArrayLen,
            W::I32Const(part),
            W::I32LeU,
            W::BrIf(0),
            W::LocalGet(input),
            cast(handles),
            W::I32Const(part),
            W::ArrayGet(handles),
            W::LocalTee(target),
            W::RefIsNull,
            W::BrIf(0),
            W::LocalGet(row),
            cast(array),
            W::I32Const(part),
            W::LocalGet(target),
            W::Call(fixed),
            W::ArraySet(array),
        ]);
        field(handle, TYPE, target, code);
        code.extend([
            W::LocalTee(sig),
            W::Call(count),
            W::LocalGet(longest),
            W::Call(count),
            W::I32GtU,
            W::If(BlockType::Empty),
            W::LocalGet(sig),
            W::LocalSet(longest),
            W::End,
            W::LocalGet(sig),
            W::Call(returns),
            W::LocalSet(ret),
        ]);
        if part == PRED {
            code.extend([
                W::I32Const(1),
                W::LocalSet(has_pred),
                W::LocalGet(ret),
                W::Call(Type::Primitive(Primitive::Boolean).mirror(linker)),
                W::RefEq,
                W::I32Eqz,
            ]);
            reject(linker, code);
        } else {
            let expected = if part == FINI { result } else { variable };
            code.extend([
                W::LocalGet(expected),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::LocalGet(ret),
                W::LocalSet(expected),
                W::Else,
                W::LocalGet(ret),
                W::LocalGet(expected),
                W::RefEq,
                W::I32Eqz,
            ]);
            reject(linker, code);
            code.push(W::End);
        }
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(variable),
        W::RefIsNull,
        W::LocalGet(variable),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(row),
        cast(array),
        W::I32Const(STATE),
        W::LocalGet(variable),
        W::ArraySet(array),
        W::LocalGet(prefix),
        W::LocalGet(variable),
        W::ArrayNewFixed {
            array_type_index: classes,
            array_size: 1,
        },
        W::Call(virtual_call(
            ty,
            "appendParameterTypes",
            "([Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalSet(prefix),
        W::End,
    ]);
    advance(index, code);
    code.extend([W::LocalGet(has_pred), W::I32Eqz]);
    reject(linker, code);
    code.extend([
        W::LocalGet(result),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(VOID.mirror(linker)),
        W::LocalSet(result),
        W::End,
        W::LocalGet(inner),
        W::Call(count),
        W::LocalGet(prefix),
        W::Call(count),
        W::LocalGet(outer),
        W::Call(count),
        W::I32Add,
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(inner),
        W::I32Const(0),
        W::LocalGet(prefix),
        W::Call(count),
        W::Call(virtual_call(
            ty,
            "dropParameterTypes",
            "(II)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalSet(outer),
        W::End,
        W::LocalGet(outer),
        W::LocalGet(result),
        W::Call(virtual_call(
            ty,
            "changeReturnType",
            "(Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalSet(outer),
        W::LocalGet(table),
        cast(array),
        W::I32Const(0),
        W::LocalGet(prefix),
        W::LocalGet(outer),
        W::Call(params),
        W::Call(virtual_call(
            ty,
            "appendParameterTypes",
            "(Ljava/util/List;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalTee(inner),
        W::ArraySet(array),
    ]);
    // Validate all parameter prefixes, including clauses that never execute.
    begin(index, code);
    code.extend([
        W::LocalGet(index),
        W::LocalGet(len),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(table),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalSet(row),
    ]);
    for part in INIT..=FINI {
        code.extend(slot(array, row, part));
        code.extend([
            W::LocalTee(target),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(row),
            cast(array),
            W::I32Const(part),
            W::LocalGet(target),
            W::I32Const(0),
            W::LocalGet(if part == INIT { outer } else { inner }),
            W::Call(params),
            W::I32Const(0),
            W::Call(extend),
            W::ArraySet(array),
            W::End,
        ]);
    }
    advance(index, code);
    code.extend([
        W::LocalGet(outer),
        W::LocalGet(table),
        W::I32Const(KIND_ID),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(handle),
    ]);
    let mut locals = vec![PAYLOAD; 11];
    locals.extend([ValType::I32; 3]);
    Ok(locals)
}

pub(super) fn dispatch<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (table, index, var, row, target, len, args, mirror, output) = (3, 4, 5, 6, 7, 8, 9, 10, 11);
    let call = linker.handle_dispatch();
    let count = virtual_call(method_type::BUILTIN, "parameterCount", "()I", linker)?;
    field(class, KIND, 0, code);
    code.extend([W::I32Const(KIND_ID), W::I32Eq, W::If(BlockType::Empty)]);
    field(class, TARGET, 0, code);
    code.push(W::LocalSet(table));
    code.extend(slot(array, table, 0));
    code.extend([
        W::Call(count),
        W::LocalTee(len),
        W::ArrayNewDefault(array),
        W::LocalSet(args),
        W::LocalGet(2),
        W::Call(count),
        W::LocalTee(var),
        W::If(BlockType::Empty),
        W::LocalGet(args),
        cast(array),
        W::LocalGet(len),
        W::LocalGet(var),
        W::I32Sub,
        W::LocalGet(1),
        cast(array),
        W::I32Const(0),
        W::LocalGet(var),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::End,
    ]);
    // Initialize in declaration order, then update state in place so each
    // predicate and subsequent step sees the value just computed.
    for phase in [INIT, STEP] {
        if phase == STEP {
            code.push(W::Loop(BlockType::Empty));
        }
        code.extend([W::I32Const(0), W::LocalSet(var)]);
        begin(index, code);
        code.extend([
            W::LocalGet(index),
            W::LocalGet(table),
            cast(array),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(table),
            cast(array),
            W::LocalGet(index),
            W::ArrayGet(array),
            W::LocalSet(row),
        ]);
        code.extend(slot(array, row, STATE));
        code.push(W::LocalSet(mirror));
        code.extend(slot(array, row, phase));
        code.extend([W::LocalTee(target), W::RefIsNull, W::If(BlockType::Empty)]);
        if phase == INIT {
            value(mirror, None, linker, code)?;
            code.push(W::LocalSet(output));
        } else {
            code.extend([
                W::LocalGet(mirror),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(args),
                cast(array),
                W::LocalGet(var),
                W::ArrayGet(array),
                W::LocalSet(output),
                W::End,
            ]);
        }
        code.extend([
            W::Else,
            W::LocalGet(target),
            W::LocalGet(if phase == INIT { 1 } else { args }),
        ]);
        field(class, TYPE, target, code);
        code.extend([
            W::Call(call),
            W::LocalSet(output),
            W::End,
            W::LocalGet(mirror),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(args),
            cast(array),
            W::LocalGet(var),
            W::LocalGet(output),
            W::ArraySet(array),
            W::LocalGet(var),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(var),
            W::End,
        ]);
        if phase == STEP {
            code.extend(slot(array, row, PRED));
            code.extend([
                W::LocalTee(target),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(target),
                W::LocalGet(args),
            ]);
            field(class, TYPE, target, code);
            code.extend([
                W::Call(call),
                W::Call(
                    linker.reflect_helper(InvokeHelper::HandleArgument(Type::Primitive(
                        Primitive::Boolean,
                    ))),
                ),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            code.extend(slot(array, row, FINI));
            code.extend([
                W::LocalTee(target),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::LocalGet(2),
                W::Call(virtual_call(
                    method_type::BUILTIN,
                    "returnType",
                    "()Ljava/lang/Class;",
                    linker,
                )?),
                W::LocalSet(mirror),
            ]);
            value(mirror, None, linker, code)?;
            code.extend([W::Return, W::End, W::LocalGet(target), W::LocalGet(args)]);
            field(class, TYPE, target, code);
            code.extend([W::Call(call), W::Return, W::End, W::End]);
        }
        advance(index, code);
    }
    code.extend([W::Br(0), W::End, W::End]);
    Ok(())
}
