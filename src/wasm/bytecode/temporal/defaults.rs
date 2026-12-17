//! Java default methods inherited by application-defined temporal types.
use super::super::{
    concat::{object_string, word},
    local_date, zoned_date_time,
};
use super::*;

const ACCESSOR: Builtin = Builtin::Temporal(Class::Accessor);
const TEMPORAL: Builtin = Builtin::Temporal(Class::Temporal);
const UNIT: Builtin = Builtin::Temporal(Class::Unit);
const FIELD: Builtin = Builtin::Temporal(Class::Field);
const PLUS: &str = "(JLjava/time/temporal/TemporalUnit;)Ljava/time/temporal/Temporal;";
const RANGE: &str = "(Ljava/time/temporal/TemporalField;)Ljava/time/temporal/ValueRange;";
const UNSUPPORTED: Builtin = zoned_date_time::Class::UnsupportedField.builtin();

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum DefaultMethod {
    Query,
    Get,
    Range,
    With,
    Add,
    Subtract,
    MinusUnit,
    Resolve,
    Display,
    Supported,
}

impl DefaultMethod {
    // The caller has already matched the full descriptor in Class::methods.
    pub fn find(owner: Class, name: &str, descriptor: &str) -> Option<Self> {
        Some(match (owner, name) {
            (Class::Accessor, "query") => Self::Query,
            (Class::Accessor, "get") => Self::Get,
            (Class::Accessor, "range") => Self::Range,
            (Class::Temporal, "with")
                if descriptor.starts_with("(Ljava/time/temporal/TemporalAdjuster;") =>
            {
                Self::With
            }
            (Class::Temporal, "plus") if descriptor != PLUS => Self::Add,
            (Class::Temporal, "minus") if descriptor == PLUS => Self::MinusUnit,
            (Class::Temporal, "minus") => Self::Subtract,
            (Class::Field, "resolve") => Self::Resolve,
            (Class::Field, "getDisplayName") => Self::Display,
            (Class::Unit, "isSupportedBy") => Self::Supported,
            _ => return None,
        })
    }

    pub fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = vec![];
        match self {
            Self::Resolve => code.push(W::RefNull(crate::wasm::bytecode::link::NULL_REF)),
            Self::Query => default_query(linker, &mut code)?,
            Self::Get => {
                locals.push(PAYLOAD);
                get_int(linker, &mut code, 2)?;
            }
            Self::Range => {
                code.push(W::LocalGet(1));
                let chrono = linker.classes.load_builtin(Builtin::ChronoField);
                linker.type_test(chrono, &mut code);
                code.extend([
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        ACCESSOR,
                        "isSupported",
                        "(Ljava/time/temporal/TemporalField;)Z",
                        linker,
                    )?),
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        FIELD,
                        "range",
                        "()Ljava/time/temporal/ValueRange;",
                        linker,
                    )?),
                    W::Return,
                    W::End,
                ]);
                unsupported("Unsupported field: ", "", linker, &mut code)?;
                code.extend([
                    W::End,
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        FIELD,
                        "rangeRefinedBy",
                        "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/temporal/ValueRange;",
                        linker,
                    )?),
                ]);
            }
            Self::With | Self::Add | Self::Subtract => {
                let (owner, name) = match self {
                    Self::With => (Class::Adjuster, "adjustInto"),
                    Self::Add => (Class::Amount, "addTo"),
                    _ => (Class::Amount, "subtractFrom"),
                };
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        Builtin::Temporal(owner),
                        name,
                        "(Ljava/time/temporal/Temporal;)Ljava/time/temporal/Temporal;",
                        linker,
                    )?),
                ]);
            }
            Self::MinusUnit => {
                let plus = virtual_call(TEMPORAL, "plus", PLUS, linker)?;
                subtract_unit(plus, &mut code);
            }
            Self::Display => {
                code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::NullPointerException),
                    W::Call(word("locale", linker)),
                    &mut code,
                );
                code.extend([
                    W::End,
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        Builtin::Object,
                        "toString",
                        "()Ljava/lang/String;",
                        linker,
                    )?),
                ]);
            }
            Self::Supported => {
                locals.push(PAYLOAD);
                supported(linker, &mut code)?;
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn unsupported<R: Read + Seek>(
    prefix: &str,
    suffix: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Call(word(prefix, linker)));
    object_string(1, linker, code)?;
    code.extend([
        W::Call(word(suffix, linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(1),
    ]);
    exceptions::throw_new_with_message(linker.exception(UNSUPPORTED), W::LocalGet(1), code);
    Ok(())
}

fn supported<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    for (owner, method) in [
        (Builtin::LocalTime, Some("isTimeBased")),
        (
            Builtin::LocalDate(local_date::Class::Chrono),
            Some("isDateBased"),
        ),
        (Builtin::ChronoLocalDateTime, None),
        (zoned_date_time::Class::Chrono.builtin(), None),
    ] {
        let ty = linker.classes.load_builtin(owner);
        code.push(W::LocalGet(1));
        linker.type_test(ty, code);
        code.push(W::If(BlockType::Empty));
        if let Some(name) = method {
            code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(UNIT, name, "()Z", linker)?),
            ]);
        } else {
            code.push(W::I32Const(1));
        }
        code.extend([W::Return, W::End]);
    }
    // At the upper bound an otherwise valid unit may only work backwards.
    let plus = virtual_call(TEMPORAL, "plus", PLUS, linker)?;
    for step in [1, -1] {
        exceptions::open_catch(code);
        code.extend([
            W::LocalGet(1),
            W::I64Const(step),
            W::LocalGet(0),
            W::Call(plus),
            W::Drop,
            W::I32Const(1),
            W::Return,
        ]);
        exceptions::close_catch(code);
        code.push(W::LocalSet(2));
        if step == 1 {
            let unsupported = linker.classes.load_builtin(UNSUPPORTED);
            code.push(W::LocalGet(2));
            linker.type_test(unsupported, code);
            code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
        }
        let runtime = linker.classes.load_builtin(Builtin::RuntimeException);
        code.push(W::LocalGet(2));
        linker.type_test(runtime, code);
        code.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::Throw(TAG),
            W::End,
        ]);
    }
    code.push(W::I32Const(0));
    Ok(())
}

pub(in crate::wasm::bytecode) fn get_int<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    temp: u32,
) -> Result<()> {
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(ACCESSOR, "range", RANGE, linker)?),
        W::LocalTee(temp),
        W::Call(virtual_call(
            Builtin::ValueRange,
            "isIntValue",
            "()Z",
            linker,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    unsupported(
        "Invalid field ",
        " for get() method, use getLong() instead",
        linker,
        code,
    )?;
    code.extend([
        W::End,
        W::LocalGet(temp),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(
            ACCESSOR,
            "getLong",
            "(Ljava/time/temporal/TemporalField;)J",
            linker,
        )?),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::ValueRange,
            "checkValidIntValue",
            "(JLjava/time/temporal/TemporalField;)I",
            linker,
        )?),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn subtract_unit(plus: u32, code: &mut Vec<W<'static>>) {
    // Long.MIN_VALUE cannot be negated. Dispatch both additions,
    // including the second one on the first result.
    code.extend([
        W::LocalGet(1),
        W::I64Const(i64::MIN),
        W::I64Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(0),
        W::I64Const(i64::MAX),
        W::LocalGet(2),
        W::Call(plus),
        W::I64Const(1),
        W::LocalGet(2),
        W::Call(plus),
        W::Else,
        W::LocalGet(0),
        W::I64Const(0),
        W::LocalGet(1),
        W::I64Sub,
        W::LocalGet(2),
        W::Call(plus),
        W::End,
    ]);
}
