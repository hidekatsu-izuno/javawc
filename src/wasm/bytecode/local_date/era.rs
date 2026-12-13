//! ISO era constants and the temporal operations inherited by all eras.
use super::*;
use crate::wasm::bytecode::{instant::static_call, zoned_date_time::Class as Zoned};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Of,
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
pub(super) const API: &[(&str, &str, Method)] = &[
    (
        "getDisplayName",
        super::super::zoned_date_time::DISPLAY_NAME,
        Method::Display,
    ),
    ("getValue", "()I", Method::Abstract),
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
    (
        "adjustInto",
        "(Ljava/time/temporal/Temporal;)Ljava/time/temporal/Temporal;",
        Method::Era(Adjust),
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
    let value =
        |linker: &mut Linker<R>| virtual_call(Class::Era.builtin(), "getValue", "()I", linker);
    let field_api = Builtin::Temporal(temporal::Class::Field);
    match op {
        Of => {
            for (i, name) in ["BCE", "CE"].into_iter().enumerate() {
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(i as i32),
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
        Value => field(class, 1, 0, &mut code),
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
                constant(Builtin::ChronoField, "ERA", linker, &mut code);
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
        Range => return temporal::DefaultMethod::Range.emit(linker, code),
        Query => {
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
            constant(Builtin::ChronoUnit, "ERAS", linker, &mut code);
            code.extend([W::Return, W::End]);
            return temporal::DefaultMethod::Query.emit(linker, code);
        }
        Adjust => {
            nonnull(1, linker, &mut code);
            code.push(W::LocalGet(1));
            constant(Builtin::ChronoField, "ERA", linker, &mut code);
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
            constant(Builtin::ChronoField, "ERA", linker, &mut code);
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
