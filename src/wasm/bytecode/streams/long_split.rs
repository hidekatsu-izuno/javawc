//! Primitive spliterators, lazy source binding, and concatenation for LongStream.

pub(super) mod concat;
mod split;

use super::*;
use crate::{
    java::classfile::{BRIDGE, SYNTHETIC},
    wasm::bytecode::{Signature, Value, exceptions::TAG},
};

use pipeline::{ARGUMENT, KIND, LONG_VALUE};
pub(super) use split::{estimate, flags};

const SPLITERATOR: &str = "java/util/Spliterator";
const LONG_CONSUMER: &str = "java/util/function/LongConsumer";
const SUPPORT: &str = "(Ljava/util/Spliterator$OfLong;Z)Ljava/util/stream/LongStream;";
const DEFERRED_SUPPORT: &str = "(Ljava/util/function/Supplier;IZ)Ljava/util/stream/LongStream;";
pub(super) const CONCAT: &str =
    "(Ljava/util/stream/LongStream;Ljava/util/stream/LongStream;)Ljava/util/stream/LongStream;";
const LONG_SPLIT: &str = "()Ljava/util/Spliterator$OfLong;";
const PRIMITIVE_SPLIT: &str = "()Ljava/util/Spliterator$OfPrimitive;";
const GENERIC_SPLIT: &str = "()Ljava/util/Spliterator;";
const ADVANCE: &str = "(Ljava/util/function/LongConsumer;)Z";
const EACH: &str = "(Ljava/util/function/LongConsumer;)V";
const COMPARATOR: &str = "()Ljava/util/Comparator;";

const DISTINCT: i32 = 0x1;
const SORTED: i32 = 0x4;
const ORDERED: i32 = 0x10;
pub(super) const SIZED: i32 = 0x40;
const NONNULL: i32 = 0x100;
const IMMUTABLE: i32 = 0x400;
const SUBSIZED: i32 = 0x4000;
pub(super) const SIZE_FLAGS: i32 = SIZED | SUBSIZED;
pub(super) const ORDERED_SIZED: i32 = ORDERED | SIZE_FLAGS;
pub(super) const ARRAY_FLAGS: i32 = ORDERED_SIZED | IMMUTABLE;
const SPLIT_SUPPLIER: u32 = 0;
const RESOLVED_SPLIT: u32 = 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    View,
    Support(bool),
    Concat,
    Advance,
    ConcatAdvance(bool),
    Each,
    PrimitiveEach,
    ConsumerBridge { boxed: bool, each: bool },
    SplitBridge(Class),
    TrySplit,
    ConcatSplit,
    Estimate,
    ConcatEstimate,
    Flags,
    ConcatFlags,
    Comparator,
    ConcatComparator,
    Delegate(&'static str, &'static str),
    Capture,
    Box,
    CloseInput,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (LongStream, "spliterator", LONG_SPLIT) => Self::Abstract,
        (LongPipeline, "spliterator", LONG_SPLIT | GENERIC_SPLIT) => Self::View,
        (StreamSupport, "longStream", SUPPORT) => Self::Support(false),
        (StreamSupport, "longStream", DEFERRED_SUPPORT) => Self::Support(true),
        (LongStream, "concat", CONCAT) => Self::Concat,
        (PrimitiveSpliterator, "trySplit", PRIMITIVE_SPLIT) => Self::Abstract,
        (PrimitiveSpliterator, "tryAdvance", "(Ljava/lang/Object;)Z") => Self::Abstract,
        (PrimitiveSpliterator, "forEachRemaining", "(Ljava/lang/Object;)V") => Self::PrimitiveEach,
        (PrimitiveSpliterator, "trySplit", GENERIC_SPLIT) => Self::SplitBridge(PrimitiveSpliterator),
        (LongSpliterator, "trySplit", LONG_SPLIT) => Self::Abstract,
        (LongSpliterator, "trySplit", PRIMITIVE_SPLIT | GENERIC_SPLIT) => Self::SplitBridge(LongSpliterator),
        (LongSpliterator, "tryAdvance", ADVANCE) => Self::Abstract,
        (LongSpliterator | LongSplit, "forEachRemaining", EACH) => Self::Each,
        (LongSpliterator, "tryAdvance", "(Ljava/lang/Object;)Z") => Self::ConsumerBridge { boxed: false, each: false },
        (LongSpliterator, "tryAdvance", "(Ljava/util/function/Consumer;)Z") => Self::ConsumerBridge { boxed: true, each: false },
        (LongSpliterator, "forEachRemaining", "(Ljava/lang/Object;)V") => Self::ConsumerBridge { boxed: false, each: true },
        (LongSpliterator, "forEachRemaining", "(Ljava/util/function/Consumer;)V") => Self::ConsumerBridge { boxed: true, each: true },
        (LongSplit, "tryAdvance", ADVANCE) => Self::Advance,
        (LongSplit, "trySplit", LONG_SPLIT) => Self::TrySplit,
        (LongSplit, "estimateSize", "()J") => Self::Estimate,
        (LongSplit, "characteristics", "()I") => Self::Flags,
        (LongSplit, "getComparator", COMPARATOR) => Self::Comparator,
        (LongConcatSplit, "tryAdvance", ADVANCE) => Self::ConcatAdvance(false),
        (LongConcatSplit, "forEachRemaining", EACH) => Self::ConcatAdvance(true),
        (LongConcatSplit, "trySplit", LONG_SPLIT) => Self::ConcatSplit,
        (LongConcatSplit, "estimateSize", "()J") => Self::ConcatEstimate,
        (LongConcatSplit, "characteristics", "()I") => Self::ConcatFlags,
        (LongConcatSplit, "getComparator", COMPARATOR) => Self::ConcatComparator,
        (DeferredLongSplit, "tryAdvance", ADVANCE) => Self::Delegate("tryAdvance", ADVANCE),
        (DeferredLongSplit, "forEachRemaining", EACH) => Self::Delegate("forEachRemaining", EACH),
        (DeferredLongSplit, "trySplit", LONG_SPLIT) => Self::Delegate("trySplit", LONG_SPLIT),
        (DeferredLongSplit, "getExactSizeIfKnown", "()J") => Self::Delegate("getExactSizeIfKnown", "()J"),
        (DeferredLongSplit, "estimateSize", "()J") => Self::Delegate("estimateSize", "()J"),
        (DeferredLongSplit, "characteristics", "()I") => Self::Delegate("characteristics", "()I"),
        (DeferredLongSplit, "getComparator", COMPARATOR) => Self::Delegate("getComparator", COMPARATOR),
        (LongSplitCapture, "accept", "(J)V") => Self::Capture,
        (LongBoxedConsumer, "accept", "(J)V") => Self::Box,
        (LongInputClose, "run", "()V") => Self::CloseInput,
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Abstract => ABSTRACT,
            Self::Support(_) | Self::Concat => STATIC,
            Self::SplitBridge(_) | Self::ConsumerBridge { boxed: false, .. } => BRIDGE | SYNTHETIC,
            _ => 0,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::View => {
                let stream = instance(Pipeline, linker);
                code.extend(long::backing(0, linker));
                code.extend([W::LocalTee(0), W::Call(linker.stream_helper(Helper::Claim))]);
                code.extend(field(stream, 0, KIND));
                code.extend([
                    W::I32Const(Stage::LongSpliterator as i32),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                code.extend(field(stream, 0, ARGUMENT));
                code.extend([
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    W::StructNew(instance(LongSplit, linker)),
                ]);
            }
            Self::Support(deferred) => locals = support(deferred, linker, &mut code)?,
            Self::Concat => locals = concat::create(concat::Kind::Long, linker, &mut code)?,
            Self::Advance => advance(linker, &mut code)?,
            Self::ConcatAdvance(each) => {
                locals = concat::advance(concat::Kind::Long, each, linker, &mut code)?;
            }
            Self::Each | Self::PrimitiveEach => {
                nonnull(1, linker, &mut code);
                let (owner, signature) = if matches!(self, Self::PrimitiveEach) {
                    (PrimitiveSpliterator, "(Ljava/lang/Object;)Z")
                } else {
                    (LongSpliterator, ADVANCE)
                };
                let advance = call(owner.name(), "tryAdvance", signature, linker)?;
                code.extend([
                    W::Loop(BlockType::Empty),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(advance),
                    W::BrIf(0),
                    W::End,
                ]);
            }
            Self::ConsumerBridge { boxed, each } => bridge(boxed, each, linker, &mut code)?,
            Self::SplitBridge(owner) => {
                let descriptor = if owner == LongSpliterator {
                    LONG_SPLIT
                } else {
                    PRIMITIVE_SPLIT
                };
                code.extend([
                    W::LocalGet(0),
                    W::Call(call(owner.name(), "trySplit", descriptor, linker)?),
                ]);
            }
            Self::TrySplit => locals = split::split(linker, &mut code)?,
            Self::ConcatSplit => locals = concat::split(concat::Kind::Long, linker, &mut code)?,
            Self::Estimate | Self::Flags | Self::Comparator => {
                code.extend(field(instance(LongSplit, linker), 0, 0));
                code.push(W::Call(linker.stream_helper(
                    if matches!(self, Self::Estimate) {
                        Helper::LongSplitEstimate
                    } else {
                        Helper::LongSplitFlags
                    },
                )));
                if matches!(self, Self::Comparator) {
                    code.extend([
                        W::I32Const(SORTED),
                        W::I32And,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::IllegalStateException),
                    ));
                    code.extend([W::End, W::RefNull(NULL_REF)]);
                }
            }
            Self::ConcatEstimate => {
                locals = concat::estimate(concat::Kind::Long, linker, &mut code)?;
            }
            Self::ConcatFlags => concat::flags(concat::Kind::Long, linker, &mut code)?,
            Self::ConcatComparator => {
                concat::comparator(concat::Kind::Long, linker, &mut code)?;
            }
            Self::Delegate(name, descriptor) => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.stream_helper(Helper::ResolveLongSplit)),
                ]);
                if !descriptor.starts_with("()") {
                    code.push(W::LocalGet(1));
                }
                code.push(W::Call(call(
                    LongSpliterator.name(),
                    name,
                    descriptor,
                    linker,
                )?));
            }
            Self::Capture => code.extend(write(
                instance(LongSplitCapture, linker),
                0,
                0,
                W::LocalGet(1),
            )),
            Self::Box => {
                code.extend(field(instance(LongBoxedConsumer, linker), 0, 0));
                code.extend([
                    W::LocalGet(1),
                    W::Call(linker.wrapper_factory(Primitive::Long)),
                    W::Call(call(CONSUMER, "accept", "(Ljava/lang/Object;)V", linker)?),
                ]);
            }
            Self::CloseInput => {
                code.extend(field(instance(LongInputClose, linker), 0, 0));
                code.push(W::Call(call(Base.name(), "close", "()V", linker)?));
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn support<R: Read + Seek>(
    deferred: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(0, linker, code);
    let (split, flags, parallel, stream, locals) = if deferred {
        code.extend([
            W::LocalGet(0),
            W::RefNull(NULL_REF),
            W::StructNew(instance(DeferredLongSplit, linker)),
            W::LocalSet(3),
        ]);
        (3, 1, 2, 3, vec![PAYLOAD])
    } else {
        const FLAGS: u32 = 3;
        code.extend([
            W::LocalGet(0),
            W::Call(call(SPLITERATOR, "characteristics", "()I", linker)?),
            W::LocalTee(FLAGS),
            W::I32Const(SORTED),
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(call(SPLITERATOR, "getComparator", COMPARATOR, linker)?),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(FLAGS),
            W::I32Const(!SORTED),
            W::I32And,
            W::LocalSet(FLAGS),
            W::End,
            W::End,
        ]);
        (0, FLAGS, 1, 2, vec![PAYLOAD, ValType::I32])
    };
    // The source has no positional fence. Keep its stream flags in that slot.
    pipeline::source(
        Stage::LongSpliterator,
        W::LocalGet(split),
        W::I32Const(0),
        W::LocalGet(flags),
        linker,
        code,
    );
    code.push(W::LocalSet(stream));
    pipeline::set_parallel(stream, W::LocalGet(parallel), linker, code);
    code.push(W::LocalGet(stream));
    long::wrap(linker, code);
    Ok(locals)
}

fn advance<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    nonnull(1, linker, code);
    let view = instance(LongSplit, linker);
    let stream = instance(Pipeline, linker);
    code.extend(field(view, 0, 0));
    code.extend([
        W::Call(linker.stream_helper(Helper::Take)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(field(view, 0, 0));
    code.extend([
        W::RefNull(NULL_REF),
        W::I32Const(1),
        W::Call(linker.stream_helper(Helper::ReleaseNested)),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(1),
    ]);
    code.extend(field(view, 0, 0));
    code.extend([
        cast(stream),
        W::StructGet {
            struct_type_index: stream,
            field_index: LONG_VALUE,
        },
        W::Call(call(LONG_CONSUMER, "accept", "(J)V", linker)?),
        W::I32Const(1),
    ]);
    Ok(())
}

fn bridge<R: Read + Seek>(
    boxed: bool,
    each: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, linker, code);
    let consumer = linker.classes.load(LONG_CONSUMER)?;
    code.push(W::LocalGet(1));
    if boxed {
        linker.type_test(consumer, code);
        code.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::StructNew(instance(LongBoxedConsumer, linker)),
            W::LocalSet(1),
            W::End,
        ]);
    } else {
        linker.checked_cast(consumer, 1, code);
        code.push(W::LocalSet(1));
    }
    let (name, descriptor) = if each {
        ("forEachRemaining", EACH)
    } else {
        ("tryAdvance", ADVANCE)
    };
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(call(LongSpliterator.name(), name, descriptor, linker)?),
    ]);
    Ok(())
}

pub(super) fn pull<R: Read + Seek>(
    stream: u32,
    temporary: u32,
    value: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use pipeline::STORAGE;
    let receiver = instance(LongSplitCapture, linker);
    code.extend(field(stream, 0, STORAGE));
    code.extend([
        W::LocalTee(temporary),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(receiver),
        W::LocalSet(temporary),
    ]);
    code.extend(write(stream, 0, STORAGE, W::LocalGet(temporary)));
    code.push(W::End);
    code.extend(field(stream, 0, ARGUMENT));
    code.extend([
        W::LocalGet(temporary),
        W::Call(call(LongSpliterator.name(), "tryAdvance", ADVANCE, linker)?),
        W::I32Eqz,
    ]);
    pipeline::return_if_exhausted(code);
    code.extend(field(receiver, temporary, 0));
    code.push(W::LocalSet(value));
    long::finish(stream, value, code);
    Ok(())
}

pub(super) fn release<R: Read + Seek>(linker: &mut Linker<R>) -> Result<(Signature, Body)> {
    let view = instance(LongSplit, linker);
    let concat = instance(LongConcatSplit, linker);
    let deferred = instance(DeferredLongSplit, linker);
    let release_nested = linker.stream_helper(Helper::ReleaseNested);
    let inner = linker.stream_helper(Helper::ReleaseLongSplit);
    let mut code = vec![
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(view)),
        W::If(BlockType::Empty),
    ];
    code.extend(field(view, 0, 0));
    code.extend([
        W::RefNull(NULL_REF),
        W::I32Const(1),
        W::Call(release_nested),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(deferred)),
        W::If(BlockType::Empty),
    ]);
    code.extend(field(deferred, 0, RESOLVED_SPLIT));
    code.extend([
        W::Call(inner),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(concat)),
        W::If(BlockType::Empty),
    ]);
    let suppress = call(
        "java/lang/Throwable",
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        linker,
    )?;
    for input in [concat::LEFT, concat::RIGHT] {
        let mut release = field(concat, 0, input).to_vec();
        release.push(W::Call(inner));
        pipeline::catch_close(release, 1, 2, suppress, &mut code);
    }
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Throw(TAG),
        W::End,
        W::End,
        W::End,
    ]);
    let split = linker
        .classes
        .load_builtin(Builtin::Streams(LongSpliterator));
    Ok((
        Signature {
            params: vec![Value::Ref(split)],
            result: None,
        },
        Body::new([PAYLOAD; 2], code),
    ))
}

pub(super) fn resolve<R: Read + Seek>(
    deferred: Class,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = instance(deferred, linker);
    let split = linker.classes.load_builtin(match deferred {
        DeferredLongSplit => Builtin::Streams(LongSpliterator),
        DeferredReferenceSplit => Builtin::Collections(collections::Class::Spliterator),
        _ => unreachable!(),
    });
    let get = call(SUPPLIER, "get", OBJECT, linker)?;
    let mut code = vec![
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ];
    code.extend(field(class, 0, RESOLVED_SPLIT));
    code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(field(class, 0, SPLIT_SUPPLIER));
    code.push(W::Call(get));
    linker.checked_cast(split, 1, &mut code);
    code.push(W::LocalSet(1));
    code.extend(write(class, 0, RESOLVED_SPLIT, W::LocalGet(1)));
    code.extend([W::End, W::LocalGet(1), W::End]);
    Ok((
        Signature {
            params: vec![Value::Ref(split)],
            result: Some(Value::Ref(split)),
        },
        Body::new([PAYLOAD], code),
    ))
}
