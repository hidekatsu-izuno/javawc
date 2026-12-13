//! Concatenating spliterators and ordered close handlers for their inputs.

use super::*;

pub(super) const LEFT: u32 = 0;
pub(super) const RIGHT: u32 = 1;
const UNSIZED: u32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Kind {
    Int,
    Double,
    Long,
    Reference,
}

impl Kind {
    fn class(self) -> Class {
        match self {
            Self::Long => LongConcatSplit,
            Self::Double => DoubleConcatSplit,
            Self::Int => IntConcatSplit,
            Self::Reference => ReferenceConcatSplit,
        }
    }

    fn spliterator(self) -> (&'static str, &'static str) {
        match self {
            Self::Long => (LongSpliterator.name(), LONG_SPLIT),
            Self::Double => ("java/util/Spliterator$OfDouble", DOUBLE_SPLIT),
            Self::Int => ("java/util/Spliterator$OfInt", INT_SPLIT),
            Self::Reference => (SPLITERATOR, GENERIC_SPLIT),
        }
    }
}

pub(in crate::wasm::bytecode::streams) fn create<R: Read + Seek>(
    kind: Kind,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FIRST: u32 = 2;
    const SECOND: u32 = 3;
    const COMBINED: u32 = 4;
    nonnull(0, linker, code);
    nonnull(1, linker, code);
    let (stream, factory_name, factory_sig) = match kind {
        Kind::Long => (LongStream, "longStream", SUPPORT),
        Kind::Double => (DoubleStream, "doubleStream", DOUBLE_SUPPORT),
        Kind::Int => (IntStream, "intStream", INT_SUPPORT),
        Kind::Reference => (
            Stream,
            "stream",
            "(Ljava/util/Spliterator;Z)Ljava/util/stream/Stream;",
        ),
    };
    let view = call(stream.name(), "spliterator", kind.spliterator().1, linker)?;
    let estimate = call(SPLITERATOR, "estimateSize", "()J", linker)?;
    let parallel = call(Base.name(), "isParallel", "()Z", linker)?;
    let owner = linker.classes.load_builtin(Builtin::Streams(stream));
    let support = linker.call(
        owner,
        &MethodRef {
            class: StreamSupport.name().into(),
            name: factory_name.into(),
            descriptor: factory_sig.into(),
        },
        false,
    )?;
    let on_close = call(
        Base.name(),
        "onClose",
        "(Ljava/lang/Runnable;)Ljava/util/stream/BaseStream;",
        linker,
    )?;
    let split = instance(kind.class(), linker);
    code.extend([
        W::LocalGet(0),
        W::Call(view),
        W::LocalTee(FIRST),
        W::LocalGet(1),
        W::Call(view),
        W::LocalTee(SECOND),
        W::LocalGet(FIRST),
        W::Call(estimate),
        W::LocalGet(SECOND),
        W::Call(estimate),
        W::I64Add,
        W::I64Const(0),
        W::I64LtS,
        W::StructNew(split),
        W::LocalGet(0),
        W::Call(parallel),
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(1),
        W::Call(parallel),
        W::End,
        W::Call(support),
        W::LocalSet(COMBINED),
    ]);
    match kind {
        Kind::Int | Kind::Long | Kind::Double => {
            let close = instance(LongInputClose, linker);
            for input in 0..=1 {
                code.extend([
                    W::LocalGet(COMBINED),
                    W::LocalGet(input),
                    W::StructNew(close),
                    W::Call(on_close),
                    W::Drop,
                ]);
            }
        }
        Kind::Reference => {
            code.extend([
                W::LocalGet(COMBINED),
                W::LocalGet(0),
                W::LocalGet(1),
                W::StructNew(instance(ReferenceConcatClose, linker)),
                W::Call(on_close),
                W::Drop,
            ]);
        }
    }
    code.push(W::LocalGet(COMBINED));
    Ok(vec![PAYLOAD; 3])
}

pub(in crate::wasm::bytecode::streams) fn advance<R: Read + Seek>(
    kind: Kind,
    each: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = instance(kind.class(), linker);
    let name = if each {
        "forEachRemaining"
    } else {
        "tryAdvance"
    };
    let descriptor = match (kind, each) {
        (Kind::Long, true) => EACH,
        (Kind::Double, true) => "(Ljava/util/function/DoubleConsumer;)V",
        (Kind::Int, true) => "(Ljava/util/function/IntConsumer;)V",
        (Kind::Long, false) => ADVANCE,
        (Kind::Double, false) => "(Ljava/util/function/DoubleConsumer;)Z",
        (Kind::Int, false) => "(Ljava/util/function/IntConsumer;)Z",
        (Kind::Reference, true) => "(Ljava/util/function/Consumer;)V",
        (Kind::Reference, false) => "(Ljava/util/function/Consumer;)Z",
    };
    let take = call(kind.spliterator().0, name, descriptor, linker)?;
    nonnull(1, linker, code);
    code.extend(field(class, 0, LEFT));
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(take),
    ]);
    if !each {
        code.extend([W::If(BlockType::Empty), W::I32Const(1), W::Return, W::End]);
        if !matches!(kind, Kind::Reference) {
            code.extend([
                W::LocalGet(2),
                W::Call(linker.stream_helper(Helper::ReleasePrimitiveSplit)),
            ]);
        }
        code.extend(write(class, 0, LEFT, W::RefNull(NULL_REF)));
    }
    code.push(W::End);
    code.extend(field(class, 0, RIGHT));
    code.extend([W::LocalGet(1), W::Call(take)]);
    Ok(vec![PAYLOAD])
}

pub(in crate::wasm::bytecode::streams) fn split<R: Read + Seek>(
    kind: Kind,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = instance(kind.class(), linker);
    let (owner, descriptor) = kind.spliterator();
    let split = call(owner, "trySplit", descriptor, linker)?;
    code.extend(field(class, 0, LEFT));
    code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(field(class, 0, RIGHT));
    code.extend([W::Call(split), W::Return, W::End]);
    code.extend(write(class, 0, LEFT, W::RefNull(NULL_REF)));
    code.push(W::LocalGet(1));
    Ok(vec![PAYLOAD])
}

pub(in crate::wasm::bytecode::streams) fn estimate<R: Read + Seek>(
    kind: Kind,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = instance(kind.class(), linker);
    let estimate = call(SPLITERATOR, "estimateSize", "()J", linker)?;
    code.extend(field(class, 0, LEFT));
    code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(field(class, 0, RIGHT));
    code.extend([
        W::Call(estimate),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(estimate),
    ]);
    code.extend(field(class, 0, RIGHT));
    code.extend([
        W::Call(estimate),
        W::I64Add,
        W::LocalTee(2),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(i64::MAX),
        W::Else,
        W::LocalGet(2),
        W::End,
    ]);
    Ok(vec![PAYLOAD, ValType::I64])
}

pub(in crate::wasm::bytecode::streams) fn flags<R: Read + Seek>(
    kind: Kind,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = instance(kind.class(), linker);
    let flags = call(SPLITERATOR, "characteristics", "()I", linker)?;
    code.extend(field(class, 0, LEFT));
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(field(class, 0, RIGHT));
    code.extend([W::Call(flags), W::Return, W::End]);
    code.extend(field(class, 0, LEFT));
    code.push(W::Call(flags));
    code.extend(field(class, 0, RIGHT));
    code.extend([W::Call(flags), W::I32And]);
    code.extend(field(class, 0, UNSIZED));
    code.extend([
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(!(DISTINCT | SORTED | SIZE_FLAGS)),
        W::Else,
        W::I32Const(!(DISTINCT | SORTED)),
        W::End,
        W::I32And,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode::streams) fn comparator<R: Read + Seek>(
    kind: Kind,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = instance(kind.class(), linker);
    code.extend(field(class, 0, LEFT));
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalStateException),
    ));
    code.push(W::End);
    code.extend(field(class, 0, RIGHT));
    code.push(W::Call(call(
        SPLITERATOR,
        "getComparator",
        COMPARATOR,
        linker,
    )?));
    Ok(())
}

pub(in crate::wasm::bytecode::streams) fn close<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = instance(ReferenceConcatClose, linker);
    let close = call(Base.name(), "close", "()V", linker)?;
    let suppress = call(
        "java/lang/Throwable",
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        linker,
    )?;
    for input in [LEFT, RIGHT] {
        let mut invoke = field(class, 0, input).to_vec();
        invoke.push(W::Call(close));
        pipeline::catch_close(invoke, 1, 2, suppress, code);
    }
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(vec![PAYLOAD; 2])
}
