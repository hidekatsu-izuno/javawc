//! IntStream sources and terminals over the shared unboxed stream storage.

use super::{
    pipeline::{ARGUMENT, FENCE, LONG_VALUE, POSITION, each, source, source_with_longs},
    *,
};

const INT: &str = "()Ljava/util/stream/IntStream;";
const INT_ARRAY: &str = "([I)Ljava/util/stream/IntStream;";
const INT_RANGE: &str = "(II)Ljava/util/stream/IntStream;";
const EACH: &str = "(Ljava/util/function/IntConsumer;)V";
const MATCH: &str = "(Ljava/util/function/IntPredicate;)Z";
const OPTIONAL: &str = "()Ljava/util/OptionalInt;";
const MAP_TO_INT: &str = "(Ljava/util/function/ToIntFunction;)Ljava/util/stream/IntStream;";
const FILTER: &str = "(Ljava/util/function/IntPredicate;)Ljava/util/stream/IntStream;";
const MAP: &str = "(Ljava/util/function/IntUnaryOperator;)Ljava/util/stream/IntStream;";
const PEEK: &str = "(Ljava/util/function/IntConsumer;)Ljava/util/stream/IntStream;";
const MAP_TO_OBJECT: &str = "(Ljava/util/function/IntFunction;)Ljava/util/stream/Stream;";
const ON_CLOSE: &str = "(Ljava/lang/Runnable;)Ljava/util/stream/BaseStream;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    One(bool),
    Array(bool),
    Range(bool),
    ForEach,
    Count,
    Sum,
    ToArray,
    Extremum(bool),
    Find,
    Match { stop: bool, matched: bool },
    Stage(Stage),
    Parallel(bool),
    IsParallel,
    Close,
    OnClose,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (IntStream, "empty", INT) => Self::One(false),
        (IntStream, "of", "(I)Ljava/util/stream/IntStream;") => Self::One(true),
        (IntStream, "of", INT_ARRAY) => Self::Array(true),
        (Arrays, "stream", INT_ARRAY) => Self::Array(false),
        (IntStream, "range" | "rangeClosed", INT_RANGE) => Self::Range(name == "rangeClosed"),
        (Stream, "mapToInt", MAP_TO_INT) => Self::Abstract,
        (Pipeline, "mapToInt", MAP_TO_INT) => Self::Stage(Stage::ObjectToInt),
        (IntStream, "filter", FILTER) => Self::Abstract,
        (IntPipeline, "filter", FILTER) => Self::Stage(Stage::IntFilter),
        (IntStream, "map", MAP) => Self::Abstract,
        (IntPipeline, "map", MAP) => Self::Stage(Stage::IntMap),
        (IntStream, "peek", PEEK) => Self::Abstract,
        (IntPipeline, "peek", PEEK) => Self::Stage(Stage::IntPeek),
        (IntStream, "boxed", STREAM) => Self::Abstract,
        (IntPipeline, "boxed", STREAM) => Self::Stage(Stage::BoxInt),
        (IntStream, "mapToObj", MAP_TO_OBJECT) => Self::Abstract,
        (IntPipeline, "mapToObj", MAP_TO_OBJECT) => Self::Stage(Stage::IntToObject),
        (IntStream, "forEach" | "forEachOrdered", EACH) => Self::Abstract,
        (IntPipeline, "forEach" | "forEachOrdered", EACH) => Self::ForEach,
        (IntStream, "count", "()J") => Self::Abstract,
        (IntPipeline, "count", "()J") => Self::Count,
        (IntStream, "sum", "()I") => Self::Abstract,
        (IntPipeline, "sum", "()I") => Self::Sum,
        (IntStream, "toArray", "()[I") => Self::Abstract,
        (IntPipeline, "toArray", "()[I") => Self::ToArray,
        (IntStream, "min" | "max" | "findFirst" | "findAny", OPTIONAL) => Self::Abstract,
        (IntPipeline, "min" | "max", OPTIONAL) => Self::Extremum(name == "max"),
        (IntPipeline, "findFirst" | "findAny", OPTIONAL) => Self::Find,
        (IntStream, "anyMatch" | "allMatch" | "noneMatch", MATCH) => Self::Abstract,
        (IntPipeline, "anyMatch" | "allMatch" | "noneMatch", MATCH) =>
            Self::Match { stop: name != "allMatch", matched: name == "anyMatch" },
        (IntStream, "limit" | "skip", "(J)Ljava/util/stream/IntStream;") => Self::Abstract,
        (IntPipeline, "limit" | "skip", "(J)Ljava/util/stream/IntStream;") =>
            Self::Stage(if name == "limit" { Stage::LongLimit } else { Stage::LongSkip }),
        (IntStream, "sorted" | "distinct", INT) => Self::Abstract,
        (IntPipeline, "sorted" | "distinct", INT) =>
            Self::Stage(if name == "sorted" { Stage::LongSort } else { Stage::LongDistinct }),
        (IntStream, "parallel" | "sequential", INT) => Self::Abstract,
        (IntPipeline, "parallel" | "sequential", INT | BASE) => Self::Parallel(name == "parallel"),
        (IntPipeline, "isParallel", "()Z") => Self::IsParallel,
        (IntPipeline, "onClose", ON_CLOSE) => Self::OnClose,
        (IntPipeline, "close", "()V") => Self::Close,
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Abstract => ABSTRACT,
            Self::Array(true) => STATIC | VARARGS,
            Self::Array(false) | Self::One(_) | Self::Range(_) => STATIC,
            _ => 0,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                vec![]
            }
            Self::One(present) => {
                if present {
                    code.extend([W::LocalGet(0), W::I64ExtendI32S, W::LocalSet(1)]);
                }
                source_with_longs(
                    Stage::LongOne,
                    W::RefNull(NULL_REF),
                    (W::I32Const(0), W::I32Const(i32::from(present))),
                    (
                        if present {
                            W::LocalGet(1)
                        } else {
                            W::I64Const(0)
                        },
                        W::I64Const(0),
                    ),
                    linker,
                    &mut code,
                );
                wrap(linker, &mut code);
                if present { vec![ValType::I64] } else { vec![] }
            }
            Self::Array(_) => {
                nonnull(0, linker, &mut code);
                let array = linker.classes.load("[I")?;
                code.extend([W::LocalGet(0), cast(array), W::ArrayLen, W::LocalSet(1)]);
                source(
                    Stage::IntArray,
                    W::LocalGet(0),
                    W::I32Const(0),
                    W::LocalGet(1),
                    linker,
                    &mut code,
                );
                wrap(linker, &mut code);
                vec![ValType::I32]
            }
            Self::Range(closed) => {
                // Empty ranges use the empty source's characteristics and
                // never become ordered simply because they came from range().
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    if closed { W::I32GtS } else { W::I32GeS },
                    W::If(BlockType::Empty),
                ]);
                source_with_longs(
                    Stage::LongOne,
                    W::RefNull(NULL_REF),
                    (W::I32Const(0), W::I32Const(0)),
                    (W::I64Const(0), W::I64Const(0)),
                    linker,
                    &mut code,
                );
                wrap(linker, &mut code);
                code.extend([W::Return, W::End]);
                code.extend([
                    W::LocalGet(0),
                    W::I64ExtendI32S,
                    W::LocalSet(2),
                    W::LocalGet(1),
                    W::I64ExtendI32S,
                    W::LocalSet(3),
                ]);
                source_with_longs(
                    Stage::LongRange,
                    W::RefNull(NULL_REF),
                    (W::I32Const(i32::from(closed)), W::I32Const(0)),
                    (W::LocalGet(2), W::LocalGet(3)),
                    linker,
                    &mut code,
                );
                wrap(linker, &mut code);
                vec![ValType::I64; 2]
            }
            Self::Stage(stage) => {
                if stage == Stage::LongSkip {
                    code.extend([
                        W::LocalGet(1),
                        W::I64Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::Return,
                        W::End,
                    ]);
                }
                if stage != Stage::ObjectToInt {
                    backing(0, linker, &mut code);
                    code.push(W::LocalSet(0));
                }
                let locals = pipeline::append(stage, linker, &mut code);
                if !matches!(stage, Stage::BoxInt | Stage::IntToObject) {
                    wrap(linker, &mut code);
                }
                locals
            }
            Self::Parallel(parallel) => {
                backing(0, linker, &mut code);
                let name = if parallel { "parallel" } else { "sequential" };
                code.extend([
                    W::Call(call(Base.name(), name, BASE, linker)?),
                    W::Drop,
                    W::LocalGet(0),
                ]);
                vec![]
            }
            Self::OnClose => {
                backing(0, linker, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(call(Base.name(), "onClose", ON_CLOSE, linker)?),
                    W::Drop,
                    W::LocalGet(0),
                ]);
                vec![]
            }
            Self::IsParallel => {
                backing(0, linker, &mut code);
                code.push(W::Call(call(Base.name(), "isParallel", "()Z", linker)?));
                vec![]
            }
            Self::Close => {
                backing(0, linker, &mut code);
                code.push(W::Call(linker.stream_helper(Helper::Close)));
                vec![]
            }
            Self::ForEach
            | Self::Count
            | Self::Sum
            | Self::ToArray
            | Self::Extremum(_)
            | Self::Find
            | Self::Match { .. } => self.terminal(linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }

    fn terminal<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let callback = matches!(self, Self::ForEach | Self::Match { .. });
        if callback {
            nonnull(1, linker, code);
        }
        backing(0, linker, code);
        code.extend([W::LocalTee(0), W::Call(linker.stream_helper(Helper::Claim))]);
        let start = code.len();
        let (result, mut locals) = match self {
            Self::ToArray => (Some(PAYLOAD), to_array(linker, code)?),
            Self::Find | Self::Extremum(_) => (Some(PAYLOAD), self.optional(linker, code)),
            _ => self.reduce(linker, code)?,
        };
        terminals::finish_traversal(
            start,
            if callback { 2 } else { 1 },
            result,
            &mut locals,
            linker,
            code,
        );
        Ok(locals)
    }

    fn optional<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        let stream = instance(Pipeline, linker);
        let optional = instance(OptionalInt, linker);
        let take = linker.stream_helper(Helper::Take);
        code.extend([
            W::LocalGet(0),
            W::Call(take),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::StructNewDefault(optional),
            W::Return,
            W::End,
        ]);
        let mut locals = Vec::new();
        if let Self::Extremum(maximum) = self {
            const BEST: u32 = 1;
            const CANDIDATE: u32 = 2;
            code.extend(field(stream, 0, LONG_VALUE));
            code.extend([W::I32WrapI64, W::LocalSet(BEST)]);
            each(0, take, code, |code| {
                code.extend(field(stream, 0, LONG_VALUE));
                code.extend([
                    W::I32WrapI64,
                    W::LocalTee(CANDIDATE),
                    W::LocalGet(BEST),
                    if maximum { W::I32GtS } else { W::I32LtS },
                    W::If(BlockType::Empty),
                    W::LocalGet(CANDIDATE),
                    W::LocalSet(BEST),
                    W::End,
                ]);
            });
            code.extend([W::I32Const(1), W::LocalGet(BEST)]);
            locals.extend([ValType::I32; 2]);
        } else {
            code.push(W::I32Const(1));
            code.extend(field(stream, 0, LONG_VALUE));
            code.push(W::I32WrapI64);
        }
        code.push(W::StructNew(optional));
        locals
    }

    fn reduce<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<(Option<ValType>, Vec<ValType>)> {
        let take = linker.stream_helper(Helper::Take);
        let stream = instance(Pipeline, linker);
        let operation = match self {
            Self::ForEach => Some(call(
                "java/util/function/IntConsumer",
                "accept",
                "(I)V",
                linker,
            )?),
            Self::Match { .. } => Some(call(
                "java/util/function/IntPredicate",
                "test",
                "(I)Z",
                linker,
            )?),
            _ => None,
        };
        if matches!(self, Self::Count) && linker.classes.target_release() >= 9 {
            code.extend([
                W::LocalGet(0),
                W::Call(linker.stream_helper(Helper::ExactSize)),
                W::LocalTee(1),
                W::I64Const(0),
                W::I64GeS,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Return,
                W::End,
                W::I64Const(0),
                W::LocalSet(1),
            ]);
        }
        each(0, take, code, |code| match self {
            Self::Count => code.extend([W::LocalGet(1), W::I64Const(1), W::I64Add, W::LocalSet(1)]),
            Self::Sum => {
                code.push(W::LocalGet(1));
                code.extend(field(stream, 0, LONG_VALUE));
                code.extend([W::I32WrapI64, W::I32Add, W::LocalSet(1)]);
            }
            Self::ForEach | Self::Match { .. } => {
                code.push(W::LocalGet(1));
                code.extend(field(stream, 0, LONG_VALUE));
                code.extend([W::I32WrapI64, W::Call(operation.unwrap())]);
                if let Self::Match { stop, matched } = self {
                    if !stop {
                        code.push(W::I32Eqz);
                    }
                    code.extend([
                        W::If(BlockType::Empty),
                        W::I32Const(i32::from(matched)),
                        W::Return,
                        W::End,
                    ]);
                }
            }
            _ => unreachable!("integer terminal"),
        });
        let value = match self {
            Self::Count => ValType::I64,
            Self::Sum => ValType::I32,
            Self::Match { matched, .. } => {
                code.push(W::I32Const(i32::from(!matched)));
                return Ok((Some(ValType::I32), vec![]));
            }
            _ => return Ok((None, vec![])),
        };
        code.push(W::LocalGet(1));
        Ok((Some(value), vec![value]))
    }
}

pub(in crate::wasm::bytecode) fn string_stream<R: Read + Seek>(
    points: bool,
    string: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> [ValType; 2] {
    code.extend(super::super::standard::text(0, string, chars));
    code.extend([W::LocalTee(1), cast(chars), W::ArrayLen, W::LocalSet(2)]);
    source(
        if points {
            Stage::StringCodePoints
        } else {
            Stage::StringChars
        },
        W::LocalGet(1),
        W::I32Const(0),
        W::LocalGet(2),
        linker,
        code,
    );
    wrap(linker, code);
    [PAYLOAD, ValType::I32]
}

pub(super) fn advance_sources<R: Read + Seek>(
    stream: u32,
    case: &impl Fn(Stage) -> [W<'static>; 4],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const VALUE: u32 = 5;
    const LOW: u32 = 6;
    let ints = linker.classes.load("[I")?;
    let chars = linker.classes.load("[C")?;
    for (stage, array) in [
        (Stage::IntArray, ints),
        (Stage::StringChars, chars),
        (Stage::StringCodePoints, chars),
    ] {
        code.extend(case(stage));
        code.extend(field(stream, 0, POSITION));
        code.extend(field(stream, 0, FENCE));
        code.push(W::I32GeU);
        pipeline::return_if_exhausted(code);
        read_unit(stream, array, stage != Stage::IntArray, code);
        code.extend([W::I64ExtendI32S, W::LocalSet(VALUE)]);
        step(stream, code);
        if stage == Stage::StringCodePoints {
            code.extend([
                W::LocalGet(VALUE),
                W::I64Const(0xd800),
                W::I64Sub,
                W::I64Const(0x400),
                W::I64LtU,
            ]);
            code.extend(field(stream, 0, POSITION));
            code.extend(field(stream, 0, FENCE));
            code.extend([W::I32LtU, W::I32And, W::If(BlockType::Empty)]);
            read_unit(stream, chars, true, code);
            code.extend([
                W::I32Const(0xdc00),
                W::I32Sub,
                W::LocalTee(LOW),
                W::I32Const(0x400),
                W::I32LtU,
                W::If(BlockType::Empty),
                W::LocalGet(VALUE),
                W::I64Const(0xd800),
                W::I64Sub,
                W::I64Const(10),
                W::I64Shl,
                W::LocalGet(LOW),
                W::I64ExtendI32U,
                W::I64Add,
                W::I64Const(0x10000),
                W::I64Add,
                W::LocalSet(VALUE),
            ]);
            step(stream, code);
            code.extend([W::End, W::End]);
        }
        super::long::finish(stream, VALUE, code);
        code.push(W::End);
    }
    Ok(())
}

fn read_unit(stream: u32, array: u32, utf16: bool, code: &mut Vec<W<'static>>) {
    code.extend(field(stream, 0, ARGUMENT));
    code.push(cast(array));
    code.extend(field(stream, 0, POSITION));
    code.push(if utf16 {
        W::ArrayGetU(array)
    } else {
        W::ArrayGet(array)
    });
}

fn step(stream: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(stream)]);
    code.extend(field(stream, 0, POSITION));
    code.extend([
        W::I32Const(1),
        W::I32Add,
        W::StructSet {
            struct_type_index: stream,
            field_index: POSITION,
        },
    ]);
}

fn to_array<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let long = linker.classes.load("[J")?;
    let int = linker.classes.load("[I")?;
    let (values, output, length, offset) = (1, 2, 3, 4);
    code.extend([
        W::LocalGet(0),
        W::Call(linker.stream_helper(Helper::CollectLong)),
        W::LocalTee(values),
        cast(long),
        W::ArrayLen,
        W::LocalTee(length),
        W::ArrayNewDefault(int),
        W::LocalSet(output),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(offset),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(output),
        cast(int),
        W::LocalGet(offset),
        W::LocalGet(values),
        cast(long),
        W::LocalGet(offset),
        W::ArrayGet(long),
        W::I32WrapI64,
        W::ArraySet(int),
        W::LocalGet(offset),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(offset),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(output),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}

fn backing<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend(field(instance(IntPipeline, linker), local, 0));
}

pub(super) fn wrap<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::StructNew(instance(IntPipeline, linker)));
}
