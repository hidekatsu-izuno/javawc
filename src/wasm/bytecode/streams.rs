//! Reference streams and collectors backed by WasmGC and Java callbacks.

mod collector;
mod long;
mod long_split;
mod long_statistics;
mod optional;
mod pipeline;
mod sort;
mod spliterator;
mod terminals;

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, MethodRef, PUBLIC, STATIC, VARARGS};

use super::{
    Body, arrays,
    boxing::Primitive,
    collections,
    documents::nonnull,
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
};

pub(super) use collector::CHARACTERISTICS;
pub(super) use pipeline::{Helper, collection_stream, iterator_stream};

const STREAM: &str = "()Ljava/util/stream/Stream;";
const BASE: &str = "()Ljava/util/stream/BaseStream;";
const ITERATOR: &str = "()Ljava/util/Iterator;";
const OPTIONAL: &str = "()Ljava/util/Optional;";
const OBJECT: &str = "()Ljava/lang/Object;";
const ARRAY: &str = "()[Ljava/lang/Object;";
const PREDICATE: &str = "java/util/function/Predicate";
const FUNCTION: &str = "java/util/function/Function";
const CONSUMER: &str = "java/util/function/Consumer";
const SUPPLIER: &str = "java/util/function/Supplier";
const BI_CONSUMER: &str = "java/util/function/BiConsumer";
const BI_FUNCTION: &str = "java/util/function/BiFunction";
const COLLECTION: &str = "java/util/Collection";
const ITER: &str = "java/util/Iterator";

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Base,
    Stream,
    LongStream,
    LongPipeline,
    LongBuilder,
    LongBuilderImpl,
    LongMapMultiConsumer,
    LongOutputBuffer,
    LongMultiFlatMapper,
    LongMultiTerminal,
    PrimitiveIterator,
    LongIterator,
    LongCursor,
    PrimitiveSpliterator,
    LongSpliterator,
    LongSplit,
    LongConcatSplit,
    DeferredLongSplit,
    LongSplitCapture,
    LongBoxedConsumer,
    LongInputClose,
    OptionalLong,
    OptionalDouble,
    LongSummaryStatistics,
    StreamSupport,
    Arrays,
    Pipeline,
    State,
    Cursor,
    SpliteratorCursor,
    CloseHandler,
    Collector,
    CollectorImpl,
    Collectors,
    Characteristics,
    CollectionSupplier,
    CollectionAccumulator,
    CollectionCombiner,
    IdentityFinisher,
    JoinSupplier,
    JoinAccumulator,
    JoinCombiner,
    JoinFinisher,
    GroupMapSupplier,
    GroupContainerFactory,
    GroupAccumulator,
    GroupCombiner,
    GroupFinisher,
    GroupValueFinisher,
    AdaptedAccumulator,
}

impl Class {
    pub const ALL: &[Self] = &[
        Self::Base,
        Self::Stream,
        Self::LongStream,
        Self::LongPipeline,
        Self::LongBuilder,
        Self::LongBuilderImpl,
        Self::LongMapMultiConsumer,
        Self::LongOutputBuffer,
        Self::LongMultiFlatMapper,
        Self::LongMultiTerminal,
        Self::PrimitiveIterator,
        Self::LongIterator,
        Self::LongCursor,
        Self::PrimitiveSpliterator,
        Self::LongSpliterator,
        Self::LongSplit,
        Self::LongConcatSplit,
        Self::DeferredLongSplit,
        Self::LongSplitCapture,
        Self::LongBoxedConsumer,
        Self::LongInputClose,
        Self::OptionalLong,
        Self::OptionalDouble,
        Self::LongSummaryStatistics,
        Self::StreamSupport,
        Self::Arrays,
        Self::Pipeline,
        Self::State,
        Self::Cursor,
        Self::SpliteratorCursor,
        Self::CloseHandler,
        Self::Collector,
        Self::CollectorImpl,
        Self::Collectors,
        Self::Characteristics,
        Self::CollectionSupplier,
        Self::CollectionAccumulator,
        Self::CollectionCombiner,
        Self::IdentityFinisher,
        Self::JoinSupplier,
        Self::JoinAccumulator,
        Self::JoinCombiner,
        Self::JoinFinisher,
        Self::GroupMapSupplier,
        Self::GroupContainerFactory,
        Self::GroupAccumulator,
        Self::GroupCombiner,
        Self::GroupFinisher,
        Self::GroupValueFinisher,
        Self::AdaptedAccumulator,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Base => "java/util/stream/BaseStream",
            Self::Stream => "java/util/stream/Stream",
            Self::LongStream => "java/util/stream/LongStream",
            Self::LongPipeline => "javawc/internal/LongStream",
            Self::LongBuilder => "java/util/stream/LongStream$Builder",
            Self::LongBuilderImpl => "javawc/internal/LongStreamBuilder",
            Self::LongMapMultiConsumer => "java/util/stream/LongStream$LongMapMultiConsumer",
            Self::LongOutputBuffer => "javawc/internal/LongStreamOutputBuffer",
            Self::LongMultiFlatMapper => "javawc/internal/LongMapMultiFlatMapper",
            Self::LongMultiTerminal => "javawc/internal/LongMapMultiTerminal",
            Self::PrimitiveIterator => "java/util/PrimitiveIterator",
            Self::LongIterator => "java/util/PrimitiveIterator$OfLong",
            Self::LongCursor => "javawc/internal/LongStreamIterator",
            Self::PrimitiveSpliterator => "java/util/Spliterator$OfPrimitive",
            Self::LongSpliterator => "java/util/Spliterator$OfLong",
            Self::LongSplit => "javawc/internal/LongStreamSpliterator",
            Self::LongConcatSplit => "java/util/stream/Streams$ConcatSpliterator$OfLong",
            Self::DeferredLongSplit => "javawc/internal/DeferredLongSpliterator",
            Self::LongSplitCapture => "javawc/internal/LongSpliteratorCapture",
            Self::LongBoxedConsumer => "javawc/internal/LongBoxedConsumer",
            Self::LongInputClose => "javawc/internal/LongStreamCloseHandler",
            Self::OptionalLong => "java/util/OptionalLong",
            Self::OptionalDouble => "java/util/OptionalDouble",
            Self::LongSummaryStatistics => "java/util/LongSummaryStatistics",
            Self::StreamSupport => "java/util/stream/StreamSupport",
            Self::Arrays => "java/util/Arrays",
            Self::Pipeline => "javawc/internal/ReferenceStream",
            Self::State => "javawc/internal/StreamState",
            Self::Cursor => "javawc/internal/StreamIterator",
            Self::SpliteratorCursor => "javawc/internal/SpliteratorIterator",
            Self::CloseHandler => "javawc/internal/StreamCloseHandler",
            Self::Collector => "java/util/stream/Collector",
            Self::CollectorImpl => "java/util/stream/Collectors$CollectorImpl",
            Self::Collectors => "java/util/stream/Collectors",
            Self::Characteristics => "java/util/stream/Collector$Characteristics",
            Self::CollectionSupplier => "javawc/internal/CollectorCollectionSupplier",
            Self::CollectionAccumulator => "javawc/internal/CollectorCollectionAccumulator",
            Self::CollectionCombiner => "javawc/internal/CollectorCollectionCombiner",
            Self::IdentityFinisher => "javawc/internal/CollectorIdentityFinisher",
            Self::JoinSupplier => "javawc/internal/CollectorJoinSupplier",
            Self::JoinAccumulator => "javawc/internal/CollectorJoinAccumulator",
            Self::JoinCombiner => "javawc/internal/CollectorJoinCombiner",
            Self::JoinFinisher => "javawc/internal/CollectorJoinFinisher",
            Self::GroupMapSupplier => "javawc/internal/CollectorGroupMapSupplier",
            Self::GroupContainerFactory => "javawc/internal/CollectorGroupContainerFactory",
            Self::GroupAccumulator => "javawc/internal/CollectorGroupAccumulator",
            Self::GroupCombiner => "javawc/internal/CollectorGroupCombiner",
            Self::GroupFinisher => "javawc/internal/CollectorGroupFinisher",
            Self::GroupValueFinisher => "javawc/internal/CollectorGroupValueFinisher",
            Self::AdaptedAccumulator => "javawc/internal/CollectorAdaptedAccumulator",
        }
    }

    pub fn is_interface(self) -> bool {
        matches!(
            self,
            Self::Base
                | Self::Stream
                | Self::LongStream
                | Self::LongBuilder
                | Self::LongMapMultiConsumer
                | Self::PrimitiveIterator
                | Self::LongIterator
                | Self::PrimitiveSpliterator
                | Self::LongSpliterator
                | Self::Collector
        )
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Base
            | Self::Stream
            | Self::LongStream
            | Self::LongBuilder
            | Self::LongMapMultiConsumer
            | Self::PrimitiveIterator
            | Self::LongIterator
            | Self::PrimitiveSpliterator
            | Self::LongSpliterator
            | Self::Collector => PUBLIC | ABSTRACT | INTERFACE,
            Self::Arrays | Self::Collectors | Self::LongSummaryStatistics => PUBLIC,
            Self::Characteristics => PUBLIC | FINAL | crate::java::classfile::ENUM,
            Self::StreamSupport | Self::OptionalLong | Self::OptionalDouble => PUBLIC | FINAL,
            _ => FINAL,
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::Characteristics => Builtin::Enum,
            _ => Builtin::Object,
        }
    }

    pub fn interfaces(self) -> Vec<Builtin> {
        let target = match self {
            Self::Base => Builtin::AutoCloseable,
            Self::Stream => Builtin::Streams(Self::Base),
            Self::LongStream => Builtin::Streams(Self::Base),
            Self::LongPipeline => Builtin::Streams(Self::LongStream),
            Self::LongBuilderImpl => Builtin::Streams(Self::LongBuilder),
            Self::PrimitiveIterator => Builtin::Collections(collections::Class::Iterator),
            Self::LongIterator => Builtin::Streams(Self::PrimitiveIterator),
            Self::LongCursor => Builtin::Streams(Self::LongIterator),
            Self::PrimitiveSpliterator => Builtin::Collections(collections::Class::Spliterator),
            Self::LongSpliterator => Builtin::Streams(Self::PrimitiveSpliterator),
            Self::LongSplit | Self::LongConcatSplit | Self::DeferredLongSplit => {
                Builtin::Streams(Self::LongSpliterator)
            }
            Self::LongSplitCapture
            | Self::LongBoxedConsumer
            | Self::LongBuilder
            | Self::LongOutputBuffer
            | Self::LongMultiTerminal => {
                Builtin::Sam(super::sam::Sam::by_name("java/util/function/LongConsumer").unwrap())
            }
            Self::LongMultiFlatMapper => {
                Builtin::Sam(super::sam::Sam::by_name("java/util/function/LongFunction").unwrap())
            }
            Self::LongInputClose => Builtin::Sam(super::sam::RUNNABLE),
            Self::LongSummaryStatistics => {
                return [
                    "java/util/function/LongConsumer",
                    "java/util/function/IntConsumer",
                ]
                .into_iter()
                .map(|name| Builtin::Sam(super::sam::Sam::by_name(name).unwrap()))
                .collect();
            }
            Self::Pipeline => Builtin::Streams(Self::Stream),
            Self::Cursor => Builtin::Collections(collections::Class::Iterator),
            Self::SpliteratorCursor => {
                return vec![
                    Builtin::Collections(collections::Class::Iterator),
                    Builtin::Sam(super::sam::CONSUMER),
                ];
            }
            Self::CollectorImpl => Builtin::Streams(Self::Collector),
            Self::CollectionSupplier | Self::JoinSupplier | Self::GroupMapSupplier => {
                Builtin::Sam(super::sam::Sam::by_name(SUPPLIER).unwrap())
            }
            Self::CollectionAccumulator
            | Self::JoinAccumulator
            | Self::GroupAccumulator
            | Self::AdaptedAccumulator => {
                Builtin::Sam(super::sam::Sam::by_name(BI_CONSUMER).unwrap())
            }
            Self::CollectionCombiner | Self::JoinCombiner | Self::GroupCombiner => {
                Builtin::Sam(super::sam::Sam::by_name("java/util/function/BinaryOperator").unwrap())
            }
            Self::IdentityFinisher
            | Self::JoinFinisher
            | Self::GroupContainerFactory
            | Self::GroupFinisher => Builtin::Sam(super::sam::Sam::by_name(FUNCTION).unwrap()),
            Self::GroupValueFinisher => {
                Builtin::Sam(super::sam::Sam::by_name(BI_FUNCTION).unwrap())
            }
            _ => return Vec::new(),
        };
        vec![target]
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::Pipeline => pipeline::FIELDS,
            Self::State => &[PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD, ValType::I32],
            Self::CloseHandler => &[PAYLOAD, PAYLOAD],
            Self::Cursor | Self::LongPipeline | Self::LongCursor => &[PAYLOAD],
            Self::LongSplit | Self::LongBoxedConsumer | Self::LongInputClose => &[PAYLOAD],
            Self::LongConcatSplit => &[PAYLOAD, PAYLOAD, ValType::I32],
            Self::LongBuilderImpl | Self::LongOutputBuffer => &[PAYLOAD, ValType::I32],
            Self::LongMultiFlatMapper => &[PAYLOAD],
            Self::LongMultiTerminal => &[PAYLOAD, ValType::I32, ValType::I32, ValType::I64],
            Self::DeferredLongSplit => &[PAYLOAD; 2],
            Self::LongSplitCapture => &[ValType::I64],
            Self::OptionalLong => &[ValType::I32, ValType::I64],
            Self::OptionalDouble => &[ValType::I32, ValType::F64],
            Self::LongSummaryStatistics => &[ValType::I64; 4],
            Self::SpliteratorCursor => spliterator::FIELDS,
            Self::CollectorImpl => &[PAYLOAD; 5],
            Self::CollectionSupplier => &[ValType::I32],
            Self::JoinSupplier => &[ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD],
            Self::JoinAccumulator | Self::JoinCombiner | Self::JoinFinisher => &[ValType::I32],
            Self::GroupAccumulator => &[PAYLOAD; 3],
            Self::AdaptedAccumulator => &[ValType::I32, PAYLOAD, PAYLOAD],
            Self::GroupContainerFactory
            | Self::GroupCombiner
            | Self::GroupFinisher
            | Self::GroupValueFinisher => &[PAYLOAD],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Abstract(u16),
    ArrayList,
    ArraySource(bool),
    ArrayToString(Option<Primitive>),
    ArrayCopy(arrays::resize::Method),
    ArrayContent(arrays::content::Method),
    Empty,
    One(bool),
    Generate,
    Stage(pipeline::Stage),
    SetParallel(bool),
    Unordered,
    IsParallel,
    OnClose,
    Close,
    Iterator,
    HasNext,
    Next,
    Spliterator(spliterator::Method),
    Terminal(terminals::Terminal),
    Collector(collector::Method),
    Long(long::Method),
    LongSplit(long_split::Method),
    Optional(optional::Method),
    LongStatistics(long_statistics::Method),
}

use Class::*;
use pipeline::Stage;
use terminals::Terminal;

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Arrays, "asList", "([Ljava/lang/Object;)Ljava/util/List;") => Self::ArrayList,
        (Arrays, "stream", "([Ljava/lang/Object;)Ljava/util/stream/Stream;") => Self::ArraySource(false),
        (Arrays, "stream", "([Ljava/lang/Object;II)Ljava/util/stream/Stream;") => Self::ArraySource(true),
        (Arrays, "toString", "([Ljava/lang/Object;)Ljava/lang/String;") => Self::ArrayToString(None),
        (Arrays, "toString", "([Z)Ljava/lang/String;") => Self::ArrayToString(Some(Primitive::Boolean)),
        (Arrays, "toString", "([B)Ljava/lang/String;") => Self::ArrayToString(Some(Primitive::Byte)),
        (Arrays, "toString", "([S)Ljava/lang/String;") => Self::ArrayToString(Some(Primitive::Short)),
        (Arrays, "toString", "([C)Ljava/lang/String;") => Self::ArrayToString(Some(Primitive::Char)),
        (Arrays, "toString", "([I)Ljava/lang/String;") => Self::ArrayToString(Some(Primitive::Int)),
        (Arrays, "toString", "([J)Ljava/lang/String;") => Self::ArrayToString(Some(Primitive::Long)),
        (Arrays, "toString", "([F)Ljava/lang/String;") => Self::ArrayToString(Some(Primitive::Float)),
        (Arrays, "toString", "([D)Ljava/lang/String;") => Self::ArrayToString(Some(Primitive::Double)),
        (Stream, "empty", STREAM) => Self::Empty,
        (Stream, "of", "(Ljava/lang/Object;)Ljava/util/stream/Stream;") => Self::One(false),
        (Stream, "of", "([Ljava/lang/Object;)Ljava/util/stream/Stream;") => Self::ArraySource(false),
        (Stream, "ofNullable", "(Ljava/lang/Object;)Ljava/util/stream/Stream;") => Self::One(true),
        (Stream, "generate", "(Ljava/util/function/Supplier;)Ljava/util/stream/Stream;") => Self::Generate,
        (StreamSupport, "stream", "(Ljava/util/Spliterator;Z)Ljava/util/stream/Stream;") => Self::Spliterator(spliterator::Method::Stream),
        (Base, "iterator", ITERATOR) => Self::Abstract(8),
        (Base, "spliterator", "()Ljava/util/Spliterator;") => Self::Abstract(8),
        (Base, "sequential" | "parallel" | "unordered", BASE) => Self::Abstract(8),
        (Base, "isParallel", "()Z") => Self::Abstract(8),
        (Base, "close", "()V") => Self::Abstract(8),
        (Base, "onClose", "(Ljava/lang/Runnable;)Ljava/util/stream/BaseStream;") => Self::Abstract(8),
        (Pipeline, "iterator", ITERATOR) => Self::Iterator,
        (Pipeline, "sequential" | "parallel", BASE) => Self::SetParallel(name == "parallel"),
        (Pipeline, "unordered", BASE) => Self::Unordered,
        (Pipeline, "isParallel", "()Z") => Self::IsParallel,
        (Pipeline, "close", "()V") => Self::Close,
        (Pipeline, "onClose", "(Ljava/lang/Runnable;)Ljava/util/stream/BaseStream;") => Self::OnClose,
        (Cursor, "hasNext", "()Z") => Self::HasNext,
        (Cursor, "next", OBJECT) => Self::Next,
        (SpliteratorCursor, "hasNext", "()Z") => Self::Spliterator(spliterator::Method::HasNext),
        (SpliteratorCursor, "next", OBJECT) => Self::Spliterator(spliterator::Method::Next),
        (SpliteratorCursor, "accept", "(Ljava/lang/Object;)V") => Self::Spliterator(spliterator::Method::Accept),
        (Stream | Pipeline, "filter", "(Ljava/util/function/Predicate;)Ljava/util/stream/Stream;") => Self::Stage(Stage::Filter),
        (Stream | Pipeline, "map", "(Ljava/util/function/Function;)Ljava/util/stream/Stream;") => Self::Stage(Stage::Map),
        (Stream | Pipeline, "peek", "(Ljava/util/function/Consumer;)Ljava/util/stream/Stream;") => Self::Stage(Stage::Peek),
        (Stream | Pipeline, "limit", "(J)Ljava/util/stream/Stream;") => Self::Stage(Stage::Limit),
        (Stream | Pipeline, "skip", "(J)Ljava/util/stream/Stream;") => Self::Stage(Stage::Skip),
        (Stream | Pipeline, "distinct", STREAM) => Self::Stage(Stage::Distinct),
        (Stream | Pipeline, "flatMap", "(Ljava/util/function/Function;)Ljava/util/stream/Stream;") => Self::Stage(Stage::FlatMap),
        (Stream | Pipeline, "sorted", STREAM) => Self::Stage(Stage::SortNatural),
        (Stream | Pipeline, "sorted", "(Ljava/util/Comparator;)Ljava/util/stream/Stream;") => Self::Stage(Stage::Sort),
        (Stream | Pipeline, "takeWhile", "(Ljava/util/function/Predicate;)Ljava/util/stream/Stream;") => Self::Stage(Stage::TakeWhile),
        (Stream | Pipeline, "dropWhile", "(Ljava/util/function/Predicate;)Ljava/util/stream/Stream;") => Self::Stage(Stage::DropWhile),
        (Stream | Pipeline, "count", "()J") => Self::Terminal(Terminal::Count),
        (Stream | Pipeline, "findFirst" | "findAny", OPTIONAL) => Self::Terminal(Terminal::Find),
        (Stream | Pipeline, "anyMatch" | "allMatch" | "noneMatch", "(Ljava/util/function/Predicate;)Z") => Self::Terminal(Terminal::Match(name == "allMatch", name == "anyMatch")),
        (Stream | Pipeline, "forEach" | "forEachOrdered", "(Ljava/util/function/Consumer;)V") => Self::Terminal(Terminal::ForEach),
        (Stream | Pipeline, "toArray", ARRAY) => Self::Terminal(Terminal::ToArray),
        (Stream | Pipeline, "toList", "()Ljava/util/List;") => Self::Terminal(Terminal::ToList),
        (Stream | Pipeline, "reduce", "(Ljava/util/function/BinaryOperator;)Ljava/util/Optional;") => Self::Terminal(Terminal::Reduce(false)),
        (Stream | Pipeline, "reduce", "(Ljava/lang/Object;Ljava/util/function/BinaryOperator;)Ljava/lang/Object;") => Self::Terminal(Terminal::Reduce(true)),
        (Stream | Pipeline, "collect", "(Ljava/util/stream/Collector;)Ljava/lang/Object;") => Self::Terminal(Terminal::Collect(true)),
        (Stream | Pipeline, "collect", "(Ljava/util/function/Supplier;Ljava/util/function/BiConsumer;Ljava/util/function/BiConsumer;)Ljava/lang/Object;") => Self::Terminal(Terminal::Collect(false)),
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        let method = Self::operation(class, name, descriptor)
            .or_else(|| {
                if class == Arrays {
                    arrays::resize::Method::find(name, descriptor)
                        .map(Self::ArrayCopy)
                        .or_else(|| {
                            arrays::content::Method::find(name, descriptor).map(Self::ArrayContent)
                        })
                } else {
                    None
                }
            })
            .or_else(|| collector::Method::find(class, name, descriptor).map(Self::Collector))
            .or_else(|| long::Method::find(class, name, descriptor).map(Self::Long))
            .or_else(|| long_split::Method::operation(class, name, descriptor).map(Self::LongSplit))
            .or_else(|| optional::Method::find(class, name, descriptor).map(Self::Optional))
            .or_else(|| {
                long_statistics::Method::operation(class, name, descriptor)
                    .map(Self::LongStatistics)
            })?;
        Some(
            if class == Stream && matches!(method, Self::Stage(_) | Self::Terminal(_)) {
                Self::Abstract(method.since())
            } else {
                method
            },
        )
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(collector::Method::operation_signatures(class))
            .chain(long::Method::operation_signatures(class))
            .chain(long_split::Method::operation_signatures(class))
            .chain(optional::Method::operation_signatures(class))
            .chain(long_statistics::Method::operation_signatures(class))
            .chain(
                (class == Arrays)
                    .then(arrays::resize::Method::signatures)
                    .into_iter()
                    .flatten(),
            )
            .chain(
                (class == Arrays)
                    .then(arrays::content::Method::signatures)
                    .into_iter()
                    .flatten(),
            )
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract(_) => ABSTRACT,
                Self::ArrayList => STATIC | VARARGS,
                Self::ArraySource(_)
                | Self::ArrayToString(_)
                | Self::ArrayCopy(_)
                | Self::ArrayContent(_)
                | Self::Empty
                | Self::One(_)
                | Self::Spliterator(spliterator::Method::Stream)
                | Self::Generate => STATIC,
                Self::Collector(method) => method.flags(),
                Self::Long(method) => method.flags(),
                Self::LongSplit(method) => method.flags(),
                Self::Optional(method) => method.flags(),
                Self::LongStatistics(method) => method.flags(),
                _ => 0,
            }
    }

    pub fn since(self) -> u16 {
        match self {
            Self::Abstract(release) => release,
            Self::One(true) | Self::Stage(Stage::TakeWhile | Stage::DropWhile) => 9,
            Self::Terminal(Terminal::ToList) => 16,
            Self::Collector(method) => method.since(),
            Self::Long(method) => method.since(),
            Self::Optional(method) => method.since(),
            Self::LongStatistics(method) => method.since(),
            Self::ArrayContent(method) => method.since(),
            _ => 8,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Abstract(_) => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::ArrayList => {
                collections::array_list(linker, &mut code);
                Vec::new()
            }
            Self::ArraySource(range) => pipeline::array_source(range, linker, &mut code)?,
            Self::ArrayToString(primitive) => arrays::to_string(primitive, linker, &mut code)?,
            Self::ArrayCopy(operation) => operation.emit(linker, &mut code)?,
            Self::ArrayContent(operation) => operation.emit(linker, &mut code)?,
            Self::Empty | Self::One(_) => pipeline::stream_of(self, linker, &mut code)?,
            Self::Generate => {
                nonnull(0, linker, &mut code);
                pipeline::source(
                    Stage::Generate,
                    W::LocalGet(0),
                    W::I32Const(0),
                    W::I32Const(0),
                    linker,
                    &mut code,
                );
                Vec::new()
            }
            Self::Stage(stage) => pipeline::append(stage, linker, &mut code),
            Self::Terminal(terminal) => return terminal.emit(linker, code),
            Self::Collector(method) => return method.emit(linker, code),
            Self::Long(method) => return method.emit(linker, code),
            Self::LongSplit(method) => return method.emit(linker, code),
            Self::Optional(method) => return method.emit(linker, code),
            Self::LongStatistics(method) => return method.emit(linker, code),
            Self::SetParallel(parallel) => {
                pipeline::set_parallel(0, W::I32Const(i32::from(parallel)), linker, &mut code);
                code.push(W::LocalGet(0));
                Vec::new()
            }
            Self::Unordered => {
                code.push(W::LocalGet(0));
                Vec::new()
            }
            Self::IsParallel => {
                pipeline::is_parallel(linker, &mut code);
                Vec::new()
            }
            Self::Spliterator(method) => method.emit(linker, &mut code)?,
            Self::Close => {
                code.extend([W::LocalGet(0), W::Call(linker.stream_helper(Helper::Close))]);
                Vec::new()
            }
            Self::OnClose => pipeline::on_close(linker, &mut code),
            Self::Iterator => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.stream_helper(Helper::Claim)),
                    W::LocalGet(0),
                ]);
                code.push(W::StructNew(instance(Cursor, linker)));
                Vec::new()
            }
            Self::HasNext | Self::Next => {
                code.extend(field(instance(Cursor, linker), 0, 0));
                let helper = if matches!(self, Self::Next) {
                    Helper::Take
                } else {
                    Helper::HasNext
                };
                code.push(W::Call(linker.stream_helper(helper)));
                if matches!(self, Self::Next) {
                    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::NoSuchElementException),
                    ));
                    code.push(W::End);
                    code.extend(field(instance(Cursor, linker), 0, 0));
                    code.extend(pipeline::current(instance(Pipeline, linker)));
                }
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn instance<R: Read + Seek>(class: Class, linker: &mut Linker<R>) -> u32 {
    linker.builtin_instance(Builtin::Streams(class))
}

fn field(class: u32, local: u32, slot: u32) -> [W<'static>; 3] {
    [
        W::LocalGet(local),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index: slot,
        },
    ]
}

fn write(class: u32, local: u32, slot: u32, value: W<'static>) -> [W<'static>; 4] {
    [
        W::LocalGet(local),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: slot,
        },
    ]
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn call<R: Read + Seek>(
    owner: &str,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let class = linker.classes.load(owner)?;
    let reference = MethodRef {
        class: owner.into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker
        .virtual_call(0, &reference, linker.classes.is_interface(class))?
        .0)
}

fn construct<R: Read + Seek>(
    class: collections::Class,
    linker: &mut Linker<R>,
) -> Result<(u32, u32)> {
    let owner = linker.builtin_instance(Builtin::Collections(class));
    let reference = MethodRef {
        class: class.name().into(),
        name: "<init>".into(),
        descriptor: "()V".into(),
    };
    let initialize = linker
        .construct(owner, &reference, owner, owner)?
        .context("missing collection constructor")?;
    Ok((owner, initialize))
}

fn references<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    linker.classes.load("[Ljava/lang/Object;")?;
    Ok(linker
        .classes
        .reference_array()
        .expect("reference array storage"))
}
