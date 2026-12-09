//! Primitive traversal, reductions, and long[] materialization.

use super::super::long_statistics;
use super::*;
use crate::wasm::bytecode::{Signature, Value};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Count,
    Sum,
    Average,
    Statistics,
    Extremum(bool),
    Find,
    ForEach,
    Match(bool, bool),
    Array,
    Reduce(bool),
    Collect,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let args = match self {
            Self::Count
            | Self::Sum
            | Self::Average
            | Self::Statistics
            | Self::Extremum(_)
            | Self::Find
            | Self::Array => 1,
            Self::ForEach | Self::Match(_, _) | Self::Reduce(false) => {
                nonnull(1, linker, &mut code);
                2
            }
            Self::Reduce(true) => {
                nonnull(2, linker, &mut code);
                3
            }
            Self::Collect => {
                for local in 1..=3 {
                    nonnull(local, linker, &mut code);
                }
                4
            }
        };
        let result = match self {
            Self::Count | Self::Sum | Self::Reduce(true) => Some(ValType::I64),
            Self::ForEach => None,
            Self::Match(_, _) => Some(ValType::I32),
            _ => Some(PAYLOAD),
        };

        code.extend(backing(0, linker));
        code.extend([W::LocalTee(0), W::Call(linker.stream_helper(Helper::Claim))]);
        let start = code.len();
        let stream = instance(Pipeline, linker);
        let take = linker.stream_helper(Helper::Take);
        let mut locals = match self {
            Self::Count | Self::Sum => {
                const TOTAL: u32 = 1;
                let count = matches!(self, Self::Count);
                if count && linker.classes.target_release() >= 9 {
                    code.extend([
                        W::LocalGet(0),
                        W::Call(linker.stream_helper(Helper::ExactSize)),
                        W::LocalTee(TOTAL),
                        W::I64Const(0),
                        W::I64GeS,
                        W::If(BlockType::Empty),
                        W::LocalGet(TOTAL),
                        W::Return,
                        W::End,
                        W::I64Const(0),
                        W::LocalSet(TOTAL),
                    ]);
                }
                each(0, take, &mut code, |code| {
                    code.push(W::LocalGet(TOTAL));
                    if count {
                        code.push(W::I64Const(1));
                    } else {
                        code.extend(field(stream, 0, LONG_VALUE));
                    }
                    code.extend([W::I64Add, W::LocalSet(TOTAL)]);
                });
                code.push(W::LocalGet(TOTAL));
                vec![ValType::I64]
            }
            Self::Average | Self::Statistics => summary(
                matches!(self, Self::Statistics),
                stream,
                take,
                linker,
                &mut code,
            ),
            Self::Find | Self::Extremum(_) | Self::Reduce(false) => {
                let direct = if matches!(self, Self::Find) {
                    super::multi::DirectTerminal::Find.emit(stream, take, linker, &mut code)?
                } else {
                    Vec::new()
                };
                let optional = instance(OptionalLong, linker);
                code.extend([
                    W::LocalGet(0),
                    W::Call(take),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::StructNewDefault(optional),
                    W::Return,
                    W::End,
                ]);
                if matches!(self, Self::Find) {
                    code.push(W::I32Const(1));
                    code.extend(field(stream, 0, LONG_VALUE));
                    code.push(W::StructNew(optional));
                    direct
                } else {
                    let total = args;
                    code.extend(field(stream, 0, LONG_VALUE));
                    code.push(W::LocalSet(total));
                    match self {
                        Self::Extremum(max) => {
                            each(0, take, &mut code, |code| {
                                code.extend(field(stream, 0, LONG_VALUE));
                                code.extend([
                                    W::LocalGet(total),
                                    if max { W::I64GtS } else { W::I64LtS },
                                    W::If(BlockType::Empty),
                                ]);
                                code.extend(field(stream, 0, LONG_VALUE));
                                code.extend([W::LocalSet(total), W::End]);
                            });
                        }
                        Self::Reduce(false) => reduce(1, total, stream, take, linker, &mut code)?,
                        _ => unreachable!("long optional terminal"),
                    }
                    code.extend([W::I32Const(1), W::LocalGet(total), W::StructNew(optional)]);
                    vec![ValType::I64]
                }
            }
            Self::ForEach | Self::Match(_, _) => {
                let direct = match self {
                    Self::Match(all, any) => super::multi::DirectTerminal::Match(all, any),
                    _ => super::multi::DirectTerminal::ForEach,
                }
                .emit(stream, take, linker, &mut code)?;
                let method = if matches!(self, Self::ForEach) {
                    call(LONG_CONSUMER, "accept", "(J)V", linker)?
                } else {
                    call(LONG_PREDICATE, "test", "(J)Z", linker)?
                };
                each(0, take, &mut code, |code| {
                    code.push(W::LocalGet(1));
                    code.extend(field(stream, 0, LONG_VALUE));
                    code.push(W::Call(method));
                    if let Self::Match(all, any) = self {
                        if all {
                            code.push(W::I32Eqz);
                        }
                        code.extend([
                            W::If(BlockType::Empty),
                            W::I32Const(i32::from(any)),
                            W::Return,
                            W::End,
                        ]);
                    }
                });
                if let Self::Match(_, any) = self {
                    code.push(W::I32Const(i32::from(!any)));
                }
                direct
            }
            Self::Array => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.stream_helper(Helper::CollectLong)),
                ]);
                vec![]
            }
            Self::Reduce(true) => {
                reduce(2, 1, stream, take, linker, &mut code)?;
                code.push(W::LocalGet(1));
                vec![]
            }
            Self::Collect => {
                const RESULT: u32 = 4;
                let supply = call(SUPPLIER, "get", OBJECT, linker)?;
                let accumulate = call(
                    "java/util/function/ObjLongConsumer",
                    "accept",
                    "(Ljava/lang/Object;J)V",
                    linker,
                )?;
                code.extend([W::LocalGet(1), W::Call(supply), W::LocalSet(RESULT)]);
                each(0, take, &mut code, |code| {
                    code.extend([W::LocalGet(2), W::LocalGet(RESULT)]);
                    code.extend(field(stream, 0, LONG_VALUE));
                    code.push(W::Call(accumulate));
                });
                code.push(W::LocalGet(RESULT));
                vec![PAYLOAD]
            }
        };
        super::super::terminals::finish_traversal(
            start,
            args,
            result,
            &mut locals,
            linker,
            &mut code,
        );
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn summary<R: Read + Seek>(
    statistics: bool,
    stream: u32,
    take: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const COUNT: u32 = 1;
    const SUM: u32 = 2;
    const MIN: u32 = 3;
    const MAX: u32 = 4;
    const VALUE: u32 = 5;
    if statistics {
        code.extend([
            W::I64Const(long_statistics::EMPTY_MIN),
            W::LocalSet(MIN),
            W::I64Const(long_statistics::EMPTY_MAX),
            W::LocalSet(MAX),
        ]);
    }
    each(0, take, code, |code| {
        code.extend([
            W::LocalGet(COUNT),
            W::I64Const(1),
            W::I64Add,
            W::LocalSet(COUNT),
            W::LocalGet(SUM),
        ]);
        code.extend(field(stream, 0, LONG_VALUE));
        if statistics {
            code.push(W::LocalTee(VALUE));
        }
        code.extend([W::I64Add, W::LocalSet(SUM)]);
        if statistics {
            for (local, comparison) in [(MIN, W::I64LtS), (MAX, W::I64GtS)] {
                code.extend([
                    W::LocalGet(local),
                    W::LocalGet(VALUE),
                    W::LocalGet(local),
                    W::LocalGet(VALUE),
                    comparison,
                    W::Select,
                    W::LocalSet(local),
                ]);
            }
        }
    });
    if statistics {
        code.extend((COUNT..=MAX).map(W::LocalGet));
        code.push(W::StructNew(instance(LongSummaryStatistics, linker)));
        vec![ValType::I64; 5]
    } else {
        let optional = instance(OptionalDouble, linker);
        code.extend([
            W::LocalGet(COUNT),
            W::I64Const(0),
            W::I64GtS,
            W::If(BlockType::Result(PAYLOAD)),
            W::I32Const(1),
        ]);
        long_statistics::divide([W::LocalGet(SUM)], [W::LocalGet(COUNT)], code);
        code.extend([
            W::StructNew(optional),
            W::Else,
            W::StructNewDefault(optional),
            W::End,
        ]);
        vec![ValType::I64; 2]
    }
}

pub(super) fn each(
    local: u32,
    take: u32,
    code: &mut Vec<W<'static>>,
    operation: impl FnOnce(&mut Vec<W<'static>>),
) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(local),
        W::Call(take),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    operation(code);
    code.extend([W::Br(0), W::End, W::End]);
}

fn reduce<R: Read + Seek>(
    callback: u32,
    total: u32,
    stream: u32,
    take: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let operator = call(
        "java/util/function/LongBinaryOperator",
        "applyAsLong",
        "(JJ)J",
        linker,
    )?;
    each(0, take, code, |code| {
        code.extend([W::LocalGet(callback), W::LocalGet(total)]);
        code.extend(field(stream, 0, LONG_VALUE));
        code.extend([W::Call(operator), W::LocalSet(total)]);
    });
    Ok(())
}

pub(in crate::wasm::bytecode::streams) fn collect_array<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const BUFFER: u32 = 1;
    const COUNT: u32 = 2;
    const CAPACITY: u32 = 3;
    const NEW: u32 = 4;
    let stream = instance(Pipeline, linker);
    let array = linker.classes.load(LONG_ARRAY)?;
    let take = linker.stream_helper(Helper::Take);
    let exhaustion = linker.exception(Builtin::OutOfMemoryError);
    let mut code = vec![
        W::I32Const(8),
        W::LocalTee(CAPACITY),
        W::ArrayNewDefault(array),
        W::LocalSet(BUFFER),
    ];
    each(0, take, &mut code, |code| {
        code.extend([
            W::LocalGet(COUNT),
            W::LocalGet(CAPACITY),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(CAPACITY),
            W::I32Const(1),
            W::I32Shl,
            W::LocalTee(CAPACITY),
            W::I32Const(0),
            W::I32LeS,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(exhaustion));
        code.extend([
            W::End,
            W::LocalGet(CAPACITY),
            W::ArrayNewDefault(array),
            W::LocalSet(NEW),
        ]);
        copy(array, BUFFER, NEW, COUNT, code);
        code.extend([
            W::LocalGet(NEW),
            W::LocalSet(BUFFER),
            W::End,
            W::LocalGet(BUFFER),
            cast(array),
            W::LocalGet(COUNT),
        ]);
        code.extend(field(stream, 0, LONG_VALUE));
        code.extend([
            W::ArraySet(array),
            W::LocalGet(COUNT),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(COUNT),
        ]);
    });
    code.extend([
        W::LocalGet(CAPACITY),
        W::LocalGet(COUNT),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(COUNT),
        W::ArrayNewDefault(array),
        W::LocalSet(NEW),
    ]);
    copy(array, BUFFER, NEW, COUNT, &mut code);
    code.extend([
        W::LocalGet(NEW),
        W::Return,
        W::End,
        W::LocalGet(BUFFER),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(stream)],
            result: Some(Value::Ref(array)),
        },
        Body::new([PAYLOAD, ValType::I32, ValType::I32, PAYLOAD], code),
    ))
}

fn copy(array: u32, source: u32, dest: u32, count: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(dest),
        cast(array),
        W::I32Const(0),
        W::LocalGet(source),
        cast(array),
        W::I32Const(0),
        W::LocalGet(count),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
    ]);
}
