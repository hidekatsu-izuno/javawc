//! Truncating clocks use the base clock's millisecond and instant APIs separately.

use super::*;

const MILLIS: i64 = 1_000_000;
const SECOND: i64 = 1_000_000_000;

pub(super) fn create<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    require_nonnull(0, "baseClock", linker, code);
    require_nonnull(1, "tickDuration", linker, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(DURATION, "isNegative", "()Z", linker)?),
        W::If(BlockType::Empty),
    ]);
    let message = concat::word("Tick duration must not be negative", linker);
    throw_message(Builtin::IllegalArgumentException, message, linker, code);
    code.extend([
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(DURATION, "toNanos", "()J", linker)?),
        W::LocalTee(2),
        W::I64Const(1),
        W::I64LeS,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
        // Ticks must span whole milliseconds or divide a second exactly.
        W::LocalGet(2),
        W::I64Const(MILLIS),
        W::I64RemU,
        W::I64Eqz,
        W::I64Const(SECOND),
        W::LocalGet(2),
        W::I64RemU,
        W::I64Eqz,
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let message = concat::word("Invalid tick duration", linker);
    throw_message(Builtin::IllegalArgumentException, message, linker, code);
    code.extend([
        W::End,
        W::LocalGet(2),
        W::LocalGet(0),
        W::StructNew(linker.builtin_instance(TickClock.builtin())),
    ]);
    Ok(vec![ValType::I64])
}

pub(super) fn millis<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, BASE, 0, code);
    code.extend([
        W::Call(virtual_call(CLOCK, "millis", "()J", linker)?),
        W::LocalSet(1),
    ]);
    field(class, ADJUSTMENT, 0, code);
    code.extend([
        W::I64Const(MILLIS),
        W::I64DivU,
        W::LocalTee(2),
        W::I64Eqz,
        W::If(BlockType::Empty),
    ]);
    // Submillisecond ticks no longer divide by zero on Java 25.
    if linker.classes.target_release() >= 25 {
        code.extend([W::LocalGet(1), W::Return]);
    } else {
        let message = concat::word("/ by zero", linker);
        throw_message(Builtin::ArithmeticException, message, linker, code);
    }
    // floorMod for negative epoch times. The divisor is at most MAX_LONG / 1_000_000.
    code.extend([
        W::End,
        W::LocalGet(1),
        W::LocalGet(1),
        W::LocalGet(2),
        W::I64RemS,
        W::LocalGet(2),
        W::I64Add,
        W::LocalGet(2),
        W::I64RemU,
        W::I64Sub,
    ]);
    Ok(vec![ValType::I64; 2])
}

pub(super) fn instant_at<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, ADJUSTMENT, 0, code);
    code.extend([
        W::I64Const(MILLIS),
        W::I64RemU,
        W::I64Eqz,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(0),
        W::Call(virtual_call(CLOCK, "millis", "()J", linker)?),
        W::Call(instant::static_call(
            class,
            Builtin::Instant,
            "ofEpochMilli",
            "(J)Ljava/time/Instant;",
            linker,
        )?),
        W::Else,
    ]);
    field(class, BASE, 0, code);
    code.extend([
        W::Call(virtual_call(CLOCK, "instant", TO_INSTANT, linker)?),
        W::LocalTee(1),
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Instant, "getNano", "()I", linker)?),
        W::I64ExtendI32U,
    ]);
    field(class, ADJUSTMENT, 0, code);
    code.extend([
        W::I64RemU,
        W::Call(virtual_call(
            Builtin::Instant,
            "minusNanos",
            "(J)Ljava/time/Instant;",
            linker,
        )?),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}
