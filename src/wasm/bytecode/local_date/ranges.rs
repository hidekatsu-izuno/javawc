//! LocalDate.datesUntil maps a sized stream of indices to dates.

use super::*;
use crate::wasm::bytecode::{instant::static_call, streams::Class as StreamClass};

pub(super) fn emit<R: Read + Seek>(
    step: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let months = if step { 3 } else { 2 };
    let days = months + 1;
    let count = days + 1;
    let message = count + 1;
    if step {
        nonnull(2, linker, code);
        code.extend([
            W::LocalGet(2),
            W::Call(virtual_call(Builtin::Period, "isZero", "()Z", linker)?),
            W::If(BlockType::Empty),
        ]);
        let zero = concat::word("step is zero", linker);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::Call(zero),
            code,
        );
        code.extend([
            W::End,
            W::LocalGet(2),
            W::Call(virtual_call(
                Builtin::Period,
                "toTotalMonths",
                "()J",
                linker,
            )?),
            W::LocalSet(months),
            W::LocalGet(2),
            W::Call(virtual_call(Builtin::Period, "getDays", "()I", linker)?),
            W::I64ExtendI32S,
            W::LocalSet(days),
        ]);
    } else {
        code.extend([W::I64Const(1), W::LocalSet(days)]);
    }
    nonnull(1, linker, code);
    field(class, 0, 0, code);
    field(class, 0, 1, code);
    code.extend([W::LocalGet(months), W::LocalGet(days)]);
    empty_chars(linker, code)?;
    code.extend([
        W::Call(linker.import(Import::DatesUntil)),
        W::LocalSet(message),
        W::LocalSet(count),
        W::LocalGet(message),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(message),
        W::RefCastNonNull(crate::wasm::bytecode::arrays::ARRAY_HEAP),
        W::StructNew(linker.runtime_string()),
        W::LocalSet(message),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(message),
        code,
    );
    code.push(W::End);
    if step {
        // A nonzero Period may still reduce to zero total months and days.
        code.extend([
            W::LocalGet(count),
            W::I64Const(0),
            W::I64LtS,
            W::If(BlockType::Empty),
        ]);
        let division = concat::word("/ by zero", linker);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::ArithmeticException),
            W::Call(division),
            code,
        );
        code.push(W::End);
    }
    let long = Builtin::Streams(StreamClass::LongStream);
    let range = static_call(
        class,
        long,
        "range",
        "(JJ)Ljava/util/stream/LongStream;",
        linker,
    )?;
    let map = virtual_call(
        long,
        "mapToObj",
        "(Ljava/util/function/LongFunction;)Ljava/util/stream/Stream;",
        linker,
    )?;
    let mapper = linker.builtin_instance(Builtin::Streams(StreamClass::DateMapper));
    code.extend([
        W::I64Const(0),
        W::LocalGet(count),
        W::Call(range),
        W::LocalGet(0),
        W::LocalGet(months),
        W::LocalGet(days),
        W::StructNew(mapper),
        W::Call(map),
    ]);
    Ok(vec![ValType::I64, ValType::I64, ValType::I64, PAYLOAD])
}
