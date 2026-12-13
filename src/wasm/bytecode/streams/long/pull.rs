//! Pull one unboxed long through a source or intermediate stage.

use super::*;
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
    for (stage, resolve) in super::super::long_split::SOURCES {
        code.extend(case(stage));
        super::super::long_split::pull(stage, resolve, stream, TEMP, VALUE, linker, code)?;
        code.push(W::End);
    }
    code.extend(case(Stage::LongArray));
    array_element(stream, array, ARGUMENT, Primitive::Long, code);
    code.push(W::End);
    code.extend(case(Stage::DoubleArray));
    let double_array = linker.classes.load("[D")?;
    array_element(stream, double_array, ARGUMENT, Primitive::Double, code);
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

    for stage in [
        Stage::SizedGenerate,
        Stage::LongGenerate,
        Stage::IntGenerate,
        Stage::DoubleGenerate,
    ] {
        code.extend(case(stage));
        if stage == Stage::SizedGenerate {
            field_value(stream, REMAINING, code);
            code.push(W::I64Eqz);
            return_if_exhausted(code);
        }
        field_value(stream, ARGUMENT, code);
        match stage {
            Stage::IntGenerate => code.extend([
                W::Call(call(
                    "java/util/function/IntSupplier",
                    "getAsInt",
                    "()I",
                    linker,
                )?),
                W::I64ExtendI32S,
            ]),
            Stage::DoubleGenerate => code.extend([
                W::Call(call(
                    "java/util/function/DoubleSupplier",
                    "getAsDouble",
                    "()D",
                    linker,
                )?),
                W::I64ReinterpretF64,
            ]),
            _ => code.push(W::Call(call(LONG_SUPPLIER, "getAsLong", "()J", linker)?)),
        }
        code.push(W::LocalSet(VALUE));
        if stage == Stage::SizedGenerate {
            pipeline::decrement(stream, code);
        }
        finish(stream, VALUE, code);
        code.push(W::End);
    }

    for (stage, operator, predicate) in [
        (
            Stage::LongIterate,
            call(LONG_OPERATOR, "applyAsLong", "(J)J", linker)?,
            call(LONG_PREDICATE, "test", "(J)Z", linker)?,
        ),
        (
            Stage::IntIterate,
            call(
                "java/util/function/IntUnaryOperator",
                "applyAsInt",
                "(I)I",
                linker,
            )?,
            call("java/util/function/IntPredicate", "test", "(I)Z", linker)?,
        ),
        (
            Stage::DoubleIterate,
            call(
                "java/util/function/DoubleUnaryOperator",
                "applyAsDouble",
                "(D)D",
                linker,
            )?,
            call("java/util/function/DoublePredicate", "test", "(D)Z", linker)?,
        ),
    ] {
        let unpack = |code: &mut Vec<W<'static>>| match stage {
            Stage::IntIterate => code.push(W::I32WrapI64),
            Stage::DoubleIterate => code.push(W::F64ReinterpretI64),
            _ => {}
        };
        let advance = |input, code: &mut Vec<W<'static>>| {
            field_value(stream, ARGUMENT, code);
            field_value(stream, input, code);
            unpack(code);
            code.push(W::Call(operator));
            match stage {
                Stage::IntIterate => code.push(W::I64ExtendI32S),
                Stage::DoubleIterate => code.push(W::I64ReinterpretF64),
                _ => {}
            }
        };
        code.extend(case(stage));
        if linker.classes.target_release() == 8 {
            // Java 8's primitive iterator computes its successor before
            // returning the current element, even for findFirst().
            field_value(stream, REMAINING, code);
            code.extend([W::LocalSet(VALUE), W::LocalGet(0), cast(stream)]);
            advance(REMAINING, code);
            code.push(W::StructSet {
                struct_type_index: stream,
                field_index: REMAINING,
            });
            finish(stream, VALUE, code);
            code.push(W::End);
            continue;
        }
        field_value(stream, POSITION, code);
        code.push(W::If(BlockType::Result(ValType::I64)));
        advance(LONG_VALUE, code);
        code.push(W::Else);
        field_value(stream, REMAINING, code);
        code.extend([W::End, W::LocalSet(VALUE)]);
        field_value(stream, STORAGE, code);
        code.extend([
            W::LocalTee(TEMP),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(TEMP),
            W::LocalGet(VALUE),
        ]);
        unpack(code);
        code.extend([W::Call(predicate), W::I32Eqz]);
        return_if_exhausted(code);
        code.push(W::End);
        code.extend(write(stream, 0, POSITION, W::I32Const(1)));
        finish(stream, VALUE, code);
        code.push(W::End);
    }

    for (stage, array, primitive) in [
        (Stage::IntSort, linker.classes.load("[I")?, Primitive::Int),
        (Stage::LongSort, array, Primitive::Long),
        (Stage::DoubleSort, double_array, Primitive::Double),
    ] {
        code.extend(case(stage));
        pipeline::ensure_sorted(stream, linker, code);
        array_element(stream, array, STORAGE, primitive, code);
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
    let int_test = call("java/util/function/IntPredicate", "test", "(I)Z", linker)?;
    let double_test = call("java/util/function/DoublePredicate", "test", "(D)Z", linker)?;
    let test = call(LONG_PREDICATE, "test", "(J)Z", linker)?;
    for (stage, callback) in [
        (
            Stage::IntToLong,
            call(
                "java/util/function/IntToLongFunction",
                "applyAsLong",
                "(I)J",
                linker,
            )?,
        ),
        (
            Stage::IntToDouble,
            call(
                "java/util/function/IntToDoubleFunction",
                "applyAsDouble",
                "(I)D",
                linker,
            )?,
        ),
        (
            Stage::LongToInt,
            call(
                "java/util/function/LongToIntFunction",
                "applyAsInt",
                "(J)I",
                linker,
            )?,
        ),
        (
            Stage::LongToDouble,
            call(
                "java/util/function/LongToDoubleFunction",
                "applyAsDouble",
                "(J)D",
                linker,
            )?,
        ),
        (
            Stage::DoubleToInt,
            call(
                "java/util/function/DoubleToIntFunction",
                "applyAsInt",
                "(D)I",
                linker,
            )?,
        ),
        (
            Stage::DoubleToLong,
            call(
                "java/util/function/DoubleToLongFunction",
                "applyAsLong",
                "(D)J",
                linker,
            )?,
        ),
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
        (Stage::DoubleFilter, double_test),
        (Stage::DoubleTakeWhile, double_test),
        (Stage::DoubleDropWhile, double_test),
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
        (Stage::IntFilter, int_test),
        (Stage::IntTakeWhile, int_test),
        (Stage::IntDropWhile, int_test),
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
        if matches!(
            stage,
            Stage::LongDropWhile | Stage::IntDropWhile | Stage::DoubleDropWhile
        ) {
            field_value(stream, REMAINING, code);
            code.extend([W::I64Eqz, W::I32Eqz, W::If(BlockType::Empty)]);
        }
        field_value(stream, ARGUMENT, code);
        code.push(W::LocalGet(VALUE));
        match stage {
            Stage::DoubleToInt
            | Stage::DoubleToLong
            | Stage::DoubleFilter
            | Stage::DoubleTakeWhile
            | Stage::DoubleDropWhile
            | Stage::DoubleMap
            | Stage::DoublePeek => {
                code.push(W::F64ReinterpretI64);
            }
            Stage::IntToLong
            | Stage::IntToDouble
            | Stage::IntFilter
            | Stage::IntTakeWhile
            | Stage::IntDropWhile
            | Stage::IntMap
            | Stage::IntPeek => code.push(W::I32WrapI64),
            _ => {}
        }
        code.push(W::Call(callback));
        match stage {
            Stage::IntToLong | Stage::DoubleToLong | Stage::LongMap => {
                code.push(W::LocalSet(VALUE))
            }
            Stage::IntToDouble | Stage::LongToDouble | Stage::DoubleMap => {
                code.extend([W::I64ReinterpretF64, W::LocalSet(VALUE)])
            }
            Stage::LongToInt | Stage::DoubleToInt | Stage::IntMap => {
                code.extend([W::I64ExtendI32S, W::LocalSet(VALUE)])
            }
            Stage::LongFilter | Stage::DoubleFilter | Stage::IntFilter => {
                code.extend([W::I32Eqz, W::BrIf(1)]);
            }
            Stage::LongTakeWhile | Stage::IntTakeWhile | Stage::DoubleTakeWhile => {
                code.push(W::I32Eqz);
                return_if_exhausted(code);
            }
            Stage::LongDropWhile | Stage::IntDropWhile | Stage::DoubleDropWhile => {
                code.push(W::BrIf(2));
                code.extend(write(stream, 0, REMAINING, W::I64Const(0)));
                code.push(W::End);
            }
            _ => {}
        }
        finish(stream, VALUE, code);
        code.push(W::End);
    }
    // The pipeline stores int values sign-extended, so widening to long
    // needs no conversion. Both integral sources use signed conversion to f64.
    for stage in [Stage::WidenIntToDouble, Stage::WidenLongToDouble] {
        code.extend(case(stage));
        code.extend(field(stream, PARENT, LONG_VALUE));
        code.extend([W::F64ConvertI64S, W::I64ReinterpretF64, W::LocalSet(VALUE)]);
        finish(stream, VALUE, code);
        code.push(W::End);
    }
    for stage in [
        Stage::WidenIntToLong,
        Stage::LongLimit,
        Stage::LongSkip,
        Stage::IntLimit,
        Stage::IntSkip,
        Stage::DoubleLimit,
        Stage::DoubleSkip,
        Stage::LongUnordered,
        Stage::PrimitiveDistinctPass,
        Stage::DoubleSortPassthrough,
    ] {
        code.extend(case(stage));
        code.extend(field(stream, PARENT, LONG_VALUE));
        code.push(W::LocalSet(VALUE));
        finish(stream, VALUE, code);
        code.push(W::End);
    }
    for (stage, primitive) in [
        (Stage::IntDistinct, Primitive::Int),
        (Stage::LongDistinct, Primitive::Long),
        (Stage::DoubleDistinct, Primitive::Double),
    ] {
        code.extend(case(stage));
        code.extend(field(stream, PARENT, LONG_VALUE));
        code.push(W::LocalTee(VALUE));
        match primitive {
            Primitive::Int => code.push(W::I32WrapI64),
            Primitive::Double => code.push(W::F64ReinterpretI64),
            _ => {}
        }
        code.extend([
            W::Call(linker.wrapper_factory(primitive)),
            W::LocalSet(REFERENCE),
        ]);
        pipeline::distinct(stream, 0, REFERENCE, TEMP, linker, code)?;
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

fn array_element(
    stream: u32,
    array: u32,
    slot: u32,
    primitive: Primitive,
    code: &mut Vec<W<'static>>,
) {
    position_available(stream, code);
    code.extend(field(stream, 0, slot));
    code.push(cast(array));
    field_value(stream, POSITION, code);
    code.push(W::ArrayGet(array));
    match primitive {
        Primitive::Int => code.push(W::I64ExtendI32S),
        Primitive::Double => code.push(W::I64ReinterpretF64),
        _ => {}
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
