//! Bind ordered operations whose output positions depend on earlier elements.
//! A single typed buffer lets later splits share the result without re-running
//! predicates or applying a skip/limit quota independently to each partition.

use super::*;
use pipeline::{PARENT, REMAINING, STATUS};

pub(super) fn prepare<R: Read + Seek>(
    stream: u32,
    stage: u32,
    flags: u32,
    buffer: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let groups = [
        (
            [
                Stage::Distinct,
                Stage::Skip,
                Stage::Limit,
                Stage::TakeWhile,
                Stage::DropWhile,
            ],
            Helper::CollectReference,
            Stage::Array,
            references(linker)?,
        ),
        (
            [
                Stage::IntDistinct,
                Stage::IntSkip,
                Stage::IntLimit,
                Stage::IntTakeWhile,
                Stage::IntDropWhile,
            ],
            Helper::CollectInt,
            Stage::IntArray,
            linker.classes.load("[I")?,
        ),
        (
            [
                Stage::LongDistinct,
                Stage::LongSkip,
                Stage::LongLimit,
                Stage::LongTakeWhile,
                Stage::LongDropWhile,
            ],
            Helper::CollectLong,
            Stage::LongArray,
            linker.classes.load("[J")?,
        ),
        (
            [
                Stage::DoubleDistinct,
                Stage::DoubleSkip,
                Stage::DoubleLimit,
                Stage::DoubleTakeWhile,
                Stage::DoubleDropWhile,
            ],
            Helper::CollectDouble,
            Stage::DoubleArray,
            linker.classes.load("[D")?,
        ),
    ];
    let stages = groups.iter().flat_map(|g| g.0).collect::<Vec<_>>();
    any_stage(stage, &stages, code);
    any_stage(stage, pipeline::DISTINCT_STAGES, code);
    distinct::prepare(stream, stage, flags, buffer, linker, code)?;
    code.push(W::Else);
    code.extend(field(stream, 0, PARENT));
    code.extend([
        W::Call(linker.stream_helper(Helper::LongSplitFlags)),
        W::LocalTee(flags),
        W::I32Const(ORDERED),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    unordered::bind(stream, stage, flags, linker, code)?;
    code.extend([W::Return, W::End]);
    any_stage(stage, pipeline::SLICE_STAGES, code);
    // Sized and subsized inputs can partition their quota directly.
    code.extend([
        W::LocalGet(flags),
        W::I32Const(long_split::SIZE_FLAGS),
        W::I32And,
        W::I32Const(long_split::SIZE_FLAGS),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::End,
    ]);
    // Keep a potentially unbounded suffix lazy. A subsequent limit can
    // still bind a finite prefix of it.
    any_stage(
        stage,
        &[
            Stage::Skip,
            Stage::IntSkip,
            Stage::LongSkip,
            Stage::DoubleSkip,
            Stage::DropWhile,
            Stage::IntDropWhile,
            Stage::LongDropWhile,
            Stage::DoubleDropWhile,
        ],
        code,
    );
    code.extend(field(stream, 0, PARENT));
    code.extend([
        W::Call(linker.stream_helper(Helper::LongSplitEstimate)),
        W::I64Const(i64::MAX),
        W::I64Eq,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::End,
        W::End,
        W::LocalGet(0),
        W::Call(linker.stream_helper(Helper::LongSplitFlags)),
        W::I32Const(long_split::SIZE_FLAGS),
        W::I32Or,
        W::LocalSet(flags),
    ]);

    for (ops, collect, kind, array) in groups {
        any_stage(stage, &ops, code);
        code.extend([
            W::LocalGet(0),
            W::Call(linker.stream_helper(collect)),
            W::LocalSet(buffer),
        ]);
        code.extend(write(stream, 0, ARGUMENT, W::LocalGet(buffer)));
        code.extend(write(stream, 0, KIND, W::I32Const(kind as i32)));
        code.extend(write(stream, 0, STATUS, W::I32Const(0)));
        code.extend([
            W::LocalGet(0),
            cast(stream),
            W::LocalGet(buffer),
            cast(array),
            W::ArrayLen,
            W::StructSet {
                struct_type_index: stream,
                field_index: FENCE,
            },
            W::LocalGet(0),
            cast(stream),
            W::LocalGet(flags),
            W::I64ExtendI32U,
            W::StructSet {
                struct_type_index: stream,
                field_index: LONG_FENCE,
            },
        ]);
        any_stage(stage, &[ops[0]], code);
        code.extend([W::LocalGet(0), cast(stream)]);
        code.extend(field(stream, 0, FENCE));
        code.extend([
            W::I64ExtendI32U,
            W::I64Const(distinct::UNIT << 32),
            W::I64Or,
            W::StructSet {
                struct_type_index: stream,
                field_index: REMAINING,
            },
            W::Else,
        ]);
        code.extend(write(stream, 0, REMAINING, W::I64Const(0)));
        code.extend([W::End, W::Return, W::End]);
    }
    code.push(W::End);
    Ok(())
}
