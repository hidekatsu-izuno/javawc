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
    array_element(stream, array, ARGUMENT, code);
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

    code.extend(case(Stage::LongGenerate));
    field_value(stream, ARGUMENT, code);
    code.extend([
        W::Call(call(LONG_SUPPLIER, "getAsLong", "()J", linker)?),
        W::LocalSet(VALUE),
    ]);
    finish(stream, VALUE, code);
    code.push(W::End);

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

    code.extend(case(Stage::LongSort));
    field_value(stream, STORAGE, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(PARENT),
        W::Call(linker.stream_helper(Helper::CollectLong)),
        W::LocalTee(TEMP),
        cast(array),
        W::Call(linker.import(Import::SortLongArray)),
    ]);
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
    array_element(stream, array, STORAGE, code);
    code.push(W::End);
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
    ] {
        code.extend(case(stage));
        code.extend(field(stream, PARENT, LONG_VALUE));
        code.push(W::LocalSet(VALUE));
        if stage == Stage::LongDropWhile {
            field_value(stream, REMAINING, code);
            code.extend([W::I64Eqz, W::I32Eqz, W::If(BlockType::Empty)]);
        }
        field_value(stream, ARGUMENT, code);
        code.extend([W::LocalGet(VALUE), W::Call(callback)]);
        match stage {
            Stage::LongMap => code.push(W::LocalSet(VALUE)),
            Stage::LongFilter => code.extend([W::I32Eqz, W::BrIf(1)]),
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
    for stage in [Stage::LongLimit, Stage::LongSkip, Stage::LongUnordered] {
        code.extend(case(stage));
        code.extend(field(stream, PARENT, LONG_VALUE));
        code.push(W::LocalSet(VALUE));
        finish(stream, VALUE, code);
        code.push(W::End);
    }
    code.extend(case(Stage::LongDistinct));
    code.extend(field(stream, PARENT, LONG_VALUE));
    code.extend([
        W::LocalTee(VALUE),
        W::Call(linker.wrapper_factory(Primitive::Long)),
        W::LocalSet(REFERENCE),
    ]);
    pipeline::distinct(stream, REFERENCE, TEMP, linker, code)?;
    code.extend([W::I32Eqz, W::BrIf(1)]);
    finish(stream, VALUE, code);
    code.push(W::End);

    code.extend(case(Stage::ObjectToLong));
    field_value(stream, ARGUMENT, code);
    code.push(W::LocalGet(PARENT));
    code.extend(pipeline::current(stream));
    code.extend([
        W::Call(call(
            "java/util/function/ToLongFunction",
            "applyAsLong",
            "(Ljava/lang/Object;)J",
            linker,
        )?),
        W::LocalSet(VALUE),
    ]);
    finish(stream, VALUE, code);
    code.push(W::End);
    for (stage, converter) in [
        (Stage::BoxLong, linker.wrapper_factory(Primitive::Long)),
        (
            Stage::LongToObject,
            call(LONG_FUN, "apply", "(J)Ljava/lang/Object;", linker)?,
        ),
    ] {
        code.extend(case(stage));
        if stage == Stage::LongToObject {
            field_value(stream, ARGUMENT, code);
        }
        code.extend(field(stream, PARENT, LONG_VALUE));
        code.extend([W::Call(converter), W::LocalSet(REFERENCE)]);
        pipeline::finish(stream, REFERENCE, code);
        code.push(W::End);
    }
    Ok(())
}

fn array_element(stream: u32, array: u32, slot: u32, code: &mut Vec<W<'static>>) {
    position_available(stream, code);
    code.extend(field(stream, 0, slot));
    code.push(cast(array));
    field_value(stream, POSITION, code);
    code.extend([W::ArrayGet(array), W::LocalSet(VALUE)]);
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
