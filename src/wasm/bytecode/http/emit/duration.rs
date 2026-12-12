//! Duration arithmetic on normalized seconds and a non-negative nanos field.
use super::*;
use crate::wasm::bytecode::{documents, instant::static_call, temporal};

pub(super) fn unit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::zoned_date_time;
    let unit = Builtin::Temporal(temporal::Class::Unit);
    documents::nonnull(1, linker, code);
    let days = linker.object_constant(Builtin::ChronoUnit, "DAYS");
    code.extend([
        W::Call(linker.initialize(days.owner)),
        W::GlobalGet(days.index),
        W::LocalGet(1),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(documents::virtual_call(
            unit,
            "isDurationEstimated",
            "()Z",
            linker,
        )?),
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::ZonedDateTime(
            zoned_date_time::Class::UnsupportedField,
        )),
        W::Call(concat::word(
            "Unit must not have an estimated duration",
            linker,
        )),
        code,
    );
    code.extend([
        W::End,
        W::End,
        W::LocalGet(0),
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(static_call(
            class,
            Builtin::Http(Class::Duration),
            "ofSeconds",
            "(J)Ljava/time/Duration;",
            linker,
        )?),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(documents::virtual_call(
            unit,
            "getDuration",
            "()Ljava/time/Duration;",
            linker,
        )?),
        W::LocalSet(1),
    ]);
    documents::nonnull(1, linker, code);
    code.extend(get(class, 0, 1));
    code.extend(get(class, 1, 1));
    code.extend([
        W::LocalGet(0),
        W::Call(linker.import(Import::DurationScale)),
        W::LocalSet(2),
        W::LocalSet(0),
        W::LocalGet(2),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::ArithmeticException),
        W::Call(concat::word("long overflow", linker)),
        code,
    );
    code.push(W::End);
    create_duration(0, 2, linker, code);
    Ok(vec![ValType::I32])
}

pub(super) fn parse<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    temporal::string_from_sequence(0, linker, code)?;
    code.push(W::LocalSet(0));
    code.extend(standard::text(0, string, chars));
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::DurationParse)),
        W::LocalSet(3),
        W::LocalSet(2),
        W::LocalSet(1),
        W::LocalGet(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::StructNew(string),
        W::LocalSet(3),
    ]);
    temporal::throw_parse_error(
        linker.exception(Builtin::DateTimeParseException),
        W::LocalGet(3),
        W::LocalGet(0),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        code,
    );
    code.push(W::End);
    create_duration(1, 2, linker, code);
    Ok(vec![ValType::I64, ValType::I32, PAYLOAD])
}

pub(super) fn negate<R: Read + Seek>(
    class: u32,
    abs: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    code.extend(get(class, 0, 0));
    code.push(W::LocalSet(1));
    if abs {
        code.extend([
            W::LocalGet(1),
            W::I64Const(0),
            W::I64GeS,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Return,
            W::End,
        ]);
    }
    code.extend(get(class, 1, 0));
    code.extend([
        W::LocalTee(2),
        W::If(BlockType::Empty),
        // -(s + n/1e9) == ~s + (1e9 - n)/1e9, including Long.MIN_VALUE.
        W::LocalGet(1),
        W::I64Const(-1),
        W::I64Xor,
        W::LocalSet(1),
        W::I32Const(1_000_000_000),
        W::LocalGet(2),
        W::I32Sub,
        W::LocalSet(2),
        W::Else,
        W::LocalGet(1),
        W::I64Const(i64::MIN),
        W::I64Eq,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::ArithmeticException),
        W::Call(concat::word(
            "Exceeds capacity of Duration: 9223372036854775808000000000",
            linker,
        )),
        code,
    );
    code.extend([
        W::End,
        W::I64Const(0),
        W::LocalGet(1),
        W::I64Sub,
        W::LocalSet(1),
        W::End,
    ]);
    create_duration(1, 2, linker, code);
    vec![ValType::I64, ValType::I32]
}

pub(super) fn add<R: Read + Seek>(
    class: u32,
    subtract: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    documents::nonnull(1, linker, code);
    let math = Builtin::Language(crate::wasm::bytecode::language::Class::Math);
    let exact = static_call(
        class,
        math,
        if subtract {
            "subtractExact"
        } else {
            "addExact"
        },
        "(JJ)J",
        linker,
    )?;
    let normalize = static_call(
        class,
        Builtin::Http(Class::Duration),
        "ofSeconds",
        "(JJ)Ljava/time/Duration;",
        linker,
    )?;
    code.extend(get(class, 0, 1));
    code.push(W::I64Eqz);
    code.extend(get(class, 1, 1));
    code.extend([
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    code.extend(get(class, 0, 0));
    code.extend(get(class, 0, 1));
    code.push(W::Call(exact));
    code.extend(get(class, 1, 0));
    code.extend(get(class, 1, 1));
    code.extend([
        if subtract { W::I32Sub } else { W::I32Add },
        W::I64ExtendI32S,
        W::Call(normalize),
    ]);
    Ok(())
}
