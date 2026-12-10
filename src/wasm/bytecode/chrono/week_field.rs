//! Temporal field views over a WeekFields definition.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::PUBLIC,
    wasm::{
        archive_runtime::{
            Import,
            chrono::{Field as ChronoField, Unit, week as abi},
        },
        bytecode::{
            Body,
            concat::word,
            documents::{cast, field, nonnull, virtual_call},
            exceptions::{Builtin, PAYLOAD},
            instant::static_call,
            link::Linker,
            local_date, temporal,
        },
    },
};

use Builtin::{ComputedWeekField, WeekFields};
use abi::Field;
type Class = Builtin;
const ACCESSOR: Builtin = Builtin::Temporal(temporal::Class::Accessor);
const TEMPORAL: Builtin = Builtin::Temporal(temporal::Class::Temporal);
const DEFINITION: u32 = 0;
const KIND: u32 = 1;
const LABEL: u32 = 2;
const BASE: u32 = 3;
const LIMIT: u32 = 4;
const RANGE: u32 = 5;

const GET: &str = "(Ljava/time/temporal/TemporalAccessor;)J";
const REFINE: &str = "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/temporal/ValueRange;";
const RANGE_DESC: &str = "()Ljava/time/temporal/ValueRange;";
const SUPPORT: &str = "(Ljava/time/temporal/TemporalAccessor;)Z";
const ADJUST: &str = "(Ljava/time/temporal/Temporal;J)Ljava/time/temporal/Temporal;";
const UNIT_DESC: &str = "()Ljava/time/temporal/TemporalUnit;";
const ACCESSOR_GET: &str = "(Ljava/time/temporal/TemporalField;)I";
const ACCESSOR_LONG: &str = "(Ljava/time/temporal/TemporalField;)J";
const ACCESSOR_SUPPORT: &str = "(Ljava/time/temporal/TemporalField;)Z";

pub(in crate::wasm::bytecode) const FIELDS: &[ValType] =
    &[PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Slot(u32),
    Boolean(bool),
    Supported,
    Get,
    Refine,
    Adjust,
    DisplayName,
    Text,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode) fn] class, name, descriptor => Self;
        (ComputedWeekField, "getBaseUnit", UNIT_DESC) => Self::Slot(BASE),
        (ComputedWeekField, "getRangeUnit", UNIT_DESC) => Self::Slot(LIMIT),
        (ComputedWeekField, "range", RANGE_DESC) => Self::Slot(RANGE),
        (ComputedWeekField, "isDateBased", "()Z") => Self::Boolean(true),
        (ComputedWeekField, "isTimeBased", "()Z") => Self::Boolean(false),
        (ComputedWeekField, "isSupportedBy", SUPPORT) => Self::Supported,
        (ComputedWeekField, "getFrom", GET) => Self::Get,
        (ComputedWeekField, "rangeRefinedBy", REFINE) => Self::Refine,
        (ComputedWeekField, "adjustInto", ADJUST) => Self::Adjust,
        (ComputedWeekField, "getDisplayName", "(Ljava/util/Locale;)Ljava/lang/String;") => Self::DisplayName,
        (ComputedWeekField, "toString", "()Ljava/lang/String;") => Self::Text,
    }

    pub fn access(self) -> u16 {
        PUBLIC
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Slot(slot) => {
                field(class, slot, 0, &mut code);
                vec![]
            }
            Self::Boolean(value) => {
                code.push(W::I32Const(i32::from(value)));
                vec![]
            }
            Self::Supported => {
                supported(class, linker, &mut code)?;
                vec![]
            }
            Self::Get => {
                get(class, linker, &mut code)?;
                vec![ValType::I32]
            }
            Self::Refine => {
                refine(class, linker, &mut code)?;
                vec![ValType::I64, ValType::I64]
            }
            Self::Adjust => {
                adjust(class, linker, &mut code)?;
                vec![ValType::I64, ValType::I64]
            }
            Self::DisplayName => {
                nonnull(1, linker, &mut code);
                field(class, LABEL, 0, &mut code);
                vec![]
            }
            Self::Text => {
                let string = virtual_call(WeekFields, "toString", "()Ljava/lang/String;", linker)?;
                field(class, LABEL, 0, &mut code);
                code.push(W::Call(word("[", linker)));
                field(class, DEFINITION, 0, &mut code);
                code.extend([
                    W::Call(string),
                    W::Call(word("]", linker)),
                    W::Call(linker.concatenate_strings(4)),
                ]);
                vec![]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn open<R: Read + Seek>(
    owner: u32,
    kind: Field,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let cache = super::week_fields::COMPUTED + kind as u32;
    field(owner, cache, 0, code);
    code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
    let kind_type = linker.builtin_instance(ComputedWeekField);
    code.extend([
        W::LocalGet(0),
        cast(owner),
        W::LocalGet(0),
        W::I32Const(kind as i32),
        W::Call(word(kind.name(), linker)),
    ]);
    match kind {
        Field::Day => {
            chrono_unit(Unit::Days, linker, code);
            chrono_unit(Unit::Weeks, linker, code);
        }
        Field::Month => {
            chrono_unit(Unit::Weeks, linker, code);
            chrono_unit(Unit::Months, linker, code);
        }
        Field::Year => {
            chrono_unit(Unit::Weeks, linker, code);
            chrono_unit(Unit::Years, linker, code);
        }
        Field::WeekBased => {
            chrono_unit(Unit::Weeks, linker, code);
            super::week_unit::unit(false, linker, code);
        }
        Field::WeekBasedYear => {
            super::week_unit::unit(false, linker, code);
            chrono_unit(Unit::Forever, linker, code);
        }
    }
    code.extend(kind.range().map(W::I64Const));
    code.extend([
        W::StructNew(linker.builtin_instance(Builtin::ValueRange)),
        W::StructNew(kind_type),
        W::LocalTee(1),
        W::StructSet {
            struct_type_index: owner,
            field_index: cache,
        },
        W::End,
        W::LocalGet(1),
    ]);
}

pub(super) fn chrono_unit<R: Read + Seek>(
    unit: Unit,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let unit = linker.object_constant(Builtin::ChronoUnit, unit.name());
    code.extend([
        W::Call(linker.initialize(unit.owner)),
        W::GlobalGet(unit.index),
    ]);
}

pub(super) fn chrono_field<R: Read + Seek>(
    field: ChronoField,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let field = linker.object_constant(Builtin::ChronoField, field.name());
    code.extend([
        W::Call(linker.initialize(field.owner)),
        W::GlobalGet(field.index),
    ]);
}

fn supported<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, linker, code);
    let test = virtual_call(ACCESSOR, "isSupported", ACCESSOR_SUPPORT, linker)?;
    code.push(W::LocalGet(1));
    chrono_field(ChronoField::DayOfWeek, linker, code);
    code.extend([
        W::Call(test),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    for (kind, required) in [
        (Field::Month, ChronoField::DayOfMonth),
        (Field::Year, ChronoField::DayOfYear),
        (Field::WeekBased, ChronoField::DayOfYear),
        (Field::WeekBasedYear, ChronoField::Year),
    ] {
        test_kind(class, kind, code);
        code.extend([W::If(BlockType::Empty), W::LocalGet(1)]);
        chrono_field(required, linker, code);
        code.extend([W::Call(test), W::Return, W::End]);
    }
    code.push(W::I32Const(1));
    Ok(())
}

fn get<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, linker, code);
    test_kind(class, Field::Day, code);
    code.extend([W::If(BlockType::Empty), W::LocalGet(1)]);
    chrono_field(ChronoField::DayOfWeek, linker, code);
    code.extend([
        W::Call(virtual_call(ACCESSOR, "get", ACCESSOR_GET, linker)?),
        W::LocalSet(2),
    ]);
    code.extend([W::LocalGet(2), W::I32Const(7), W::I32Add]);
    first_day(class, linker, code);
    code.extend([
        W::I32Sub,
        W::I32Const(7),
        W::I32RemU,
        W::I32Const(1),
        W::I32Add,
        W::I64ExtendI32S,
        W::Return,
        W::End,
    ]);
    calculate(class, abi::VALUE, W::I64Const(0), linker, code)?;
    code.push(W::Drop);
    Ok(())
}

fn refine<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    test_kind(class, Field::Day, code);
    test_kind(class, Field::WeekBasedYear, code);
    code.extend([W::I32Or, W::If(BlockType::Empty)]);
    field(class, RANGE, 0, code);
    code.extend([W::Return, W::End]);
    nonnull(1, linker, code);
    calculate(class, abi::LIMITS, W::I64Const(0), linker, code)?;
    code.extend([
        W::LocalSet(3),
        W::LocalTee(2),
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(3),
        W::StructNew(linker.builtin_instance(Builtin::ValueRange)),
    ]);
    Ok(())
}

fn adjust<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, linker, code);
    let check = virtual_call(
        Builtin::ValueRange,
        "checkValidValue",
        "(JLjava/time/temporal/TemporalField;)J",
        linker,
    )?;
    let get = virtual_call(ACCESSOR, "get", ACCESSOR_GET, linker)?;
    field(class, RANGE, 0, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(0),
        W::Call(check),
        W::LocalSet(2),
        W::LocalGet(1),
        W::LocalGet(0),
        W::Call(get),
        W::I64ExtendI32S,
        W::LocalTee(3),
        W::LocalGet(2),
        W::I64Eq,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
    ]);
    test_kind(class, Field::WeekBasedYear, code);
    code.push(W::If(BlockType::Empty));
    calculate(class, abi::MOVE_TO_YEAR, W::LocalGet(2), linker, code)?;
    let date = Builtin::LocalDate(local_date::Class::Date);
    let of_epoch = static_call(
        class,
        date,
        "ofEpochDay",
        "(J)Ljava/time/LocalDate;",
        linker,
    )?;
    code.extend([W::Drop, W::Call(of_epoch), W::Return, W::End]);
    let plus = virtual_call(
        TEMPORAL,
        "plus",
        "(JLjava/time/temporal/TemporalUnit;)Ljava/time/temporal/Temporal;",
        linker,
    )?;
    code.extend([W::LocalGet(1), W::LocalGet(2), W::LocalGet(3), W::I64Sub]);
    field(class, BASE, 0, code);
    code.push(W::Call(plus));
    Ok(())
}

fn test_kind(class: u32, kind: Field, code: &mut Vec<W<'static>>) {
    field(class, KIND, 0, code);
    code.extend([W::I32Const(kind as i32), W::I32Eq]);
}

fn first_day<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let owner = linker.classes.load_builtin(WeekFields);
    let weekday = linker.classes.load_builtin(super::week_fields::DOW);
    field(class, DEFINITION, 0, code);
    code.extend([
        cast(owner),
        W::StructGet {
            struct_type_index: owner,
            field_index: super::week_fields::DAY,
        },
        cast(weekday),
        W::StructGet {
            struct_type_index: weekday,
            field_index: 1,
        },
        W::I32Const(1),
        W::I32Add,
    ]);
}

fn calculate<R: Read + Seek>(
    class: u32,
    operation: i32,
    value: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let get_day = virtual_call(ACCESSOR, "getLong", ACCESSOR_LONG, linker)?;
    code.push(W::I32Const(operation));
    field(class, KIND, 0, code);
    code.push(W::LocalGet(1));
    chrono_field(ChronoField::EpochDay, linker, code);
    code.push(W::Call(get_day));
    first_day(class, linker, code);
    let owner = linker.classes.load_builtin(WeekFields);
    field(class, DEFINITION, 0, code);
    code.extend([
        cast(owner),
        W::StructGet {
            struct_type_index: owner,
            field_index: super::week_fields::MINIMUM,
        },
        value,
        W::Call(linker.import(Import::WeekFieldOp)),
    ]);
    Ok(())
}
