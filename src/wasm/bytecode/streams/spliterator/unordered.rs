//! Unordered, unsized slices share a single quota across every partition.
//! Each skip or limit has its own counter, including in a chain of slices.

use super::*;
use pipeline::{LONG_VALUE, REMAINING, return_if_exhausted};

const SHARED: &[Stage] = &[Stage::SharedSkip, Stage::SharedLimit];

pub(super) fn bind<R: Read + Seek>(
    stream: u32,
    stage: u32,
    flags: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    any_stage(stage, pipeline::SLICE_STAGES, code);
    // SUBSIZED sources can keep using disjoint position ranges.
    code.extend([
        W::LocalGet(flags),
        W::I32Const(long_split::SIZE_FLAGS),
        W::I32And,
        W::I32Const(long_split::SIZE_FLAGS),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(stream),
    ]);
    code.extend(field(stream, 0, REMAINING));
    code.extend([
        W::ArrayNewFixed {
            array_type_index: linker.classes.load("[J")?,
            array_size: 1,
        },
        W::StructSet {
            struct_type_index: stream,
            field_index: ARGUMENT,
        },
    ]);
    any_stage(stage, pipeline::SKIP_STAGES, code);
    code.extend(write(
        stream,
        0,
        KIND,
        W::I32Const(Stage::SharedSkip as i32),
    ));
    code.push(W::Else);
    code.extend(write(
        stream,
        0,
        KIND,
        W::I32Const(Stage::SharedLimit as i32),
    ));
    code.extend([W::End, W::End]);
    if linker.classes.target_release() >= 11 {
        code.push(W::Else);
        unordered_while::bind(stream, stage, linker, code)?;
    }
    code.push(W::End);
    Ok(())
}

fn counter(stream: u32, array: u32, code: &mut Vec<W<'static>>) {
    code.extend(field(stream, 0, ARGUMENT));
    code.extend([cast(array), W::I32Const(0)]);
}

fn exhausted(stream: u32, array: u32, code: &mut Vec<W<'static>>) {
    counter(stream, array, code);
    code.extend([W::ArrayGet(array), W::I64Eqz]);
}

pub(super) fn check_split<R: Read + Seek>(
    stream: u32,
    stage: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    any_stage(stage, SHARED, code);
    // Discarded primitive pipelines release the argument on exhaustion.
    code.extend(field(stream, 0, ARGUMENT));
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    exhausted(stream, linker.classes.load("[J")?, code);
    code.extend([
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::End,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode::streams) fn advance<R: Read + Seek>(
    stream: u32,
    stage: u32,
    upstream: u32,
    value: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[J")?;
    let take = linker.stream_helper(Helper::Take);
    any_stage(stage, SHARED, code);
    code.push(W::Loop(BlockType::Empty));
    any_stage(stage, &[Stage::SharedLimit], code);
    exhausted(stream, array, code);
    return_if_exhausted(code);
    code.push(W::End);

    // A filter can exhaust one partition without producing anything. Only
    // claim a permit after the upstream call, which can also run Java code.
    code.extend([W::LocalGet(upstream), W::Call(take), W::I32Eqz]);
    return_if_exhausted(code);
    exhausted(stream, array, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(stage),
        W::I32Const(Stage::SharedLimit as i32),
        W::I32Eq,
    ]);
    return_if_exhausted(code);
    code.push(W::Else);
    counter(stream, array, code);
    counter(stream, array, code);
    code.extend([
        W::ArrayGet(array),
        W::I64Const(1),
        W::I64Sub,
        W::ArraySet(array),
        W::LocalGet(stage),
        W::I32Const(Stage::SharedSkip as i32),
        W::I32Eq,
        W::BrIf(1),
        W::End,
    ]);
    forward(stream, upstream, value, code);
    code.extend([W::End, W::End]);
    Ok(())
}

pub(super) fn forward(stream: u32, upstream: u32, value: u32, code: &mut Vec<W<'static>>) {
    // Both reference and primitive pipelines use this stage. Copy the two
    // value slots without boxing or converting floating-point bits.
    code.extend([W::LocalGet(0), cast(stream)]);
    code.extend(field(stream, upstream, LONG_VALUE));
    code.extend([
        W::StructSet {
            struct_type_index: stream,
            field_index: LONG_VALUE,
        },
        W::LocalGet(upstream),
    ]);
    code.extend(pipeline::current(stream));
    code.push(W::LocalSet(value));
    pipeline::finish(stream, value, code);
}
