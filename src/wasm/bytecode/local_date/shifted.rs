//! Built-in calendars use the same epoch-day payload as LocalDate.
//! The linked class determines the year offset or era rules.
use super::*;
use crate::wasm::archive_runtime::chrono::{Field, hijrah, japanese, shifted as calendar};
use crate::wasm::bytecode::{
    collections, instant::static_call, streams, zoned_date_time::{self, Class as Zoned},
};
use Method::Shifted as M;
use Op::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Create(Factory, bool),
    Bridge(Factory),
    Calendar(bool),
    Era(bool),
    Variant,
    LocalDateTime,
    ZonedDateTime(bool),
    Resolve(bool),
    Id,
    Type,
    Leap,
    IsoBased,
    Range,
    Proleptic,
    EraOf(bool),
    Eras,
    Text,
    Hash,
    Until,
}
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Factory {
    Date,
    YearDay,
    Epoch,
    From,
    Now,
    AtZone,
    Clock,
    EraDate,
    EraDay,
}
impl Op {
    pub(super) fn flags(self) -> u16 {
        match self {
            Create(_, true) => STATIC,
            Resolve(true) | Bridge(_) | Calendar(true) | Era(true) | EraOf(true) => {
                BRIDGE | SYNTHETIC
            }
            _ => 0,
        }
    }
}

macro_rules! api {
    ($date:ident,$chrono:ident,$name:literal, $length:expr $(,$extra:expr)*) => {
        pub(super) const $date: &[(&str, &str, Method)] = &[
            $($extra,)*
            (
                "of",
                concat!("(III)Ljava/time/chrono/", $name, "Date;"),
                M(Create(Factory::Date, true)),
            ),
            (
                "from",
                concat!(
                    "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/",
                    $name,
                    "Date;"
                ),
                M(Create(Factory::From, true)),
            ),
            (
                "now",
                concat!("()Ljava/time/chrono/", $name, "Date;"),
                M(Create(Factory::Now, true)),
            ),
            (
                "now",
                concat!("(Ljava/time/ZoneId;)Ljava/time/chrono/", $name, "Date;"),
                M(Create(Factory::AtZone, true)),
            ),
            (
                "now",
                concat!("(Ljava/time/Clock;)Ljava/time/chrono/", $name, "Date;"),
                M(Create(Factory::Clock, true)),
            ),
            (
                "getChronology",
                concat!("()Ljava/time/chrono/", $name, "Chronology;"),
                M(Calendar(false)),
            ),
            (
                "getChronology",
                "()Ljava/time/chrono/Chronology;",
                M(Calendar(true)),
            ),
            (
                "getEra",
                concat!("()Ljava/time/chrono/", $name, "Era;"),
                M(Era(false)),
            ),
            ("getEra", "()Ljava/time/chrono/Era;", M(Era(true))),
            ("toEpochDay", "()J", Method::EpochDay),
            ("lengthOfMonth", "()I", Method::Integer($length)),
            (
                "atTime",
                "(Ljava/time/LocalTime;)Ljava/time/chrono/ChronoLocalDateTime;",
                Method::Stamp(chrono_stamp::Op::AtTime),
            ),
            (
                "until",
                "(Ljava/time/chrono/ChronoLocalDate;)Ljava/time/chrono/ChronoPeriod;",
                M(Until),
            ),
            ("toString", "()Ljava/lang/String;", M(Text)),
            ("hashCode", "()I", M(Hash)),
            ("equals", "(Ljava/lang/Object;)Z", Method::Equal),
        ];
        pub(super) const $chrono: &[(&str, &str, Method)] = &[
            ("localDateTime", "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/ChronoLocalDateTime;", M(LocalDateTime)),
            ("zonedDateTime", "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/ChronoZonedDateTime;", M(ZonedDateTime(false))),
            ("zonedDateTime", "(Ljava/time/Instant;Ljava/time/ZoneId;)Ljava/time/chrono/ChronoZonedDateTime;", M(ZonedDateTime(true))),
            ("resolveDate", crate::wasm::bytecode::zoned_date_time::resolve_date::DESC, M(Resolve(true))),
            ("resolveDate", concat!("(Ljava/util/Map;Ljava/time/format/ResolverStyle;)Ljava/time/chrono/", $name, "Date;"), M(Resolve(false))),
            ("getId", "()Ljava/lang/String;", M(Id)),
            ("toString", "()Ljava/lang/String;", M(Id)),
            ("getCalendarType", "()Ljava/lang/String;", M(Type)),
            ("isLeapYear", "(J)Z", M(Leap)),
            ("isIsoBased", "()Z", M(IsoBased)),
            (
                "range",
                "(Ljava/time/temporal/ChronoField;)Ljava/time/temporal/ValueRange;",
                M(Range),
            ),
            ("prolepticYear", "(Ljava/time/chrono/Era;I)I", M(Proleptic)),
            (
                "eraOf",
                concat!("(I)Ljava/time/chrono/", $name, "Era;"),
                M(EraOf(false)),
            ),
            ("eraOf", "(I)Ljava/time/chrono/Era;", M(EraOf(true))),
            ("eras", "()Ljava/util/List;", M(Eras)),
            (
                "date",
                concat!("(III)Ljava/time/chrono/", $name, "Date;"),
                M(Create(Factory::Date, false)),
            ),
            (
                "dateYearDay",
                concat!("(II)Ljava/time/chrono/", $name, "Date;"),
                M(Create(Factory::YearDay, false)),
            ),
            (
                "dateEpochDay",
                concat!("(J)Ljava/time/chrono/", $name, "Date;"),
                M(Create(Factory::Epoch, false)),
            ),
            (
                "date",
                concat!(
                    "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/",
                    $name,
                    "Date;"
                ),
                M(Create(Factory::From, false)),
            ),
            (
                "date",
                concat!(
                    "(Ljava/time/chrono/Era;III)Ljava/time/chrono/",
                    $name,
                    "Date;"
                ),
                M(Create(Factory::EraDate, false)),
            ),
            (
                "dateYearDay",
                concat!(
                    "(Ljava/time/chrono/Era;II)Ljava/time/chrono/",
                    $name,
                    "Date;"
                ),
                M(Create(Factory::EraDay, false)),
            ),
            (
                "dateNow",
                concat!("()Ljava/time/chrono/", $name, "Date;"),
                M(Create(Factory::Now, false)),
            ),
            (
                "dateNow",
                concat!("(Ljava/time/Clock;)Ljava/time/chrono/", $name, "Date;"),
                M(Create(Factory::Clock, false)),
            ),
            (
                "dateNow",
                concat!("(Ljava/time/ZoneId;)Ljava/time/chrono/", $name, "Date;"),
                M(Create(Factory::AtZone, false)),
            ),
            (
                "date",
                "(III)Ljava/time/chrono/ChronoLocalDate;",
                M(Bridge(Factory::Date)),
            ),
            (
                "dateYearDay",
                "(II)Ljava/time/chrono/ChronoLocalDate;",
                M(Bridge(Factory::YearDay)),
            ),
            (
                "dateEpochDay",
                "(J)Ljava/time/chrono/ChronoLocalDate;",
                M(Bridge(Factory::Epoch)),
            ),
            (
                "date",
                "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/ChronoLocalDate;",
                M(Bridge(Factory::From)),
            ),
            (
                "date",
                "(Ljava/time/chrono/Era;III)Ljava/time/chrono/ChronoLocalDate;",
                M(Bridge(Factory::EraDate)),
            ),
            (
                "dateYearDay",
                "(Ljava/time/chrono/Era;II)Ljava/time/chrono/ChronoLocalDate;",
                M(Bridge(Factory::EraDay)),
            ),
            (
                "dateNow",
                "()Ljava/time/chrono/ChronoLocalDate;",
                M(Bridge(Factory::Now)),
            ),
            (
                "dateNow",
                "(Ljava/time/Clock;)Ljava/time/chrono/ChronoLocalDate;",
                M(Bridge(Factory::Clock)),
            ),
            (
                "dateNow",
                "(Ljava/time/ZoneId;)Ljava/time/chrono/ChronoLocalDate;",
                M(Bridge(Factory::AtZone)),
            ),
        ];
    };
}
api!(
    JAPANESEDATE,
    JAPANESECHRONOLOGY,
    "Japanese",
    abi::MONTH_LENGTH,
    ("lengthOfYear", "()I", Method::Integer(abi::JAPANESE_LENGTH)),
    (
        "of",
        "(Ljava/time/chrono/JapaneseEra;III)Ljava/time/chrono/JapaneseDate;",
        M(Create(Factory::EraDate, true))
    )
);
api!(
    HIJRAHDATE,
    HIJRAHCHRONOLOGY,
    "Hijrah",
    abi::HIJRAH_MONTH_LENGTH,
    ("lengthOfYear", "()I", Method::Integer(abi::HIJRAH_LENGTH)),
    ("isLeapYear", "()Z", Method::Stamp(chrono_stamp::Op::Leap)),
    (
        "withVariant",
        "(Ljava/time/chrono/HijrahChronology;)Ljava/time/chrono/HijrahDate;",
        M(Variant)
    )
);
api!(MINGUODATE, MINGUOCHRONOLOGY, "Minguo", abi::MONTH_LENGTH);
api!(
    THAIBUDDHISTDATE,
    THAIBUDDHISTCHRONOLOGY,
    "ThaiBuddhist",
    abi::MONTH_LENGTH
);

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    kind: Class,
    class: u32,
    linker: &mut Linker<R>,
    locals: &mut Vec<ValType>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (date, chrono, era, id, cal, ty) = match kind {
        Class::HijrahDate | Class::HijrahChronology => (
            Class::HijrahDate,
            Class::HijrahChronology,
            Class::HijrahEra,
            hijrah::ID,
            hijrah::CALENDAR,
            "islamic-umalqura",
        ),
        Class::JapaneseDate | Class::JapaneseChronology => (
            Class::JapaneseDate,
            Class::JapaneseChronology,
            Class::JapaneseEra,
            "Japanese",
            japanese::CALENDAR,
            "japanese",
        ),
        Class::MinguoDate | Class::MinguoChronology => (
            Class::MinguoDate,
            Class::MinguoChronology,
            Class::MinguoEra,
            "Minguo",
            calendar::MINGUO,
            "roc",
        ),
        Class::ThaiBuddhistDate | Class::ThaiBuddhistChronology => (
            Class::ThaiBuddhistDate,
            Class::ThaiBuddhistChronology,
            Class::ThaiBuddhistEra,
            "ThaiBuddhist",
            calendar::THAI,
            "buddhist",
        ),
        _ => unreachable!(),
    };
    let jp = cal == japanese::CALENDAR;
    let h = cal == hijrah::CALENDAR;
    let shift = if jp || h {
        0
    } else {
        calendar::year_shift(cal)
    };
    match op {
        Resolve(_) => {
            crate::wasm::bytecode::zoned_date_time::resolve_date::delegate(class, linker, code)?
        }
        LocalDateTime => zoned_date_time::chronology::local_date_time(class, linker, code)?,
        ZonedDateTime(false) => {
            locals.extend([PAYLOAD; 2]);
            zoned_date_time::chronology::zoned_date_time(class, linker, code)?;
        }
        ZonedDateTime(true) => {
            code.extend([W::LocalGet(0), W::LocalGet(1)]);
            zoned_date_time::custom::from_instant(2, 1, linker, code)?;
        }
        Variant => {
            nonnull(1, linker, code);
            code.push(W::LocalGet(0));
        }
        Create(f, _) | Bridge(f) => {
            let base = u32::from(!matches!(op, Create(_, true)));
            let target = linker.builtin_instance(date.builtin());
            match f {
                Factory::Epoch => checked_date(
                    if h {
                        abi::HIJRAH_EPOCH
                    } else if jp {
                        abi::JAPANESE_EPOCH
                    } else {
                        abi::OF_EPOCH_DAY
                    },
                    [vec![W::LocalGet(1)], zero(), zero()],
                    2,
                    target,
                    false,
                    linker,
                    locals,
                    code,
                )?,
                Factory::EraDate | Factory::EraDay if jp => {
                    let era_class = linker.builtin_instance(era.builtin());
                    if base == 0 || matches!(f, Factory::EraDay) {
                        require_nonnull(base, "era", linker, code);
                    }
                    if base != 0 {
                        check_era(era_class, id, linker, code);
                    }
                    let mut packed = Vec::new();
                    field(era_class, 0, base, &mut packed);
                    packed.extend([
                        W::I64ExtendI32S,
                        W::I64Const(32),
                        W::I64Shl,
                        W::LocalGet(base + 1),
                        W::I64ExtendI32U,
                        W::I64Or,
                    ]);
                    let (method, last, params) = if matches!(f, Factory::EraDay) {
                        (abi::JAPANESE_ERA_DAY, zero(), base + 3)
                    } else {
                        (abi::JAPANESE_ERA_DATE, int(base + 3).to_vec(), base + 4)
                    };
                    checked_date(
                        method,
                        [packed, int(base + 2).to_vec(), last],
                        params,
                        target,
                        false,
                        linker,
                        locals,
                        code,
                    )?;
                }
                Factory::Date | Factory::YearDay | Factory::EraDate | Factory::EraDay => {
                    let (mut year, b) = if matches!(f, Factory::EraDate | Factory::EraDay) {
                        (
                            vec![
                                W::LocalGet(0),
                                W::LocalGet(1),
                                W::LocalGet(2),
                                W::Call(virtual_call(
                                    chrono.builtin(),
                                    "prolepticYear",
                                    "(Ljava/time/chrono/Era;I)I",
                                    linker,
                                )?),
                            ],
                            2,
                        )
                    } else {
                        (vec![W::LocalGet(base)], base)
                    };
                    year.extend([W::I32Const(shift as i32), W::I32Sub, W::I64ExtendI32S]);
                    let (method, last, params) = if matches!(f, Factory::YearDay | Factory::EraDay)
                    {
                        (
                            if h {
                                abi::HIJRAH_YEAR_DAY
                            } else if jp {
                                abi::JAPANESE_YEAR_DAY
                            } else {
                                abi::OF_YEAR_DAY
                            },
                            zero(),
                            b + 2,
                        )
                    } else {
                        (
                            if h {
                                abi::HIJRAH_OF
                            } else if jp {
                                abi::JAPANESE_OF
                            } else {
                                abi::OF
                            },
                            int(b + 2).to_vec(),
                            b + 3,
                        )
                    };
                    checked_date(
                        method,
                        [year, int(b + 1).to_vec(), last],
                        params,
                        target,
                        false,
                        linker,
                        locals,
                        code,
                    )?;
                }
                _ => {
                    let (name, desc) = match f {
                        Factory::From => {
                            code.extend([
                                W::LocalGet(base),
                                W::RefTestNonNull(HeapType::Concrete(target)),
                                W::If(BlockType::Empty),
                                W::LocalGet(base),
                                W::Return,
                                W::End,
                            ]);
                            (
                                "from",
                                "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/LocalDate;",
                            )
                        }
                        Factory::Now => ("now", "()Ljava/time/LocalDate;"),
                        Factory::Clock => ("now", "(Ljava/time/Clock;)Ljava/time/LocalDate;"),
                        Factory::AtZone => ("now", "(Ljava/time/ZoneId;)Ljava/time/LocalDate;"),
                        _ => unreachable!(),
                    };
                    if !matches!(f, Factory::Now) {
                        code.push(W::LocalGet(base));
                    }
                    let iso = linker.builtin_instance(Class::Date.builtin());
                    code.extend([
                        W::Call(static_call(
                            class,
                            Class::Date.builtin(),
                            name,
                            desc,
                            linker,
                        )?),
                        W::RefCastNonNull(HeapType::Concrete(iso)),
                        W::StructGet {
                            struct_type_index: iso,
                            field_index: 0,
                        },
                    ]);
                    if jp || h {
                        let params = base + u32::from(!matches!(f, Factory::Now));
                        locals.push(ValType::I64);
                        code.push(W::LocalSet(params));
                        checked_date(
                            if h {
                                abi::HIJRAH_EPOCH
                            } else {
                                abi::JAPANESE_EPOCH
                            },
                            [vec![W::LocalGet(params)], zero(), zero()],
                            params + 1,
                            target,
                            false,
                            linker,
                            locals,
                            code,
                        )?;
                    } else {
                        code.push(W::StructNew(target));
                    }
                }
            }
        }
        Id | Type => code.push(W::Call(concat::word(
            if matches!(op, Id) { id } else { ty },
            linker,
        ))),
        Calendar(_) | Until => {
            if matches!(op, Until) {
                nonnull(1, linker, code);
                let mut start = Vec::new();
                field(class, 0, 0, &mut start);
                let end = vec![
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Class::Chrono.builtin(),
                        "toEpochDay",
                        "()J",
                        linker,
                    )?),
                ];
                if h {
                    checked_value(
                        abi::HIJRAH_PERIOD,
                        [start, end, zero()],
                        2,
                        linker,
                        locals,
                        code,
                    )?;
                    for shift in [32, 16, 0] {
                        code.extend([
                            W::LocalGet(6),
                            W::I64Const(shift),
                            W::I64ShrS,
                            W::I32WrapI64,
                            W::I32Extend16S,
                        ]);
                    }
                } else {
                    code.extend(start);
                    code.extend(end);
                    code.push(W::Call(linker.import(Import::PeriodBetween)));
                }
            }
            let slot = linker.object_constant(chrono.builtin(), "INSTANCE");
            code.extend([
                W::Call(linker.initialize(slot.owner)),
                W::GlobalGet(slot.index),
            ]);
            if matches!(op, Until) {
                code.push(W::StructNew(
                    linker.builtin_instance(Zoned::PeriodImpl.builtin()),
                ));
            }
        }
        Era(_) | EraOf(_) if h => {
            if matches!(op, EraOf(_)) {
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::I32Ne,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::DateTimeException),
                    W::Call(concat::word("invalid Hijrah era", linker)),
                    code,
                );
                code.push(W::End);
            }
            let slot = linker.object_constant(era.builtin(), "AH");
            code.extend([
                W::Call(linker.initialize(slot.owner)),
                W::GlobalGet(slot.index),
            ]);
        }
        Era(_) | EraOf(_) => {
            if matches!(op, Era(_)) {
                operation(if jp { abi::JAPANESE_ERA } else { abi::YEAR }, linker, code);
                field(class, 0, 0, code);
                code.extend([
                    W::I64Const(0),
                    W::I64Const(0),
                    W::Call(linker.import(Import::LocalDateOp)),
                    W::Drop,
                ]);
                if jp {
                    code.push(W::I32WrapI64);
                } else {
                    code.extend([W::I64Const(-shift), W::I64GtS]);
                }
            } else {
                code.push(W::LocalGet(1));
            }
            code.push(W::Call(static_call(
                class,
                era.builtin(),
                "of",
                &format!("(I)L{};", era.name()),
                linker,
            )?));
        }
        Proleptic => {
            let e = linker.builtin_instance(era.builtin());
            check_era(e, if h { "Hijrah" } else { id }, linker, code);
            if h {
                code.push(W::LocalGet(2));
                return Ok(());
            }
            if jp {
                let mut era_value = Vec::new();
                field(e, 0, 1, &mut era_value);
                era_value.push(W::I64ExtendI32S);
                checked_value(
                    abi::JAPANESE_YEAR,
                    [era_value, int(2).to_vec(), zero()],
                    3,
                    linker,
                    locals,
                    code,
                )?;
                code.extend([W::LocalGet(7), W::I32WrapI64]);
                return Ok(());
            }
            field(e, 1, 1, code);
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
        Leap | Hash => {
            if matches!(op, Leap) {
                operation(
                    if h { abi::HIJRAH_LEAP } else { abi::YEAR_LEAP },
                    linker,
                    code,
                );
                code.extend([W::LocalGet(1), W::I64Const(shift), W::I64Sub]);
            } else {
                operation(if h { abi::HIJRAH_HASH } else { abi::HASH }, linker, code);
                field(class, 0, 0, code);
            }
            code.extend([
                W::I64Const(0),
                W::I64Const(0),
                W::Call(linker.import(Import::LocalDateOp)),
                W::Drop,
                W::I32WrapI64,
            ]);
            if matches!(op, Hash) {
                let hash = id
                    .bytes()
                    .fold(0i32, |h, b| h.wrapping_mul(31).wrapping_add(i32::from(b)));
                code.extend([W::I32Const(hash), W::I32Xor]);
            }
        }
        IsoBased => code.push(W::I32Const(i32::from(!h))),
        Range => {
            nonnull(1, linker, code);
            if jp {
                for f in japanese::ALIGNED {
                    field(linker.builtin_instance(Builtin::ChronoField), 1, 1, code);
                    code.extend([W::I32Const(f as i32), W::I32Eq, W::If(BlockType::Empty)]);
                    exceptions::throw_new_with_message(
                        linker.exception(Zoned::UnsupportedField.builtin()),
                        W::Call(concat::word(
                            &format!("Unsupported field: {}", f.label()),
                            linker,
                        )),
                        code,
                    );
                    code.push(W::End);
                }
            }
            for f in [
                Field::Year,
                Field::YearOfEra,
                Field::ProlepticMonth,
                Field::Era,
                Field::DayOfYear,
                Field::DayOfMonth,
                Field::AlignedWeekOfMonth,
            ] {
                let Some(limits) = (if h {
                    hijrah::range(f)
                } else if jp {
                    japanese::range(f)
                } else {
                    calendar::range(f, shift)
                }) else {
                    continue;
                };
                field(linker.builtin_instance(Builtin::ChronoField), 1, 1, code);
                code.extend([W::I32Const(f as i32), W::I32Eq, W::If(BlockType::Empty)]);
                code.extend(limits.0.map(W::I64Const));
                code.extend([
                    W::StructNew(linker.builtin_instance(Builtin::ValueRange)),
                    W::Return,
                    W::End,
                ]);
            }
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
        Text => {
            code.push(W::I32Const(cal));
            field(class, 0, 0, code);
            empty_chars(linker, code)?;
            code.extend([
                W::Call(linker.import(Import::ShiftedDateFormat)),
                W::StructNew(linker.runtime_string()),
            ]);
        }
        Eras => {
            code.extend([
                W::Call(static_call(
                    class,
                    era.builtin(),
                    "values",
                    &format!("()[L{};", era.name()),
                    linker,
                )?),
                W::Call(static_call(
                    class,
                    Builtin::Streams(streams::Class::Arrays),
                    "asList",
                    "([Ljava/lang/Object;)Ljava/util/List;",
                    linker,
                )?),
            ]);
            if linker.classes.target_release() >= 9 {
                code.push(W::Call(static_call(
                    class,
                    Builtin::Collections(collections::Class::Collections),
                    "unmodifiableList",
                    "(Ljava/util/List;)Ljava/util/List;",
                    linker,
                )?));
            }
        }
    }
    Ok(())
}

fn check_era<R: Read + Seek>(e: u32, id: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(e)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::ClassCastException),
        W::Call(concat::word(&format!("Era must be {id}Era"), linker)),
        code,
    );
    code.push(W::End);
}
