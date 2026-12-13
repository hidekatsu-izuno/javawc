//! Ordered distinct buffers split like a LinkedHashSet iterator. Unordered
//! pipelines instead share a seen set across lazy traversal of all splits.

use super::*;
use pipeline::{PARENT, REMAINING};

pub(super) const UNIT: i64 = 1024;
const MAX_BATCH: i64 = 1 << 25;

// The upper word of an array stage's REMAINING holds the next batch size,
// the lower word holds the reported iterator estimate. Zero selects ordinary
// midpoint splitting, including for the array returned by each batch.
pub(super) fn prepare<R: Read + Seek>(
    stream: u32,
    stage: u32,
    flags: u32,
    buffer: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(field(stream, 0, PARENT));
    code.extend([
        W::Call(linker.stream_helper(Helper::LongSplitFlags)),
        W::LocalTee(flags),
        W::I32Const(long_split::DISTINCT),
        W::I32And,
    ]);
    if linker.classes.target_release() == 8 {
        // Boxing primitive values in Java 8 clears the distinct flag.
        code.extend([
            W::LocalGet(stage),
            W::I32Const(Stage::Distinct as i32),
            W::I32Eq,
            W::I32And,
        ]);
    }
    code.extend([
        W::If(BlockType::Empty),
        W::I32Const(Stage::DistinctPass as i32),
        W::I32Const(Stage::PrimitiveDistinctPass as i32),
        W::LocalGet(stage),
        W::I32Const(Stage::Distinct as i32),
        W::I32Eq,
        W::Select,
        W::LocalSet(flags),
    ]);
    code.extend(write(stream, 0, KIND, W::LocalGet(flags)));
    code.extend([
        W::Return,
        W::End,
        W::LocalGet(flags),
        W::I32Const(ORDERED),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    pipeline::ensure_distinct_set(stream, 0, buffer, linker, code)?;
    code.extend([W::Return, W::End]);
    Ok(())
}

pub(super) fn batch_end(
    stream: u32,
    start: u32,
    end: u32,
    middle: u32,
    state: u32,
    batch: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend(field(stream, 0, REMAINING));
    code.extend([
        W::LocalTee(state),
        W::I64Eqz,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(state),
        W::I64Const(32),
        W::I64ShrU,
        W::LocalSet(batch),
        W::LocalGet(start),
        W::LocalGet(batch),
        W::I32WrapI64,
        W::I32Add,
        W::LocalTee(middle),
        W::LocalGet(end),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(end),
        W::LocalSet(middle),
        W::End,
        W::LocalGet(batch),
        W::I64Const(MAX_BATCH),
        W::I64LtU,
        W::If(BlockType::Empty),
        W::LocalGet(batch),
        W::I64Const(UNIT),
        W::I64Add,
        W::LocalSet(batch),
        W::End,
        W::LocalGet(0),
        cast(stream),
        W::LocalGet(batch),
        W::I64Const(32),
        W::I64Shl,
        W::LocalGet(state),
        W::I32WrapI64,
        W::LocalGet(middle),
        W::LocalGet(start),
        W::I32Sub,
        W::I32Sub,
        W::I64ExtendI32U,
        W::I64Or,
        W::StructSet {
            struct_type_index: stream,
            field_index: REMAINING,
        },
        W::End,
    ]);
}
