//! Characteristics, estimates, and midpoint splitting for long pipelines.

use super::*;
use pipeline::{FENCE, LONG_FENCE, PARENT, POSITION, REMAINING, any_stage, source_with_longs};

pub(super) fn split<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const STREAM: u32 = 1;
    const HALF: u32 = 2;
    const STAGE: u32 = 3;
    const MID: u32 = 4;
    const PREFIX: u32 = 5;
    const ARRAY_MID: u32 = 6;
    let view = instance(LongSplit, linker);
    let stream = instance(Pipeline, linker);
    code.extend(field(view, 0, 0));
    code.push(W::LocalSet(STREAM));
    code.extend(field(stream, STREAM, KIND));
    code.extend([
        W::LocalTee(STAGE),
        W::I32Const(Stage::LongArray as i32),
        W::I32Eq,
        W::LocalGet(STAGE),
        W::I32Const(Stage::LongRange as i32),
        W::I32Eq,
        W::I32Or,
        W::LocalGet(STAGE),
        W::I32Const(Stage::SizedGenerate as i32),
        W::I32Eq,
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(STREAM),
        W::Call(linker.stream_helper(Helper::ExactSize)),
        W::LocalTee(HALF),
        W::I64Const(1),
        W::I64LeS,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    // Wide ranges hand off an eighth, keeping smaller prefixes shallow.
    code.extend([
        W::LocalGet(HALF),
        W::LocalGet(STAGE),
        W::I32Const(Stage::LongRange as i32),
        W::I32Eq,
        W::LocalGet(HALF),
        W::I64Const(1 << 24),
        W::I64GeS,
        W::I32And,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(3),
        W::Else,
        W::I64Const(1),
        W::End,
        W::I64ShrU,
        W::LocalSet(HALF),
    ]);
    // Split only the remaining length. Both halves draw from the same supplier.
    any_stage(STAGE, &[Stage::SizedGenerate], code);
    code.extend(field(stream, STREAM, ARGUMENT));
    code.push(W::LocalSet(PREFIX));
    code.extend(field(stream, STREAM, REMAINING));
    code.extend([W::LocalGet(HALF), W::I64Sub, W::LocalSet(MID)]);
    code.extend(write(stream, STREAM, REMAINING, W::LocalGet(MID)));
    source_with_longs(
        Stage::SizedGenerate,
        W::LocalGet(PREFIX),
        (W::I32Const(0), W::I32Const(0)),
        (W::LocalGet(HALF), W::I64Const(0)),
        linker,
        code,
    );
    code.extend([W::StructNew(view), W::Return, W::End]);

    any_stage(STAGE, &[Stage::LongArray], code);
    code.extend(field(stream, STREAM, ARGUMENT));
    code.push(W::LocalSet(PREFIX));
    code.extend(field(stream, STREAM, POSITION));
    code.extend([
        W::LocalTee(STAGE),
        W::LocalGet(HALF),
        W::I32WrapI64,
        W::I32Add,
        W::LocalSet(ARRAY_MID),
    ]);
    code.extend(field(stream, STREAM, LONG_FENCE));
    code.push(W::LocalSet(MID));
    pipeline::long_array(
        W::LocalGet(PREFIX),
        (W::LocalGet(STAGE), W::LocalGet(ARRAY_MID)),
        W::LocalGet(MID),
        linker,
        code,
    );
    code.push(W::LocalSet(PREFIX));
    code.extend(write(stream, STREAM, POSITION, W::LocalGet(ARRAY_MID)));
    code.extend([W::LocalGet(PREFIX), W::StructNew(view), W::Return, W::End]);

    code.extend(field(stream, STREAM, REMAINING));
    code.extend([
        W::LocalTee(MID),
        W::LocalGet(HALF),
        W::I64Add,
        W::LocalSet(HALF),
    ]);
    source_with_longs(
        Stage::LongRange,
        W::RefNull(NULL_REF),
        (W::I32Const(0), W::I32Const(0)),
        (W::LocalGet(MID), W::LocalGet(HALF)),
        linker,
        code,
    );
    code.push(W::LocalSet(PREFIX));
    code.extend(write(stream, STREAM, REMAINING, W::LocalGet(HALF)));
    code.extend([W::LocalGet(PREFIX), W::StructNew(view)]);
    Ok(vec![
        PAYLOAD,
        ValType::I64,
        ValType::I32,
        ValType::I64,
        PAYLOAD,
        ValType::I32,
    ])
}

pub(in crate::wasm::bytecode::streams) fn flags<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    const STAGE: u32 = 1;
    const FLAGS: u32 = 2;
    let mut code = field(stream, 0, KIND).to_vec();
    code.push(W::LocalSet(STAGE));
    for (stages, flags) in [
        (
            &[Stage::IntArray, Stage::DoubleArray][..],
            ORDERED | IMMUTABLE | SIZE_FLAGS,
        ),
        (&[Stage::Generate, Stage::LongGenerate][..], IMMUTABLE),
        (
            &[Stage::SizedGenerate][..],
            IMMUTABLE | NONNULL | SIZE_FLAGS,
        ),
        (&[Stage::LongIterate][..], IMMUTABLE | NONNULL | ORDERED),
    ] {
        any_stage(STAGE, stages, &mut code);
        code.extend([W::I32Const(flags), W::Return, W::End]);
    }
    any_stage(STAGE, &[Stage::ReferenceSpliterator], &mut code);
    code.extend(field(stream, 0, FENCE));
    code.extend([W::Return, W::End]);
    any_stage(STAGE, &[Stage::Array, Stage::LongArray], &mut code);
    code.extend(field(stream, 0, LONG_FENCE));
    code.extend([W::I32WrapI64, W::Return, W::End]);
    any_stage(STAGE, &[Stage::LongOne], &mut code);
    code.extend(field(stream, 0, FENCE));
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(SIZE_FLAGS),
        W::Else,
        W::I32Const(ORDERED | IMMUTABLE | SIZE_FLAGS),
        W::End,
        W::Return,
        W::End,
    ]);
    any_stage(STAGE, &[Stage::LongRange], &mut code);
    code.extend([
        W::LocalGet(0),
        W::Call(linker.stream_helper(Helper::ExactSize)),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(ORDERED | IMMUTABLE | NONNULL),
        W::Else,
        W::I32Const(ORDERED | IMMUTABLE | NONNULL | SIZE_FLAGS | SORTED | DISTINCT),
        W::End,
        W::Return,
        W::End,
    ]);
    any_stage(STAGE, &[Stage::LongSpliterator], &mut code);
    code.extend(field(stream, 0, ARGUMENT));
    code.extend([
        W::Call(linker.stream_helper(Helper::ResolveLongSplit)),
        W::Drop,
    ]);
    code.extend(field(stream, 0, FENCE));
    code.extend([W::Return, W::End]);
    code.extend(field(stream, 0, PARENT));
    code.extend([
        W::LocalTee(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::LocalGet(0),
        W::Call(linker.stream_helper(Helper::LongSplitFlags)),
        W::I32Const(DISTINCT | SORTED | ORDERED | SIZE_FLAGS),
        W::I32And,
        W::LocalSet(FLAGS),
    ]);
    // Java 8 implements boxed() with mapToObj, which drops both properties.
    if linker.classes.target_release() == 8 {
        any_stage(
            STAGE,
            &[Stage::BoxInt, Stage::BoxLong, Stage::BoxDouble],
            &mut code,
        );
        code.extend([
            W::LocalGet(FLAGS),
            W::I32Const(!(SORTED | DISTINCT)),
            W::I32And,
            W::Return,
            W::End,
        ]);
    }
    for (stages, mask) in [
        (
            &[
                Stage::Map,
                Stage::LongMap,
                Stage::IntMap,
                Stage::IntToObject,
                Stage::ObjectToInt,
                Stage::DoubleMap,
                Stage::DoubleToObject,
                Stage::ObjectToDouble,
                Stage::LongToObject,
                Stage::ObjectToLong,
            ][..],
            DISTINCT | SORTED,
        ),
        (
            &[Stage::FlatMap, Stage::LongFlatMap, Stage::LongMapMulti][..],
            DISTINCT | SORTED | SIZE_FLAGS,
        ),
        (
            &[
                Stage::Filter,
                Stage::LongFilter,
                Stage::IntFilter,
                Stage::DoubleFilter,
                Stage::TakeWhile,
                Stage::LongTakeWhile,
                Stage::DropWhile,
                Stage::LongDropWhile,
            ][..],
            SIZE_FLAGS,
        ),
        (&[Stage::LongDistinct][..], DISTINCT | SORTED | SIZE_FLAGS),
        (
            &[Stage::Unordered, Stage::LongUnordered][..],
            ORDERED | SORTED,
        ),
    ] {
        any_stage(STAGE, stages, &mut code);
        code.extend([
            W::LocalGet(FLAGS),
            W::I32Const(!mask),
            W::I32And,
            W::Return,
            W::End,
        ]);
    }
    if linker.classes.target_release() < 17 {
        any_stage(
            STAGE,
            &[Stage::Limit, Stage::Skip, Stage::LongLimit, Stage::LongSkip],
            &mut code,
        );
        code.extend([
            W::LocalGet(FLAGS),
            W::I32Const(!SIZE_FLAGS),
            W::I32And,
            W::Return,
            W::End,
        ]);
    }
    any_stage(STAGE, &[Stage::SortNatural, Stage::LongSort], &mut code);
    code.extend([
        W::LocalGet(FLAGS),
        W::I32Const(ORDERED | SORTED),
        W::I32Or,
        W::Return,
        W::End,
    ]);
    any_stage(STAGE, &[Stage::Sort], &mut code);
    code.extend([
        W::LocalGet(FLAGS),
        W::I32Const(!SORTED),
        W::I32And,
        W::I32Const(ORDERED),
        W::I32Or,
        W::Return,
        W::End,
    ]);
    any_stage(STAGE, &[Stage::Distinct], &mut code);
    code.extend([
        W::LocalGet(FLAGS),
        W::I32Const(DISTINCT),
        W::I32Or,
        W::I32Const(!SIZE_FLAGS),
        W::I32And,
        W::Return,
        W::End,
    ]);
    code.push(W::LocalGet(FLAGS));
    Ok(code)
}

pub(in crate::wasm::bytecode::streams) fn estimate<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    const SIZE: u32 = 1;
    const SOURCE: u32 = 2;
    let exact = linker.stream_helper(Helper::ExactSize);
    let estimate = call(SPLITERATOR, "estimateSize", "()J", linker)?;
    let mut code = vec![
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::Call(exact),
        W::LocalTee(SIZE),
        W::I64Const(0),
        W::I64GeS,
        W::If(BlockType::Empty),
        W::LocalGet(SIZE),
        W::Return,
        W::End,
    ];
    code.extend(field(stream, 0, KIND));
    code.extend([
        W::I32Const(Stage::ReferenceSpliterator as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    super::super::spliterator::reference_source(stream, 0, linker, &mut code);
    code.extend([W::Call(estimate), W::Return, W::End]);
    code.extend(field(stream, 0, KIND));
    code.extend([
        W::I32Const(Stage::Generate as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(field(stream, 0, LONG_FENCE));
    code.extend([W::Return, W::End]);
    code.extend(field(stream, 0, KIND));
    code.extend([
        W::I32Const(Stage::LongSpliterator as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(field(stream, 0, ARGUMENT));
    code.extend([
        W::LocalTee(SOURCE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I64Const(0),
        W::Return,
        W::End,
        W::LocalGet(SOURCE),
        W::Call(estimate),
        W::Return,
        W::End,
    ]);
    code.extend(field(stream, 0, PARENT));
    code.extend([
        W::LocalTee(0),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::I64Const(i64::MAX),
    ]);
    Ok(code)
}
