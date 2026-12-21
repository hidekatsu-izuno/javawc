//! A combiner consumes a slice of arguments and optionally produces a target
//! argument. Folding retains that slice, collecting replaces it. Filters use
//! the same operation with a unary filter or a zero-argument continuation.
use super::*;

pub(super) const POSITIONAL: &str = "(Ljava/lang/invoke/MethodHandle;ILjava/lang/invoke/MethodHandle;)Ljava/lang/invoke/MethodHandle;";
pub(super) const PAIR: &str = "(Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodHandle;)Ljava/lang/invoke/MethodHandle;";
pub(super) const FILTERS: &str = "(Ljava/lang/invoke/MethodHandle;I[Ljava/lang/invoke/MethodHandle;)Ljava/lang/invoke/MethodHandle;";

// One byte holds any valid parameter position. Two extra bits record
// whether the input slice is retained and whether the combiner returns a value.
const BASE: i32 = routing::TABLE + 1;
const FOLD: i32 = 256;
const VALUE: i32 = 512;
pub(super) const END: i32 = BASE + 1024;

fn reject<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    throw(Builtin::IllegalArgumentException, linker, code);
    code.push(W::End);
}

fn count<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(method_type::BUILTIN, "parameterCount", "()I", linker)
}
fn returns<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(
        method_type::BUILTIN,
        "returnType",
        "()Ljava/lang/Class;",
        linker,
    )
}

pub(super) fn create<R: Read + Seek>(
    fold: bool,
    positional: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.builtin_instance(HANDLE);
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let parameter = virtual_call(
        method_type::BUILTIN,
        "parameterType",
        "(I)Ljava/lang/Class;",
        linker,
    )?;
    let count = count(linker)?;
    let (pos, combiner) = if positional { (1, 2) } else { (2, 1) };
    let (ty, ct, result, value, index) = (3, 4, 5, 6, 7);
    nonnull(0, linker, code);
    nonnull(combiner, linker, code);
    field(class, TYPE, 0, code);
    code.push(W::LocalSet(ty));
    field(class, TYPE, combiner, code);
    code.extend([
        W::LocalTee(ct),
        W::Call(returns(linker)?),
        W::LocalTee(result),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::I32Eqz,
        W::LocalSet(value),
    ]);
    // Older collectArguments implementations read the result slot directly
    // and use insertion bounds for a void combiner.
    if !fold && linker.classes.target_release() <= 11 {
        code.extend([
            W::LocalGet(pos),
            W::LocalGet(ty),
            W::Call(count),
            W::LocalGet(value),
            W::I32Sub,
            W::I32GtU,
            W::LocalGet(ty),
            W::Call(count),
            W::I32Eqz,
            W::LocalGet(value),
            W::I32And,
            W::I32Or,
            W::If(BlockType::Empty),
            W::LocalGet(value),
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::ArrayIndexOutOfBoundsException, linker, code);
        code.push(W::Else);
        throw(Builtin::IndexOutOfBoundsException, linker, code);
        code.extend([W::End, W::End]);
    }
    if fold && positional {
        code.extend([
            W::LocalGet(pos),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::ArrayIndexOutOfBoundsException, linker, code);
        code.push(W::End);
    }
    code.extend([W::LocalGet(pos), W::LocalGet(ty), W::Call(count), W::I32GtU]);
    reject(linker, code);
    code.extend([
        W::LocalGet(value),
        W::If(BlockType::Empty),
        W::LocalGet(pos),
        W::LocalGet(ty),
        W::Call(count),
        W::I32Eq,
    ]);
    reject(linker, code);
    code.extend([
        W::LocalGet(ty),
        W::LocalGet(pos),
        W::Call(parameter),
        W::LocalGet(result),
        W::RefEq,
        W::I32Eqz,
    ]);
    reject(linker, code);
    code.extend([
        W::LocalGet(ty),
        W::LocalGet(pos),
        W::LocalGet(pos),
        W::I32Const(1),
        W::I32Add,
        W::Call(virtual_call(
            method_type::BUILTIN,
            "dropParameterTypes",
            "(II)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalSet(ty),
        W::End,
    ]);
    if fold {
        // After dropping the result slot the shared inputs start at pos.
        code.extend([
            W::LocalGet(pos),
            W::LocalGet(ct),
            W::Call(count),
            W::I32Add,
            W::LocalGet(ty),
            W::Call(count),
            W::I32GtU,
        ]);
        reject(linker, code);
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(index),
            W::LocalGet(ct),
            W::Call(count),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(ty),
            W::LocalGet(pos),
            W::LocalGet(index),
            W::I32Add,
            W::Call(parameter),
            W::LocalGet(ct),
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
    } else {
        code.extend([
            W::LocalGet(ty),
            W::LocalGet(pos),
            W::LocalGet(ct),
            W::Call(virtual_call(
                method_type::BUILTIN,
                "parameterArray",
                "()[Ljava/lang/Class;",
                linker,
            )?),
            W::Call(virtual_call(
                method_type::BUILTIN,
                "insertParameterTypes",
                "(I[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
                linker,
            )?),
        ]);
        code.push(W::LocalTee(ty));
        basic::check_slots(ty, false, linker, code);
    }
    varargs::fixed(class, code);
    code.extend([
        W::LocalGet(combiner),
        W::Call(virtual_call(
            HANDLE,
            "asFixedArity",
            "()Ljava/lang/invoke/MethodHandle;",
            linker,
        )?),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 2,
        },
        W::I32Const(BASE + if fold { FOLD } else { 0 }),
        W::LocalGet(pos),
        W::I32Add,
        W::LocalGet(value),
        W::I32Const(VALUE),
        W::I32Mul,
        W::I32Add,
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(class),
    ]);
    let mut locals = Vec::new();
    if !positional {
        locals.push(ValType::I32);
    }
    locals.extend([PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32]);
    Ok(locals)
}

pub(super) fn result<R: Read + Seek>(
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.builtin_instance(HANDLE);
    nonnull(0, linker, code);
    nonnull(1, linker, code);
    field(class, TYPE, 0, code);
    code.extend([
        W::Call(returns(linker)?),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::I32Eqz,
    ]);
    field(class, TYPE, 1, code);
    code.extend([W::Call(count(linker)?), W::I32Ne]);
    reject(linker, code);
    code.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::LocalGet(0),
        W::Call(static_call(
            owner,
            FACTORY,
            "collectArguments",
            POSITIONAL,
            linker,
        )?),
    ]);
    Ok(vec![])
}

pub(super) fn arguments<R: Read + Seek>(
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.builtin_instance(HANDLE);
    let array = linker.classes.load("[Ljava/lang/invoke/MethodHandle;")?;
    let count = count(linker)?;
    let (index, filter, arity) = (3, 4, 5);
    nonnull(0, linker, code);
    nonnull(2, linker, code);
    field(class, TYPE, 0, code);
    code.extend([
        W::Call(count),
        W::LocalSet(arity),
        W::LocalGet(2),
        cast(array),
        W::ArrayLen,
        W::LocalTee(index),
        W::LocalGet(arity),
        W::LocalGet(1),
        W::I32Sub,
        W::I32GtS,
    ]);
    reject(linker, code);
    // The outermost wrapper runs first. OpenJDK 8 applies filters in
    // reverse order. Later supported releases apply them left to right.
    let slot = if linker.classes.target_release() == 8 {
        6
    } else {
        index
    };
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(2),
        cast(array),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(index),
    ]);
    if slot != index {
        code.extend([
            W::LocalGet(2),
            cast(array),
            W::ArrayLen,
            W::I32Const(1),
            W::I32Sub,
            W::LocalGet(index),
            W::I32Sub,
            W::LocalSet(slot),
        ]);
    }
    code.push(W::LocalGet(slot));
    code.extend([
        W::ArrayGet(array),
        W::LocalTee(filter),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    field(class, TYPE, filter, code);
    code.extend([W::Call(count), W::I32Const(1), W::I32Ne]);
    field(class, TYPE, filter, code);
    code.extend([
        W::Call(returns(linker)?),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::I32Or,
    ]);
    reject(linker, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(slot),
        W::I32Add,
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::ArrayIndexOutOfBoundsException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(slot),
        W::I32Add,
        W::LocalGet(filter),
        W::Call(static_call(
            owner,
            FACTORY,
            "collectArguments",
            POSITIONAL,
            linker,
        )?),
        W::LocalSet(0),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
    ]);
    let mut locals = vec![ValType::I32, PAYLOAD, ValType::I32];
    if slot != index {
        locals.push(ValType::I32);
    }
    Ok(locals)
}

pub(super) fn dispatch<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (data, kind, pos, combiner, inputs, len, output, result) = (3, 4, 5, 6, 7, 8, 9, 10);
    let (value, tail, offset) = (14, 15, 16);
    let count = count(linker)?;
    let copy = W::ArrayCopy {
        array_type_index_dst: array,
        array_type_index_src: array,
    };
    field(class, KIND, 0, code);
    code.extend([
        W::I32Const(BASE),
        W::I32Sub,
        W::LocalTee(kind),
        W::I32Const(END - BASE),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(kind),
        W::I32Const(FOLD - 1),
        W::I32And,
        W::LocalSet(pos),
        W::LocalGet(kind),
        W::I32Const(VALUE),
        W::I32DivU,
        W::LocalSet(value),
    ]);
    field(class, TARGET, 0, code);
    code.extend([
        W::LocalTee(data),
        cast(array),
        W::I32Const(1),
        W::ArrayGet(array),
        W::LocalSet(combiner),
    ]);
    field(class, TYPE, combiner, code);
    code.extend([
        W::Call(count),
        W::LocalTee(len),
        W::ArrayNewDefault(array),
        W::LocalSet(inputs),
        W::LocalGet(len),
        W::If(BlockType::Empty),
        W::LocalGet(inputs),
        cast(array),
        W::I32Const(0),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(pos),
        W::LocalGet(len),
        copy.clone(),
        W::End,
        W::LocalGet(combiner),
        W::LocalGet(inputs),
    ]);
    field(class, TYPE, combiner, code);
    code.extend([
        W::Call(linker.handle_dispatch()),
        W::LocalSet(result),
        W::LocalGet(data),
        cast(array),
        W::I32Const(0),
        W::ArrayGet(array),
        W::LocalSet(0),
    ]);
    field(class, TYPE, 0, code);
    code.extend([
        W::LocalTee(2),
        W::Call(count),
        W::LocalTee(tail),
        W::ArrayNewDefault(array),
        W::LocalSet(output),
        W::LocalGet(pos),
        W::If(BlockType::Empty),
        W::LocalGet(output),
        cast(array),
        W::I32Const(0),
        W::LocalGet(1),
        cast(array),
        W::I32Const(0),
        W::LocalGet(pos),
        copy.clone(),
        W::End,
        W::LocalGet(value),
        W::If(BlockType::Empty),
        W::LocalGet(output),
        cast(array),
        W::LocalGet(pos),
        W::LocalGet(result),
        W::ArraySet(array),
        W::End,
        W::LocalGet(tail),
        W::LocalGet(pos),
        W::LocalGet(value),
        W::I32Add,
        W::LocalTee(offset),
        W::I32Sub,
        W::LocalTee(tail),
        W::If(BlockType::Empty),
        W::LocalGet(output),
        cast(array),
        W::LocalGet(offset),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(pos),
        W::I32Const(0),
        W::LocalGet(len),
        W::LocalGet(kind),
        W::I32Const(FOLD),
        W::I32And,
        W::Select,
        W::I32Add,
        W::LocalGet(tail),
        copy,
        W::End,
        W::LocalGet(output),
        W::LocalSet(1),
        W::Br(1),
        W::End,
    ]);
    Ok(())
}
