//! One-to-many primitive stream stages and the LongStream interface default.

use super::*;
use buffer::{ARRAY_SLOT, COUNT};
use pipeline::{ARGUMENT, KIND, PARENT, POSITION, return_if_exhausted};

pub(super) const DESCRIPTOR: &str =
    "(Ljava/util/stream/LongStream$LongMapMultiConsumer;)Ljava/util/stream/LongStream;";
pub(super) const ACCEPT: &str = "(JLjava/util/function/LongConsumer;)V";
const TEST: u32 = 0;
const STOP_WHEN: u32 = 1;
const DONE: u32 = 2;
const MATCHED_VALUE: u32 = 3;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Default,
    Apply,
    AcceptTerminal,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if matches!(self, Self::AcceptTerminal) {
            accept_terminal(linker, code)?;
            return Ok(Vec::new());
        }
        let mapper = instance(LongMultiFlatMapper, linker);
        if matches!(self, Self::Default) {
            nonnull(1, linker, code);
            code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::StructNew(mapper),
                W::Call(call(
                    LongStream.name(),
                    "flatMap",
                    "(Ljava/util/function/LongFunction;)Ljava/util/stream/LongStream;",
                    linker,
                )?),
            ]);
            return Ok(Vec::new());
        }

        const BUFFER: u32 = 2;
        const ARRAY: u32 = 3;
        const SIZE: u32 = 4;
        let buffer = instance(LongOutputBuffer, linker);
        code.extend(field(mapper, 0, 0));
        code.extend([
            W::LocalGet(1),
            W::StructNewDefault(buffer),
            W::LocalTee(BUFFER),
            W::Call(invoke(linker)?),
        ]);
        code.extend(field(buffer, BUFFER, ARRAY_SLOT));
        code.push(W::LocalSet(ARRAY));
        code.extend(field(buffer, BUFFER, COUNT));
        code.push(W::LocalSet(SIZE));
        pipeline::long_array(
            W::LocalGet(ARRAY),
            (W::I32Const(0), W::LocalGet(SIZE)),
            W::I64Const(i64::from(super::super::long_split::ORDERED_SIZED)),
            linker,
            code,
        );
        wrap(linker, code);
        Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
    }
}

pub(in crate::wasm::bytecode::streams) fn pull<R: Read + Seek>(
    stream: u32,
    parent: u32,
    buffer_local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const VALUE: u32 = 5;
    let buffer = instance(LongOutputBuffer, linker);
    let array = linker.classes.load(LONG_ARRAY)?;
    let take = linker.stream_helper(Helper::Take);
    code.extend(field(stream, 0, STORAGE));
    code.push(W::LocalSet(buffer_local));
    code.extend([
        W::Loop(BlockType::Empty),
        W::LocalGet(buffer_local),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(field(stream, 0, POSITION));
    code.extend(field(buffer, buffer_local, COUNT));
    code.extend([W::I32LtU, W::If(BlockType::Empty)]);
    code.extend(field(buffer, buffer_local, ARRAY_SLOT));
    code.push(cast(array));
    code.extend(field(stream, 0, POSITION));
    code.extend([W::ArrayGet(array), W::LocalSet(VALUE)]);
    super::pull::increment(stream, code);
    finish(stream, VALUE, code);
    code.extend([
        W::End,
        W::End,
        W::LocalGet(parent),
        W::Call(take),
        W::I32Eqz,
    ]);
    return_if_exhausted(code);
    code.extend([
        W::LocalGet(buffer_local),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(buffer),
        W::LocalSet(buffer_local),
    ]);
    code.extend(write(stream, 0, STORAGE, W::LocalGet(buffer_local)));
    code.push(W::End);
    code.extend(write(buffer, buffer_local, COUNT, W::I32Const(0)));
    code.extend(write(stream, 0, POSITION, W::I32Const(0)));
    code.extend(field(stream, 0, ARGUMENT));
    code.extend(field(stream, parent, LONG_VALUE));
    code.extend([
        W::LocalGet(buffer_local),
        W::Call(invoke(linker)?),
        W::Br(0),
        W::End,
        W::Unreachable,
    ]);
    Ok(())
}

pub(super) enum DirectTerminal {
    ForEach,
    Find,
    Match(bool, bool),
}

impl DirectTerminal {
    pub(super) fn emit<R: Read + Seek>(
        self,
        stream: u32,
        take: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if linker.classes.target_release() < 16 {
            return Ok(Vec::new());
        }
        let upstream = if matches!(self, Self::Find) { 1 } else { 2 };
        let sink = upstream + 1;
        let terminal = instance(LongMultiTerminal, linker);
        let mapper = invoke(linker)?;
        code.extend(field(stream, 0, KIND));
        code.extend([
            W::I32Const(Stage::LongMapMulti as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        code.extend(field(stream, 0, PARENT));
        code.push(W::LocalSet(upstream));
        match self {
            Self::ForEach => {}
            Self::Find | Self::Match(_, _) => {
                match self {
                    Self::Match(all, _) => {
                        code.extend([W::LocalGet(1), W::I32Const(i32::from(!all))]);
                    }
                    _ => code.extend([W::RefNull(NULL_REF), W::I32Const(0)]),
                }
                code.extend([
                    W::I32Const(0),
                    W::I64Const(0),
                    W::StructNew(terminal),
                    W::LocalSet(sink),
                ]);
            }
        }
        terminal::each(upstream, take, code, |code| {
            code.extend(field(stream, 0, ARGUMENT));
            code.extend(field(stream, upstream, LONG_VALUE));
            let consumer = if matches!(self, Self::ForEach) {
                1
            } else {
                sink
            };
            code.extend([W::LocalGet(consumer), W::Call(mapper)]);
            if !matches!(self, Self::ForEach) {
                code.extend(field(terminal, sink, DONE));
                code.push(W::BrIf(1));
            }
        });
        match self {
            Self::ForEach => {}
            Self::Find => {
                code.extend(field(terminal, sink, DONE));
                code.extend(field(terminal, sink, MATCHED_VALUE));
                code.push(W::StructNew(instance(OptionalLong, linker)));
            }
            Self::Match(_, any) => {
                code.extend(field(terminal, sink, DONE));
                if !any {
                    code.push(W::I32Eqz);
                }
            }
        }
        code.extend([W::Return, W::End]);
        Ok(vec![
            PAYLOAD;
            if matches!(self, Self::ForEach) { 1 } else { 2 }
        ])
    }
}

fn accept_terminal<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let terminal = instance(LongMultiTerminal, linker);
    code.extend(field(terminal, 0, DONE));
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    code.extend(field(terminal, 0, TEST));
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(write(terminal, 0, MATCHED_VALUE, W::LocalGet(1)));
    code.push(W::Else);
    code.extend(field(terminal, 0, TEST));
    code.extend([
        W::LocalGet(1),
        W::Call(call(LONG_PREDICATE, "test", "(J)Z", linker)?),
    ]);
    code.extend(field(terminal, 0, STOP_WHEN));
    code.extend([W::I32Ne, W::If(BlockType::Empty), W::Return, W::End, W::End]);
    code.extend(write(terminal, 0, DONE, W::I32Const(1)));
    Ok(())
}

fn invoke<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    call(LongMapMultiConsumer.name(), "accept", ACCEPT, linker)
}
