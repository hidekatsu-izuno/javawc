//! The pair created by ChronoLocalDate.atTime for application-defined calendars.
use super::*;
use crate::wasm::bytecode::{local_time, zoned_date_time};

const ACCESSOR: Builtin = Builtin::Temporal(temporal::Class::Accessor);
const FIELD: Builtin = Builtin::Temporal(temporal::Class::Field);
const DATE: Builtin = Builtin::LocalDate(Class::Chrono);
const GET: &str = "(Ljava/time/temporal/TemporalField;)I";
const LONG: &str = "(Ljava/time/temporal/TemporalField;)J";
const RANGE: &str = "(Ljava/time/temporal/TemporalField;)Ljava/time/temporal/ValueRange;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    AtTime,
    Epoch,
    Leap,
    Length,
    Part(u32),
    ReadField(&'static str, &'static str),
    Text,
    Hash,
    Equals,
}

use Method::Stamp;
use Op::*;
pub(super) const METHODS: &[(&str, &str, Method)] = &[
    (
        "toLocalDate",
        "()Ljava/time/chrono/ChronoLocalDate;",
        Stamp(Part(0)),
    ),
    (
        "atZone",
        "(Ljava/time/ZoneId;)Ljava/time/chrono/ChronoZonedDateTime;",
        Method::BindZone,
    ),
    ("toLocalTime", "()Ljava/time/LocalTime;", Stamp(Part(1))),
    ("get", GET, Stamp(ReadField("get", GET))),
    ("getLong", LONG, Stamp(ReadField("getLong", LONG))),
    ("range", RANGE, Stamp(ReadField("range", RANGE))),
    ("toString", "()Ljava/lang/String;", Stamp(Text)),
    ("hashCode", "()I", Stamp(Hash)),
    ("equals", "(Ljava/lang/Object;)Z", Stamp(Equals)),
];

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    match op {
        AtTime => {
            local_time::require(1, "time", linker, code);
            let pair = linker.builtin_instance(Class::ChronoStamp.builtin());
            code.extend([W::LocalGet(0), W::LocalGet(1), W::StructNew(pair)]);
        }
        Epoch | Leap => {
            let chronology = zoned_date_time::Class::Chronology.builtin();
            if matches!(op, Leap) {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        DATE,
                        "getChronology",
                        "()Ljava/time/chrono/Chronology;",
                        linker,
                    )?),
                ]);
            }
            let key = linker.object_constant(
                Builtin::ChronoField,
                if matches!(op, Leap) {
                    "YEAR"
                } else {
                    "EPOCH_DAY"
                },
            );
            code.extend([
                W::LocalGet(0),
                W::Call(linker.initialize(key.owner)),
                W::GlobalGet(key.index),
                W::Call(virtual_call(ACCESSOR, "getLong", LONG, linker)?),
            ]);
            if matches!(op, Leap) {
                code.push(W::Call(virtual_call(
                    chronology,
                    "isLeapYear",
                    "(J)Z",
                    linker,
                )?));
            }
        }
        Length => code.extend([
            W::I32Const(366),
            W::I32Const(365),
            W::LocalGet(0),
            W::Call(virtual_call(DATE, "isLeapYear", "()Z", linker)?),
            W::Select,
        ]),
        Part(slot) => field(class, slot, 0, code),
        ReadField(name, desc) => {
            nonnull(1, linker, code);
            let chrono = linker.classes.load_builtin(Builtin::ChronoField);
            code.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(chrono)),
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::ChronoField,
                    "isTimeBased",
                    "()Z",
                    linker,
                )?),
                W::If(BlockType::Result(PAYLOAD)),
            ]);
            field(class, 1, 0, code);
            code.push(W::Else);
            field(class, 0, 0, code);
            code.extend([
                W::End,
                W::LocalGet(1),
                W::Call(virtual_call(ACCESSOR, name, desc, linker)?),
                W::Return,
                W::End,
            ]);
            // Custom fields see the combined temporal rather than one of its parts.
            if desc == GET {
                for (method, signature) in [("range", RANGE), ("getLong", LONG)] {
                    code.extend([
                        W::LocalGet(0),
                        W::LocalGet(1),
                        W::Call(virtual_call(ACCESSOR, method, signature, linker)?),
                    ]);
                }
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::ValueRange,
                        "checkValidIntValue",
                        "(JLjava/time/temporal/TemporalField;)I",
                        linker,
                    )?),
                ]);
            } else {
                let (method, signature) = if desc == LONG {
                    ("getFrom", "(Ljava/time/temporal/TemporalAccessor;)J")
                } else {
                    (
                        "rangeRefinedBy",
                        "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/temporal/ValueRange;",
                    )
                };
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::Call(virtual_call(FIELD, method, signature, linker)?),
                ]);
            }
        }
        Text | Hash => {
            let text = matches!(op, Text);
            let (name, desc) = if text {
                ("toString", "()Ljava/lang/String;")
            } else {
                ("hashCode", "()I")
            };
            let call = virtual_call(Builtin::Object, name, desc, linker)?;
            field(class, 0, 0, code);
            code.push(W::Call(call));
            if text {
                code.push(W::Call(concat::word("T", linker)));
            }
            field(class, 1, 0, code);
            code.push(W::Call(call));
            code.push(if text {
                W::Call(linker.concatenate_strings(3))
            } else {
                W::I32Xor
            });
        }
        Equals => {
            let ty = linker.classes.load_builtin(Builtin::ChronoLocalDateTime);
            code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::RefEq,
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::Return,
                W::End,
                W::LocalGet(1),
            ]);
            linker.type_test(ty, code);
            code.extend([
                W::If(BlockType::Result(ValType::I32)),
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::ChronoLocalDateTime,
                    "compareTo",
                    "(Ljava/time/chrono/ChronoLocalDateTime;)I",
                    linker,
                )?),
                W::I32Eqz,
                W::Else,
                W::I32Const(0),
                W::End,
            ]);
        }
    }
    Ok(())
}
