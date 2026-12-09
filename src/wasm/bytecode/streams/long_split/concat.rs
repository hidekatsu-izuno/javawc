//! A concatenating OfLong spliterator and ordered close handlers for both inputs.

use super::*;

pub(super) const LEFT: u32 = 0;
pub(super) const RIGHT: u32 = 1;
const UNSIZED: u32 = 2;

pub(super) fn create<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FIRST: u32 = 2;
    const SECOND: u32 = 3;
    const COMBINED: u32 = 4;
    nonnull(0, linker, code);
    nonnull(1, linker, code);
    let view = call(LongStream.name(), "spliterator", LONG_SPLIT, linker)?;
    let estimate = call(SPLITERATOR, "estimateSize", "()J", linker)?;
    let parallel = call(Base.name(), "isParallel", "()Z", linker)?;
    let owner = linker.classes.load_builtin(Builtin::Streams(LongStream));
    let support = linker.call(
        owner,
        &MethodRef {
            class: StreamSupport.name().into(),
            name: "longStream".into(),
            descriptor: SUPPORT.into(),
        },
        false,
    )?;
    let on_close = call(
        Base.name(),
        "onClose",
        "(Ljava/lang/Runnable;)Ljava/util/stream/BaseStream;",
        linker,
    )?;
    let split = instance(LongConcatSplit, linker);
    let close = instance(LongInputClose, linker);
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
    for input in 0..=1 {
        code.extend([
            W::LocalGet(COMBINED),
            W::LocalGet(input),
            W::StructNew(close),
            W::Call(on_close),
            W::Drop,
        ]);
    }
    code.push(W::LocalGet(COMBINED));
    Ok(vec![PAYLOAD; 3])
}

pub(super) fn advance<R: Read + Seek>(
    each: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = instance(LongConcatSplit, linker);
    let (name, descriptor) = if each {
        ("forEachRemaining", EACH)
    } else {
        ("tryAdvance", ADVANCE)
    };
    let take = call(LongSpliterator.name(), name, descriptor, linker)?;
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
        code.extend([
            W::LocalGet(2),
            W::Call(linker.stream_helper(Helper::ReleaseLongSplit)),
        ]);
        code.extend(write(class, 0, LEFT, W::RefNull(NULL_REF)));
    }
    code.push(W::End);
    code.extend(field(class, 0, RIGHT));
    code.extend([W::LocalGet(1), W::Call(take)]);
    Ok(vec![PAYLOAD])
}

pub(super) fn split<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = instance(LongConcatSplit, linker);
    let split = call(LongSpliterator.name(), "trySplit", LONG_SPLIT, linker)?;
    code.extend(field(class, 0, LEFT));
    code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(field(class, 0, RIGHT));
    code.extend([W::Call(split), W::Return, W::End]);
    code.extend(write(class, 0, LEFT, W::RefNull(NULL_REF)));
    code.push(W::LocalGet(1));
    Ok(vec![PAYLOAD])
}

pub(super) fn estimate<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = instance(LongConcatSplit, linker);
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

pub(super) fn flags<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = instance(LongConcatSplit, linker);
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

pub(super) fn comparator<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = instance(LongConcatSplit, linker);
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
