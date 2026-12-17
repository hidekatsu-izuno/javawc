//! The standard temporal field and unit enums and immutable ranges.
use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{Instruction as W, ValType};

use crate::{
    java::classfile::{PUBLIC, STATIC},
    wasm::archive_runtime::chrono::{Field, Unit},
};

use super::{
    Body,
    documents::{field, nonnull, virtual_call},
    enums,
    exceptions::{Builtin, PAYLOAD},
    link::Linker,
    temporal,
};

pub(super) mod adjusters;
mod duration;
pub(super) mod iso_field;
pub(super) mod julian;
pub(super) mod local;
mod range;
pub(super) mod week_field;
pub(super) mod week_fields;
pub(super) mod week_unit;
pub(super) use duration::duration_between;

pub(super) const FIELD_FIELDS: &[ValType] = &[PAYLOAD; 4];
pub(super) const UNIT_FIELDS: &[ValType] = &[PAYLOAD; 2];
pub(super) const RANGE_FIELDS: &[ValType] = &[ValType::I64; 4];

const ACCESSOR: Builtin = Builtin::Temporal(temporal::Class::Accessor);
const TEMPORAL: Builtin = Builtin::Temporal(temporal::Class::Temporal);
const FIELD: Builtin = Builtin::Temporal(temporal::Class::Field);
const UNIT: Builtin = Builtin::Temporal(temporal::Class::Unit);

const FIELD_ARG: &str = "(Ljava/time/temporal/TemporalField;)Z";
const UNIT_ARG: &str = "(Ljava/time/temporal/TemporalUnit;)Z";
const RANGE: &str = "()Ljava/time/temporal/ValueRange;";
const FIELD_RANGE: &str = "(Ljava/time/temporal/TemporalField;)Ljava/time/temporal/ValueRange;";
const GET_LONG: &str = "(Ljava/time/temporal/TemporalField;)J";
const WITH: &str = "(Ljava/time/temporal/TemporalField;J)Ljava/time/temporal/Temporal;";
const PLUS: &str = "(JLjava/time/temporal/TemporalUnit;)Ljava/time/temporal/Temporal;";
const UNTIL: &str = "(Ljava/time/temporal/Temporal;Ljava/time/temporal/TemporalUnit;)J";
const RANGE_CHECK: &str = "(JLjava/time/temporal/TemporalField;)J";
const RANGE_CHECK_INT: &str = "(JLjava/time/temporal/TemporalField;)I";
const GET_FROM: &str = "(Ljava/time/temporal/TemporalAccessor;)J";
const ADJUST_INTO: &str = "(Ljava/time/temporal/Temporal;J)Ljava/time/temporal/Temporal;";
const BETWEEN: &str = "(Ljava/time/temporal/Temporal;Ljava/time/temporal/Temporal;)J";

use Builtin::{ChronoField, ChronoUnit};
type Class = Builtin;

fn word<R: Read + Seek>(text: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::Call(super::concat::word(text, linker)));
}

pub(super) fn emit_constant<R: Read + Seek>(
    builtin: Builtin,
    ordinal: usize,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.builtin_instance(builtin);
    if builtin == ChronoField {
        let field = Field::at(ordinal as i32).unwrap();
        let units = linker.classes.load_builtin(ChronoUnit);
        code.push(W::Call(linker.initialize(units)));
        word(field.name(), linker, code);
        code.push(W::I32Const(ordinal as i32));
        word(field.label(), linker, code);
        let (base, limit) = field.units();
        for unit in [base, limit] {
            code.push(W::GlobalGet(
                linker.object_constant(ChronoUnit, unit.name()).index,
            ));
        }
        let release = linker.classes.target_release();
        let range = linker.builtin_instance(Builtin::ValueRange);
        code.extend(field.range(i32::from(release)).0.map(W::I64Const));
        code.push(W::StructNew(range));
    } else {
        let unit = Unit::at(ordinal as i32).unwrap();
        word(unit.name(), linker, code);
        code.push(W::I32Const(ordinal as i32));
        word(unit.label(), linker, code);
        let (seconds, nanos) = unit.duration();
        let duration = linker.builtin_instance(Builtin::Http(super::http::Class::Duration));
        code.extend([
            W::I64Const(seconds),
            W::I32Const(nanos),
            W::StructNew(duration),
        ]);
    }
    code.push(W::StructNew(class));
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Values,
    ValueOf,
    Slot(u32),
    DisplayName,
    OrdinalRange(i32, i32),
    Check(bool),
    Delegate {
        owner: Builtin,
        name: &'static str,
        descriptor: &'static str,
        args: &'static [u32],
    },
    Range(range::Method),
}

impl Method {
    runtime_methods! {
        enum_class, name, descriptor => Self;
        (ChronoField, "values", "()[Ljava/time/temporal/ChronoField;") => Self::Values,
        (ChronoUnit, "values", "()[Ljava/time/temporal/ChronoUnit;") => Self::Values,
        (ChronoField, "valueOf", "(Ljava/lang/String;)Ljava/time/temporal/ChronoField;") => Self::ValueOf,
        (ChronoUnit, "valueOf", "(Ljava/lang/String;)Ljava/time/temporal/ChronoUnit;") => Self::ValueOf,
        (ChronoField | ChronoUnit, "toString", "()Ljava/lang/String;") => Self::Slot(2),
        (ChronoField, "getDisplayName", "(Ljava/util/Locale;)Ljava/lang/String;") => Self::DisplayName,
        (ChronoField, "getBaseUnit", "()Ljava/time/temporal/TemporalUnit;") => Self::Slot(3),
        (ChronoField, "getRangeUnit", "()Ljava/time/temporal/TemporalUnit;") => Self::Slot(4),
        (ChronoField, "range", RANGE) => Self::Slot(5),
        (ChronoField, "isDateBased", "()Z") => Self::OrdinalRange(Field::DayOfWeek as i32, Field::Era as i32),
        (ChronoField, "isTimeBased", "()Z") => Self::OrdinalRange(0, Field::AmPmOfDay as i32),
        (ChronoField, "checkValidValue", "(J)J") => Self::Check(false),
        (ChronoField, "checkValidIntValue", "(J)I") => Self::Check(true),
        (ChronoField, "isSupportedBy", "(Ljava/time/temporal/TemporalAccessor;)Z") =>
            Self::Delegate { owner: ACCESSOR, name: "isSupported", descriptor: FIELD_ARG, args: &[1, 0] },
        (ChronoField, "rangeRefinedBy", "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/temporal/ValueRange;") =>
            Self::Delegate { owner: ACCESSOR, name: "range", descriptor: FIELD_RANGE, args: &[1, 0] },
        (ChronoField, "getFrom", GET_FROM) =>
            Self::Delegate { owner: ACCESSOR, name: "getLong", descriptor: GET_LONG, args: &[1, 0] },
        (ChronoField, "adjustInto", ADJUST_INTO) =>
            Self::Delegate { owner: TEMPORAL, name: "with", descriptor: WITH, args: &[1, 0, 2] },
        (ChronoUnit, "getDuration", "()Ljava/time/Duration;") => Self::Slot(3),
        (ChronoUnit, "isDateBased", "()Z") => Self::OrdinalRange(Unit::Days as i32, Unit::Eras as i32),
        (ChronoUnit, "isTimeBased", "()Z") => Self::OrdinalRange(0, Unit::HalfDays as i32),
        (ChronoUnit, "isDurationEstimated", "()Z") => Self::OrdinalRange(Unit::Days as i32, Unit::Forever as i32),
        (ChronoUnit, "isSupportedBy", "(Ljava/time/temporal/Temporal;)Z") =>
            Self::Delegate { owner: TEMPORAL, name: "isSupported", descriptor: UNIT_ARG, args: &[1, 0] },
        (ChronoUnit, "addTo", ADJUST_INTO) =>
            Self::Delegate { owner: TEMPORAL, name: "plus", descriptor: PLUS, args: &[1, 2, 0] },
        (ChronoUnit, "between", BETWEEN) =>
            Self::Delegate { owner: TEMPORAL, name: "until", descriptor: UNTIL, args: &[1, 2, 0] },
    }

    pub fn find(builtin: Builtin, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(builtin, name, descriptor)
            .or_else(|| range::Method::operation(builtin, name, descriptor).map(Self::Range))
    }

    pub fn signatures(builtin: Builtin) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(builtin).chain(range::Method::operation_signatures(builtin))
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Values | Self::ValueOf => PUBLIC | STATIC,
            Self::Range(method) => method.access(),
            _ => PUBLIC,
        }
    }
}

pub(super) fn emit<R: Read + Seek>(
    builtin: Builtin,
    method: Method,
    linker: &mut Linker<R>,
) -> Result<Body> {
    if let Method::Range(method) = method {
        return range::emit(method, linker);
    }
    let class = linker.classes.load_builtin(builtin);
    let mut code = Vec::new();
    match method {
        Method::Values => enums::values(builtin, linker, &mut code)?,
        Method::ValueOf => enums::value_of(builtin, linker, &mut code),
        Method::Slot(index) => field(class, index, 0, &mut code),
        Method::DisplayName => display_name(Some(class), linker, &mut code)?,
        Method::OrdinalRange(min, max) => {
            field(class, 1, 0, &mut code);
            code.extend([
                W::I32Const(min),
                W::I32Sub,
                W::I32Const(max - min),
                W::I32LeU,
            ]);
        }
        Method::Check(int) => {
            field(class, 5, 0, &mut code);
            code.extend([
                W::LocalGet(1),
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::ValueRange,
                    if int {
                        "checkValidIntValue"
                    } else {
                        "checkValidValue"
                    },
                    if int { RANGE_CHECK_INT } else { RANGE_CHECK },
                    linker,
                )?),
            ]);
        }
        Method::Delegate {
            owner,
            name,
            descriptor,
            args,
        } => {
            nonnull(1, linker, &mut code);
            code.extend(args.iter().copied().map(W::LocalGet));
            code.push(W::Call(virtual_call(owner, name, descriptor, linker)?));
        }
        Method::Range(_) => unreachable!(),
    }
    code.push(W::End);
    Ok(Body::new([], code))
}

fn display_name<R: Read + Seek>(
    chrono: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::archive_runtime::{Import, zoned_date_time::TEXT_CHRONO_FIELD};
    super::zoned_date_time::require_nonnull(1, "locale", linker, code);
    let locale = linker
        .classes
        .load_builtin(Builtin::Collections(super::collections::Class::Locale));
    code.extend([
        W::LocalGet(1),
        super::documents::cast(locale),
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load("[C")?),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::I32Const(TEXT_CHRONO_FIELD),
        W::I32Const(0),
    ]);
    if let Some(class) = chrono {
        field(class, 1, 0, code);
    } else {
        code.push(W::I32Const(Field::NAMES.len() as i32));
    }
    code.extend([
        W::Call(linker.import(Import::TimeDisplayName)),
        W::StructNew(linker.runtime_string()),
    ]);
    Ok(())
}
