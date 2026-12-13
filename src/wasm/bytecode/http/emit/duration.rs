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
    require(1, "unit", linker, code);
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
        W::RefTestNonNull(HeapType::Concrete(
            linker.classes.load_builtin(Builtin::ChronoUnit),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(documents::virtual_call(
            unit,
            "getDuration",
            "()Ljava/time/Duration;",
            linker,
        )?),
        W::LocalGet(0),
        W::Call(documents::virtual_call(
            DURATION,
            "multipliedBy",
            SCALAR,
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
        W::Call(linker.import(Import::DurationParseDetailed)),
        W::LocalSet(5),
        W::LocalSet(4),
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
    for (kind, error) in [
        (
            abi::instant::DURATION_NUMBER_ERROR,
            Builtin::NumberFormatException,
        ),
        (
            abi::instant::DURATION_ARITHMETIC_ERROR,
            Builtin::ArithmeticException,
        ),
    ] {
        code.extend([
            W::LocalGet(4),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(5),
            W::StructNew(string),
            W::LocalSet(5),
        ]);
        code.extend(exceptions::new_throwable(
            linker.exception(error),
            W::RefNull(NULL_REF),
            W::LocalGet(5),
            false,
        ));
        code.extend([W::LocalSet(5), W::End]);
    }
    temporal::throw_parse_error(
        linker.exception(Builtin::DateTimeParseException),
        W::LocalGet(3),
        W::LocalGet(0),
        W::I32Const(0),
        W::LocalGet(5),
        code,
    );
    code.push(W::End);
    create_duration(1, 2, linker, code);
    Ok(vec![
        ValType::I64,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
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
    if subtract {
        // A negative fractional adjustment can borrow a second before the
        // final increment, so subtractExact alone would reject valid results.
        code.extend(get(class, 0, 1));
        code.extend([W::I64Const(i64::MIN), W::I64Eq, W::If(BlockType::Empty)]);
        code.extend(get(class, 0, 0));
        code.extend([
            W::I64Const(i64::MAX),
            W::Call(static_call(class, math, "addExact", "(JJ)J", linker)?),
        ]);
        code.extend(get(class, 1, 0));
        code.extend(get(class, 1, 1));
        code.extend([
            W::I32Sub,
            W::I64ExtendI32S,
            W::Call(normalize),
            W::I64Const(1),
            W::Call(documents::virtual_call(
                DURATION,
                "plusSeconds",
                SCALAR,
                linker,
            )?),
            W::Return,
            W::End,
        ]);
    }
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

pub(super) fn arithmetic<R: Read + Seek>(
    class: u32,
    op: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let ratio = op == abi::instant::DURATION_RATIO;
    if ratio {
        code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::NullPointerException),
            W::Call(concat::word("divisor", linker)),
            code,
        );
        code.push(W::End);
    } else {
        code.extend([
            W::LocalGet(1),
            W::I64Const(1),
            W::I64Eq,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Return,
            W::End,
        ]);
    }
    let chars = linker.classes.load("[C")?;
    code.extend([W::I32Const(0), W::ArrayNewDefault(chars)]);
    code.extend(get(class, 0, 0));
    code.extend(get(class, 1, 0));
    if ratio {
        code.extend(get(class, 0, 1));
        code.extend(get(class, 1, 1));
    } else {
        code.extend([W::LocalGet(1), W::I32Const(0)]);
    }
    code.extend([
        W::I32Const(op),
        W::Call(linker.import(Import::DurationArithmetic)),
        W::LocalSet(4),
        W::LocalSet(3),
        W::LocalSet(2),
        W::LocalGet(4),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::StructNew(linker.runtime_string()),
        W::LocalSet(4),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::ArithmeticException),
        W::LocalGet(4),
        code,
    );
    code.push(W::End);
    if ratio {
        code.push(W::LocalGet(2));
    } else {
        create_duration(2, 3, linker, code);
    }
    Ok(vec![ValType::I64, ValType::I32, PAYLOAD])
}

const DURATION: Builtin = Builtin::Http(Class::Duration);
const SHIFT: &str = "(JLjava/time/temporal/TemporalUnit;)Ljava/time/Duration;";
const SCALAR: &str = "(J)Ljava/time/Duration;";
const BILLION: i64 = 1_000_000_000;
const UNSUPPORTED: Builtin =
    Builtin::ZonedDateTime(crate::wasm::bytecode::zoned_date_time::Class::UnsupportedField);

fn constant<R: Read + Seek>(
    name: &'static str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let unit = linker.object_constant(Builtin::ChronoUnit, name);
    code.extend([
        W::Call(linker.initialize(unit.owner)),
        W::GlobalGet(unit.index),
    ]);
}

pub(super) fn get_unit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    for (index, name) in [(0, "SECONDS"), (1, "NANOS")] {
        constant(name, linker, code);
        code.extend([W::LocalGet(1), W::RefEq, W::If(BlockType::Empty)]);
        code.extend(get(class, index, 0));
        if index == 1 {
            code.push(W::I64ExtendI32S);
        }
        code.extend([W::Return, W::End]);
    }
    code.push(W::Call(concat::word("Unsupported unit: ", linker)));
    concat::object_string(1, linker, code)?;
    code.extend([W::Call(linker.concatenate_strings(2)), W::LocalSet(2)]);
    exceptions::throw_new_with_message(linker.exception(UNSUPPORTED), W::LocalGet(2), code);
    Ok(vec![PAYLOAD])
}

pub(super) fn positive(class: u32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, 0, 0));
    code.extend(get(class, 1, 0));
    code.extend([W::I64ExtendI32U, W::I64Or, W::I64Const(0), W::I64GtS]);
}

pub(super) fn with<R: Read + Seek>(
    class: u32,
    nanos: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if nanos {
        let field = linker.object_constant(Builtin::ChronoField, "NANO_OF_SECOND");
        code.extend([
            W::Call(linker.initialize(field.owner)),
            W::GlobalGet(field.index),
            W::LocalGet(1),
            W::I64ExtendI32S,
            W::Call(documents::virtual_call(
                Builtin::ChronoField,
                "checkValidIntValue",
                "(J)I",
                linker,
            )?),
            W::Drop,
        ]);
        code.extend(get(class, 0, 0));
        code.push(W::LocalSet(2));
        create_duration(2, 1, linker, code);
        Ok(vec![ValType::I64])
    } else {
        code.extend(get(class, 1, 0));
        code.push(W::LocalSet(2));
        create_duration(1, 2, linker, code);
        Ok(vec![ValType::I32])
    }
}

fn require<R: Read + Seek>(
    local: u32,
    label: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(concat::word(label, linker)),
        code,
    );
    code.push(W::End);
}

// Positive scales are seconds per unit. Negative scales encode units per second.
// Zero selects the overload with an explicit TemporalUnit.
pub(super) fn shift<R: Read + Seek>(
    class: u32,
    scale: i64,
    minus: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if minus {
        let (name, descriptor) = match scale {
            0 => ("plus", SHIFT),
            86400 => ("plusDays", SCALAR),
            3600 => ("plusHours", SCALAR),
            60 => ("plusMinutes", SCALAR),
            1 => ("plusSeconds", SCALAR),
            -1000 => ("plusMillis", SCALAR),
            _ => ("plusNanos", SCALAR),
        };
        let plus = documents::virtual_call(DURATION, name, descriptor, linker)?;
        code.extend([
            W::LocalGet(1),
            W::I64Const(i64::MIN),
            W::I64Eq,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::I64Const(i64::MAX),
        ]);
        if scale == 0 {
            code.push(W::LocalGet(2));
        }
        code.extend([W::Call(plus), W::I64Const(1)]);
        if scale == 0 {
            code.push(W::LocalGet(2));
        }
        code.extend([
            W::Call(plus),
            W::Return,
            W::End,
            W::LocalGet(0),
            W::I64Const(0),
            W::LocalGet(1),
            W::I64Sub,
        ]);
        if scale == 0 {
            code.push(W::LocalGet(2));
        }
        code.push(W::Call(plus));
        return Ok(vec![]);
    }
    if scale == 0 {
        require(2, "unit", linker, code);
        // Keep subsecond remainders signed until the final normalization.
        for (name, method) in [
            ("NANOS", "plusNanos"),
            ("MILLIS", "plusMillis"),
            ("MICROS", "plusNanos"),
        ] {
            constant(name, linker, code);
            code.extend([
                W::LocalGet(2),
                W::RefEq,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::LocalGet(1),
            ]);
            if name == "MICROS" {
                code.extend([
                    W::I64Const(BILLION),
                    W::I64DivS,
                    W::I64Const(1000),
                    W::I64Mul,
                    W::Call(documents::virtual_call(
                        DURATION,
                        "plusSeconds",
                        SCALAR,
                        linker,
                    )?),
                    W::LocalGet(1),
                    W::I64Const(BILLION),
                    W::I64RemS,
                    W::I64Const(1000),
                    W::I64Mul,
                ]);
            }
            code.extend([
                W::Call(documents::virtual_call(DURATION, method, SCALAR, linker)?),
                W::Return,
                W::End,
            ]);
        }
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(static_call(class, DURATION, "of", SHIFT, linker)?),
            W::Call(documents::virtual_call(
                DURATION,
                "plus",
                "(Ljava/time/Duration;)Ljava/time/Duration;",
                linker,
            )?),
        ]);
        return Ok(vec![]);
    }
    let math = Builtin::Language(crate::wasm::bytecode::language::Class::Math);
    code.extend([
        W::LocalGet(1),
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    code.extend(get(class, 0, 0));
    code.push(W::LocalGet(1));
    if scale < 0 {
        code.extend([W::I64Const(-scale), W::I64DivS]);
    } else if scale > 1 {
        code.extend([
            W::I64Const(scale),
            W::Call(static_call(class, math, "multiplyExact", "(JJ)J", linker)?),
        ]);
    }
    code.push(W::Call(static_call(
        class, math, "addExact", "(JJ)J", linker,
    )?));
    code.extend(get(class, 1, 0));
    code.push(W::I64ExtendI32S);
    if scale < 0 {
        code.extend([
            W::LocalGet(1),
            W::I64Const(-scale),
            W::I64RemS,
            W::I64Const(BILLION / -scale),
            W::I64Mul,
            W::I64Add,
        ]);
    }
    code.push(W::Call(static_call(
        class,
        DURATION,
        "ofSeconds",
        "(JJ)Ljava/time/Duration;",
        linker,
    )?));
    Ok(vec![])
}

pub(super) fn adjust<R: Read + Seek>(
    class: u32,
    minus: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let call = documents::virtual_call(
        Builtin::Temporal(temporal::Class::Temporal),
        if minus { "minus" } else { "plus" },
        "(JLjava/time/temporal/TemporalUnit;)Ljava/time/temporal/Temporal;",
        linker,
    )?;
    for (index, name) in [(0, "SECONDS"), (1, "NANOS")] {
        code.extend(get(class, index, 0));
        code.extend([
            if index == 0 { W::I64Eqz } else { W::I32Eqz },
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
        ]);
        code.extend(get(class, index, 0));
        if index == 1 {
            code.push(W::I64ExtendI32S);
        }
        constant(name, linker, code);
        code.extend([W::Call(call), W::LocalSet(1), W::End]);
    }
    code.push(W::LocalGet(1));
    Ok(())
}

pub(super) fn from<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::collections::Class as Collection;
    let amount = Builtin::Temporal(temporal::Class::Amount);
    let iterator = Builtin::Collections(Collection::Iterator);
    let zero = linker.object_constant(DURATION, "ZERO");
    require(0, "amount", linker, code);
    code.extend([
        W::Call(linker.initialize(zero.owner)),
        W::GlobalGet(zero.index),
        W::LocalSet(1),
        W::LocalGet(0),
        W::Call(documents::virtual_call(
            amount,
            "getUnits",
            "()Ljava/util/List;",
            linker,
        )?),
        W::Call(documents::virtual_call(
            Builtin::Collections(Collection::List),
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::Call(documents::virtual_call(iterator, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(2),
        W::Call(documents::virtual_call(
            iterator,
            "next",
            "()Ljava/lang/Object;",
            linker,
        )?),
        W::LocalSet(3),
        W::LocalGet(1),
        W::LocalGet(0),
        W::LocalGet(3),
        W::Call(documents::virtual_call(
            amount,
            "get",
            "(Ljava/time/temporal/TemporalUnit;)J",
            linker,
        )?),
        W::LocalGet(3),
        W::Call(documents::virtual_call(DURATION, "plus", SHIFT, linker)?),
        W::LocalSet(1),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
    ]);
    Ok(vec![PAYLOAD; 3])
}
