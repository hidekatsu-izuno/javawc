//! Pull one unboxed long through a source or intermediate stage.

use super::*;
use crate::wasm::archive_runtime::Import;
use pipeline::{ARGUMENT, FENCE, LONG_FENCE, POSITION, REMAINING, STORAGE, return_if_exhausted};

const REFERENCE: u32 = 2;
const PARENT: u32 = 3;
const TEMP: u32 = 4;
const VALUE: u32 = 5;

pub(in crate::wasm::bytecode::streams) fn advance_sources<R: Read + Seek>(
    stream: u32,
    case: &impl Fn(Stage) -> [W<'static>; 4],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load(LONG_ARRAY)?;
    code.extend(case(Stage::LongSpliterator));
    super::super::long_split::pull(stream, TEMP, VALUE, linker, code)?;
    code.push(W::End);
    code.extend(case(Stage::LongArray));
    array_element(stream, array, ARGUMENT, false, code);
    code.push(W::End);
    code.extend(case(Stage::DoubleArray));
    let double_array = linker.classes.load("[D")?;
    array_element(stream, double_array, ARGUMENT, true, code);
    code.push(W::End);

    code.extend(case(Stage::LongOne));
    field_value(stream, REMAINING, code);
    code.extend([W::LocalSet(VALUE)]);
    position_available(stream, code);
    increment(stream, code);
    finish(stream, VALUE, code);
    code.push(W::End);

    code.extend(case(Stage::LongRange));
    field_value(stream, REMAINING, code);
    code.push(W::LocalTee(VALUE));
    field_value(stream, LONG_FENCE, code);
    code.extend([
        W::I64LtS,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(stream),
        W::LocalGet(VALUE),
        W::I64Const(1),
        W::I64Add,
        W::StructSet {
            struct_type_index: stream,
            field_index: REMAINING,
        },
        W::Else,
    ]);
    code.push(W::LocalGet(VALUE));
    field_value(stream, LONG_FENCE, code);
    code.push(W::I64Ne);
    return_if_exhausted(code);
    field_value(stream, POSITION, code);
    code.push(W::I32Eqz);
    return_if_exhausted(code);
    code.extend(write(stream, 0, POSITION, W::I32Const(0)));
    code.push(W::End);
    finish(stream, VALUE, code);
    code.push(W::End);

    for stage in [Stage::SizedGenerate, Stage::LongGenerate] {
        code.extend(case(stage));
        if stage == Stage::SizedGenerate {
            field_value(stream, REMAINING, code);
            code.push(W::I64Eqz);
            return_if_exhausted(code);
        }
        field_value(stream, ARGUMENT, code);
        code.extend([
            W::Call(call(LONG_SUPPLIER, "getAsLong", "()J", linker)?),
            W::LocalSet(VALUE),
        ]);
        if stage == Stage::SizedGenerate {
            pipeline::decrement(stream, code);
        }
        finish(stream, VALUE, code);
        code.push(W::End);
    }

    code.extend(case(Stage::LongIterate));
    field_value(stream, POSITION, code);
    code.push(W::If(BlockType::Result(ValType::I64)));
    field_value(stream, ARGUMENT, code);
    field_value(stream, LONG_VALUE, code);
    code.extend([
        W::Call(call(LONG_OPERATOR, "applyAsLong", "(J)J", linker)?),
        W::Else,
    ]);
    field_value(stream, REMAINING, code);
    code.extend([W::End, W::LocalSet(VALUE)]);
    field_value(stream, STORAGE, code);
    code.extend([
        W::LocalTee(TEMP),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(TEMP),
        W::LocalGet(VALUE),
        W::Call(call(LONG_PREDICATE, "test", "(J)Z", linker)?),
        W::I32Eqz,
    ]);
    return_if_exhausted(code);
    code.push(W::End);
    code.extend(write(stream, 0, POSITION, W::I32Const(1)));
    finish(stream, VALUE, code);
    code.push(W::End);

    for (stage, array, collect) in [
        (Stage::LongSort, array, Helper::CollectLong),
        (Stage::DoubleSort, double_array, Helper::CollectDouble),
    ] {
        let floating = stage == Stage::DoubleSort;
        code.extend(case(stage));
        field_value(stream, STORAGE, code);
        code.extend([
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(PARENT),
            W::Call(linker.stream_helper(collect)),
            W::LocalTee(TEMP),
            cast(array),
        ]);
        if floating {
            code.extend([
                W::I32Const(0),
                W::LocalGet(TEMP),
                cast(array),
                W::ArrayLen,
                W::I32Const(i32::from(b'D')),
                W::Call(linker.import(Import::SortPrimitiveArray)),
            ]);
        } else {
            code.push(W::Call(linker.import(Import::SortLongArray)));
        }
        code.extend(write(stream, 0, STORAGE, W::LocalGet(TEMP)));
        code.extend([
            W::LocalGet(0),
            cast(stream),
            W::LocalGet(TEMP),
            cast(array),
            W::ArrayLen,
            W::StructSet {
                struct_type_index: stream,
                field_index: FENCE,
            },
            W::End,
        ]);
        array_element(stream, array, STORAGE, floating, code);
        code.push(W::End);
    }
    Ok(())
}

pub(in crate::wasm::bytecode::streams) fn advance_stage<R: Read + Seek>(
    stream: u32,
    case: &impl Fn(Stage) -> [W<'static>; 4],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let test = call(LONG_PREDICATE, "test", "(J)Z", linker)?;
    for (stage, callback) in [
        (
            Stage::LongMap,
            call(LONG_OPERATOR, "applyAsLong", "(J)J", linker)?,
        ),
        (Stage::LongFilter, test),
        (Stage::LongTakeWhile, test),
        (Stage::LongDropWhile, test),
        (
            Stage::LongPeek,
            call(LONG_CONSUMER, "accept", "(J)V", linker)?,
        ),
        (
            Stage::DoubleFilter,
            call("java/util/function/DoublePredicate", "test", "(D)Z", linker)?,
        ),
        (
            Stage::DoubleMap,
            call(
                "java/util/function/DoubleUnaryOperator",
                "applyAsDouble",
                "(D)D",
                linker,
            )?,
        ),
        (
            Stage::DoublePeek,
            call(
                "java/util/function/DoubleConsumer",
                "accept",
                "(D)V",
                linker,
            )?,
        ),
        (
            Stage::IntFilter,
            call("java/util/function/IntPredicate", "test", "(I)Z", linker)?,
        ),
        (
            Stage::IntMap,
            call(
                "java/util/function/IntUnaryOperator",
                "applyAsInt",
                "(I)I",
                linker,
            )?,
        ),
        (
            Stage::IntPeek,
            call("java/util/function/IntConsumer", "accept", "(I)V", linker)?,
        ),
    ] {
        code.extend(case(stage));
        code.extend(field(stream, PARENT, LONG_VALUE));
        code.push(W::LocalSet(VALUE));
        if stage == Stage::LongDropWhile {
            field_value(stream, REMAINING, code);
            code.extend([W::I64Eqz, W::I32Eqz, W::If(BlockType::Empty)]);
        }
        field_value(stream, ARGUMENT, code);
        code.push(W::LocalGet(VALUE));
        match stage {
            Stage::DoubleFilter | Stage::DoubleMap | Stage::DoublePeek => {
                code.push(W::F64ReinterpretI64);
            }
            Stage::IntFilter | Stage::IntMap | Stage::IntPeek => code.push(W::I32WrapI64),
            _ => {}
        }
        code.push(W::Call(callback));
        match stage {
            Stage::LongMap => code.push(W::LocalSet(VALUE)),
            Stage::DoubleMap => code.extend([W::I64ReinterpretF64, W::LocalSet(VALUE)]),
            Stage::IntMap => code.extend([W::I64ExtendI32S, W::LocalSet(VALUE)]),
            Stage::LongFilter | Stage::DoubleFilter | Stage::IntFilter => {
                code.extend([W::I32Eqz, W::BrIf(1)]);
            }
            Stage::LongTakeWhile => {
                code.push(W::I32Eqz);
                return_if_exhausted(code);
            }
            Stage::LongDropWhile => {
                code.push(W::BrIf(2));
                code.extend(write(stream, 0, REMAINING, W::I64Const(0)));
                code.push(W::End);
            }
            _ => {}
        }
        finish(stream, VALUE, code);
        code.push(W::End);
    }
    for stage in [
        Stage::LongLimit,
        Stage::LongSkip,
        Stage::LongUnordered,
        Stage::DoubleSortPassthrough,
    ] {
        code.extend(case(stage));
        code.extend(field(stream, PARENT, LONG_VALUE));
        code.push(W::LocalSet(VALUE));
        finish(stream, VALUE, code);
        code.push(W::End);
    }
    for (stage, primitive) in [
        (Stage::LongDistinct, Primitive::Long),
        (Stage::DoubleDistinct, Primitive::Double),
    ] {
        code.extend(case(stage));
        code.extend(field(stream, PARENT, LONG_VALUE));
        code.push(W::LocalTee(VALUE));
        if primitive == Primitive::Double {
            code.push(W::F64ReinterpretI64);
        }
        code.extend([
            W::Call(linker.wrapper_factory(primitive)),
            W::LocalSet(REFERENCE),
        ]);
        pipeline::distinct(stream, REFERENCE, TEMP, linker, code)?;
        code.extend([W::I32Eqz, W::BrIf(1)]);
        finish(stream, VALUE, code);
        code.push(W::End);
    }

    for (stage, function, method, signature) in [
        (
            Stage::ObjectToLong,
            "java/util/function/ToLongFunction",
            "applyAsLong",
            "(Ljava/lang/Object;)J",
        ),
        (
            Stage::ObjectToInt,
            "java/util/function/ToIntFunction",
            "applyAsInt",
            "(Ljava/lang/Object;)I",
        ),
        (
            Stage::ObjectToDouble,
            "java/util/function/ToDoubleFunction",
            "applyAsDouble",
            "(Ljava/lang/Object;)D",
        ),
    ] {
        code.extend(case(stage));
        field_value(stream, ARGUMENT, code);
        code.push(W::LocalGet(PARENT));
        code.extend(pipeline::current(stream));
        code.push(W::Call(call(function, method, signature, linker)?));
        match stage {
            Stage::ObjectToInt => code.push(W::I64ExtendI32S),
            Stage::ObjectToDouble => code.push(W::I64ReinterpretF64),
            _ => {}
        }
        code.push(W::LocalSet(VALUE));
        finish(stream, VALUE, code);
        code.push(W::End);
    }
    for (stage, converter, primitive) in [
        (
            Stage::BoxLong,
            linker.wrapper_factory(Primitive::Long),
            Primitive::Long,
        ),
        (
            Stage::LongToObject,
            call(LONG_FUN, "apply", "(J)Ljava/lang/Object;", linker)?,
            Primitive::Long,
        ),
        (
            Stage::BoxDouble,
            linker.wrapper_factory(Primitive::Double),
            Primitive::Double,
        ),
        (
            Stage::DoubleToObject,
            call(
                "java/util/function/DoubleFunction",
                "apply",
                "(D)Ljava/lang/Object;",
                linker,
            )?,
            Primitive::Double,
        ),
        (
            Stage::BoxInt,
            linker.wrapper_factory(Primitive::Int),
            Primitive::Int,
        ),
        (
            Stage::IntToObject,
            call(
                "java/util/function/IntFunction",
                "apply",
                "(I)Ljava/lang/Object;",
                linker,
            )?,
            Primitive::Int,
        ),
    ] {
        code.extend(case(stage));
        if matches!(
            stage,
            Stage::LongToObject | Stage::DoubleToObject | Stage::IntToObject
        ) {
            field_value(stream, ARGUMENT, code);
        }
        code.extend(field(stream, PARENT, LONG_VALUE));
        match primitive {
            Primitive::Double => code.push(W::F64ReinterpretI64),
            Primitive::Int => code.push(W::I32WrapI64),
            _ => {}
        }
        code.extend([W::Call(converter), W::LocalSet(REFERENCE)]);
        pipeline::finish(stream, REFERENCE, code);
        code.push(W::End);
    }
    Ok(())
}

fn array_element(stream: u32, array: u32, slot: u32, floating: bool, code: &mut Vec<W<'static>>) {
    position_available(stream, code);
    code.extend(field(stream, 0, slot));
    code.push(cast(array));
    field_value(stream, POSITION, code);
    code.push(W::ArrayGet(array));
    if floating {
        code.push(W::I64ReinterpretF64);
    }
    code.push(W::LocalSet(VALUE));
    increment(stream, code);
    finish(stream, VALUE, code);
}

fn position_available(stream: u32, code: &mut Vec<W<'static>>) {
    field_value(stream, POSITION, code);
    field_value(stream, FENCE, code);
    code.push(W::I32GeU);
    return_if_exhausted(code);
}

pub(super) fn increment(stream: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(stream)]);
    field_value(stream, POSITION, code);
    code.extend([
        W::I32Const(1),
        W::I32Add,
        W::StructSet {
            struct_type_index: stream,
            field_index: POSITION,
        },
    ]);
}

fn field_value(stream: u32, slot: u32, code: &mut Vec<W<'static>>) {
    code.extend(field(stream, 0, slot));
}

pub(in crate::wasm::bytecode::streams) fn finish(
    stream: u32,
    value: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend(write(stream, 0, LONG_VALUE, W::LocalGet(value)));
    code.extend([W::I32Const(1), W::Return]);
}
