//! TemporalAccessor fields supported by an Instant, including custom field callbacks.
use super::*;
use crate::wasm::{archive_runtime::chrono::Field, bytecode::chrono::local};

pub(super) fn access<R: Read + Seek>(
    class: u32,
    operation: local::Method,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use local::Method::{Get, Range, Supported, With};
    let chrono = linker.classes.load_builtin(Builtin::ChronoField);
    if matches!(operation, Supported(_)) {
        code.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    } else {
        nonnull(1, linker, code);
    }
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(chrono)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    local::custom(operation, 1, linker, code)?;
    if matches!(operation, With(_)) {
        linker.checked_cast(class, 1, code);
    }
    code.extend([W::Return, W::End]);
    if matches!(operation, With(_)) {
        code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(virtual_call(
                Builtin::ChronoField,
                "checkValidValue",
                "(J)J",
                linker,
            )?),
            W::Drop,
        ]);
    }
    for (key, scale) in [
        (Field::NanoOfSecond, 1),
        (Field::MicroOfSecond, 1000),
        (Field::MilliOfSecond, 1_000_000),
        (Field::InstantSeconds, 0),
    ] {
        if scale == 0 && matches!(operation, Get(true)) && linker.classes.target_release() != 8 {
            continue;
        }
        field(chrono, 1, 1, code);
        code.extend([W::I32Const(key as i32), W::I32Eq, W::If(BlockType::Empty)]);
        match operation {
            Supported(_) => code.push(W::I32Const(1)),
            Range => code.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::ChronoField,
                    "range",
                    "()Ljava/time/temporal/ValueRange;",
                    linker,
                )?),
            ]),
            Get(int) if scale == 0 => {
                // Java 8 checks the entire field range for int compatibility.
                if int {
                    code.push(W::LocalGet(1));
                }
                field(class, SECONDS, 0, code);
                if int {
                    code.push(W::Call(virtual_call(
                        Builtin::ChronoField,
                        "checkValidIntValue",
                        "(J)I",
                        linker,
                    )?));
                }
            }
            Get(int) => {
                field(class, NANOS, 0, code);
                if scale > 1 {
                    code.extend([W::I32Const(scale), W::I32DivS]);
                }
                if !int {
                    code.push(W::I64ExtendI32S);
                }
            }
            With(_) => {
                if scale == 0 {
                    field(class, SECONDS, 0, code);
                } else {
                    field(class, NANOS, 0, code);
                    code.extend([
                        W::I64ExtendI32S,
                        W::LocalGet(2),
                        W::I64Const(i64::from(scale)),
                        W::I64Mul,
                        W::LocalSet(2),
                    ]);
                }
                code.extend([
                    W::LocalGet(2),
                    W::I64Eq,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Return,
                    W::End,
                ]);
                if scale == 0 {
                    code.push(W::LocalGet(2));
                    field(class, NANOS, 0, code);
                    code.push(W::I64ExtendI32S);
                } else {
                    field(class, SECONDS, 0, code);
                    code.push(W::LocalGet(2));
                }
                code.push(W::Call(static_call(
                    class,
                    Builtin::Instant,
                    "ofEpochSecond",
                    "(JJ)Ljava/time/Instant;",
                    linker,
                )?));
            }
            _ => unreachable!(),
        }
        code.extend([W::Return, W::End]);
    }
    if matches!(operation, Supported(_)) {
        code.push(W::I32Const(0));
    } else {
        code.push(W::Call(word("Unsupported field: ", linker)));
        super::super::concat::object_string(1, linker, code)?;
        code.extend([W::Call(linker.concatenate_strings(2)), W::LocalSet(1)]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::ZonedDateTime(
                super::super::zoned_date_time::Class::UnsupportedField,
            )),
            W::LocalGet(1),
            code,
        );
    }
    Ok(())
}

pub(super) fn adjust_into<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let with = virtual_call(
        Builtin::Temporal(temporal::Class::Temporal),
        "with",
        "(Ljava/time/temporal/TemporalField;J)Ljava/time/temporal/Temporal;",
        linker,
    )?;
    code.push(W::LocalGet(1));
    for (key, slot) in [("INSTANT_SECONDS", SECONDS), ("NANO_OF_SECOND", NANOS)] {
        let value = linker.object_constant(Builtin::ChronoField, key);
        code.extend([
            W::Call(linker.initialize(value.owner)),
            W::GlobalGet(value.index),
        ]);
        field(class, slot, 0, code);
        if slot == NANOS {
            code.push(W::I64ExtendI32S);
        }
        code.push(W::Call(with));
    }
    Ok(())
}
