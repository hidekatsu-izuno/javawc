//! Calendar era constants and the temporal operations inherited by all eras.
use super::*;
use crate::wasm::bytecode::{instant::static_call, zoned_date_time::Class as Zoned};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Of,
    Name,
    Value,
    Date,
    Bridge,
    Supported,
    Get,
    Long,
    Range,
    Query,
    Adjust,
}
use Operation::*;

pub(super) const ISO: &[(&str, &str, Method)] = &[
    ("of", "(I)Ljava/time/chrono/IsoEra;", Method::Era(Of)),
    ("getValue", "()I", Method::Era(Value)),
    ("values", "()[Ljava/time/chrono/IsoEra;", Method::EnumValues),
    (
        "valueOf",
        "(Ljava/lang/String;)Ljava/time/chrono/IsoEra;",
        Method::EnumValueOf,
    ),
];
macro_rules! calendar_era {
    ($name:ident, $ty:literal $(, $extra:expr)*) => {
        pub(super) const $name: &[(&str, &str, Method)] = &[
            ("of", concat!("(I)Ljava/time/chrono/", $ty, ";"), Method::Era(Of)),
            ("getValue", "()I", Method::Era(Value)),
            ("values", concat!("()[Ljava/time/chrono/", $ty, ";"), Method::EnumValues),
            ("valueOf", concat!("(Ljava/lang/String;)Ljava/time/chrono/", $ty, ";"), Method::EnumValueOf),
            ("getDisplayName", super::super::zoned_date_time::DISPLAY_NAME, Method::Display),
            $($extra,)*
        ];
    };
}
const ERA_RANGE: (&str, &str, Method) = (
    "range",
    "(Ljava/time/temporal/TemporalField;)Ljava/time/temporal/ValueRange;",
    Method::Era(Range),
);
calendar_era!(
    JAPANESE,
    "JapaneseEra",
    ERA_RANGE,
    ("toString", "()Ljava/lang/String;", Method::Era(Name))
);
calendar_era!(MINGUO, "MinguoEra");
calendar_era!(THAI, "ThaiBuddhistEra");
calendar_era!(HIJRAH, "HijrahEra", ERA_RANGE);

pub(super) const API: &[(&str, &str, Method)] = &[
    (
        "getDisplayName",
        super::super::zoned_date_time::DISPLAY_NAME,
        Method::Display,
    ),
    ("getValue", "()I", Method::Abstract),
    (
        "adjustInto",
        "(Ljava/time/temporal/Temporal;)Ljava/time/temporal/Temporal;",
        Method::Era(Adjust),
    ),
];

// Era, Month and DayOfWeek each expose a single ChronoField.
pub(super) const TEMPORAL: &[(&str, &str, Method)] = &[
    (
        "isSupported",
        "(Ljava/time/temporal/TemporalField;)Z",
        Method::Era(Supported),
    ),
    (
        "range",
        "(Ljava/time/temporal/TemporalField;)Ljava/time/temporal/ValueRange;",
        Method::Era(Range),
    ),
    (
        "get",
        "(Ljava/time/temporal/TemporalField;)I",
        Method::Era(Get),
    ),
    (
        "getLong",
        "(Ljava/time/temporal/TemporalField;)J",
        Method::Era(Long),
    ),
    (
        "query",
        "(Ljava/time/temporal/TemporalQuery;)Ljava/lang/Object;",
        Method::Era(Query),
    ),
];

pub(super) fn emit<R: Read + Seek>(
    op: Operation,
    kind: Class,
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let constant = |owner, name, linker: &mut Linker<R>, code: &mut Vec<W<'static>>| {
        let key = linker.object_constant(owner, name);
        code.extend([
            W::Call(linker.initialize(key.owner)),
            W::GlobalGet(key.index),
        ]);
    };
    let (owner, component, precision) = match kind {
        Class::Month => (kind, "MONTH_OF_YEAR", "MONTHS"),
        Class::DayOfWeek => (kind, "DAY_OF_WEEK", "DAYS"),
        _ => (Class::Era, "ERA", "ERAS"),
    };
    let value = |linker: &mut Linker<R>| virtual_call(owner.builtin(), "getValue", "()I", linker);
    let field_api = Builtin::Temporal(temporal::Class::Field);
    match op {
        Of => {
            let first = match kind {
                Class::JapaneseEra => -1,
                Class::HijrahEra => 1,
                _ => 0,
            };
            let names = kind
                .constants(linker.classes.target_release())
                .expect("era constants");
            for (i, &name) in (first..).zip(names) {
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(i),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                constant(kind.builtin(), name, linker, &mut code);
                code.extend([W::Return, W::End]);
            }
            code.extend([
                W::Call(concat::word("Invalid era: ", linker)),
                W::LocalGet(0),
                W::Call(static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(I)Ljava/lang/String;",
                    linker,
                )?),
                W::Call(linker.concatenate_strings(2)),
                W::LocalSet(1),
            ]);
            exceptions::throw_new_with_message(
                linker.exception(Builtin::DateTimeException),
                W::LocalGet(1),
                &mut code,
            );
            code.push(W::End);
            return Ok(Body::new([PAYLOAD], code));
        }
        Value if kind == Class::JapaneseEra => field(class, 0, 0, &mut code),
        Value if kind == Class::HijrahEra => code.push(W::I32Const(1)),
        Value | Name => field(class, 1, 0, &mut code),
        Bridge if linker.classes.target_release() >= 9 => code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                kind.builtin(),
                "getEra",
                "()Ljava/time/chrono/IsoEra;",
                linker,
            )?),
        ]),
        Date | Bridge => {
            if kind == Class::Chrono {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        kind.builtin(),
                        "getChronology",
                        "()Ljava/time/chrono/Chronology;",
                        linker,
                    )?),
                    W::LocalGet(0),
                ]);
                constant(Builtin::ChronoField, component, linker, &mut code);
                code.extend([
                    W::Call(virtual_call(
                        Builtin::Temporal(temporal::Class::Accessor),
                        "get",
                        "(Ljava/time/temporal/TemporalField;)I",
                        linker,
                    )?),
                    W::Call(virtual_call(
                        Zoned::Chronology.builtin(),
                        "eraOf",
                        "(I)Ljava/time/chrono/Era;",
                        linker,
                    )?),
                ]);
            } else {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(kind.builtin(), "getYear", "()I", linker)?),
                    W::I32Const(0),
                    W::I32GtS,
                    W::Call(static_call(
                        class,
                        Class::IsoEra.builtin(),
                        "of",
                        "(I)Ljava/time/chrono/IsoEra;",
                        linker,
                    )?),
                ]);
            }
        }
        Range => {
            if matches!(kind, Class::JapaneseEra | Class::HijrahEra) {
                let (min, max) = if kind == Class::JapaneseEra {
                    (-1, 3)
                } else {
                    (1, 1)
                };
                code.push(W::LocalGet(1));
                constant(Builtin::ChronoField, component, linker, &mut code);
                code.extend([
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::I64Const(min),
                    W::I64Const(max),
                    W::Call(static_call(
                        class,
                        Builtin::ValueRange,
                        "of",
                        "(JJ)Ljava/time/temporal/ValueRange;",
                        linker,
                    )?),
                    W::Return,
                    W::End,
                ]);
            }
            return temporal::DefaultMethod::Range.emit(linker, code);
        }
        Query => {
            if kind == Class::Month {
                code.extend([
                    W::LocalGet(1),
                    W::Call(static_call(
                        class,
                        Zoned::Queries.builtin(),
                        "chronology",
                        "()Ljava/time/temporal/TemporalQuery;",
                        linker,
                    )?),
                    W::RefEq,
                    W::If(BlockType::Empty),
                ]);
                super::super::zoned_date_time::iso(linker, &mut code);
                code.extend([W::Return, W::End]);
            }
            code.extend([
                W::LocalGet(1),
                W::Call(static_call(
                    class,
                    Zoned::Queries.builtin(),
                    "precision",
                    "()Ljava/time/temporal/TemporalQuery;",
                    linker,
                )?),
                W::RefEq,
                W::If(BlockType::Empty),
            ]);
            constant(Builtin::ChronoUnit, precision, linker, &mut code);
            code.extend([W::Return, W::End]);
            return temporal::DefaultMethod::Query.emit(linker, code);
        }
        Adjust => {
            nonnull(1, linker, &mut code);
            code.push(W::LocalGet(1));
            constant(Builtin::ChronoField, component, linker, &mut code);
            code.extend([
                W::LocalGet(0),
                W::Call(value(linker)?),
                W::I64ExtendI32S,
                W::Call(virtual_call(
                    Builtin::Temporal(temporal::Class::Temporal),
                    "with",
                    "(Ljava/time/temporal/TemporalField;J)Ljava/time/temporal/Temporal;",
                    linker,
                )?),
            ]);
        }
        Supported | Get | Long => {
            code.push(W::LocalGet(1));
            constant(Builtin::ChronoField, component, linker, &mut code);
            code.extend([W::RefEq, W::If(BlockType::Empty)]);
            if matches!(op, Supported) {
                code.push(W::I32Const(1));
            } else {
                code.extend([W::LocalGet(0), W::Call(value(linker)?)]);
                if matches!(op, Long) {
                    code.push(W::I64ExtendI32S);
                }
            }
            code.extend([W::Return, W::End]);
            if matches!(op, Get) {
                return temporal::DefaultMethod::Get.emit(linker, code);
            }
            let chrono = linker.classes.load_builtin(Builtin::ChronoField);
            code.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(chrono)),
            ]);
            if matches!(op, Supported) {
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Or,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        field_api,
                        "isSupportedBy",
                        "(Ljava/time/temporal/TemporalAccessor;)Z",
                        linker,
                    )?),
                ]);
            } else {
                code.extend([
                    W::If(BlockType::Empty),
                    W::Call(concat::word("Unsupported field: ", linker)),
                ]);
                concat::object_string(1, linker, &mut code)?;
                code.extend([W::Call(linker.concatenate_strings(2)), W::LocalSet(1)]);
                exceptions::throw_new_with_message(
                    linker.exception(Zoned::UnsupportedField.builtin()),
                    W::LocalGet(1),
                    &mut code,
                );
                code.push(W::End);
                nonnull(1, linker, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        field_api,
                        "getFrom",
                        "(Ljava/time/temporal/TemporalAccessor;)J",
                        linker,
                    )?),
                ]);
            }
        }
    }
    code.push(W::End);
    Ok(Body::new([], code))
}

// JapaneseEra is a class. Its public names differ from the field names,
// and each values() call returns an independent array of shared instances.
pub(super) fn japanese_constants<R: Read + Seek>(
    by_name: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let kind = Class::JapaneseEra;
    let names = kind.constants(linker.classes.target_release()).unwrap();
    code.push(W::Call(linker.initialize(class)));
    if by_name {
        require_nonnull(0, "japaneseEra", linker, code);
    }
    for (&name, label) in names.iter().zip(JAPANESE_NAMES) {
        let slot = linker.object_constant(kind.builtin(), name).index;
        if by_name {
            code.extend([
                W::Call(concat::word(label, linker)),
                W::LocalGet(0),
                W::Call(linker.string_equals()),
                W::If(BlockType::Empty),
                W::GlobalGet(slot),
                W::Return,
                W::End,
            ]);
        } else {
            code.push(W::GlobalGet(slot));
        }
    }
    if by_name {
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::Call(concat::word("japaneseEra is invalid", linker)),
            code,
        );
    } else {
        code.push(W::ArrayNewFixed {
            array_type_index: linker.classes.load("[Ljava/time/chrono/JapaneseEra;")?,
            array_size: names.len() as u32,
        });
    }
    Ok(())
}
