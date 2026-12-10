//! Splits a source and copies the stateless stages above the returned prefix.

use super::*;
use pipeline::PARENT;

pub(in crate::wasm::bytecode::streams) fn split_pipeline<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
) -> Result<(Vec<W<'static>>, Vec<ValType>)> {
    const STAGE: u32 = 1;
    const PREFIX: u32 = 2;
    const START: u32 = 3;
    const END: u32 = 4;
    const MIDDLE: u32 = 5;
    const LONG: u32 = 6;
    let mut code = field(stream, 0, KIND).to_vec();
    code.push(W::LocalSet(STAGE));
    any_stage(STAGE, &[Stage::Array], &mut code);
    code.extend(field(stream, 0, POSITION));
    code.push(W::LocalSet(START));
    code.extend(field(stream, 0, FENCE));
    code.extend([
        W::LocalSet(END),
        W::LocalGet(START),
        W::LocalGet(END),
        W::LocalGet(START),
        W::I32Sub,
        W::I32Const(1),
        W::I32ShrU,
        W::I32Add,
        W::LocalTee(MIDDLE),
        W::LocalGet(START),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    code.extend(field(stream, 0, ARGUMENT));
    code.push(W::LocalSet(PREFIX));
    code.extend(field(stream, 0, LONG_FENCE));
    code.push(W::LocalSet(LONG));
    pipeline::source_with_longs(
        Stage::Array,
        W::LocalGet(PREFIX),
        (W::LocalGet(START), W::LocalGet(MIDDLE)),
        (W::I64Const(0), W::LocalGet(LONG)),
        linker,
        &mut code,
    );
    code.extend(write(stream, 0, POSITION, W::LocalGet(MIDDLE)));
    code.extend([W::Return, W::End]);

    any_stage(STAGE, &[Stage::ReferenceSpliterator], &mut code);
    reference_source(stream, 0, linker, &mut code);
    code.extend([
        W::Call(call(SPLITERATOR, "trySplit", SPLIT, linker)?),
        W::LocalTee(PREFIX),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(PREFIX),
        W::Call(call(SPLITERATOR, "characteristics", "()I", linker)?),
        W::LocalSet(END),
        W::LocalGet(PREFIX),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::StructNew(instance(SpliteratorCursor, linker)),
        W::LocalSet(PREFIX),
    ]);
    pipeline::source(
        Stage::ReferenceSpliterator,
        W::LocalGet(PREFIX),
        W::I32Const(0),
        W::LocalGet(END),
        linker,
        &mut code,
    );
    code.extend([W::Return, W::End]);

    any_stage(STAGE, &[Stage::Generate], &mut code);
    code.extend(field(stream, 0, LONG_FENCE));
    code.extend([
        W::LocalTee(LONG),
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(LONG),
        W::I64Const(1),
        W::I64ShrU,
        W::LocalSet(LONG),
    ]);
    code.extend(field(stream, 0, ARGUMENT));
    code.push(W::LocalSet(PREFIX));
    code.extend(write(stream, 0, LONG_FENCE, W::LocalGet(LONG)));
    pipeline::source_with_longs(
        Stage::Generate,
        W::LocalGet(PREFIX),
        (W::I32Const(0), W::I32Const(0)),
        (W::I64Const(0), W::LocalGet(LONG)),
        linker,
        &mut code,
    );
    code.extend([W::Return, W::End]);

    any_stage(
        STAGE,
        &[Stage::Filter, Stage::Map, Stage::Peek, Stage::Unordered],
        &mut code,
    );
    code.extend(field(stream, 0, PARENT));
    code.extend([
        W::Call(linker.stream_helper(Helper::SplitReference)),
        W::LocalTee(PREFIX),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    pipeline::fork_stateless(stream, PREFIX, STAGE, &mut code);
    code.extend([W::Return, W::End, W::RefNull(NULL_REF)]);
    Ok((
        code,
        vec![
            ValType::I32,
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            ValType::I32,
            ValType::I64,
        ],
    ))
}
