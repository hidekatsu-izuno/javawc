//! Drain and close one flatMap result within the enclosing mapMulti callback.

use super::*;

// Direct traversal never pulls the source mapper's buffered output. Use
// its idle cursor slots for flags shared by the typed consumers.
pub(super) const SHORT_CIRCUIT: u32 = REMAINING;
pub(super) const TERMINAL_DONE: u32 = POSITION;

// The key and set scratch slots are idle while this stage runs.
const INNER: u32 = 4;
const CURSOR: u32 = 5;
const PRIMARY: u32 = 6;
const FAILURE: u32 = 7;

pub(super) fn emit<R: Read + Seek>(
    input: Class,
    output: Class,
    step: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let stream = instance(Pipeline, linker);
    let terminal = instance(input, linker);
    let (ty, arg) = element_type(input);
    let (out, result) = element_type(output);
    let (interface, iterator, next) = match output {
        ReferenceMultiTerminal => (Stream, ITER, "next"),
        IntMultiTerminal => (IntStream, IntIterator.name(), "nextInt"),
        LongMultiTerminal => (LongStream, LongIterator.name(), "nextLong"),
        DoubleMultiTerminal => (DoubleStream, DoubleIterator.name(), "nextDouble"),
        _ => unreachable!(),
    };
    let apply = call(
        &format!("java/util/function/{ty}Function"),
        "apply",
        &format!("({arg})Ljava/lang/Object;"),
        linker,
    )?;
    let mapped = linker.classes.load(interface.name())?;
    code.extend(field(stream, step, ARGUMENT));
    code.extend([W::LocalGet(1), W::Call(apply)]);
    linker.checked_cast(mapped, INNER, code);
    code.extend([
        W::LocalTee(INNER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);

    let consumer = format!("java/util/function/{out}Consumer");
    let sequential = call(Base.name(), "sequential", BASE, linker)?;
    let close = call(Base.name(), "close", "()V", linker)?;
    let suppress = call(
        "java/lang/Throwable",
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        linker,
    )?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([W::LocalGet(INNER), W::Call(sequential), W::LocalSet(CURSOR)]);
    code.extend(field(terminal, 0, SOURCE));
    code.extend([
        cast(stream),
        W::StructGet {
            struct_type_index: stream,
            field_index: SHORT_CIRCUIT,
        },
        W::I64Eqz,
        W::If(BlockType::Empty),
    ]);
    // Without cancellation, let the inner stream run its own push traversal.
    code.push(W::LocalGet(CURSOR));
    code.extend(field(stream, step, STORAGE));
    code.extend([
        W::Call(call(
            interface.name(),
            "forEach",
            &format!("(L{consumer};)V"),
            linker,
        )?),
        W::Else,
        W::LocalGet(CURSOR),
        W::Call(call(Base.name(), "iterator", ITERATOR, linker)?),
        W::LocalSet(CURSOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    let check_cancelled = |code: &mut Vec<W<'static>>| {
        code.extend(field(stream, step, CANCELLED));
        code.extend(field(terminal, 0, SOURCE));
        code.extend([
            cast(stream),
            W::StructGet {
                struct_type_index: stream,
                field_index: TERMINAL_DONE,
            },
            W::I32Or,
            W::BrIf(1),
        ]);
    };
    // Java 25 checks cancellation after forwarding the first element of
    // each nested stream. Earlier supported releases check before advancing.
    let after = linker.classes.target_release() >= 25;
    if !after {
        check_cancelled(code);
    }
    code.extend([
        W::LocalGet(CURSOR),
        W::Call(call(ITER, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    code.extend(field(stream, step, STORAGE));
    code.extend([
        W::LocalGet(CURSOR),
        W::Call(call(iterator, next, &format!("(){result}"), linker)?),
        W::Call(call(&consumer, "accept", &format!("({result})V"), linker)?),
    ]);
    if after {
        check_cancelled(code);
    }
    code.extend([W::Br(0), W::End, W::End, W::End, W::Br(2)]);
    exceptions::close_catch(code);
    code.extend([W::LocalSet(PRIMARY), W::End]);
    // Close before returning or rethrowing into the mapper, even on a short
    // circuit. Suppress a close failure when traversal already failed.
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
    Ok(())
}
