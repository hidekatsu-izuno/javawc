//! One-to-many stream stages, interface defaults and direct terminal callbacks.

pub(in crate::wasm::bytecode::streams) mod cursor;
mod flat;

use super::*;
use buffer::{ARRAY_SLOT, COUNT};
use pipeline::{ARGUMENT, KIND, PARENT, POSITION, REMAINING, return_if_exhausted};

pub(super) const DESCRIPTOR: &str =
    "(Ljava/util/stream/LongStream$LongMapMultiConsumer;)Ljava/util/stream/LongStream;";
pub(super) const ACCEPT: &str = "(JLjava/util/function/LongConsumer;)V";
const TEST: u32 = 0;
const STOP_WHEN: u32 = 1;
const DONE: u32 = 2;
const MATCHED_VALUE: u32 = 3;
const FIRST_STEP: u32 = 4;
// Upstream cancellation does not imply that a match or search succeeded.
const SOURCE: u32 = 5;
const CONTAINER: u32 = 6;
const ELEMENTS: u32 = 7;
// Direct traversal never buffers the mapper output, so its unused buffer
// fence can carry cancellation across all typed segments of this traversal.
const CANCELLED: u32 = pipeline::FENCE;
// Match sinks stop on 0 or 1. A traversal sink runs its action on every value.
const FOR_EACH: i32 = 2;
// For reductions DONE means that the accumulator has a value, including null.
const REDUCE: i32 = 3;
const COLLECT: i32 = 4;
const COUNT_ONLY: i32 = 5;
const APPEND_LIST: i32 = 6;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Default,
    Adapt(Class),
    Expand(Class),
    Apply,
    AcceptTerminal(Class),
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if let Self::Adapt(adapter) = self {
            nonnull(1, linker, code);
            let (owner, name, descriptor) = match adapter {
                ReferenceMultiMapper => (
                    Stream,
                    "flatMap",
                    "(Ljava/util/function/Function;)Ljava/util/stream/Stream;",
                ),
                ReferenceToIntMultiMapper => (
                    Stream,
                    "flatMapToInt",
                    "(Ljava/util/function/Function;)Ljava/util/stream/IntStream;",
                ),
                ReferenceToLongMultiMapper => (
                    Stream,
                    "flatMapToLong",
                    "(Ljava/util/function/Function;)Ljava/util/stream/LongStream;",
                ),
                ReferenceToDoubleMultiMapper => (
                    Stream,
                    "flatMapToDouble",
                    "(Ljava/util/function/Function;)Ljava/util/stream/DoubleStream;",
                ),
                IntMultiMapper => (
                    IntStream,
                    "flatMap",
                    "(Ljava/util/function/IntFunction;)Ljava/util/stream/IntStream;",
                ),
                DoubleMultiMapper => (
                    DoubleStream,
                    "flatMap",
                    "(Ljava/util/function/DoubleFunction;)Ljava/util/stream/DoubleStream;",
                ),
                _ => unreachable!(),
            };
            code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::StructNew(instance(adapter, linker)),
                W::Call(call(owner.name(), name, descriptor, linker)?),
            ]);
            return Ok(vec![]);
        }
        if let Self::Expand(adapter) = self {
            let (builder, interface, descriptor) = match adapter {
                ReferenceMultiMapper => (ReferenceBuilderImpl, ReferenceBuilder, STREAM),
                IntMultiMapper | ReferenceToIntMultiMapper => {
                    (IntBuilderImpl, IntBuilder, "()Ljava/util/stream/IntStream;")
                }
                DoubleMultiMapper | ReferenceToDoubleMultiMapper => (
                    DoubleBuilderImpl,
                    DoubleBuilder,
                    "()Ljava/util/stream/DoubleStream;",
                ),
                ReferenceToLongMultiMapper => (LongBuilderImpl, LongBuilder, LONG_STREAM),
                _ => unreachable!(),
            };
            code.extend(field(instance(adapter, linker), 0, 0));
            code.extend([
                W::LocalGet(1),
                W::StructNewDefault(instance(builder, linker)),
                W::LocalTee(2),
                W::Call(callback(adapter, linker)?),
                W::LocalGet(2),
                W::Call(call(interface.name(), "build", descriptor, linker)?),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        if let Self::AcceptTerminal(owner) = self {
            accept_terminal(owner, linker, code)?;
            return Ok(vec![
                PAYLOAD,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
            ]);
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

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::streams) enum Numeric {
    Count,
    Sum,
    Average,
    Extremum(bool),
    Statistics,
}

impl Numeric {
    // The ordinary traversal has a different set of locals for each terminal.
    // Allocate the direct path's scratch space after those locals.
    pub(in crate::wasm::bytecode::streams) fn prepend<R: Read + Seek>(
        self,
        output: Class,
        start: usize,
        locals: &mut Vec<ValType>,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        if linker.classes.target_release() >= 16 {
            let fallback = code.split_off(start);
            let direct = DirectTerminal::Numeric(self, 1 + locals.len() as u32);
            locals.extend(direct.emit(output, linker, code)?);
            code.extend(fallback);
        }
        Ok(())
    }

    fn result<R: Read + Seek>(
        self,
        output: Class,
        terminal: u32,
        sink: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        if matches!(self, Self::Count) {
            code.extend(field(terminal, sink, ELEMENTS));
            return Ok(());
        }
        let (stats, optional, ty) = match output {
            IntStream => (IntSummaryStatistics, OptionalInt, "()I"),
            LongStream => (LongSummaryStatistics, OptionalLong, "()J"),
            DoubleStream => (DoubleSummaryStatistics, OptionalDouble, "()D"),
            _ => unreachable!(),
        };
        code.extend(field(terminal, sink, TEST));
        match self {
            Self::Statistics => {}
            Self::Sum => {
                code.push(W::Call(call(
                    stats.name(),
                    "getSum",
                    if output == DoubleStream { "()D" } else { "()J" },
                    linker,
                )?));
                if output == IntStream {
                    code.push(W::I32WrapI64);
                }
            }
            Self::Average | Self::Extremum(_) => {
                let (method, signature, optional) = match self {
                    Self::Average => ("getAverage", "()D", OptionalDouble),
                    Self::Extremum(max) => (if max { "getMax" } else { "getMin" }, ty, optional),
                    _ => unreachable!(),
                };
                let class = instance(optional, linker);
                code.extend([
                    W::Call(call(stats.name(), "getCount", "()J", linker)?),
                    W::I64Eqz,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::StructNewDefault(class),
                    W::Else,
                    W::I32Const(1),
                ]);
                code.extend(field(terminal, sink, TEST));
                code.extend([
                    W::Call(call(stats.name(), method, signature, linker)?),
                    W::StructNew(class),
                    W::End,
                ]);
            }
            Self::Count => unreachable!(),
        }
        Ok(())
    }
}

// The reference and int/double defaults use private adapters on flatMap
// stages. Only those adapters have mapMulti semantics. A regular flatMap
// must keep its nested-stream lifetime and close handling.
#[derive(Clone, Copy)]
struct Mapper {
    stage: Stage,
    adapter: Option<Class>,
    input: Class,
    output: Class,
}

const MAPPERS: &[Mapper] = {
    use Class::{
        DoubleMultiTerminal as Double, IntMultiTerminal as Int, LongMultiTerminal as Long,
        ReferenceMultiTerminal as Obj,
    };
    &[
        Mapper {
            stage: Stage::FlatMap,
            adapter: Some(ReferenceMultiMapper),
            input: Obj,
            output: Obj,
        },
        Mapper {
            stage: Stage::FlatMapToInt,
            adapter: Some(ReferenceToIntMultiMapper),
            input: Obj,
            output: Int,
        },
        Mapper {
            stage: Stage::FlatMapToLong,
            adapter: Some(ReferenceToLongMultiMapper),
            input: Obj,
            output: Long,
        },
        Mapper {
            stage: Stage::FlatMapToDouble,
            adapter: Some(ReferenceToDoubleMultiMapper),
            input: Obj,
            output: Double,
        },
        Mapper {
            stage: Stage::IntFlatMap,
            adapter: Some(IntMultiMapper),
            input: Int,
            output: Int,
        },
        Mapper {
            stage: Stage::LongMapMulti,
            adapter: None,
            input: Long,
            output: Long,
        },
        Mapper {
            stage: Stage::DoubleFlatMap,
            adapter: Some(DoubleMultiMapper),
            input: Double,
            output: Double,
        },
    ]
};

impl Mapper {
    fn load<R: Read + Seek>(
        self,
        stream: u32,
        stage: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        if let Some(adapter) = self.adapter {
            let class = instance(adapter, linker);
            code.extend(field(stream, stage, ARGUMENT));
            code.extend([
                cast(class),
                W::StructGet {
                    struct_type_index: class,
                    field_index: 0,
                },
            ]);
        } else {
            code.extend(field(stream, stage, ARGUMENT));
        }
    }

    fn send<R: Read + Seek>(
        self,
        stream: u32,
        source: u32,
        upstream: u32,
        consumer: u32,
        target: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        self.load(stream, source, linker, code);
        match self.input {
            LongMultiTerminal => code.extend(field(stream, upstream, LONG_VALUE)),
            IntMultiTerminal | DoubleMultiTerminal => {
                code.extend(field(stream, upstream, LONG_VALUE));
                code.push(if self.input == IntMultiTerminal {
                    W::I32WrapI64
                } else {
                    W::F64ReinterpretI64
                });
            }
            ReferenceMultiTerminal => {
                code.push(W::LocalGet(upstream));
                code.extend(pipeline::current(stream));
            }
            _ => unreachable!(),
        }
        code.extend([W::LocalGet(consumer), W::Call(target)]);
    }

    fn target<R: Read + Seek>(self, linker: &mut Linker<R>) -> Result<u32> {
        match self.adapter {
            Some(adapter) => callback(adapter, linker),
            None => invoke(linker),
        }
    }
}

pub(in crate::wasm::bytecode::streams) enum DirectTerminal {
    Numeric(Numeric, u32),
    Cursor,
    Array { first: u32 },
    List { list: u32, first: u32 },
    ForEach,
    Find,
    Match(bool, bool),
    Reduce(bool),
    ReduceWithCombiner,
    Collect { result: u32, accumulator: u32 },
}

impl DirectTerminal {
    // A mapper can catch a downstream exception and emit more elements.
    // Short-circuiting ignores later emissions but lets that mapper finish.
    pub(in crate::wasm::bytecode::streams) fn emit<R: Read + Seek>(
        self,
        output: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if linker.classes.target_release() < 16 {
            return Ok(Vec::new());
        }
        let stream = instance(Pipeline, linker);
        let take = linker.stream_helper(Helper::Take);
        // Reserve the pull path's accumulator local for unseeded reductions.
        let upstream = match self {
            Self::Numeric(_, first) | Self::Array { first } | Self::List { first, .. } => first,
            Self::Find | Self::Cursor => 1,
            Self::Reduce(_) => 3,
            Self::ReduceWithCombiner => 4,
            Self::Collect {
                result,
                accumulator,
            } => result.max(accumulator) + 1,
            _ => 2,
        };
        let sink = upstream + 1;
        let source = sink + 1;
        let kind = source + 1;
        let head = kind + 1;
        let consumer = head + 1;
        let op = consumer + 1;
        let owner = match output {
            Stream => ReferenceMultiTerminal,
            IntStream => IntMultiTerminal,
            LongStream => LongMultiTerminal,
            DoubleStream => DoubleMultiTerminal,
            _ => unreachable!(),
        };
        let terminal = instance(owner, linker);
        let mut supported = vec![
            Stage::Distinct,
            Stage::IntDistinct,
            Stage::LongDistinct,
            Stage::DoubleDistinct,
            Stage::LongFlatMap,
            Stage::Unordered,
            Stage::LongUnordered,
        ];
        for ty in [
            ReferenceMultiTerminal,
            IntMultiTerminal,
            LongMultiTerminal,
            DoubleMultiTerminal,
        ] {
            for stage in steps(ty) {
                if !supported.contains(&stage) {
                    supported.push(stage);
                }
            }
        }
        supported.extend(CONVERSIONS.iter().map(|c| c.0));
        // Scan through flatMap, but only a mapMulti adapter can start a
        // direct traversal. Other flatMaps upstream retain their pull path.
        code.extend([
            W::LocalGet(0),
            W::LocalSet(upstream),
            W::Block(BlockType::Empty),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::Block(BlockType::Empty),
        ]);
        code.extend(field(stream, upstream, KIND));
        code.push(W::LocalSet(op));
        // Keep limit(0) on the ordinary path to preserve deferred-source binding.
        pipeline::any_stage(op, pipeline::LIMIT_STAGES, code);
        code.extend(field(stream, upstream, REMAINING));
        code.extend([W::I64Eqz, W::BrIf(3), W::End]);
        pipeline::any_stage(op, &supported, code);
        code.extend([W::Br(1), W::End]);
        let mut dispatch = Vec::new();
        for &mapper in MAPPERS {
            pipeline::any_stage(op, &[mapper.stage], code);
            if let Some(adapter) = mapper.adapter {
                let class = instance(adapter, linker);
                code.extend(field(stream, upstream, ARGUMENT));
                code.extend([
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::BrIf(1),
                ]);
            }
            code.extend([
                W::LocalGet(upstream),
                W::LocalSet(source),
                W::LocalGet(op),
                W::LocalSet(kind),
                W::Br(1),
                W::End,
            ]);
            dispatch.push((mapper, mapper.target(linker)?));
        }
        code.extend([W::Br(2), W::End]);
        code.extend(field(stream, upstream, PARENT));
        code.extend([
            W::LocalSet(upstream),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(source),
            W::RefIsNull,
            W::BrIf(0),
        ]);
        code.extend([W::StructNewDefault(terminal), W::LocalSet(sink)]);
        let callback = match self {
            Self::Find => None,
            Self::List { list, .. } => {
                code.extend(write(terminal, sink, CONTAINER, W::LocalGet(list)));
                code.extend(write(terminal, sink, STOP_WHEN, W::I32Const(APPEND_LIST)));
                None
            }
            Self::Cursor | Self::Array { .. } => {
                let builder = instance(array_builder(output), linker);
                code.extend([W::StructNewDefault(builder), W::LocalSet(upstream)]);
                Some((upstream, FOR_EACH))
            }
            Self::Numeric(Numeric::Count, _) => {
                code.extend(write(terminal, sink, STOP_WHEN, W::I32Const(COUNT_ONLY)));
                None
            }
            Self::Numeric(_, _) => {
                // Summary statistics implement the corresponding primitive
                // consumer and retain compensated double sums and signed zero.
                match output {
                    DoubleStream => {
                        double_statistics::empty(instance(DoubleSummaryStatistics, linker), code)
                    }
                    IntStream | LongStream => {
                        let stats = if output == IntStream {
                            IntSummaryStatistics
                        } else {
                            LongSummaryStatistics
                        };
                        let (min, max) = long_statistics::empty_extrema(stats);
                        code.extend([
                            W::I64Const(0),
                            W::I64Const(0),
                            W::I64Const(min),
                            W::I64Const(max),
                            W::StructNew(instance(stats, linker)),
                        ]);
                    }
                    _ => unreachable!(),
                }
                code.push(W::LocalSet(upstream));
                Some((upstream, FOR_EACH))
            }
            Self::Match(all, _) => Some((1, i32::from(!all))),
            Self::ForEach => Some((1, FOR_EACH)),
            Self::Collect {
                result,
                accumulator,
            } => {
                code.extend(write(terminal, sink, CONTAINER, W::LocalGet(result)));
                Some((accumulator, COLLECT))
            }
            Self::Reduce(false) => Some((1, REDUCE)),
            Self::Reduce(true) | Self::ReduceWithCombiner => {
                code.extend(write(terminal, sink, MATCHED_VALUE, W::LocalGet(1)));
                code.extend(write(terminal, sink, DONE, W::I32Const(1)));
                Some((2, REDUCE))
            }
        };
        if let Some((local, mode)) = callback {
            code.extend(write(terminal, sink, TEST, W::LocalGet(local)));
            code.extend(write(terminal, sink, STOP_WHEN, W::I32Const(mode)));
        }
        // Build the chain backwards. Ordinary stages link to the next step.
        // A conversion or nested mapper ends a segment. Even a same-type
        // mapper needs a separate consumer so it can emit zero or more values.
        code.extend(write(terminal, sink, SOURCE, W::LocalGet(source)));
        if matches!(self, Self::Find | Self::Match(..)) {
            code.extend(write(stream, source, flat::SHORT_CIRCUIT, W::I64Const(1)));
        }
        code.extend([
            W::LocalGet(sink),
            W::LocalSet(consumer),
            W::LocalGet(0),
            W::LocalSet(upstream),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(upstream),
            W::LocalGet(source),
            W::RefEq,
            W::BrIf(1),
        ]);
        code.extend(field(stream, upstream, KIND));
        code.extend([W::LocalSet(op), W::Block(BlockType::Empty)]);
        pipeline::any_stage(
            op,
            &[
                Stage::Limit,
                Stage::LongLimit,
                Stage::IntLimit,
                Stage::DoubleLimit,
                Stage::TakeWhile,
                Stage::IntTakeWhile,
                Stage::LongTakeWhile,
                Stage::DoubleTakeWhile,
            ],
            code,
        );
        code.extend(write(stream, source, flat::SHORT_CIRCUIT, W::I64Const(1)));
        code.push(W::End);
        let boundaries = CONVERSIONS
            .iter()
            .copied()
            .chain(MAPPERS.iter().map(|m| (m.stage, m.input, m.output)))
            .chain([(Stage::LongFlatMap, LongMultiTerminal, LongMultiTerminal)]);
        for (stage, from, to) in boundaries {
            pipeline::any_stage(op, &[stage], code);
            code.extend(write(
                instance(to, linker),
                consumer,
                FIRST_STEP,
                W::LocalGet(head),
            ));
            code.extend(write(stream, upstream, STORAGE, W::LocalGet(consumer)));
            let next = instance(from, linker);
            code.extend([W::StructNewDefault(next), W::LocalSet(consumer)]);
            code.extend(write(next, consumer, SOURCE, W::LocalGet(source)));
            code.extend([W::Br(1), W::End]);
        }
        code.extend(write(stream, upstream, STORAGE, W::LocalGet(head)));
        code.extend([W::End, W::LocalGet(upstream), W::LocalSet(head)]);
        code.extend(field(stream, upstream, PARENT));
        code.extend([W::LocalSet(upstream), W::Br(0), W::End, W::End]);
        for &(mapper, _) in &dispatch {
            pipeline::any_stage(kind, &[mapper.stage], code);
            code.extend(write(
                instance(mapper.output, linker),
                consumer,
                FIRST_STEP,
                W::LocalGet(head),
            ));
            code.push(W::End);
        }
        if matches!(self, Self::Cursor) {
            cursor::wrap(output, [source, consumer, sink, upstream], linker, code);
        } else {
            code.extend(field(stream, source, PARENT));
            code.push(W::LocalSet(upstream));
            terminal::each(upstream, take, code, |code| {
                for (mapper, target) in dispatch {
                    pipeline::any_stage(kind, &[mapper.stage], code);
                    mapper.send(stream, source, upstream, consumer, target, linker, code);
                    code.push(W::End);
                }
                code.extend(field(stream, source, CANCELLED));
                code.push(W::BrIf(1));
                if matches!(self, Self::Find | Self::Match(..)) {
                    code.extend(field(terminal, sink, DONE));
                    code.push(W::BrIf(1));
                }
            });
        }
        match self {
            Self::Numeric(op, _) => op.result(output, terminal, sink, linker, code)?,
            Self::Cursor | Self::ForEach | Self::Collect { .. } | Self::List { .. } => {}
            Self::Array { .. } => {
                // The private builder consumes each output in its native type.
                // Reuse traversal locals once the mapper has finished.
                code.extend(field(terminal, sink, TEST));
                code.push(W::LocalSet(upstream));
                buffer::finish_array(array_builder(output), upstream, source, kind, linker, code)?;
            }
            Self::Reduce(true) | Self::ReduceWithCombiner => {
                code.extend(field(terminal, sink, MATCHED_VALUE));
            }
            Self::Find | Self::Reduce(false) if output == Stream => {
                let optional = linker
                    .builtin_instance(Builtin::Http(crate::wasm::bytecode::http::Class::Optional));
                code.extend(field(terminal, sink, DONE));
                code.push(W::If(BlockType::Result(PAYLOAD)));
                code.extend(field(terminal, sink, MATCHED_VALUE));
                exceptions::check_nonnull(
                    code,
                    upstream,
                    linker.exception(Builtin::NullPointerException),
                );
                code.extend([
                    W::StructNew(optional),
                    W::Else,
                    W::StructNewDefault(optional),
                    W::End,
                ]);
            }
            Self::Find | Self::Reduce(false) => {
                let optional = match output {
                    IntStream => OptionalInt,
                    LongStream => OptionalLong,
                    DoubleStream => OptionalDouble,
                    _ => unreachable!(),
                };
                code.extend(field(terminal, sink, DONE));
                code.extend(field(terminal, sink, MATCHED_VALUE));
                code.push(W::StructNew(instance(optional, linker)));
            }
            Self::Match(_, any) => {
                code.extend(field(terminal, sink, DONE));
                if !any {
                    code.push(W::I32Eqz);
                }
            }
        }
        // Collection must rejoin the caller at the shared finisher.
        code.push(
            if matches!(self, Self::Collect { .. } | Self::List { .. }) {
                W::Br(1)
            } else {
                W::Return
            },
        );
        code.push(W::End);
        Ok(vec![
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
        ])
    }
}

fn array_builder(output: Class) -> Class {
    match output {
        Stream => ReferenceBuilderImpl,
        IntStream => IntBuilderImpl,
        LongStream => LongBuilderImpl,
        DoubleStream => DoubleBuilderImpl,
        _ => unreachable!(),
    }
}

// A limit stops only the flatMaps upstream of it. The last accepted
// value must still be able to expand fully in any downstream flatMap.
fn cancel(terminal: u32, stream: u32, step: u32, cursor: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(step),
        W::LocalSet(cursor),
        W::Loop(BlockType::Empty),
    ]);
    code.extend(field(stream, cursor, PARENT));
    code.push(W::LocalSet(cursor));
    code.extend(write(stream, cursor, CANCELLED, W::I32Const(1)));
    code.push(W::LocalGet(cursor));
    code.extend(field(terminal, 0, SOURCE));
    code.extend([W::RefEq, W::I32Eqz, W::BrIf(0), W::End]);
}

const CONVERSIONS: &[(Stage, Class, Class)] = {
    use Class::{
        DoubleMultiTerminal as Double, IntMultiTerminal as Int, LongMultiTerminal as Long,
        ReferenceMultiTerminal as Obj,
    };
    use Stage::*;
    &[
        (ObjectToInt, Obj, Int),
        (ObjectToLong, Obj, Long),
        (ObjectToDouble, Obj, Double),
        (IntToObject, Int, Obj),
        (LongToObject, Long, Obj),
        (DoubleToObject, Double, Obj),
        (IntToLong, Int, Long),
        (IntToDouble, Int, Double),
        (LongToInt, Long, Int),
        (LongToDouble, Long, Double),
        (DoubleToInt, Double, Int),
        (DoubleToLong, Double, Long),
        (BoxInt, Int, Obj),
        (BoxLong, Long, Obj),
        (BoxDouble, Double, Obj),
        (WidenIntToLong, Int, Long),
        (WidenIntToDouble, Int, Double),
        (WidenLongToDouble, Long, Double),
    ]
};

fn element_type(owner: Class) -> (&'static str, &'static str) {
    match owner {
        ReferenceMultiTerminal => ("", "Ljava/lang/Object;"),
        IntMultiTerminal => ("Int", "I"),
        LongMultiTerminal => ("Long", "J"),
        DoubleMultiTerminal => ("Double", "D"),
        _ => unreachable!(),
    }
}

fn steps(owner: Class) -> [Stage; 7] {
    use Stage::*;
    match owner {
        ReferenceMultiTerminal => [Map, Filter, Peek, Skip, Limit, TakeWhile, DropWhile],
        IntMultiTerminal => [
            IntMap,
            IntFilter,
            IntPeek,
            IntSkip,
            IntLimit,
            IntTakeWhile,
            IntDropWhile,
        ],
        LongMultiTerminal => [
            LongMap,
            LongFilter,
            LongPeek,
            LongSkip,
            LongLimit,
            LongTakeWhile,
            LongDropWhile,
        ],
        DoubleMultiTerminal => [
            DoubleMap,
            DoubleFilter,
            DoublePeek,
            DoubleSkip,
            DoubleLimit,
            DoubleTakeWhile,
            DoubleDropWhile,
        ],
        _ => unreachable!(),
    }
}

fn accept_terminal<R: Read + Seek>(
    owner: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let terminal = instance(owner, linker);
    const STEP: u32 = 2;
    const OP: u32 = 3;
    let stream = instance(Pipeline, linker);
    let (predicate, descriptor, consumer, accept, operator, apply, signature) = match owner {
        ReferenceMultiTerminal => (
            PREDICATE,
            "(Ljava/lang/Object;)Z",
            CONSUMER,
            "(Ljava/lang/Object;)V",
            FUNCTION,
            "apply",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
        ),
        IntMultiTerminal => (
            "java/util/function/IntPredicate",
            "(I)Z",
            "java/util/function/IntConsumer",
            "(I)V",
            "java/util/function/IntUnaryOperator",
            "applyAsInt",
            "(I)I",
        ),
        DoubleMultiTerminal => (
            "java/util/function/DoublePredicate",
            "(D)Z",
            "java/util/function/DoubleConsumer",
            "(D)V",
            "java/util/function/DoubleUnaryOperator",
            "applyAsDouble",
            "(D)D",
        ),
        LongMultiTerminal => (
            LONG_PREDICATE,
            "(J)Z",
            LONG_CONSUMER,
            "(J)V",
            LONG_OPERATOR,
            "applyAsLong",
            "(J)J",
        ),
        _ => unreachable!(),
    };
    let test = call(predicate, "test", descriptor, linker)?;
    let action = call(consumer, "accept", accept, linker)?;
    let transform = call(operator, apply, signature, linker)?;
    let [map, filter, peek, skip, limit, take_while, drop_while] = steps(owner);
    code.extend(field(terminal, 0, FIRST_STEP));
    code.extend([
        W::LocalSet(STEP),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(STEP),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    code.extend(field(stream, STEP, KIND));
    code.push(W::LocalSet(OP));
    const KEY: u32 = 4;
    const SET: u32 = 5;
    let (distinct, primitive) = match owner {
        ReferenceMultiTerminal => (Stage::Distinct, None),
        IntMultiTerminal => (Stage::IntDistinct, Some(Primitive::Int)),
        LongMultiTerminal => (Stage::LongDistinct, Some(Primitive::Long)),
        DoubleMultiTerminal => (Stage::DoubleDistinct, Some(Primitive::Double)),
        _ => unreachable!(),
    };
    pipeline::any_stage(OP, &[distinct], code);
    code.push(W::LocalGet(1));
    if let Some(primitive) = primitive {
        code.push(W::Call(linker.wrapper_factory(primitive)));
    }
    code.push(W::LocalSet(KEY));
    pipeline::distinct(stream, STEP, KEY, SET, linker, code)?;
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::End,
    ]);
    for &mapper in MAPPERS {
        if mapper.input != owner {
            continue;
        }
        pipeline::any_stage(OP, &[mapper.stage], code);
        if let Some(adapter) = mapper.adapter {
            code.extend(field(stream, STEP, ARGUMENT));
            code.extend([
                W::RefTestNonNull(HeapType::Concrete(instance(adapter, linker))),
                W::If(BlockType::Empty),
            ]);
        }
        mapper.load(stream, STEP, linker, code);
        code.push(W::LocalGet(1));
        code.extend(field(stream, STEP, STORAGE));
        code.extend([W::Call(mapper.target(linker)?), W::Return, W::End]);
        if mapper.adapter.is_some() {
            flat::emit(owner, mapper.output, STEP, linker, code)?;
            code.push(W::End);
        }
    }
    if owner == LongMultiTerminal {
        pipeline::any_stage(OP, &[Stage::LongFlatMap], code);
        flat::emit(owner, owner, STEP, linker, code)?;
        code.push(W::End);
    }
    for &(stage, from, to) in CONVERSIONS {
        if from != owner {
            continue;
        }
        let (input, arg) = element_type(from);
        let (output, result) = element_type(to);
        pipeline::any_stage(OP, &[stage], code);
        code.extend(field(stream, STEP, STORAGE));
        let conversion = match stage {
            Stage::BoxInt => W::Call(linker.wrapper_factory(Primitive::Int)),
            Stage::BoxLong => W::Call(linker.wrapper_factory(Primitive::Long)),
            Stage::BoxDouble => W::Call(linker.wrapper_factory(Primitive::Double)),
            Stage::WidenIntToLong => W::I64ExtendI32S,
            Stage::WidenIntToDouble => W::F64ConvertI32S,
            Stage::WidenLongToDouble => W::F64ConvertI64S,
            _ => {
                code.extend(field(stream, STEP, ARGUMENT));
                let (suffix, method) = if output.is_empty() {
                    (String::new(), "apply".to_owned())
                } else {
                    (format!("To{output}"), format!("applyAs{output}"))
                };
                W::Call(call(
                    &format!("java/util/function/{input}{suffix}Function"),
                    &method,
                    &format!("({arg}){result}"),
                    linker,
                )?)
            }
        };
        let forward = call(
            &format!("java/util/function/{output}Consumer"),
            "accept",
            &format!("({result})V"),
            linker,
        )?;
        code.extend([
            W::LocalGet(1),
            conversion,
            W::Call(forward),
            W::Return,
            W::End,
        ]);
    }
    for (stage, callback) in [(map, transform), (filter, test), (peek, action)] {
        pipeline::any_stage(OP, &[stage], code);
        code.extend(field(stream, STEP, ARGUMENT));
        code.extend([W::LocalGet(1), W::Call(callback)]);
        if stage == map {
            code.push(W::LocalSet(1));
        } else if stage == filter {
            code.extend([W::I32Eqz, W::If(BlockType::Empty), W::Return, W::End]);
        }
        code.push(W::End);
    }
    for stage in [skip, limit] {
        pipeline::any_stage(OP, &[stage], code);
        code.extend(field(stream, STEP, REMAINING));
        code.extend([W::I64Eqz, W::If(BlockType::Empty)]);
        if stage == limit {
            code.push(W::Return);
        }
        code.extend([W::Else, W::LocalGet(STEP), cast(stream)]);
        code.extend(field(stream, STEP, REMAINING));
        code.extend([
            W::I64Const(1),
            W::I64Sub,
            W::StructSet {
                struct_type_index: stream,
                field_index: REMAINING,
            },
        ]);
        if stage == skip {
            code.push(W::Return);
        } else {
            code.extend(field(stream, STEP, REMAINING));
            code.extend([W::I64Eqz, W::If(BlockType::Empty)]);
            cancel(terminal, stream, STEP, KEY, code);
            code.push(W::End);
        }
        code.extend([W::End, W::End]);
    }
    pipeline::any_stage(OP, &[take_while], code);
    code.extend(field(stream, STEP, POSITION));
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    code.extend(field(stream, STEP, ARGUMENT));
    code.extend([
        W::LocalGet(1),
        W::Call(test),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(write(stream, STEP, POSITION, W::I32Const(1)));
    cancel(terminal, stream, STEP, KEY, code);
    code.extend([W::Return, W::End, W::End]);
    pipeline::any_stage(OP, &[drop_while], code);
    code.extend(field(stream, STEP, REMAINING));
    code.extend([W::I64Eqz, W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(field(stream, STEP, ARGUMENT));
    code.extend([
        W::LocalGet(1),
        W::Call(test),
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    code.extend(write(stream, STEP, REMAINING, W::I64Const(0)));
    code.extend([W::End, W::End]);
    code.extend(field(stream, STEP, STORAGE));
    code.extend([W::LocalSet(STEP), W::Br(0), W::End, W::End]);
    code.extend(field(terminal, 0, STOP_WHEN));
    code.extend([
        W::I32Const(COUNT_ONLY),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(terminal),
    ]);
    code.extend(field(terminal, 0, ELEMENTS));
    code.extend([
        W::I64Const(1),
        W::I64Add,
        W::StructSet {
            struct_type_index: terminal,
            field_index: ELEMENTS,
        },
        W::Return,
        W::End,
    ]);
    if owner == ReferenceMultiTerminal {
        code.extend(field(terminal, 0, STOP_WHEN));
        code.extend([W::I32Const(APPEND_LIST), W::I32Eq, W::If(BlockType::Empty)]);
        code.extend(field(terminal, 0, CONTAINER));
        code.extend([
            W::LocalGet(1),
            W::Call(call(
                "java/util/ArrayList",
                "add",
                "(Ljava/lang/Object;)Z",
                linker,
            )?),
            W::Drop,
            W::Return,
            W::End,
        ]);
    }
    let (ty, descriptor) = element_type(owner);
    let accumulate = if owner == ReferenceMultiTerminal {
        call(
            BI_CONSUMER,
            "accept",
            "(Ljava/lang/Object;Ljava/lang/Object;)V",
            linker,
        )?
    } else {
        call(
            &format!("java/util/function/Obj{ty}Consumer"),
            "accept",
            &format!("(Ljava/lang/Object;{descriptor})V"),
            linker,
        )?
    };
    code.extend(field(terminal, 0, STOP_WHEN));
    code.extend([W::I32Const(COLLECT), W::I32Eq, W::If(BlockType::Empty)]);
    code.extend(field(terminal, 0, TEST));
    code.extend(field(terminal, 0, CONTAINER));
    code.extend([W::LocalGet(1), W::Call(accumulate), W::Return, W::End]);
    // Commit only after apply succeeds. If the mapper catches a callback
    // exception, its next emission must see the previous accumulator.
    let reduce = if owner == ReferenceMultiTerminal {
        call(
            BI_FUNCTION,
            "apply",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?
    } else {
        call(
            &format!("java/util/function/{ty}BinaryOperator"),
            &format!("applyAs{ty}"),
            &format!("({descriptor}{descriptor}){descriptor}"),
            linker,
        )?
    };
    code.extend(field(terminal, 0, STOP_WHEN));
    code.extend([W::I32Const(REDUCE), W::I32Eq, W::If(BlockType::Empty)]);
    code.extend(field(terminal, 0, DONE));
    code.push(W::If(BlockType::Empty));
    code.extend(field(terminal, 0, TEST));
    code.extend(field(terminal, 0, MATCHED_VALUE));
    code.extend([W::LocalGet(1), W::Call(reduce), W::LocalSet(1), W::End]);
    code.extend(write(terminal, 0, MATCHED_VALUE, W::LocalGet(1)));
    code.extend(write(terminal, 0, DONE, W::I32Const(1)));
    code.extend([W::Return, W::End]);
    // The mapper can still emit after cancellation. Each emission reaches
    // intermediate callbacks, but a completed terminal ignores the value.
    code.extend(field(terminal, 0, STOP_WHEN));
    code.extend([W::I32Const(FOR_EACH), W::I32Eq, W::If(BlockType::Empty)]);
    code.extend(field(terminal, 0, TEST));
    code.extend([W::LocalGet(1), W::Call(action), W::Return, W::End]);
    code.extend(field(terminal, 0, DONE));
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    code.extend(field(terminal, 0, TEST));
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(write(terminal, 0, MATCHED_VALUE, W::LocalGet(1)));
    code.push(W::Else);
    code.extend(field(terminal, 0, TEST));
    code.extend([W::LocalGet(1), W::Call(test)]);
    code.extend(field(terminal, 0, STOP_WHEN));
    code.extend([W::I32Ne, W::If(BlockType::Empty), W::Return, W::End, W::End]);
    code.extend(field(terminal, 0, SOURCE));
    code.extend([
        cast(stream),
        W::I32Const(1),
        W::StructSet {
            struct_type_index: stream,
            field_index: flat::TERMINAL_DONE,
        },
    ]);
    code.extend(write(terminal, 0, DONE, W::I32Const(1)));
    Ok(())
}

fn invoke<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    call(LongMapMultiConsumer.name(), "accept", ACCEPT, linker)
}

fn callback<R: Read + Seek>(adapter: Class, linker: &mut Linker<R>) -> Result<u32> {
    let (owner, descriptor) = match adapter {
        IntMultiMapper => (
            IntMapMultiConsumer.name(),
            "(ILjava/util/function/IntConsumer;)V",
        ),
        DoubleMultiMapper => (
            DoubleMapMultiConsumer.name(),
            "(DLjava/util/function/DoubleConsumer;)V",
        ),
        _ => (BI_CONSUMER, "(Ljava/lang/Object;Ljava/lang/Object;)V"),
    };
    call(owner, "accept", descriptor, linker)
}
