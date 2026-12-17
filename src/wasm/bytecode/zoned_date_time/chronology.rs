//! Chronology factories, including IsoChronology's covariant return types.
use super::resolve_date::DESC as RESOLVE_DESC;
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
    Lookup(bool),
    Available,
    Resolve(bool),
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
        (Chronology, "resolveDate", RESOLVE_DESC) => Self::Abstract,
        (AbstractChronology, "resolveDate", RESOLVE_DESC) => Self::Resolve(false),
        (IsoChronology, "resolveDate", RESOLVE_DESC | "(Ljava/util/Map;Ljava/time/format/ResolverStyle;)Ljava/time/LocalDate;") => Self::Resolve(descriptor == RESOLVE_DESC),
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
        (Chronology, "getAvailableChronologies", "()Ljava/util/Set;") => Self::Available,
        (Chronology, "of", "(Ljava/lang/String;)Ljava/time/chrono/Chronology;") => Self::Lookup(false),
        (Chronology, "ofLocale", "(Ljava/util/Locale;)Ljava/time/chrono/Chronology;") => Self::Lookup(true),
        (Chronology, "from", "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/Chronology;") => Self::From,
        (Chronology, "range", "(Ljava/time/temporal/ChronoField;)Ljava/time/temporal/ValueRange;") => Self::Abstract,
        (IsoChronology, "range", "(Ljava/time/temporal/ChronoField;)Ljava/time/temporal/ValueRange;") => Self::Range,
        (Chronology | IsoChronology, "epochSecond", "(IIIIIILjava/time/ZoneOffset;)J") => Self::Epoch,
        (Chronology | IsoChronology, "isIsoBased", "()Z") => Self::IsoBased,
    }

    pub(super) fn find(kind: Class, name: &str, descriptor: &str) -> Option<Self> {
        if kind == AbstractChronology {
            return Self::operation(kind, name, descriptor);
        }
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
                Self::From | Self::Lookup(_) | Self::Available => STATIC,
                Self::Abstract => ABSTRACT,
                Self::Resolve(true)
                | Self::EraDate(_, true)
                | Self::EraOf(true)
                | Self::Factory(_, true) => BRIDGE | SYNTHETIC,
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
            Self::Resolve(_) if kind == AbstractChronology => {
                resolve_date::emit(class, linker, locals, code)?
            }
            Self::Resolve(_) => resolve_date::delegate(class, linker, code)?,
            Self::Available => available(class, linker, locals, code)?,
            Self::Lookup(locale) => lookup(locale, class, linker, locals, code)?,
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
                if kind == Chronology && f.name == "dateNow" {
                    return date_now(class, f, linker, code);
                }
                if bridge {
                    code.push(W::LocalGet(0));
                }
                code.extend((1..=f.arguments).map(W::LocalGet));
                if bridge {
                    code.push(W::Call(virtual_call(ISO, f.name, f.concrete, linker)?));
                } else {
                    code.push(W::Call(instant::static_call(
                        class, f.target, f.method, f.concrete, linker,
                    )?));
                }
            }
        }
        Ok(())
    }
}

// Preserve virtual dispatch through dateNow(Clock) even when the caller
// supplies no clock. A provider can override that overload independently.
fn date_now<R: Read + Seek>(
    class: u32,
    factory: &Factory,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const CLOCK_DATE: &str = "(Ljava/time/Clock;)Ljava/time/chrono/ChronoLocalDate;";
    code.push(W::LocalGet(0));
    if factory.erased == CLOCK_DATE {
        code.extend([
            W::LocalGet(1),
            W::Call(instant::static_call(
                class,
                DATE,
                "now",
                factory.concrete,
                linker,
            )?),
            W::Call(virtual_call(
                API,
                "date",
                "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/ChronoLocalDate;",
                linker,
            )?),
        ]);
    } else {
        let (name, desc) = if factory.arguments == 0 {
            ("systemDefaultZone", "()Ljava/time/Clock;")
        } else {
            code.push(W::LocalGet(1));
            ("system", "(Ljava/time/ZoneId;)Ljava/time/Clock;")
        };
        code.extend([
            W::Call(instant::static_call(
                class,
                Clock.builtin(),
                name,
                desc,
                linker,
            )?),
            W::Call(virtual_call(API, "dateNow", CLOCK_DATE, linker)?),
        ]);
    }
    Ok(())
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

pub(in crate::wasm::bytecode) fn local_date_time<R: Read + Seek>(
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

pub(in crate::wasm::bytecode) fn zoned_date_time<R: Read + Seek>(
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

// Static lookups prefer the runtime singletons. Application providers are
// discovered anew through the caller's context class loader on a miss.
fn lookup<R: Read + Seek>(
    locale: bool,
    class: u32,
    linker: &mut Linker<R>,
    locals: &mut Vec<ValType>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::collections;
    require_nonnull(0, if locale { "locale" } else { "id" }, linker, code);
    if locale {
        code.extend([
            W::LocalGet(0),
            W::Call(concat::word("ca", linker)),
            W::Call(virtual_call(
                Builtin::Collections(collections::Class::Locale),
                "getUnicodeLocaleType",
                "(Ljava/lang/String;)Ljava/lang/String;",
                linker,
            )?),
            W::LocalTee(0),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        iso(linker, code);
        code.extend([W::Return, W::End]);
    }
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    // Hijrah and islamic are ID aliases, not Unicode calendar types.
    let aliases = (!locale).then_some((
        local_date::Class::HijrahChronology.builtin(),
        "Hijrah",
        "islamic",
    ));
    for (owner, id, ty) in calendars().into_iter().chain(aliases) {
        code.extend([
            W::LocalGet(0),
            W::Call(concat::word(ty, linker)),
            W::Call(equals),
        ]);
        if !locale || owner == ISO {
            code.extend([
                W::LocalGet(0),
                W::Call(concat::word(if locale { "iso" } else { id }, linker)),
                W::Call(equals),
                W::I32Or,
            ]);
        }
        let slot = linker.object_constant(owner, "INSTANCE");
        code.extend([
            W::If(BlockType::Empty),
            W::Call(linker.initialize(slot.owner)),
            W::GlobalGet(slot.index),
            W::Return,
            W::End,
        ]);
    }
    providers(class, linker, locals, code, |linker, code| {
        for getter in ["getId", "getCalendarType"] {
            if locale && getter == "getId" {
                continue;
            }
            code.extend([
                W::LocalGet(0),
                W::LocalGet(2),
                W::Call(virtual_call(API, getter, GET_ID, linker)?),
                W::Call(equals),
                W::If(BlockType::Empty),
                W::LocalGet(2),
                W::Return,
                W::End,
            ]);
        }
        Ok(())
    })?;
    let prefix = if locale {
        "Unknown calendar system: "
    } else {
        "Unknown chronology: "
    };
    code.extend([
        W::Call(concat::word(prefix, linker)),
        W::LocalGet(0),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(0),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::DateTimeException),
        W::LocalGet(0),
        code,
    );
    Ok(())
}

// Built-ins already know the label index. Providers can use the same
// localized labels by returning the corresponding Unicode calendar type.
// iso8601 has no calendarname resource, so custom providers keep their ID.
pub(super) fn display_label<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let labels = [
        abi::TEXT_ISO,
        abi::TEXT_HIJRAH_CALENDAR,
        abi::TEXT_JAPANESE_CALENDAR,
        abi::TEXT_MINGUO_CALENDAR,
        abi::TEXT_THAI_CALENDAR,
    ];
    code.push(W::Block(BlockType::Empty));
    for ((owner, _, _), label) in calendars().into_iter().zip(labels) {
        code.extend([
            W::I32Const(label),
            W::LocalSet(3),
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(linker.classes.load_builtin(owner))),
            W::BrIf(0),
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(API, "getCalendarType", GET_ID, linker)?),
        W::LocalSet(4),
    ]);
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    for ((_, _, ty), label) in calendars().into_iter().zip(labels).skip(1) {
        code.extend([
            W::I32Const(label),
            W::LocalSet(3),
            W::Call(concat::word(ty, linker)),
            W::LocalGet(4),
            W::Call(equals),
            W::BrIf(0),
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(API, "getId", GET_ID, linker)?),
        W::Return,
        W::End,
    ]);
    Ok(())
}

fn calendars() -> [(Builtin, &'static str, &'static str); 5] {
    [
        (ISO, "ISO", "iso8601"),
        (
            local_date::Class::HijrahChronology.builtin(),
            "Hijrah-umalqura",
            "islamic-umalqura",
        ),
        (
            local_date::Class::JapaneseChronology.builtin(),
            "Japanese",
            "japanese",
        ),
        (
            local_date::Class::MinguoChronology.builtin(),
            "Minguo",
            "roc",
        ),
        (
            local_date::Class::ThaiBuddhistChronology.builtin(),
            "ThaiBuddhist",
            "buddhist",
        ),
    ]
}

// Local 0 holds the lookup key or result set. Locals 1 and 2 are only
// required when the archive declares a provider.
fn providers<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    locals: &mut Vec<ValType>,
    code: &mut Vec<W<'static>>,
    visit: impl FnOnce(&mut Linker<R>, &mut Vec<W<'static>>) -> Result<()>,
) -> Result<()> {
    use crate::wasm::bytecode::{collections, services};
    if linker.classes.declares_service(API) {
        locals.extend([PAYLOAD; 2]);
        let loader = Builtin::Services(services::Class::Loader);
        let iter = Builtin::Collections(collections::Class::Iterator);
        let api = linker.classes.load_builtin(API);
        code.extend([
            W::Call(linker.class_mirror(api).1),
            W::Call(instant::static_call(
                class,
                loader,
                "load",
                "(Ljava/lang/Class;)Ljava/util/ServiceLoader;",
                linker,
            )?),
            W::Call(virtual_call(
                loader,
                "iterator",
                "()Ljava/util/Iterator;",
                linker,
            )?),
            W::LocalSet(1),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(1),
            W::Call(virtual_call(iter, "hasNext", "()Z", linker)?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(1),
            W::Call(virtual_call(iter, "next", "()Ljava/lang/Object;", linker)?),
            W::LocalSet(2),
        ]);
        visit(linker, code)?;
        code.extend([W::Br(0), W::End, W::End]);
    }
    Ok(())
}

fn available<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    locals: &mut Vec<ValType>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::{java::classfile::MethodRef, wasm::bytecode::collections};
    let set = Builtin::Collections(collections::Class::HashSet);
    let ty = linker.builtin_instance(set);
    let ctor = MethodRef {
        class: set.name().into(),
        name: "<init>".into(),
        descriptor: "()V".into(),
    };
    let new = linker.construct(class, &ctor, ty, ty)?.expect("HashSet()");
    let add = virtual_call(set, "add", "(Ljava/lang/Object;)Z", linker)?;
    locals.push(PAYLOAD);
    code.extend([
        W::Call(linker.initialize(ty)),
        W::StructNewDefault(ty),
        W::LocalTee(0),
        W::Call(new),
    ]);
    for (owner, _, _) in calendars() {
        let slot = linker.object_constant(owner, "INSTANCE");
        code.extend([
            W::LocalGet(0),
            W::Call(linker.initialize(slot.owner)),
            W::GlobalGet(slot.index),
            W::Call(add),
            W::Drop,
        ]);
    }
    providers(class, linker, locals, code, |_, code| {
        code.extend([W::LocalGet(0), W::LocalGet(2), W::Call(add), W::Drop]);
        Ok(())
    })?;
    code.push(W::LocalGet(0));
    Ok(())
}
