//! Traverse each mapped stream sequentially, then close it before the next input.
use super::*;

pub(super) fn accumulate<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INNER: u32 = 3;
    const TEMP: u32 = 4;
    const PRIMARY: u32 = 5;
    const FAILURE: u32 = 6;
    let adapter = instance(FlatAccumulator, linker);
    let stream = linker.classes.load(Stream.name())?;
    code.extend(field(adapter, 0, 0));
    code.push(W::LocalSet(TEMP));
    nonnull(TEMP, linker, code);
    code.extend([
        W::LocalGet(TEMP),
        W::LocalGet(2),
        W::Call(call(FUNCTION, "apply", APPLY, linker)?),
    ]);
    linker.checked_cast(stream, TEMP, code);
    code.extend([
        W::LocalTee(INNER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(INNER),
        W::Call(call(Base.name(), "sequential", BASE, linker)?),
    ]);
    linker.checked_cast(stream, TEMP, code);
    code.push(W::LocalSet(TEMP));
    nonnull(TEMP, linker, code);
    code.push(W::LocalGet(TEMP));
    code.extend(field(adapter, 0, 1));
    code.extend([
        W::LocalGet(1),
        W::StructNew(instance(FlatConsumer, linker)),
        W::Call(call(
            Stream.name(),
            "forEach",
            "(Ljava/util/function/Consumer;)V",
            linker,
        )?),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([W::LocalSet(PRIMARY), W::End]);

    let close = call(Base.name(), "close", "()V", linker)?;
    let suppress = call(
        "java/lang/Throwable",
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        linker,
    )?;
    pipeline::close_resource(
        [W::LocalGet(INNER), W::Call(close)],
        PRIMARY,
        FAILURE,
        suppress,
        code,
    );
    code.extend([
        W::LocalGet(PRIMARY),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(PRIMARY),
        W::Throw(exceptions::TAG),
    ]);
    Ok(vec![PAYLOAD; 4])
}

pub(super) fn accept<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let consumer = instance(FlatConsumer, linker);
    code.extend(field(consumer, 0, 0));
    code.push(W::LocalSet(2));
    nonnull(2, linker, code);
    code.push(W::LocalGet(2));
    code.extend(field(consumer, 0, 1));
    code.extend([
        W::LocalGet(1),
        W::Call(call(BI_CONSUMER, "accept", ACCEPT_TWO, linker)?),
    ]);
    Ok(vec![PAYLOAD])
}
