//! Immutable year, month, and day amounts in the ISO calendar.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{PUBLIC, STATIC},
    wasm::archive_runtime::Import,
};

use super::{
    Body, Value,
    boxing::Primitive,
    collections,
    concat::{object_string, word},
    documents::{field, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    language,
    link::Linker,
    local_date,
};

pub(super) const FIELDS: &[ValType] = &[ValType::I32; 3];
pub(super) const YEARS: u32 = 0;
pub(super) const MONTHS: u32 = 1;
pub(super) const DAYS: u32 = 2;
const OF: &str = "(III)Ljava/time/Period;";
const SCALAR: &str = "(I)Ljava/time/Period;";
const SHIFT: &str = "(J)Ljava/time/Period;";
const RESULT: &str = "()Ljava/time/Period;";
const DATE: Builtin = Builtin::LocalDate(local_date::Class::Date);
const MATH: Builtin = Builtin::Language(language::Class::Math);
type Class = Builtin;

#[derive(Clone, Copy)]
pub(super) enum Method {
    Parse,
    Of,
    Unit(u32),
    Weeks,
    Between,
    Get(u32),
    GetUnit,
    Units,
    Months,
    Zero,
    Negative,
    With(u32),
    Shift(u32, bool),
    Multiply(bool),
    Normalize,
    Equals,
    Hash,
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Builtin::Period, "parse", "(Ljava/lang/CharSequence;)Ljava/time/Period;") => Self::Parse,
        (Builtin::Period, "of", OF) => Self::Of,
        (Builtin::Period, "ofYears", SCALAR) => Self::Unit(YEARS),
        (Builtin::Period, "ofMonths", SCALAR) => Self::Unit(MONTHS),
        (Builtin::Period, "ofDays", SCALAR) => Self::Unit(DAYS),
        (Builtin::Period, "ofWeeks", SCALAR) => Self::Weeks,
        (Builtin::Period, "between", "(Ljava/time/LocalDate;Ljava/time/LocalDate;)Ljava/time/Period;") => Self::Between,
        (Builtin::Period, "getYears", "()I") => Self::Get(YEARS),
        (Builtin::Period, "getMonths", "()I") => Self::Get(MONTHS),
        (Builtin::Period, "getDays", "()I") => Self::Get(DAYS),
        (Builtin::Period, "get", "(Ljava/time/temporal/TemporalUnit;)J") => Self::GetUnit,
        (Builtin::Period, "getUnits", "()Ljava/util/List;") => Self::Units,
        (Builtin::Period, "toTotalMonths", "()J") => Self::Months,
        (Builtin::Period, "isZero", "()Z") => Self::Zero,
        (Builtin::Period, "isNegative", "()Z") => Self::Negative,
        (Builtin::Period, "withYears", SCALAR) => Self::With(YEARS),
        (Builtin::Period, "withMonths", SCALAR) => Self::With(MONTHS),
        (Builtin::Period, "withDays", SCALAR) => Self::With(DAYS),
        (Builtin::Period, "plusYears" | "minusYears", SHIFT) => Self::Shift(YEARS, name == "minusYears"),
        (Builtin::Period, "plusMonths" | "minusMonths", SHIFT) => Self::Shift(MONTHS, name == "minusMonths"),
        (Builtin::Period, "plusDays" | "minusDays", SHIFT) => Self::Shift(DAYS, name == "minusDays"),
        (Builtin::Period, "multipliedBy", SCALAR) => Self::Multiply(false),
        (Builtin::Period, "negated", RESULT) => Self::Multiply(true),
        (Builtin::Period, "normalized", RESULT) => Self::Normalize,
        (Builtin::Period, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Builtin::Period, "hashCode", "()I") => Self::Hash,
        (Builtin::Period, "toString", "()Ljava/lang/String;") => Self::Text,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(
                self,
                Self::Parse | Self::Of | Self::Unit(_) | Self::Weeks | Self::Between
            ) {
                STATIC
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self {
            Self::Parse => {
                locals.extend([ValType::I32; 5]);
                locals.push(PAYLOAD);
                parse(class, linker, &mut code)?;
            }
            Self::Of => {
                let zero = linker.object_constant(Builtin::Period, "ZERO");
                code.extend([
                    W::LocalGet(YEARS),
                    W::LocalGet(MONTHS),
                    W::I32Or,
                    W::LocalGet(DAYS),
                    W::I32Or,
                    W::I32Eqz,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(linker.initialize(zero.owner)),
                    W::GlobalGet(zero.index),
                    W::Else,
                    W::LocalGet(YEARS),
                    W::LocalGet(MONTHS),
                    W::LocalGet(DAYS),
                    W::StructNew(linker.builtin_instance(Builtin::Period)),
                    W::End,
                ]);
            }
            Self::Unit(selected) => {
                code.extend((0..3).map(|slot| {
                    if slot == selected {
                        W::LocalGet(0)
                    } else {
                        W::I32Const(0)
                    }
                }));
                create(class, linker, &mut code)?;
            }
            Self::Weeks => {
                code.extend([
                    W::I32Const(0),
                    W::I32Const(0),
                    W::LocalGet(0),
                    W::I32Const(7),
                ]);
                code.push(W::Call(static_call(
                    class,
                    MATH,
                    "multiplyExact",
                    "(II)I",
                    linker,
                )?));
                create(class, linker, &mut code)?;
            }
            Self::Between => {
                let epoch = virtual_call(DATE, "toEpochDay", "()J", linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(epoch),
                    W::LocalGet(1),
                    W::Call(epoch),
                    W::Call(linker.import(Import::PeriodBetween)),
                ]);
                create(class, linker, &mut code)?;
            }
            Self::Get(slot) => field(class, slot, 0, &mut code),
            Self::GetUnit => {
                get_unit(class, linker, &mut code)?;
                locals.push(PAYLOAD);
            }
            Self::Units => units(linker, &mut code)?,
            Self::Months => total_months(class, &mut code),
            Self::Zero | Self::Negative => {
                components_or(class, &mut code);
                if matches!(self, Self::Zero) {
                    code.push(W::I32Eqz);
                } else {
                    code.extend([W::I32Const(0), W::I32LtS]);
                }
            }
            Self::With(selected) => {
                field(class, selected, 0, &mut code);
                code.extend([W::LocalGet(1), W::I32Eq]);
                return_this_if(&mut code);
                replace(class, selected, 1, linker, &mut code)?;
            }
            Self::Shift(selected, subtract) => {
                code.extend([W::LocalGet(1), W::I64Eqz]);
                return_this_if(&mut code);
                field(class, selected, 0, &mut code);
                code.push(W::I64ExtendI32S);
                if subtract {
                    code.extend([
                        W::LocalGet(1),
                        W::I64Const(i64::MIN),
                        W::I64Eq,
                        W::If(BlockType::Result(ValType::I64)),
                        W::I64Const(i64::MAX),
                        W::Else,
                        W::I64Const(0),
                        W::LocalGet(1),
                        W::I64Sub,
                        W::End,
                    ]);
                } else {
                    code.push(W::LocalGet(1));
                }
                code.extend([
                    W::Call(static_call(class, MATH, "addExact", "(JJ)J", linker)?),
                    W::Call(static_call(class, MATH, "toIntExact", "(J)I", linker)?),
                    W::LocalSet(2),
                ]);
                replace(class, selected, 2, linker, &mut code)?;
                locals.push(ValType::I32);
            }
            Self::Multiply(negated) => {
                components_or(class, &mut code);
                code.push(W::I32Eqz);
                if !negated {
                    code.extend([W::LocalGet(1), W::I32Const(1), W::I32Eq, W::I32Or]);
                }
                return_this_if(&mut code);
                let mul = static_call(class, MATH, "multiplyExact", "(II)I", linker)?;
                for slot in [YEARS, MONTHS, DAYS] {
                    field(class, slot, 0, &mut code);
                    code.extend([
                        if negated {
                            W::I32Const(-1)
                        } else {
                            W::LocalGet(1)
                        },
                        W::Call(mul),
                    ]);
                }
                create(class, linker, &mut code)?;
            }
            Self::Normalize => {
                total_months(class, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::I64Const(12),
                    W::I64DivS,
                    W::Call(static_call(class, MATH, "toIntExact", "(J)I", linker)?),
                    W::LocalSet(2),
                    W::LocalGet(1),
                    W::I64Const(12),
                    W::I64RemS,
                    W::I32WrapI64,
                    W::LocalSet(3),
                ]);
                field(class, YEARS, 0, &mut code);
                code.extend([W::LocalGet(2), W::I32Eq]);
                field(class, MONTHS, 0, &mut code);
                code.extend([W::LocalGet(3), W::I32Eq, W::I32And]);
                return_this_if(&mut code);
                code.extend([W::LocalGet(2), W::LocalGet(3)]);
                field(class, DAYS, 0, &mut code);
                create(class, linker, &mut code)?;
                locals.extend([ValType::I64, ValType::I32, ValType::I32]);
            }
            Self::Equals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(1),
                ]);
                for slot in [YEARS, MONTHS, DAYS] {
                    field(class, slot, 0, &mut code);
                    field(class, slot, 1, &mut code);
                    code.extend([W::I32Eq, W::I32And]);
                }
                code.extend([W::Else, W::I32Const(0), W::End]);
            }
            Self::Hash => {
                field(class, YEARS, 0, &mut code);
                for (slot, shift) in [(MONTHS, 8), (DAYS, 16)] {
                    field(class, slot, 0, &mut code);
                    code.extend([W::I32Const(shift), W::I32Rotl, W::I32Add]);
                }
            }
            Self::Text => period_text(class, linker, &mut code)?,
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn parse<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use super::{link::NULL_REF, standard, temporal};
    temporal::string_from_sequence(0, linker, code)?;
    code.push(W::LocalSet(0));
    code.extend(standard::text(
        0,
        linker.runtime_string(),
        linker.classes.load("[C")?,
    ));
    code.push(W::Call(linker.import(Import::PeriodParse)));
    code.extend((1..=5).rev().map(W::LocalSet));
    code.extend([W::LocalGet(5), W::If(BlockType::Empty)]);
    for (status, kind) in [
        (2, Builtin::NumberFormatException),
        (3, Builtin::ArithmeticException),
    ] {
        code.extend([
            W::LocalGet(5),
            W::I32Const(status),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::new_throwable(
            linker.exception(kind),
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            false,
        ));
        code.extend([W::LocalSet(6), W::End]);
    }
    temporal::throw_parse_error(
        linker.exception(Builtin::DateTimeParseException),
        W::Call(word("Text cannot be parsed to a Period", linker)),
        W::LocalGet(0),
        W::I32Const(0),
        W::LocalGet(6),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(4),
        W::LocalGet(3),
        W::I32Const(7),
        W::Call(static_call(class, MATH, "multiplyExact", "(II)I", linker)?),
        W::Call(static_call(class, MATH, "addExact", "(II)I", linker)?),
    ]);
    create(class, linker, code)
}

fn create<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Call(static_call(
        class,
        Builtin::Period,
        "of",
        OF,
        linker,
    )?));
    Ok(())
}

const UNIT_NAMES: [&str; 3] = ["YEARS", "MONTHS", "DAYS"];

fn get_unit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    for (slot, name) in UNIT_NAMES.into_iter().enumerate() {
        let unit = linker.object_constant(Builtin::ChronoUnit, name);
        code.extend([
            W::Call(linker.initialize(unit.owner)),
            W::LocalGet(1),
            W::GlobalGet(unit.index),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        field(class, slot as u32, 0, code);
        code.extend([W::I64ExtendI32S, W::Return, W::End]);
    }
    code.push(W::Call(word("Unsupported unit: ", linker)));
    object_string(1, linker, code)?;
    code.extend([W::Call(linker.concatenate_strings(2)), W::LocalSet(2)]);
    let error = linker.exception(Builtin::ZonedDateTime(
        super::zoned_date_time::Class::UnsupportedField,
    ));
    exceptions::throw_new_with_message(error, W::LocalGet(2), code);
    Ok(())
}

fn units<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let list = linker.builtin_instance(Builtin::Collections(collections::Class::ImmutableList));
    let cache = linker.global(Value::Ref(list));
    code.extend([W::GlobalGet(cache), W::RefIsNull, W::If(BlockType::Empty)]);
    collections::snapshot_list(linker, code, |linker, code| {
        for name in UNIT_NAMES {
            let unit = linker.object_constant(Builtin::ChronoUnit, name);
            code.extend([
                W::Call(linker.initialize(unit.owner)),
                W::GlobalGet(unit.index),
            ]);
        }
        code.push(W::ArrayNewFixed {
            array_type_index: linker.classes.load("[Ljava/lang/Object;")?,
            array_size: 3,
        });
        Ok(())
    })?;
    code.extend([W::GlobalSet(cache), W::End, W::GlobalGet(cache)]);
    Ok(())
}

fn components_or(class: u32, code: &mut Vec<W<'static>>) {
    field(class, YEARS, 0, code);
    for slot in [MONTHS, DAYS] {
        field(class, slot, 0, code);
        code.push(W::I32Or);
    }
}

fn total_months(class: u32, code: &mut Vec<W<'static>>) {
    field(class, YEARS, 0, code);
    code.extend([W::I64ExtendI32S, W::I64Const(12), W::I64Mul]);
    field(class, MONTHS, 0, code);
    code.extend([W::I64ExtendI32S, W::I64Add]);
}

fn return_this_if(code: &mut Vec<W<'static>>) {
    code.extend([W::If(BlockType::Empty), W::LocalGet(0), W::Return, W::End]);
}

fn replace<R: Read + Seek>(
    class: u32,
    selected: u32,
    value: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    for slot in [YEARS, MONTHS, DAYS] {
        if slot == selected {
            code.push(W::LocalGet(value));
        } else {
            field(class, slot, 0, code);
        }
    }
    create(class, linker, code)
}

fn period_text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    components_or(class, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word("P0D", linker)),
        W::Return,
        W::End,
    ]);
    let decimal = static_call(
        class,
        Builtin::Wrapper(Primitive::Int),
        "toString",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let join = linker.concatenate_strings(2);
    code.push(W::Call(word("P", linker)));
    for (slot, unit) in [(YEARS, "Y"), (MONTHS, "M"), (DAYS, "D")] {
        field(class, slot, 0, code);
        code.extend([
            W::I32Eqz,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word("", linker)),
            W::Else,
        ]);
        field(class, slot, 0, code);
        code.extend([
            W::Call(decimal),
            W::Call(word(unit, linker)),
            W::Call(join),
            W::End,
        ]);
    }
    code.push(W::Call(linker.concatenate_strings(4)));
    Ok(())
}
