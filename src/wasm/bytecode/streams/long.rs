//! LongStream methods over the shared single-use pipeline and primitive values.

mod buffer;
mod multi;
mod pull;
mod terminal;

pub(super) use multi::pull as pull_multi;
pub(super) use pull::{advance_sources, advance_stage, finish};
pub(super) use terminal::collect_array;

use super::pipeline::{LONG_VALUE, STORAGE, source_with_longs};
use super::*;
use multi::{ACCEPT as MULTI_CALLBACK, DESCRIPTOR as MAP_MULTI};

const LONG_STREAM: &str = "()Ljava/util/stream/LongStream;";
const LONG_ITERATOR: &str = "()Ljava/util/PrimitiveIterator$OfLong;";
const LONG_OPTIONAL: &str = "()Ljava/util/OptionalLong;";
const LONG_CONSUMER: &str = "java/util/function/LongConsumer";
const LONG_PREDICATE: &str = "java/util/function/LongPredicate";
const LONG_OPERATOR: &str = "java/util/function/LongUnaryOperator";
const LONG_SUPPLIER: &str = "java/util/function/LongSupplier";
const LONG_FUN: &str = "java/util/function/LongFunction";
const LONG_ARRAY: &str = "[J";
const RANGE: &str = "(JJ)Ljava/util/stream/LongStream;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract(u16),
    Empty,
    One,
    Array(bool, bool),
    Range(bool),
    Generate,
    Iterate(bool),
    Builder(buffer::Method),
    Multi(multi::Method),
    Stage(Stage, bool),
    SetParallel(bool),
    IsParallel,
    Close,
    OnClose,
    Iterator,
    HasNext,
    Next(bool),
    ForEachRemaining,
    Terminal(terminal::Method),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (LongStream, "empty", LONG_STREAM) => Self::Empty,
        (LongStream, "of", "(J)Ljava/util/stream/LongStream;") => Self::One,
        (LongStream, "of", "([J)Ljava/util/stream/LongStream;") => Self::Array(false, true),
        (Arrays, "stream", "([J)Ljava/util/stream/LongStream;") => Self::Array(false, false),
        (Arrays, "stream", "([JII)Ljava/util/stream/LongStream;") => Self::Array(true, false),
        (LongStream, "range" | "rangeClosed", RANGE) => Self::Range(name == "rangeClosed"),
        (LongStream, "generate", "(Ljava/util/function/LongSupplier;)Ljava/util/stream/LongStream;") => Self::Generate,
        (LongStream, "iterate", "(JLjava/util/function/LongUnaryOperator;)Ljava/util/stream/LongStream;") => Self::Iterate(false),
        (LongStream, "iterate", "(JLjava/util/function/LongPredicate;Ljava/util/function/LongUnaryOperator;)Ljava/util/stream/LongStream;") => Self::Iterate(true),
        (LongStream, "builder", "()Ljava/util/stream/LongStream$Builder;") => Self::Builder(buffer::Method::New),
        (LongBuilder, "add", "(J)Ljava/util/stream/LongStream$Builder;") => Self::Builder(buffer::Method::Add),
        (LongBuilder, "accept", "(J)V") => Self::Abstract(8),
        (LongBuilder, "build", LONG_STREAM) => Self::Abstract(8),
        (LongBuilderImpl, "accept", "(J)V") => Self::Builder(buffer::Method::Accept(LongBuilderImpl)),
        (LongBuilderImpl, "build", LONG_STREAM) => Self::Builder(buffer::Method::Build),
        (LongOutputBuffer, "accept", "(J)V") => Self::Builder(buffer::Method::Accept(LongOutputBuffer)),
        (LongStream, "mapMulti", MAP_MULTI) => Self::Multi(multi::Method::Default),
        (LongPipeline, "mapMulti", MAP_MULTI) => Self::Stage(Stage::LongMapMulti, true),
        (LongMapMultiConsumer, "accept", MULTI_CALLBACK) => Self::Abstract(16),
        (LongMultiFlatMapper, "apply", "(J)Ljava/lang/Object;") => Self::Multi(multi::Method::Apply),
        (LongMultiTerminal, "accept", "(J)V") => Self::Multi(multi::Method::AcceptTerminal),
        (LongStream | LongPipeline, "map", "(Ljava/util/function/LongUnaryOperator;)Ljava/util/stream/LongStream;") => Self::Stage(Stage::LongMap, true),
        (LongStream | LongPipeline, "filter", "(Ljava/util/function/LongPredicate;)Ljava/util/stream/LongStream;") => Self::Stage(Stage::LongFilter, true),
        (LongStream | LongPipeline, "peek", "(Ljava/util/function/LongConsumer;)Ljava/util/stream/LongStream;") => Self::Stage(Stage::LongPeek, true),
        (LongStream | LongPipeline, "flatMap", "(Ljava/util/function/LongFunction;)Ljava/util/stream/LongStream;") => Self::Stage(Stage::LongFlatMap, true),
        (LongStream | LongPipeline, "takeWhile", "(Ljava/util/function/LongPredicate;)Ljava/util/stream/LongStream;") => Self::Stage(Stage::LongTakeWhile, true),
        (LongStream | LongPipeline, "dropWhile", "(Ljava/util/function/LongPredicate;)Ljava/util/stream/LongStream;") => Self::Stage(Stage::LongDropWhile, true),
        (LongStream | LongPipeline, "limit", "(J)Ljava/util/stream/LongStream;") => Self::Stage(Stage::LongLimit, true),
        (LongStream | LongPipeline, "skip", "(J)Ljava/util/stream/LongStream;") => Self::Stage(Stage::LongSkip, true),
        (LongStream | LongPipeline, "distinct", LONG_STREAM) => Self::Stage(Stage::LongDistinct, true),
        (LongStream | LongPipeline, "sorted", LONG_STREAM) => Self::Stage(Stage::LongSort, true),
        (LongStream | LongPipeline, "boxed", STREAM) => Self::Stage(Stage::BoxLong, false),
        (LongStream | LongPipeline, "mapToObj", "(Ljava/util/function/LongFunction;)Ljava/util/stream/Stream;") => Self::Stage(Stage::LongToObject, false),
        (Stream | Pipeline, "mapToLong", "(Ljava/util/function/ToLongFunction;)Ljava/util/stream/LongStream;") => Self::Stage(Stage::ObjectToLong, true),
        (LongPipeline, "unordered", BASE) => Self::Stage(Stage::LongUnordered, true),
        (LongStream | LongPipeline, "sequential" | "parallel", LONG_STREAM) => Self::SetParallel(name == "parallel"),
        (LongPipeline, "sequential" | "parallel", BASE) => Self::SetParallel(name == "parallel"),
        (LongPipeline, "isParallel", "()Z") => Self::IsParallel,
        (LongPipeline, "close", "()V") => Self::Close,
        (LongPipeline, "onClose", "(Ljava/lang/Runnable;)Ljava/util/stream/BaseStream;") => Self::OnClose,
        (LongStream | LongPipeline, "iterator", LONG_ITERATOR) => Self::Iterator,
        (LongPipeline, "iterator", ITERATOR) => Self::Iterator,
        (LongCursor, "hasNext", "()Z") => Self::HasNext,
        (LongIterator | LongCursor, "nextLong", "()J") => Self::Next(false),
        (LongIterator | LongCursor, "next", "()Ljava/lang/Long;" | OBJECT) => Self::Next(true),
        (LongIterator | LongCursor, "forEachRemaining", "(Ljava/util/function/LongConsumer;)V") => Self::ForEachRemaining,
        (LongStream | LongPipeline, "count", "()J") => Self::Terminal(terminal::Method::Count),
        (LongStream | LongPipeline, "sum", "()J") => Self::Terminal(terminal::Method::Sum),
        (LongStream | LongPipeline, "average", "()Ljava/util/OptionalDouble;") => Self::Terminal(terminal::Method::Average),
        (LongStream | LongPipeline, "summaryStatistics", "()Ljava/util/LongSummaryStatistics;") => Self::Terminal(terminal::Method::Statistics),
        (LongStream | LongPipeline, "min" | "max", LONG_OPTIONAL) => Self::Terminal(terminal::Method::Extremum(name == "max")),
        (LongStream | LongPipeline, "findFirst" | "findAny", LONG_OPTIONAL) => Self::Terminal(terminal::Method::Find),
        (LongStream | LongPipeline, "forEach" | "forEachOrdered", "(Ljava/util/function/LongConsumer;)V") => Self::Terminal(terminal::Method::ForEach),
        (LongStream | LongPipeline, "anyMatch" | "allMatch" | "noneMatch", "(Ljava/util/function/LongPredicate;)Z") => Self::Terminal(terminal::Method::Match(name == "allMatch", name == "anyMatch")),
        (LongStream | LongPipeline, "toArray", "()[J") => Self::Terminal(terminal::Method::Array),
        (LongStream | LongPipeline, "reduce", "(JLjava/util/function/LongBinaryOperator;)J") => Self::Terminal(terminal::Method::Reduce(true)),
        (LongStream | LongPipeline, "reduce", "(Ljava/util/function/LongBinaryOperator;)Ljava/util/OptionalLong;") => Self::Terminal(terminal::Method::Reduce(false)),
        (LongStream | LongPipeline, "collect", "(Ljava/util/function/Supplier;Ljava/util/function/ObjLongConsumer;Ljava/util/function/BiConsumer;)Ljava/lang/Object;") => Self::Terminal(terminal::Method::Collect),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        let method = Self::operation(class, name, descriptor)?;
        if matches!(class, Stream | LongStream | LongIterator)
            && method.flags() & STATIC == 0
            && !matches!(method, Self::Multi(multi::Method::Default))
        {
            Some(Self::Abstract(method.since()))
        } else {
            Some(method)
        }
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Abstract(_) => ABSTRACT,
            Self::Array(_, true) => STATIC | VARARGS,
            Self::Empty
            | Self::One
            | Self::Array(_, _)
            | Self::Range(_)
            | Self::Generate
            | Self::Iterate(_)
            | Self::Builder(buffer::Method::New) => STATIC,
            _ => 0,
        }
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Abstract(release) => release,
            Self::Iterate(true) | Self::Stage(Stage::LongTakeWhile | Stage::LongDropWhile, _) => 9,
            Self::Multi(_) | Self::Stage(Stage::LongMapMulti, _) => 16,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self {
            Self::Abstract(_) => code.push(W::Unreachable),
            Self::Builder(method) => locals = method.emit(linker, &mut code)?,
            Self::Multi(method) => locals = method.emit(linker, &mut code)?,
            Self::Empty | Self::One => {
                let present = matches!(self, Self::One);
                source_with_longs(
                    Stage::LongOne,
                    W::RefNull(NULL_REF),
                    (W::I32Const(0), W::I32Const(i32::from(present))),
                    (
                        if present {
                            W::LocalGet(0)
                        } else {
                            W::I64Const(0)
                        },
                        W::I64Const(0),
                    ),
                    linker,
                    &mut code,
                );
                wrap(linker, &mut code);
            }
            Self::Array(range, _) => {
                locals = array_source(range, linker, &mut code)?;
            }
            Self::Range(inclusive) => {
                locals = range_source(inclusive, linker, &mut code)?;
            }
            Self::Generate => {
                nonnull(0, linker, &mut code);
                pipeline::source(
                    Stage::LongGenerate,
                    W::LocalGet(0),
                    W::I32Const(0),
                    W::I32Const(0),
                    linker,
                    &mut code,
                );
                wrap(linker, &mut code);
            }
            Self::Iterate(guarded) => {
                let mapper = if guarded { 2 } else { 1 };
                nonnull(mapper, linker, &mut code);
                if guarded {
                    nonnull(1, linker, &mut code);
                }
                source_with_longs(
                    Stage::LongIterate,
                    W::LocalGet(mapper),
                    (W::I32Const(0), W::I32Const(0)),
                    (W::LocalGet(0), W::I64Const(0)),
                    linker,
                    &mut code,
                );
                if guarded {
                    code.push(W::LocalSet(3));
                    let stream = instance(Pipeline, linker);
                    code.extend(write(stream, 3, STORAGE, W::LocalGet(1)));
                    code.push(W::LocalGet(3));
                    locals.push(PAYLOAD);
                }
                wrap(linker, &mut code);
            }
            Self::Stage(stage, returns_long) => {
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
                if stage != Stage::ObjectToLong {
                    code.extend(backing(0, linker));
                    code.push(W::LocalSet(0));
                }
                locals = pipeline::append(stage, linker, &mut code);
                if returns_long {
                    wrap(linker, &mut code);
                }
            }
            Self::SetParallel(parallel) => {
                code.extend(backing(0, linker));
                let name = if parallel { "parallel" } else { "sequential" };
                code.extend([
                    W::Call(call(Base.name(), name, BASE, linker)?),
                    W::Drop,
                    W::LocalGet(0),
                ]);
            }
            Self::IsParallel => {
                code.extend(backing(0, linker));
                code.push(W::Call(call(Base.name(), "isParallel", "()Z", linker)?));
            }
            Self::OnClose => {
                code.extend(backing(0, linker));
                let on_close = call(
                    Base.name(),
                    "onClose",
                    "(Ljava/lang/Runnable;)Ljava/util/stream/BaseStream;",
                    linker,
                )?;
                code.extend([W::LocalGet(1), W::Call(on_close), W::Drop, W::LocalGet(0)]);
            }
            Self::Close => {
                code.extend(backing(0, linker));
                code.push(W::Call(linker.stream_helper(Helper::Close)));
            }
            Self::Iterator => {
                code.extend(backing(0, linker));
                code.push(W::Call(linker.stream_helper(Helper::Claim)));
                code.extend(backing(0, linker));
                code.push(W::StructNew(instance(LongCursor, linker)));
            }
            Self::HasNext => {
                code.extend(field(instance(LongCursor, linker), 0, 0));
                code.push(W::Call(linker.stream_helper(Helper::HasNext)));
            }
            Self::Next(boxed) => {
                code.extend(field(instance(LongCursor, linker), 0, 0));
                code.extend([
                    W::Call(linker.stream_helper(Helper::Take)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NoSuchElementException),
                ));
                code.push(W::End);
                let next = instance(Pipeline, linker);
                code.extend(field(instance(LongCursor, linker), 0, 0));
                code.extend([
                    cast(next),
                    W::StructGet {
                        struct_type_index: next,
                        field_index: LONG_VALUE,
                    },
                ]);
                if boxed {
                    code.push(W::Call(linker.wrapper_factory(Primitive::Long)));
                }
            }
            Self::ForEachRemaining => {
                nonnull(1, linker, &mut code);
                let cursor = instance(LongCursor, linker);
                code.extend(field(cursor, 0, 0));
                code.push(W::LocalSet(0));
                let consume = call(LONG_CONSUMER, "accept", "(J)V", linker)?;
                let stream = instance(Pipeline, linker);
                terminal::each(0, linker.stream_helper(Helper::Take), &mut code, |code| {
                    code.push(W::LocalGet(1));
                    code.extend(field(stream, 0, LONG_VALUE));
                    code.push(W::Call(consume));
                });
            }
            Self::Terminal(op) => return op.emit(linker, code),
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn backing<R: Read + Seek>(local: u32, linker: &mut Linker<R>) -> [W<'static>; 3] {
    field(instance(LongPipeline, linker), local, 0)
}

pub(super) fn wrap<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::StructNew(instance(LongPipeline, linker)));
}

fn array_source<R: Read + Seek>(
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load(LONG_ARRAY)?;
    let length = if range { 3 } else { 1 };
    nonnull(0, linker, code);
    code.extend([
        W::LocalGet(0),
        cast(array),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
    if range {
        code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::I32GtS,
            W::LocalGet(1),
            W::I32Const(0),
            W::I32LtS,
            W::I32Or,
            W::LocalGet(2),
            W::LocalGet(length),
            W::I32GtS,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ArrayIndexOutOfBoundsException),
        ));
        code.push(W::End);
    }
    pipeline::long_array(
        W::LocalGet(0),
        (
            if range {
                W::LocalGet(1)
            } else {
                W::I32Const(0)
            },
            W::LocalGet(if range { 2 } else { length }),
        ),
        W::I64Const(i64::from(super::long_split::ARRAY_FLAGS)),
        linker,
        code,
    );
    wrap(linker, code);
    Ok(vec![ValType::I32])
}

fn range_source<R: Read + Seek>(
    inclusive: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MID: u32 = 2;
    let owner = linker.classes.load_builtin(Builtin::Streams(LongStream));
    let mut method = |name: &str, descriptor: &str| {
        linker.call(
            owner,
            &MethodRef {
                class: LongStream.name().into(),
                name: name.into(),
                descriptor: descriptor.into(),
            },
            true,
        )
    };
    let empty = method("empty", LONG_STREAM)?;
    let range = method("range", RANGE)?;
    let upper = if inclusive {
        method("rangeClosed", RANGE)?
    } else {
        range
    };
    let concat = method("concat", super::long_split::CONCAT)?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        if inclusive { W::I64GtS } else { W::I64GeS },
        W::If(BlockType::Empty),
        W::Call(empty),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::LocalGet(0),
        W::I64Sub,
        W::LocalTee(MID),
    ]);
    if inclusive {
        code.extend([W::I64Const(1), W::I64Add]);
    }
    // A range larger than Long.MAX_VALUE is represented by concatenated ranges.
    code.extend([
        W::I64Const(0),
        if inclusive { W::I64LeS } else { W::I64LtS },
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(MID),
        W::I64Const(1),
        W::I64ShrU,
        W::I64Add,
        W::I64Const(1),
        W::I64Add,
        W::LocalSet(MID),
        W::LocalGet(0),
        W::LocalGet(MID),
        W::Call(range),
        W::LocalGet(MID),
        W::LocalGet(1),
        W::Call(upper),
        W::Call(concat),
        W::Return,
        W::End,
    ]);
    source_with_longs(
        Stage::LongRange,
        W::RefNull(NULL_REF),
        (W::I32Const(i32::from(inclusive)), W::I32Const(0)),
        (W::LocalGet(0), W::LocalGet(1)),
        linker,
        code,
    );
    wrap(linker, code);
    Ok(vec![ValType::I64])
}
