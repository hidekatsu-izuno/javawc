//! Unordered while operations share cancellation, but track progress and
//! predicate evaluation separately in each spliterator.
use super::*;
use pipeline::{LONG_VALUE, REMAINING, STORAGE, return_if_exhausted};

const CANCEL: i32 = 0;
const OP: i32 = 1;
const CHECK_MASK: i32 = 63;

pub(super) fn bind<R: Read + Seek>(
    stream: u32,
    stage: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    // Called only for the non-slice branch of an unordered buffered stage.
    // STORAGE carries [cancelled, original predicate type] to every split.
    code.extend([
        W::LocalGet(0),
        cast(stream),
        W::I32Const(0),
        W::LocalGet(stage),
        W::ArrayNewFixed {
            array_type_index: linker.classes.load("[I")?,
            array_size: 2,
        },
        W::StructSet {
            struct_type_index: stream,
            field_index: STORAGE,
        },
    ]);
    any_stage(
        stage,
        &[
            Stage::TakeWhile,
            Stage::IntTakeWhile,
            Stage::LongTakeWhile,
            Stage::DoubleTakeWhile,
        ],
        code,
    );
    code.extend(write(
        stream,
        0,
        KIND,
        W::I32Const(Stage::SharedTakeWhile as i32),
    ));
    code.push(W::Else);
    code.extend(write(
        stream,
        0,
        KIND,
        W::I32Const(Stage::SharedDropWhile as i32),
    ));
    code.extend(write(stream, 0, REMAINING, W::I64Const(0)));
    code.push(W::End);
    Ok(())
}

fn slot(stream: u32, array: u32, index: i32, code: &mut Vec<W<'static>>) {
    code.extend(field(stream, 0, STORAGE));
    code.extend([cast(array), W::I32Const(index)]);
}

fn cancel(stream: u32, array: u32, code: &mut Vec<W<'static>>) {
    slot(stream, array, CANCEL, code);
    code.extend([W::I32Const(1), W::ArraySet(array)]);
}

pub(super) fn check_split<R: Read + Seek>(
    stream: u32,
    stage: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    any_stage(stage, &[Stage::SharedTakeWhile], code);
    let array = linker.classes.load("[I")?;
    slot(stream, array, CANCEL, code);
    code.extend([
        W::ArrayGet(array),
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::End,
    ]);
    Ok(())
}

fn cancelled(stream: u32, array: u32, code: &mut Vec<W<'static>>) {
    code.extend(field(stream, 0, POSITION));
    code.extend([W::I32Eqz, W::If(BlockType::Result(ValType::I32))]);
    slot(stream, array, CANCEL, code);
    code.extend([W::ArrayGet(array), W::Else, W::I32Const(0), W::End]);
}

fn step(stream: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(stream)]);
    code.extend(field(stream, 0, POSITION));
    code.extend([
        W::I32Const(1),
        W::I32Add,
        W::I32Const(CHECK_MASK),
        W::I32And,
        W::StructSet {
            struct_type_index: stream,
            field_index: POSITION,
        },
    ]);
}

fn test<R: Read + Seek>(
    stream: u32,
    array: u32,
    upstream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Block(BlockType::Result(ValType::I32)));
    for (taking, dropping, owner, sig) in [
        (
            Stage::TakeWhile,
            Stage::DropWhile,
            PREDICATE,
            "(Ljava/lang/Object;)Z",
        ),
        (
            Stage::IntTakeWhile,
            Stage::IntDropWhile,
            "java/util/function/IntPredicate",
            "(I)Z",
        ),
        (
            Stage::LongTakeWhile,
            Stage::LongDropWhile,
            "java/util/function/LongPredicate",
            "(J)Z",
        ),
        (
            Stage::DoubleTakeWhile,
            Stage::DoubleDropWhile,
            "java/util/function/DoublePredicate",
            "(D)Z",
        ),
    ] {
        for op in [taking, dropping] {
            slot(stream, array, OP, code);
            code.extend([W::ArrayGet(array), W::I32Const(op as i32), W::I32Eq]);
        }
        code.extend([W::I32Or, W::If(BlockType::Empty)]);
        code.extend(field(stream, 0, ARGUMENT));
        if taking == Stage::TakeWhile {
            code.push(W::LocalGet(upstream));
            code.extend(pipeline::current(stream));
        } else {
            code.extend(field(stream, upstream, LONG_VALUE));
            match taking {
                Stage::IntTakeWhile => code.push(W::I32WrapI64),
                Stage::DoubleTakeWhile => code.push(W::F64ReinterpretI64),
                _ => {}
            }
        }
        code.extend([W::Call(call(owner, "test", sig, linker)?), W::Br(1), W::End]);
    }
    code.extend([W::Unreachable, W::End]);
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
    let array = linker.classes.load("[I")?;
    let take = linker.stream_helper(Helper::Take);
    let next = |code: &mut Vec<W<'static>>| {
        code.extend([W::LocalGet(upstream), W::Call(take), W::I32Eqz]);
        return_if_exhausted(code);
    };
    any_stage(stage, &[Stage::SharedTakeWhile], code);
    cancelled(stream, array, code);
    return_if_exhausted(code);
    next(code);
    step(stream, code);
    test(stream, array, upstream, linker, code)?;
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    cancel(stream, array, code);
    code.extend([W::I32Const(0), W::Return, W::End]);
    unordered::forward(stream, upstream, value, code);
    code.push(W::End);

    any_stage(stage, &[Stage::SharedDropWhile], code);
    // Only the first advance drops values. Mark it before invoking Java,
    // since the predicate can throw. Reuse the stage local as a dropped flag.
    code.extend(field(stream, 0, REMAINING));
    code.extend([W::I64Eqz, W::If(BlockType::Empty)]);
    code.extend(write(stream, 0, REMAINING, W::I64Const(1)));
    code.extend([
        W::I32Const(0),
        W::LocalSet(stage),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    next(code);
    step(stream, code);
    cancelled(stream, array, code);
    code.push(W::BrIf(1));
    test(stream, array, upstream, linker, code)?;
    code.extend([
        W::I32Eqz,
        W::BrIf(1),
        W::I32Const(1),
        W::LocalSet(stage),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(stage),
        W::If(BlockType::Empty),
    ]);
    cancel(stream, array, code);
    code.extend([W::End, W::Else]);
    next(code);
    code.push(W::End);
    unordered::forward(stream, upstream, value, code);
    code.push(W::End);
    Ok(())
}
