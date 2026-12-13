//! Chronology factories, including IsoChronology's covariant return types.
use super::*;

const DATE: Builtin = Builtin::LocalDate(local_date::Class::Date);
const ISO: Builtin = IsoChronology.builtin();
const API: Builtin = Chronology.builtin();

struct Factory {
    name: &'static str,
    concrete: &'static str,
    erased: &'static str,
    target: Builtin,
    method: &'static str,
    arguments: u32,
    abstract_method: bool,
}

macro_rules! factory {
    ($name:literal, $args:literal, $count:literal, $result:literal, $target:expr, $method:literal, $abstract:literal) => {
        Factory {
            name: $name,
            concrete: concat!($args, "Ljava/time/", $result, ";"),
            erased: concat!($args, "Ljava/time/chrono/Chrono", $result, ";"),
            target: $target,
            method: $method,
            arguments: $count,
            abstract_method: $abstract,
        }
    };
}

const FACTORIES: &[Factory] = &[
    factory!("date", "(III)", 3, "LocalDate", DATE, "of", true),
    factory!(
        "dateYearDay",
        "(II)",
        2,
        "LocalDate",
        DATE,
        "ofYearDay",
        true
    ),
    factory!(
        "dateEpochDay",
        "(J)",
        1,
        "LocalDate",
        DATE,
        "ofEpochDay",
        true
    ),
    factory!(
        "date",
        "(Ljava/time/temporal/TemporalAccessor;)",
        1,
        "LocalDate",
        DATE,
        "from",
        true
    ),
    factory!("dateNow", "()", 0, "LocalDate", DATE, "now", false),
    factory!(
        "dateNow",
        "(Ljava/time/ZoneId;)",
        1,
        "LocalDate",
        DATE,
        "now",
        false
    ),
    factory!(
        "dateNow",
        "(Ljava/time/Clock;)",
        1,
        "LocalDate",
        DATE,
        "now",
        false
    ),
    factory!(
        "localDateTime",
        "(Ljava/time/temporal/TemporalAccessor;)",
        1,
        "LocalDateTime",
        Builtin::LocalDateTime,
        "from",
        false
    ),
    factory!(
        "zonedDateTime",
        "(Ljava/time/temporal/TemporalAccessor;)",
        1,
        "ZonedDateTime",
        Zoned.builtin(),
        "from",
        false
    ),
    factory!(
        "zonedDateTime",
        "(Ljava/time/Instant;Ljava/time/ZoneId;)",
        2,
        "ZonedDateTime",
        Zoned.builtin(),
        "ofInstant",
        false
    ),
    factory!("period", "(III)", 3, "Period", Builtin::Period, "of", false),
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory(usize, bool),
    Abstract,
    From,
    Range,
    IsoBased,
    Epoch,
    Proleptic,
    EraOf(bool),
    Eras,
    EraDate(bool, bool),
    EraEpoch,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Chronology, "prolepticYear", "(Ljava/time/chrono/Era;I)I") => Self::Abstract,
        (Chronology, "eraOf", "(I)Ljava/time/chrono/Era;") => Self::Abstract,
        (Chronology, "eras", "()Ljava/util/List;") => Self::Abstract,
        (IsoChronology, "prolepticYear", "(Ljava/time/chrono/Era;I)I") => Self::Proleptic,
        (IsoChronology, "eraOf", "(I)Ljava/time/chrono/Era;" | "(I)Ljava/time/chrono/IsoEra;") => Self::EraOf(descriptor.ends_with("/Era;")),
        (IsoChronology, "eras", "()Ljava/util/List;") => Self::Eras,
        (Chronology | IsoChronology, "date", "(Ljava/time/chrono/Era;III)Ljava/time/chrono/ChronoLocalDate;") => Self::EraDate(false,class == IsoChronology),
        (Chronology | IsoChronology, "dateYearDay", "(Ljava/time/chrono/Era;II)Ljava/time/chrono/ChronoLocalDate;") => Self::EraDate(true,class == IsoChronology),
        (IsoChronology, "date", "(Ljava/time/chrono/Era;III)Ljava/time/LocalDate;") => Self::EraDate(false,false),
        (IsoChronology, "dateYearDay", "(Ljava/time/chrono/Era;II)Ljava/time/LocalDate;") => Self::EraDate(true,false),
        (Chronology, "epochSecond", "(Ljava/time/chrono/Era;IIIIIILjava/time/ZoneOffset;)J") => Self::EraEpoch,
        (Chronology, "from", "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/Chronology;") => Self::From,
        (Chronology, "range", "(Ljava/time/temporal/ChronoField;)Ljava/time/temporal/ValueRange;") => Self::Abstract,
        (IsoChronology, "range", "(Ljava/time/temporal/ChronoField;)Ljava/time/temporal/ValueRange;") => Self::Range,
        (Chronology | IsoChronology, "epochSecond", "(IIIIIILjava/time/ZoneOffset;)J") => Self::Epoch,
        (Chronology | IsoChronology, "isIsoBased", "()Z") => Self::IsoBased,
    }

    pub(super) fn find(kind: Class, name: &str, descriptor: &str) -> Option<Self> {
        if !matches!(kind, Chronology | IsoChronology) {
            return None;
        }
        Self::operation(kind, name, descriptor).or_else(|| {
            FACTORIES.iter().enumerate().find_map(|(index, f)| {
                if name != f.name {
                    return None;
                }
                if descriptor == f.erased {
                    Some(if kind == Chronology && f.abstract_method {
                        Self::Abstract
                    } else {
                        Self::Factory(index, kind == IsoChronology)
                    })
                } else if kind == IsoChronology && descriptor == f.concrete {
                    Some(Self::Factory(index, false))
                } else {
                    None
                }
            })
        })
    }

    pub(super) fn signatures(kind: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(kind).chain(FACTORIES.iter().flat_map(move |f| {
            [
                matches!(kind, IsoChronology | Chronology).then_some((f.name, f.erased)),
                (kind == IsoChronology).then_some((f.name, f.concrete)),
            ]
            .into_iter()
            .flatten()
        }))
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::From => STATIC,
                Self::Abstract => ABSTRACT,
                Self::EraDate(_, true) | Self::EraOf(true) | Self::Factory(_, true) => {
                    BRIDGE | SYNTHETIC
                }
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        kind: Class,
        class: u32,
        linker: &mut Linker<R>,
        locals: &mut Vec<ValType>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::Proleptic => {
                let era = linker
                    .classes
                    .load_builtin(local_date::Class::IsoEra.builtin());
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(era)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                throw_message(
                    Builtin::ClassCastException,
                    concat::word("Era must be IsoEra", linker),
                    linker,
                    code,
                );
                code.push(W::End);
                field(era, 1, 1, code);
                code.extend([
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(2),
                    W::Else,
                    W::I32Const(1),
                    W::LocalGet(2),
                    W::I32Sub,
                    W::End,
                ]);
            }
            Self::EraOf(_) => code.extend([
                W::LocalGet(1),
                W::Call(instant::static_call(
                    class,
                    local_date::Class::IsoEra.builtin(),
                    "of",
                    "(I)Ljava/time/chrono/IsoEra;",
                    linker,
                )?),
            ]),
            Self::Eras => {
                use crate::wasm::bytecode::{collections, streams};
                code.extend([
                    W::Call(instant::static_call(
                        class,
                        local_date::Class::IsoEra.builtin(),
                        "values",
                        "()[Ljava/time/chrono/IsoEra;",
                        linker,
                    )?),
                    W::Call(instant::static_call(
                        class,
                        Builtin::Streams(streams::Class::Arrays),
                        "asList",
                        "([Ljava/lang/Object;)Ljava/util/List;",
                        linker,
                    )?),
                ]);
                if linker.classes.target_release() >= 9 {
                    code.push(W::Call(instant::static_call(
                        class,
                        Builtin::Collections(collections::Class::Collections),
                        "unmodifiableList",
                        "(Ljava/util/List;)Ljava/util/List;",
                        linker,
                    )?));
                }
            }
            Self::EraDate(..) | Self::EraEpoch => {
                let (last, name, desc) = match self {
                    Self::EraDate(true, _) => {
                        (3, "dateYearDay", "(II)Ljava/time/chrono/ChronoLocalDate;")
                    }
                    Self::EraDate(false, _) => {
                        (4, "date", "(III)Ljava/time/chrono/ChronoLocalDate;")
                    }
                    _ => {
                        require_nonnull(1, "era", linker, code);
                        (8, "epochSecond", "(IIIIIILjava/time/ZoneOffset;)J")
                    }
                };
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        API,
                        "prolepticYear",
                        "(Ljava/time/chrono/Era;I)I",
                        linker,
                    )?),
                ]);
                code.extend((3..=last).map(W::LocalGet));
                code.push(W::Call(virtual_call(API, name, desc, linker)?));
            }
            Self::Epoch => epoch_second(kind, class, linker, code)?,
            Self::IsoBased => code.push(W::I32Const(i32::from(kind == IsoChronology))),
            Self::From => {
                require_nonnull(0, "temporal", linker, code);
                query(class, linker, code)?;
                let api = linker.classes.load_builtin(API);
                linker.bytecode_cast(api, 0, code);
                code.extend([
                    W::LocalTee(0),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                iso(linker, code);
                code.extend([W::Else, W::LocalGet(0), W::End]);
            }
            Self::Range => {
                super::super::documents::nonnull(1, linker, code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::ChronoField,
                        "range",
                        "()Ljava/time/temporal/ValueRange;",
                        linker,
                    )?),
                ]);
            }
            Self::Factory(index, bridge) => {
                let f = &FACTORIES[index];
                if kind == Chronology && f.name == "localDateTime" {
                    return local_date_time(class, linker, code);
                }
                if kind == Chronology && f.name == "zonedDateTime" {
                    if f.arguments == 1 {
                        locals.extend([PAYLOAD; 2]);
                        return zoned_date_time(class, linker, code);
                    }
                    code.extend([W::LocalGet(0), W::LocalGet(1)]);
                    return custom::from_instant(2, 1, linker, code);
                }
                if kind == Chronology && f.name == "period" {
                    code.extend([
                        W::LocalGet(1),
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::LocalGet(0),
                        W::StructNew(linker.builtin_instance(PeriodImpl.builtin())),
                    ]);
                    return Ok(());
                }
                let today = kind == Chronology && f.name == "dateNow";
                if bridge || today {
                    code.push(W::LocalGet(0));
                }
                code.extend((1..=f.arguments).map(W::LocalGet));
                if bridge {
                    code.push(W::Call(virtual_call(ISO, f.name, f.concrete, linker)?));
                } else {
                    code.push(W::Call(instant::static_call(
                        class, f.target, f.method, f.concrete, linker,
                    )?));
                    if today {
                        code.push(W::Call(virtual_call(API, "date", "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/ChronoLocalDate;", linker)?));
                    }
                }
            }
        }
        Ok(())
    }
}

pub(super) fn query<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(0),
        W::Call(instant::static_call(
            class,
            Queries.builtin(),
            "chronology",
            "()Ljava/time/temporal/TemporalQuery;",
            linker,
        )?),
        W::Call(virtual_call(
            Builtin::Temporal(temporal::Class::Accessor),
            "query",
            "(Ljava/time/temporal/TemporalQuery;)Ljava/lang/Object;",
            linker,
        )?),
    ]);
    Ok(())
}

// IsoChronology validates the six fields before the offset. The interface
// validates the offset and time first and leaves date validation to date().
fn epoch_second<R: Read + Seek>(
    kind: Class,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let math = Builtin::Language(super::super::language::Class::Math);
    if kind == Chronology {
        require_nonnull(7, "zoneOffset", linker, code);
    }
    let check = virtual_call(Builtin::ChronoField, "checkValidValue", "(J)J", linker)?;
    for (index, name) in [
        "YEAR",
        "MONTH_OF_YEAR",
        "DAY_OF_MONTH",
        "HOUR_OF_DAY",
        "MINUTE_OF_HOUR",
        "SECOND_OF_MINUTE",
    ]
    .iter()
    .enumerate()
    {
        if kind == Chronology && index < 3 {
            continue;
        }
        let field = linker.object_constant(Builtin::ChronoField, name);
        code.extend([
            W::Call(linker.initialize(field.owner)),
            W::GlobalGet(field.index),
            W::LocalGet(index as u32 + 1),
            W::I64ExtendI32S,
            W::Call(check),
            W::Drop,
        ]);
    }
    if kind == IsoChronology {
        require_nonnull(7, "zoneOffset", linker, code);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(
            API,
            "date",
            "(III)Ljava/time/chrono/ChronoLocalDate;",
            linker,
        )?),
        W::Call(virtual_call(
            local_date::Class::Chrono.builtin(),
            "toEpochDay",
            "()J",
            linker,
        )?),
        W::I64Const(86400),
        W::Call(instant::static_call(
            class,
            math,
            "multiplyExact",
            "(JJ)J",
            linker,
        )?),
        W::LocalGet(4),
        W::I32Const(60),
        W::I32Mul,
        W::LocalGet(5),
        W::I32Add,
        W::I32Const(60),
        W::I32Mul,
        W::LocalGet(6),
        W::I32Add,
        W::LocalGet(7),
        W::Call(virtual_call(
            ZoneOffset.builtin(),
            "getTotalSeconds",
            "()I",
            linker,
        )?),
        W::I32Sub,
        W::I64ExtendI32S,
        W::Call(instant::static_call(
            class, math, "addExact", "(JJ)J", linker,
        )?),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn from_temporal<R: Read + Seek>(
    owner: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.classes.load_builtin(owner);
    let name = owner.name().rsplit('/').next().unwrap();
    let factory = match owner {
        Builtin::LocalDate(local_date::Class::Chrono) => "date",
        Builtin::ChronoLocalDateTime => "localDateTime",
        _ => "zonedDateTime",
    };
    let descriptor = FACTORIES
        .iter()
        .find(|f| {
            f.name == factory
                && f.erased
                    .starts_with("(Ljava/time/temporal/TemporalAccessor;)")
        })
        .unwrap()
        .erased;
    require_nonnull(0, "temporal", linker, code);
    code.push(W::LocalGet(0));
    linker.type_test(class, code);
    code.extend([W::If(BlockType::Empty), W::LocalGet(0), W::Return, W::End]);
    query(class, linker, code)?;
    let api = linker.classes.load_builtin(Chronology.builtin());
    linker.bytecode_cast(api, 1, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(concat::word(
            &format!("Unable to obtain {name} from TemporalAccessor: "),
            linker,
        )),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(virtual_call(Builtin::Class, "toString", GET_ID, linker)?),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(0),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::DateTimeException),
        W::LocalGet(0),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(1),
        W::LocalGet(0),
        W::Call(virtual_call(
            Chronology.builtin(),
            factory,
            descriptor,
            linker,
        )?),
    ]);

    Ok(())
}

fn local_date_time<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let date = virtual_call(
        API,
        "date",
        "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/ChronoLocalDate;",
        linker,
    )?;
    let time = instant::static_call(
        class,
        Builtin::LocalTime,
        "from",
        "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/LocalTime;",
        linker,
    )?;
    let combine = virtual_call(
        local_date::Class::Chrono.builtin(),
        "atTime",
        "(Ljava/time/LocalTime;)Ljava/time/chrono/ChronoLocalDateTime;",
        linker,
    )?;
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(date),
        W::LocalGet(1),
        W::Call(time),
        W::Call(combine),
        W::Return,
    ]);
    exceptions::close_catch(code);
    conversion_error(
        "Unable to obtain ChronoLocalDateTime from TemporalAccessor: ",
        linker,
        code,
    )
}

fn zoned_date_time<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let zone = instant::static_call(
        class,
        ZoneId.builtin(),
        "from",
        "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/ZoneId;",
        linker,
    )?;
    let instant = instant::static_call(
        class,
        Builtin::Instant,
        "from",
        "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/Instant;",
        linker,
    )?;
    let by_instant = virtual_call(
        API,
        "zonedDateTime",
        "(Ljava/time/Instant;Ljava/time/ZoneId;)Ljava/time/chrono/ChronoZonedDateTime;",
        linker,
    )?;
    let local = virtual_call(
        API,
        "localDateTime",
        "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/ChronoLocalDateTime;",
        linker,
    )?;
    let bind = virtual_call(
        Builtin::ChronoLocalDateTime,
        "atZone",
        "(Ljava/time/ZoneId;)Ljava/time/chrono/ChronoZonedDateTime;",
        linker,
    )?;
    exceptions::open_catch(code);
    code.extend([W::LocalGet(1), W::Call(zone), W::LocalSet(2)]);
    // A parsed wall time can carry a zone without supplying an instant.
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(instant),
        W::LocalGet(2),
        W::Call(by_instant),
        W::Return,
    ]);
    exceptions::close_catch(code);
    let error = linker.exception(Builtin::DateTimeException);
    code.extend([
        W::LocalTee(3),
        W::RefTestNonNull(HeapType::Concrete(error)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(0),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(local),
    ]);
    validate_chronology(
        Builtin::ChronoLocalDateTime,
        local_date::Class::ChronoStamp.builtin(),
        3,
        linker,
        code,
    )?;
    code.extend([W::LocalGet(2), W::Call(bind), W::Return]);
    exceptions::close_catch(code);
    conversion_error(
        "Unable to obtain ChronoZonedDateTime from TemporalAccessor: ",
        linker,
        code,
    )
}

fn conversion_error<R: Read + Seek>(
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let error = linker.exception(Builtin::DateTimeException);
    code.extend([
        W::LocalTee(0),
        W::RefTestNonNull(HeapType::Concrete(error)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Throw(exceptions::TAG),
        W::End,
        W::Call(concat::word(message, linker)),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(virtual_call(Builtin::Class, "toString", GET_ID, linker)?),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(1),
    ]);
    code.extend(exceptions::new_throwable(
        error,
        W::LocalGet(0),
        W::LocalGet(1),
        true,
    ));
    code.push(W::Throw(exceptions::TAG));
    Ok(())
}
