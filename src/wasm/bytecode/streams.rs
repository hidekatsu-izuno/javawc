//! Reference streams and collectors backed by WasmGC and Java callbacks.

mod collector;
mod double;
mod double_statistics;
mod int;
mod long;
mod long_iterator_defaults;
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

pub(super) use collector::{CHARACTERISTICS, function_chain};
pub(super) use int::string_stream;
pub(super) use pipeline::{Helper, collection_stream, iterator_stream};

pub(super) const SUPPLIED_STREAM: &str =
    "(Ljava/util/function/Supplier;IZ)Ljava/util/stream/Stream;";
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
    IntStream,
    DoubleStream,
    IntPipeline,
    DoublePipeline,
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
    DeferredReferenceSplit,
    DeferredLongSplit,
    LongSplitCapture,
    LongBoxedConsumer,
    LongInputClose,
    OptionalInt,
    OptionalLong,
    OptionalDouble,
    LongSummaryStatistics,
    DoubleSummaryStatistics,
    StreamSupport,
    Arrays,
    Pipeline,
    State,
    Cursor,
    SpliteratorCursor,
    ReferenceSplit,
    ReferenceConcatSplit,
    ReferenceConcatClose,
    CloseHandler,
    Collector,
    CollectorImpl,
    Collectors,
    Characteristics,
    CollectionSupplier,
    CollectionAccumulator,
    CollectionCombiner,
    IdentityFinisher,
    ChainedFunction,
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
    UniqueMapAccumulator,
    MergingMapAccumulator,
    UniqueMapCombiner,
    DuplicateMapValueMerger,
}

impl Class {
    pub const ALL: &[Self] = &[
        Self::Base,
        Self::Stream,
        Self::LongStream,
        Self::IntStream,
        Self::DoubleStream,
        Self::IntPipeline,
        Self::DoublePipeline,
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
        Self::DeferredReferenceSplit,
        Self::DeferredLongSplit,
        Self::LongSplitCapture,
        Self::LongBoxedConsumer,
        Self::LongInputClose,
        Self::OptionalInt,
        Self::OptionalLong,
        Self::OptionalDouble,
        Self::LongSummaryStatistics,
        Self::DoubleSummaryStatistics,
        Self::StreamSupport,
        Self::Arrays,
        Self::Pipeline,
        Self::State,
        Self::Cursor,
        Self::SpliteratorCursor,
        Self::ReferenceSplit,
        Self::ReferenceConcatSplit,
        Self::ReferenceConcatClose,
        Self::CloseHandler,
        Self::Collector,
        Self::CollectorImpl,
        Self::Collectors,
        Self::Characteristics,
        Self::CollectionSupplier,
        Self::CollectionAccumulator,
        Self::CollectionCombiner,
        Self::IdentityFinisher,
        Self::ChainedFunction,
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
        Self::UniqueMapAccumulator,
        Self::MergingMapAccumulator,
        Self::UniqueMapCombiner,
        Self::DuplicateMapValueMerger,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Base => "java/util/stream/BaseStream",
            Self::Stream => "java/util/stream/Stream",
            Self::LongStream => "java/util/stream/LongStream",
            Self::IntStream => "java/util/stream/IntStream",
            Self::DoubleStream => "java/util/stream/DoubleStream",
            Self::IntPipeline => "javawc/internal/IntStream",
            Self::DoublePipeline => "javawc/internal/DoubleStream",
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
            Self::DeferredReferenceSplit => {
                "java/util/stream/StreamSpliterators$DelegatingSpliterator"
            }
            Self::DeferredLongSplit => {
                "java/util/stream/StreamSpliterators$DelegatingSpliterator$OfLong"
            }
            Self::LongSplitCapture => "javawc/internal/LongSpliteratorCapture",
            Self::LongBoxedConsumer => "javawc/internal/LongBoxedConsumer",
            Self::LongInputClose => "javawc/internal/LongStreamCloseHandler",
            Self::OptionalInt => "java/util/OptionalInt",
            Self::OptionalLong => "java/util/OptionalLong",
            Self::OptionalDouble => "java/util/OptionalDouble",
            Self::LongSummaryStatistics => "java/util/LongSummaryStatistics",
            Self::DoubleSummaryStatistics => "java/util/DoubleSummaryStatistics",
            Self::StreamSupport => "java/util/stream/StreamSupport",
            Self::Arrays => "java/util/Arrays",
            Self::Pipeline => "javawc/internal/ReferenceStream",
            Self::State => "javawc/internal/StreamState",
            Self::Cursor => "javawc/internal/StreamIterator",
            Self::SpliteratorCursor => "javawc/internal/SpliteratorIterator",
            Self::ReferenceSplit => "java/util/stream/StreamSpliterators$WrappingSpliterator",
            Self::ReferenceConcatSplit => "java/util/stream/Streams$ConcatSpliterator$OfRef",
            Self::ReferenceConcatClose => "javawc/internal/ReferenceStreamConcatClose",
            Self::CloseHandler => "javawc/internal/StreamCloseHandler",
            Self::Collector => "java/util/stream/Collector",
            Self::CollectorImpl => "java/util/stream/Collectors$CollectorImpl",
            Self::Collectors => "java/util/stream/Collectors",
            Self::Characteristics => "java/util/stream/Collector$Characteristics",
            Self::CollectionSupplier => "javawc/internal/CollectorCollectionSupplier",
            Self::CollectionAccumulator => "javawc/internal/CollectorCollectionAccumulator",
            Self::CollectionCombiner => "javawc/internal/CollectorCollectionCombiner",
            Self::IdentityFinisher => "javawc/internal/CollectorIdentityFinisher",
            Self::ChainedFunction => "javawc/internal/ChainedFunction",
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
            Self::UniqueMapAccumulator => "javawc/internal/CollectorUniqueMapAccumulator",
            Self::MergingMapAccumulator => "javawc/internal/CollectorMergingMapAccumulator",
            Self::UniqueMapCombiner => "javawc/internal/CollectorUniqueMapCombiner",
            Self::DuplicateMapValueMerger => "javawc/internal/CollectorDuplicateMapValueMerger",
        }
    }

    pub fn is_interface(self) -> bool {
        matches!(
            self,
            Self::Base
                | Self::Stream
                | Self::LongStream
                | Self::IntStream
                | Self::DoubleStream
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
            | Self::IntStream
            | Self::DoubleStream
            | Self::LongBuilder
            | Self::LongMapMultiConsumer
            | Self::PrimitiveIterator
            | Self::LongIterator
            | Self::PrimitiveSpliterator
            | Self::LongSpliterator
            | Self::Collector => PUBLIC | ABSTRACT | INTERFACE,
            Self::Arrays
            | Self::Collectors
            | Self::LongSummaryStatistics
            | Self::DoubleSummaryStatistics => PUBLIC,
            Self::Characteristics => PUBLIC | FINAL | crate::java::classfile::ENUM,
            Self::StreamSupport | Self::OptionalInt | Self::OptionalLong | Self::OptionalDouble => {
                PUBLIC | FINAL
            }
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
            Self::IntStream => Builtin::Streams(Self::Base),
            Self::DoubleStream => Builtin::Streams(Self::Base),
            Self::IntPipeline => Builtin::Streams(Self::IntStream),
            Self::DoublePipeline => Builtin::Streams(Self::DoubleStream),
            Self::LongPipeline => Builtin::Streams(Self::LongStream),
            Self::LongBuilderImpl => Builtin::Streams(Self::LongBuilder),
            Self::PrimitiveIterator => Builtin::Collections(collections::Class::Iterator),
            Self::LongIterator => Builtin::Streams(Self::PrimitiveIterator),
            Self::LongCursor => Builtin::Streams(Self::LongIterator),
            Self::PrimitiveSpliterator => Builtin::Collections(collections::Class::Spliterator),
            Self::ReferenceSplit | Self::ReferenceConcatSplit | Self::DeferredReferenceSplit => {
                Builtin::Collections(collections::Class::Spliterator)
            }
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
            Self::LongInputClose | Self::ReferenceConcatClose => Builtin::Sam(super::sam::RUNNABLE),
            Self::LongSummaryStatistics => {
                return [
                    "java/util/function/LongConsumer",
                    "java/util/function/IntConsumer",
                ]
                .into_iter()
                .map(|name| Builtin::Sam(super::sam::Sam::by_name(name).unwrap()))
                .collect();
            }
            Self::DoubleSummaryStatistics => {
                Builtin::Sam(super::sam::Sam::by_name("java/util/function/DoubleConsumer").unwrap())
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
            | Self::AdaptedAccumulator
            | Self::UniqueMapAccumulator
            | Self::MergingMapAccumulator => {
                Builtin::Sam(super::sam::Sam::by_name(BI_CONSUMER).unwrap())
            }
            Self::CollectionCombiner
            | Self::JoinCombiner
            | Self::GroupCombiner
            | Self::UniqueMapCombiner
            | Self::DuplicateMapValueMerger => {
                Builtin::Sam(super::sam::Sam::by_name("java/util/function/BinaryOperator").unwrap())
            }
            Self::IdentityFinisher
            | Self::ChainedFunction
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
            Self::CloseHandler | Self::ReferenceConcatClose => &[PAYLOAD, PAYLOAD],
            Self::Cursor
            | Self::LongPipeline
            | Self::LongCursor
            | Self::IntPipeline
            | Self::DoublePipeline => &[PAYLOAD],
            Self::LongSplit | Self::LongBoxedConsumer | Self::LongInputClose => &[PAYLOAD],
            Self::LongConcatSplit | Self::ReferenceConcatSplit => &[PAYLOAD, PAYLOAD, ValType::I32],
            Self::ReferenceSplit => spliterator::VIEW_FIELDS,
            Self::LongBuilderImpl | Self::LongOutputBuffer => &[PAYLOAD, ValType::I32],
            Self::LongMultiFlatMapper => &[PAYLOAD],
            Self::LongMultiTerminal => &[PAYLOAD, ValType::I32, ValType::I32, ValType::I64],
            Self::DeferredLongSplit | Self::DeferredReferenceSplit => &[PAYLOAD; 2],
            Self::LongSplitCapture => &[ValType::I64],
            Self::OptionalInt => &[ValType::I32, ValType::I32],
            Self::OptionalLong => &[ValType::I32, ValType::I64],
            Self::OptionalDouble => &[ValType::I32, ValType::F64],
            Self::LongSummaryStatistics => &[ValType::I64; 4],
            Self::DoubleSummaryStatistics => double_statistics::FIELDS,
            Self::SpliteratorCursor => spliterator::FIELDS,
            Self::CollectorImpl => &[PAYLOAD; 5],
            Self::ChainedFunction => &[PAYLOAD; 2],
            Self::CollectionSupplier => &[ValType::I32],
            Self::JoinSupplier => &[ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD],
            Self::JoinAccumulator | Self::JoinCombiner | Self::JoinFinisher => &[ValType::I32],
            Self::GroupAccumulator | Self::MergingMapAccumulator => &[PAYLOAD; 3],
            Self::UniqueMapAccumulator => &[PAYLOAD; 2],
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
    DeepArrayText,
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
    Int(int::Method),
    Double(double::Method),
    LongIterator(long_iterator_defaults::Method),
    LongSplit(long_split::Method),
    Optional(optional::Method),
    LongStatistics(long_statistics::Method),
    DoubleStatistics(double_statistics::Method),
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
        (Arrays, "deepToString", "([Ljava/lang/Object;)Ljava/lang/String;") => Self::DeepArrayText,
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
        (Stream, "concat", "(Ljava/util/stream/Stream;Ljava/util/stream/Stream;)Ljava/util/stream/Stream;") => Self::Spliterator(spliterator::Method::Concat),
        (StreamSupport, "stream", SUPPLIED_STREAM) => Self::Spliterator(spliterator::Method::Supplied),
        (DeferredReferenceSplit, "tryAdvance", "(Ljava/util/function/Consumer;)Z") => Self::Spliterator(spliterator::Method::Delegate("tryAdvance", "(Ljava/util/function/Consumer;)Z")),
        (DeferredReferenceSplit, "forEachRemaining", "(Ljava/util/function/Consumer;)V") => Self::Spliterator(spliterator::Method::Delegate("forEachRemaining", "(Ljava/util/function/Consumer;)V")),
        (DeferredReferenceSplit, "trySplit", "()Ljava/util/Spliterator;") => Self::Spliterator(spliterator::Method::Delegate("trySplit", "()Ljava/util/Spliterator;")),
        (DeferredReferenceSplit, "getExactSizeIfKnown", "()J") => Self::Spliterator(spliterator::Method::Delegate("getExactSizeIfKnown", "()J")),
        (DeferredReferenceSplit | DeferredLongSplit, "toString", "()Ljava/lang/String;") => Self::Spliterator(spliterator::Method::DelegateText(class)),
        (DeferredReferenceSplit, "estimateSize", "()J") => Self::Spliterator(spliterator::Method::Delegate("estimateSize", "()J")),
        (DeferredReferenceSplit, "characteristics", "()I") => Self::Spliterator(spliterator::Method::Delegate("characteristics", "()I")),
        (DeferredReferenceSplit, "getComparator", "()Ljava/util/Comparator;") => Self::Spliterator(spliterator::Method::Delegate("getComparator", "()Ljava/util/Comparator;")),
        (StreamSupport, "stream", "(Ljava/util/Spliterator;Z)Ljava/util/stream/Stream;") => Self::Spliterator(spliterator::Method::Stream),
        (Base, "iterator", ITERATOR) => Self::Abstract(8),
        (Base, "spliterator", "()Ljava/util/Spliterator;") => Self::Abstract(8),
        (Base, "sequential" | "parallel" | "unordered", BASE) => Self::Abstract(8),
        (Base, "isParallel", "()Z") => Self::Abstract(8),
        (Base, "close", "()V") => Self::Abstract(8),
        (Base, "onClose", "(Ljava/lang/Runnable;)Ljava/util/stream/BaseStream;") => Self::Abstract(8),
        (Pipeline, "iterator", ITERATOR) => Self::Iterator,
        (Pipeline, "spliterator", "()Ljava/util/Spliterator;") => Self::Spliterator(spliterator::Method::View),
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
        (ReferenceSplit, "tryAdvance", "(Ljava/util/function/Consumer;)Z") => Self::Spliterator(spliterator::Method::Advance(false)),
        (ReferenceSplit, "forEachRemaining", "(Ljava/util/function/Consumer;)V") => Self::Spliterator(spliterator::Method::Advance(true)),
        (ReferenceSplit, "estimateSize", "()J") => Self::Spliterator(spliterator::Method::Estimate),
        (ReferenceSplit, "characteristics", "()I") => Self::Spliterator(spliterator::Method::Flags),
        (ReferenceSplit, "trySplit", "()Ljava/util/Spliterator;") => Self::Spliterator(spliterator::Method::Split),
        (ReferenceSplit, "getComparator", "()Ljava/util/Comparator;") => Self::Spliterator(spliterator::Method::Comparator),
        (ReferenceConcatSplit, "tryAdvance", "(Ljava/util/function/Consumer;)Z") => Self::Spliterator(spliterator::Method::ConcatAdvance(false)),
        (ReferenceConcatSplit, "forEachRemaining", "(Ljava/util/function/Consumer;)V") => Self::Spliterator(spliterator::Method::ConcatAdvance(true)),
        (ReferenceConcatSplit, "estimateSize", "()J") => Self::Spliterator(spliterator::Method::ConcatEstimate),
        (ReferenceConcatSplit, "characteristics", "()I") => Self::Spliterator(spliterator::Method::ConcatFlags),
        (ReferenceConcatSplit, "trySplit", "()Ljava/util/Spliterator;") => Self::Spliterator(spliterator::Method::ConcatSplit),
        (ReferenceConcatSplit, "getComparator", "()Ljava/util/Comparator;") => Self::Spliterator(spliterator::Method::ConcatComparator),
        (ReferenceConcatClose, "run", "()V") => Self::Spliterator(spliterator::Method::ConcatClose),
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
        (Stream | Pipeline, "toArray", "(Ljava/util/function/IntFunction;)[Ljava/lang/Object;") => Self::Terminal(Terminal::TypedArray),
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
            .or_else(|| int::Method::operation(class, name, descriptor).map(Self::Int))
            .or_else(|| double::Method::operation(class, name, descriptor).map(Self::Double))
            .or_else(|| {
                long_iterator_defaults::Method::operation(class, name, descriptor)
                    .map(Self::LongIterator)
            })
            .or_else(|| long_split::Method::operation(class, name, descriptor).map(Self::LongSplit))
            .or_else(|| optional::Method::find(class, name, descriptor).map(Self::Optional))
            .or_else(|| {
                long_statistics::Method::operation(class, name, descriptor)
                    .map(Self::LongStatistics)
            })
            .or_else(|| {
                double_statistics::Method::operation(class, name, descriptor)
                    .map(Self::DoubleStatistics)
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
            .chain(int::Method::operation_signatures(class))
            .chain(double::Method::operation_signatures(class))
            .chain(long_iterator_defaults::Method::operation_signatures(class))
            .chain(long_split::Method::operation_signatures(class))
            .chain(optional::Method::operation_signatures(class))
            .chain(long_statistics::Method::operation_signatures(class))
            .chain(double_statistics::Method::operation_signatures(class))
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
                | Self::DeepArrayText
                | Self::ArrayToString(_)
                | Self::ArrayCopy(_)
                | Self::ArrayContent(_)
                | Self::Empty
                | Self::One(_)
                | Self::Spliterator(
                    spliterator::Method::Stream
                    | spliterator::Method::Supplied
                    | spliterator::Method::Concat,
                )
                | Self::Generate => STATIC,
                Self::Collector(method) => method.flags(),
                Self::Long(method) => method.flags(),
                Self::Int(method) => method.flags(),
                Self::Double(method) => method.flags(),
                Self::LongIterator(method) => method.flags(),
                Self::LongSplit(method) => method.flags(),
                Self::Optional(method) => method.flags(),
                Self::LongStatistics(method) => method.flags(),
                Self::DoubleStatistics(method) => method.flags(),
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
            Self::DoubleStatistics(method) => method.since(),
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
            Self::DeepArrayText => {
                code.extend([
                    W::LocalGet(0),
                    W::RefNull(super::link::NULL_REF),
                    W::Call(linker.deep_array_text()),
                ]);
                vec![]
            }
            Self::ArrayToString(primitive) => arrays::to_string(primitive, linker, &mut code)?,
            Self::ArrayCopy(operation) => operation.emit(linker, &mut code)?,
            Self::ArrayContent(operation) => operation.emit(linker, &mut code)?,
            Self::Empty | Self::One(_) => pipeline::stream_of(self, linker, &mut code)?,
            Self::Generate => {
                nonnull(0, linker, &mut code);
                pipeline::source_with_longs(
                    Stage::Generate,
                    W::LocalGet(0),
                    (W::I32Const(0), W::I32Const(0)),
                    (W::I64Const(0), W::I64Const(i64::MAX)),
                    linker,
                    &mut code,
                );
                Vec::new()
            }
            Self::Stage(stage) => pipeline::append(stage, linker, &mut code),
            Self::Terminal(terminal) => return terminal.emit(linker, code),
            Self::Collector(method) => return method.emit(linker, code),
            Self::Long(method) => return method.emit(linker, code),
            Self::Int(method) => return method.emit(linker, code),
            Self::Double(method) => return method.emit(linker, code),
            Self::LongIterator(method) => return method.emit(linker, code),
            Self::LongSplit(method) => return method.emit(linker, code),
            Self::Optional(method) => return method.emit(linker, code),
            Self::LongStatistics(method) => return method.emit(linker, code),
            Self::DoubleStatistics(method) => return method.emit(linker, code),
            Self::SetParallel(parallel) => {
                pipeline::set_parallel(0, W::I32Const(i32::from(parallel)), linker, &mut code);
                code.push(W::LocalGet(0));
                Vec::new()
            }
            Self::Unordered => spliterator::unordered(linker, &mut code),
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

pub(super) fn random_source<R: Read + Seek>(
    kind: collections::random::stream::Kind,
    supplier: u32,
    size: Option<W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    use collections::random::stream::Kind;
    pipeline::source_with_longs(
        if size.is_some() {
            Stage::SizedGenerate
        } else {
            Stage::LongGenerate
        },
        W::LocalGet(supplier),
        (W::I32Const(0), W::I32Const(0)),
        (size.unwrap_or(W::I64Const(0)), W::I64Const(0)),
        linker,
        code,
    );
    match kind {
        Kind::Int => int::wrap(linker, code),
        Kind::Long => long::wrap(linker, code),
        Kind::Double => double::wrap(linker, code),
    }
}
