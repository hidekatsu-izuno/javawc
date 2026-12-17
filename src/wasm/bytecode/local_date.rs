//! Immutable guest storage and bytecode entry points for java.time.LocalDate.

mod calendar_enum;
mod chrono_stamp;
mod era;
mod ranges;
mod shifted;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, BRIDGE, ENUM, FINAL, INTERFACE, PUBLIC, STATIC, SYNTHETIC},
    wasm::archive_runtime::{Import, local_date as abi},
};

use super::{
    Body, concat,
    documents::{field, nonnull, throw, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    temporal,
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Date,
    Year,
    MonthDay,
    YearMonth,
    Chrono,
    ChronoStamp,
    Month,
    DayOfWeek,
    Era,
    IsoEra,
    JapaneseEra,
    MinguoEra,
    ThaiBuddhistEra,
    HijrahEra,
    MinguoDate,
    HijrahDate,
    JapaneseDate,
    ThaiBuddhistDate,
    MinguoChronology,
    HijrahChronology,
    JapaneseChronology,
    ThaiBuddhistChronology,
}

impl Class {
    pub const ALL: [Self; 22] = [
        Self::Year,
        Self::MonthDay,
        Self::Date,
        Self::YearMonth,
        Self::Chrono,
        Self::ChronoStamp,
        Self::Month,
        Self::DayOfWeek,
        Self::Era,
        Self::IsoEra,
        Self::JapaneseEra,
        Self::MinguoEra,
        Self::ThaiBuddhistEra,
        Self::MinguoDate,
        Self::HijrahDate,
        Self::JapaneseDate,
        Self::ThaiBuddhistDate,
        Self::MinguoChronology,
        Self::HijrahChronology,
        Self::JapaneseChronology,
        Self::ThaiBuddhistChronology,
        Self::HijrahEra,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Date => "java/time/LocalDate",
            Self::Year => "java/time/Year",
            Self::MonthDay => "java/time/MonthDay",
            Self::YearMonth => "java/time/YearMonth",
            Self::Chrono => "java/time/chrono/ChronoLocalDate",
            Self::ChronoStamp => "java/time/chrono/ChronoLocalDateTimeImpl",
            Self::Month => "java/time/Month",
            Self::DayOfWeek => "java/time/DayOfWeek",
            Self::Era => "java/time/chrono/Era",
            Self::JapaneseEra => "java/time/chrono/JapaneseEra",
            Self::MinguoEra => "java/time/chrono/MinguoEra",
            Self::ThaiBuddhistEra => "java/time/chrono/ThaiBuddhistEra",
            Self::HijrahEra => "java/time/chrono/HijrahEra",
            Self::MinguoDate => "java/time/chrono/MinguoDate",
            Self::HijrahDate => "java/time/chrono/HijrahDate",
            Self::JapaneseDate => "java/time/chrono/JapaneseDate",
            Self::ThaiBuddhistDate => "java/time/chrono/ThaiBuddhistDate",
            Self::MinguoChronology => "java/time/chrono/MinguoChronology",
            Self::HijrahChronology => "java/time/chrono/HijrahChronology",
            Self::JapaneseChronology => "java/time/chrono/JapaneseChronology",
            Self::ThaiBuddhistChronology => "java/time/chrono/ThaiBuddhistChronology",
            Self::IsoEra => "java/time/chrono/IsoEra",
        }
    }

    pub fn builtin(self) -> Builtin {
        Builtin::LocalDate(self)
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::Month
            | Self::DayOfWeek
            | Self::IsoEra
            | Self::MinguoEra
            | Self::ThaiBuddhistEra
            | Self::HijrahEra => Builtin::Enum,
            Self::MinguoChronology
            | Self::ThaiBuddhistChronology
            | Self::JapaneseChronology
            | Self::HijrahChronology => super::zoned_date_time::Class::AbstractChronology.builtin(),
            _ => Builtin::Object,
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Date | Self::Year | Self::MonthDay | Self::YearMonth | Self::JapaneseEra => {
                PUBLIC | FINAL
            }
            Self::MinguoChronology
            | Self::ThaiBuddhistChronology
            | Self::JapaneseChronology
            | Self::HijrahChronology
            | Self::MinguoDate
            | Self::ThaiBuddhistDate
            | Self::JapaneseDate
            | Self::HijrahDate => PUBLIC | FINAL,
            Self::ChronoStamp => FINAL,
            Self::Chrono | Self::Era => PUBLIC | ABSTRACT | INTERFACE,
            Self::Month
            | Self::DayOfWeek
            | Self::IsoEra
            | Self::MinguoEra
            | Self::ThaiBuddhistEra
            | Self::HijrahEra => PUBLIC | FINAL | ENUM,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        if self == Self::JapaneseEra {
            return &[ValType::I32, PAYLOAD];
        }
        if self == Self::ChronoStamp {
            return &[PAYLOAD, PAYLOAD];
        }
        if matches!(
            self,
            Self::Date
                | Self::YearMonth
                | Self::Year
                | Self::MonthDay
                | Self::MinguoDate
                | Self::ThaiBuddhistDate
                | Self::JapaneseDate
                | Self::HijrahDate
        ) {
            &[ValType::I64]
        } else {
            &[]
        }
    }

    pub fn interfaces(self) -> Vec<Builtin> {
        use temporal::Class::{Accessor, Adjuster, Temporal};
        match self {
            Self::MonthDay => vec![
                Builtin::Temporal(Accessor),
                Builtin::Temporal(Adjuster),
                Builtin::Sam(super::sam::COMPARABLE),
                Builtin::Serializable,
            ],
            Self::Year | Self::YearMonth => vec![
                Builtin::Temporal(Temporal),
                Builtin::Temporal(Adjuster),
                Builtin::Sam(super::sam::COMPARABLE),
                Builtin::Serializable,
            ],
            Self::MinguoChronology
            | Self::ThaiBuddhistChronology
            | Self::JapaneseChronology
            | Self::HijrahChronology => {
                vec![Builtin::Serializable]
            }
            Self::MinguoDate | Self::ThaiBuddhistDate | Self::JapaneseDate | Self::HijrahDate => {
                vec![Self::Chrono.builtin(), Builtin::Serializable]
            }
            Self::Date => vec![
                Builtin::Temporal(Temporal),
                Builtin::Temporal(Adjuster),
                Self::Chrono.builtin(),
                Builtin::Serializable,
            ],
            Self::ChronoStamp => vec![
                Builtin::ChronoLocalDateTime,
                Builtin::Temporal(Temporal),
                Builtin::Temporal(Adjuster),
                Builtin::Serializable,
            ],
            Self::Chrono => vec![
                Builtin::Temporal(Temporal),
                Builtin::Temporal(Adjuster),
                Builtin::Sam(super::sam::COMPARABLE),
            ],
            Self::JapaneseEra => vec![Self::Era.builtin(), Builtin::Serializable],
            Self::IsoEra | Self::MinguoEra | Self::ThaiBuddhistEra | Self::HijrahEra => {
                vec![Self::Era.builtin()]
            }
            Self::Month | Self::DayOfWeek | Self::Era => {
                vec![Builtin::Temporal(Accessor), Builtin::Temporal(Adjuster)]
            }
        }
    }

    pub fn enum_names(self) -> Option<&'static [&'static str]> {
        match self {
            Self::IsoEra => Some(&["BCE", "CE"]),
            Self::MinguoEra => Some(&["BEFORE_ROC", "ROC"]),
            Self::ThaiBuddhistEra => Some(&["BEFORE_BE", "BE"]),
            Self::HijrahEra => Some(&["AH"]),
            Self::Month => Some(&abi::MONTH_NAMES),
            Self::DayOfWeek => Some(&abi::WEEKDAY_NAMES),
            _ => None,
        }
    }

    pub fn constants(self, release: u16) -> Option<&'static [&'static str]> {
        match self {
            Self::MinguoChronology
            | Self::ThaiBuddhistChronology
            | Self::JapaneseChronology
            | Self::HijrahChronology => Some(&["INSTANCE"]),
            Self::Date if release >= 9 => Some(&["MIN", "MAX", "EPOCH"]),
            Self::Date => Some(&["MIN", "MAX"]),
            Self::JapaneseEra => Some(&["MEIJI", "TAISHO", "SHOWA", "HEISEI", "REIWA"]),
            _ => self.enum_names(),
        }
    }

    fn methods(self) -> impl Iterator<Item = &'static (&'static str, &'static str, Method)> {
        let common = if matches!(self, Self::Month | Self::DayOfWeek | Self::Era) {
            era::TEMPORAL
        } else {
            &[]
        };
        self.own_methods().iter().chain(common)
    }

    fn own_methods(self) -> &'static [(&'static str, &'static str, Method)] {
        match self {
            Self::Year => Method::YEAR,
            Self::MonthDay => Method::MONTH_DAY,
            Self::YearMonth => Method::YEAR_MONTH,
            Self::Date => Method::DATE,
            Self::Chrono => Method::CHRONO,
            Self::ChronoStamp => chrono_stamp::METHODS,
            Self::Era => era::API,
            Self::MinguoDate => shifted::MINGUODATE,
            Self::HijrahDate => shifted::HIJRAHDATE,
            Self::JapaneseDate => shifted::JAPANESEDATE,
            Self::ThaiBuddhistDate => shifted::THAIBUDDHISTDATE,
            Self::MinguoChronology => shifted::MINGUOCHRONOLOGY,
            Self::HijrahChronology => shifted::HIJRAHCHRONOLOGY,
            Self::JapaneseChronology => shifted::JAPANESECHRONOLOGY,
            Self::ThaiBuddhistChronology => shifted::THAIBUDDHISTCHRONOLOGY,
            Self::IsoEra => era::ISO,
            Self::JapaneseEra => era::JAPANESE,
            Self::MinguoEra => era::MINGUO,
            Self::ThaiBuddhistEra => era::THAI,
            Self::HijrahEra => era::HIJRAH,
            Self::Month => Method::MONTH,
            Self::DayOfWeek => Method::WEEKDAY,
        }
    }
}

pub(super) use crate::wasm::archive_runtime::chrono::japanese::NAMES as JAPANESE_NAMES;

pub(super) fn emit_constant(class: u32, name: &str, code: &mut Vec<W<'static>>) {
    let date = match name {
        "MIN" => abi::MIN_DAY,
        "MAX" => abi::MAX_DAY,
        "EPOCH" => 0,
        _ => unreachable!("unknown LocalDate constant"),
    };
    code.extend([W::I64Const(date), W::StructNew(class)]);
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Now,
    NowAt(bool),
    Of(bool),
    OfYearDay,
    OfEpochDay,
    OfInstant,
    EpochSecond,
    DatesUntil(bool),
    EpochDay,
    BindZone,
    Timeline,
    From,
    Parse,
    ParseFormatted,
    Text,
    Integer(i32),
    GetEnum(Class, i32),
    Era(era::Operation),
    Shifted(shifted::Op),
    Stamp(chrono_stamp::Op),
    Display,
    EnumOf,
    Cycle(bool),
    MonthInfo(calendar_enum::Info),
    EnumValue,
    EnumValues,
    EnumValueOf,
    Change(i32, i64),
    AtTime(u32),
    AtTimeBridge,
    Query,
    Format,
    AtOffsetTime,
    ZonedStart,
    AtDay(bool),
    ValidDay,
    ValidYear,
    AtMonth,
    WithMonth,
    AtMonthDay,
    ValidMonthDay,
    Iso(bool),
    YearLeap,
    Combine(i32, Class),
    Equal,
    Relation(Relation),
    Abstract,
}

#[derive(Clone, Copy)]
pub(super) enum Relation {
    Before,
    After,
    Equal,
    Compare,
    Bridge,
}

impl Method {
    const YEAR: &[(&str, &str, Self)] = &[
        ("now", "()Ljava/time/Year;", Self::Now),
        (
            "now",
            "(Ljava/time/Clock;)Ljava/time/Year;",
            Self::NowAt(true),
        ),
        (
            "now",
            "(Ljava/time/ZoneId;)Ljava/time/Year;",
            Self::NowAt(false),
        ),
        (
            "query",
            "(Ljava/time/temporal/TemporalQuery;)Ljava/lang/Object;",
            Self::Query,
        ),
        (
            "from",
            "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/Year;",
            Self::From,
        ),
        (
            "format",
            "(Ljava/time/format/DateTimeFormatter;)Ljava/lang/String;",
            Self::Format,
        ),
        (
            "parse",
            "(Ljava/lang/CharSequence;Ljava/time/format/DateTimeFormatter;)Ljava/time/Year;",
            Self::ParseFormatted,
        ),
        (
            "parse",
            "(Ljava/lang/CharSequence;)Ljava/time/Year;",
            Self::Parse,
        ),
        ("toString", "()Ljava/lang/String;", Self::Text),
        ("equals", "(Ljava/lang/Object;)Z", Self::Equal),
        (
            "isBefore",
            "(Ljava/time/Year;)Z",
            Self::Relation(Relation::Before),
        ),
        (
            "isAfter",
            "(Ljava/time/Year;)Z",
            Self::Relation(Relation::After),
        ),
        (
            "compareTo",
            "(Ljava/time/Year;)I",
            Self::Relation(Relation::Compare),
        ),
        (
            "compareTo",
            "(Ljava/lang/Object;)I",
            Self::Relation(Relation::Bridge),
        ),
        ("of", "(I)Ljava/time/Year;", Self::Of(false)),
        ("getValue", "()I", Self::Integer(abi::YEAR)),
        ("isLeap", "()Z", Self::Integer(abi::LEAP)),
        ("isLeap", "(J)Z", Self::YearLeap),
        ("length", "()I", Self::Integer(abi::YEAR_LENGTH)),
        ("hashCode", "()I", Self::Integer(abi::YEAR)),
        (
            "atDay",
            "(I)Ljava/time/LocalDate;",
            Self::Combine(abi::WITH_YEAR_DAY, Class::Date),
        ),
        (
            "atMonth",
            "(Ljava/time/Month;)Ljava/time/YearMonth;",
            Self::AtMonth,
        ),
        (
            "isValidMonthDay",
            "(Ljava/time/MonthDay;)Z",
            Self::ValidMonthDay,
        ),
        (
            "atMonthDay",
            "(Ljava/time/MonthDay;)Ljava/time/LocalDate;",
            Self::AtMonthDay,
        ),
        (
            "atMonth",
            "(I)Ljava/time/YearMonth;",
            Self::Combine(abi::WITH_MONTH, Class::YearMonth),
        ),
        (
            "plusYears",
            "(J)Ljava/time/Year;",
            Self::Change(abi::PLUS, abi::YEARS),
        ),
        (
            "minusYears",
            "(J)Ljava/time/Year;",
            Self::Change(abi::MINUS, abi::YEARS),
        ),
    ];
    const MONTH_DAY: &[(&str, &str, Self)] = &[
        ("now", "()Ljava/time/MonthDay;", Self::Now),
        (
            "now",
            "(Ljava/time/Clock;)Ljava/time/MonthDay;",
            Self::NowAt(true),
        ),
        (
            "now",
            "(Ljava/time/ZoneId;)Ljava/time/MonthDay;",
            Self::NowAt(false),
        ),
        (
            "query",
            "(Ljava/time/temporal/TemporalQuery;)Ljava/lang/Object;",
            Self::Query,
        ),
        (
            "from",
            "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/MonthDay;",
            Self::From,
        ),
        (
            "format",
            "(Ljava/time/format/DateTimeFormatter;)Ljava/lang/String;",
            Self::Format,
        ),
        (
            "parse",
            "(Ljava/lang/CharSequence;Ljava/time/format/DateTimeFormatter;)Ljava/time/MonthDay;",
            Self::ParseFormatted,
        ),
        (
            "parse",
            "(Ljava/lang/CharSequence;)Ljava/time/MonthDay;",
            Self::Parse,
        ),
        ("toString", "()Ljava/lang/String;", Self::Text),
        ("equals", "(Ljava/lang/Object;)Z", Self::Equal),
        (
            "isBefore",
            "(Ljava/time/MonthDay;)Z",
            Self::Relation(Relation::Before),
        ),
        (
            "isAfter",
            "(Ljava/time/MonthDay;)Z",
            Self::Relation(Relation::After),
        ),
        (
            "compareTo",
            "(Ljava/time/MonthDay;)I",
            Self::Relation(Relation::Compare),
        ),
        (
            "compareTo",
            "(Ljava/lang/Object;)I",
            Self::Relation(Relation::Bridge),
        ),
        ("of", "(II)Ljava/time/MonthDay;", Self::Of(false)),
        (
            "of",
            "(Ljava/time/Month;I)Ljava/time/MonthDay;",
            Self::Of(true),
        ),
        ("getDayOfMonth", "()I", Self::Integer(abi::DAY_OF_MONTH)),
        ("getMonthValue", "()I", Self::Integer(abi::MONTH)),
        (
            "getMonth",
            "()Ljava/time/Month;",
            Self::GetEnum(Class::Month, abi::MONTH),
        ),
        ("isValidYear", "(I)Z", Self::ValidYear),
        (
            "atYear",
            "(I)Ljava/time/LocalDate;",
            Self::Combine(abi::WITH_YEAR, Class::Date),
        ),
        (
            "with",
            "(Ljava/time/Month;)Ljava/time/MonthDay;",
            Self::WithMonth,
        ),
        (
            "withMonth",
            "(I)Ljava/time/MonthDay;",
            Self::Change(abi::WITH_MONTH, 0),
        ),
        (
            "withDayOfMonth",
            "(I)Ljava/time/MonthDay;",
            Self::Change(abi::MONTH_DAY_WITH_DAY, 0),
        ),
        ("hashCode", "()I", Self::Integer(abi::MONTH_DAY_HASH)),
    ];
    // YearMonth stores the epoch day of the first day of its month. This
    // preserves the LocalDate range and permits shared checked arithmetic.
    const YEAR_MONTH: &[(&str, &str, Self)] = &[
        ("now", "()Ljava/time/YearMonth;", Self::Now),
        (
            "now",
            "(Ljava/time/Clock;)Ljava/time/YearMonth;",
            Self::NowAt(true),
        ),
        (
            "now",
            "(Ljava/time/ZoneId;)Ljava/time/YearMonth;",
            Self::NowAt(false),
        ),
        (
            "query",
            "(Ljava/time/temporal/TemporalQuery;)Ljava/lang/Object;",
            Self::Query,
        ),
        (
            "from",
            "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/YearMonth;",
            Self::From,
        ),
        (
            "format",
            "(Ljava/time/format/DateTimeFormatter;)Ljava/lang/String;",
            Self::Format,
        ),
        ("of", "(II)Ljava/time/YearMonth;", Self::Of(false)),
        (
            "of",
            "(ILjava/time/Month;)Ljava/time/YearMonth;",
            Self::Of(true),
        ),
        (
            "parse",
            "(Ljava/lang/CharSequence;Ljava/time/format/DateTimeFormatter;)Ljava/time/YearMonth;",
            Self::ParseFormatted,
        ),
        (
            "parse",
            "(Ljava/lang/CharSequence;)Ljava/time/YearMonth;",
            Self::Parse,
        ),
        ("getYear", "()I", Self::Integer(abi::YEAR)),
        ("getMonthValue", "()I", Self::Integer(abi::MONTH)),
        (
            "getMonth",
            "()Ljava/time/Month;",
            Self::GetEnum(Class::Month, abi::MONTH),
        ),
        ("isLeapYear", "()Z", Self::Integer(abi::LEAP)),
        ("lengthOfMonth", "()I", Self::Integer(abi::MONTH_LENGTH)),
        ("lengthOfYear", "()I", Self::Integer(abi::YEAR_LENGTH)),
        ("isValidDay", "(I)Z", Self::ValidDay),
        ("atDay", "(I)Ljava/time/LocalDate;", Self::AtDay(false)),
        ("atEndOfMonth", "()Ljava/time/LocalDate;", Self::AtDay(true)),
        (
            "plusMonths",
            "(J)Ljava/time/YearMonth;",
            Self::Change(abi::PLUS, abi::MONTHS),
        ),
        (
            "minusMonths",
            "(J)Ljava/time/YearMonth;",
            Self::Change(abi::MINUS, abi::MONTHS),
        ),
        (
            "plusYears",
            "(J)Ljava/time/YearMonth;",
            Self::Change(abi::PLUS, abi::YEARS),
        ),
        (
            "minusYears",
            "(J)Ljava/time/YearMonth;",
            Self::Change(abi::MINUS, abi::YEARS),
        ),
        (
            "withYear",
            "(I)Ljava/time/YearMonth;",
            Self::Change(abi::WITH_YEAR, 0),
        ),
        (
            "withMonth",
            "(I)Ljava/time/YearMonth;",
            Self::Change(abi::WITH_MONTH, 0),
        ),
        ("hashCode", "()I", Self::Integer(abi::YEAR_MONTH_HASH)),
        ("equals", "(Ljava/lang/Object;)Z", Self::Equal),
        (
            "isBefore",
            "(Ljava/time/YearMonth;)Z",
            Self::Relation(Relation::Before),
        ),
        (
            "isAfter",
            "(Ljava/time/YearMonth;)Z",
            Self::Relation(Relation::After),
        ),
        (
            "compareTo",
            "(Ljava/time/YearMonth;)I",
            Self::Relation(Relation::Compare),
        ),
        (
            "compareTo",
            "(Ljava/lang/Object;)I",
            Self::Relation(Relation::Bridge),
        ),
        ("toString", "()Ljava/lang/String;", Self::Text),
    ];
    const DATE: &[(&str, &str, Self)] = &[
        (
            "format",
            "(Ljava/time/format/DateTimeFormatter;)Ljava/lang/String;",
            Self::Format,
        ),
        (
            "query",
            "(Ljava/time/temporal/TemporalQuery;)Ljava/lang/Object;",
            Self::Query,
        ),
        (
            "atTime",
            "(Ljava/time/LocalTime;)Ljava/time/chrono/ChronoLocalDateTime;",
            Self::AtTimeBridge,
        ),
        (
            "getEra",
            "()Ljava/time/chrono/IsoEra;",
            Self::Era(era::Operation::Date),
        ),
        (
            "getEra",
            "()Ljava/time/chrono/Era;",
            Self::Era(era::Operation::Bridge),
        ),
        ("now", "()Ljava/time/LocalDate;", Self::Now),
        (
            "now",
            "(Ljava/time/Clock;)Ljava/time/LocalDate;",
            Self::NowAt(true),
        ),
        (
            "now",
            "(Ljava/time/ZoneId;)Ljava/time/LocalDate;",
            Self::NowAt(false),
        ),
        ("of", "(III)Ljava/time/LocalDate;", Self::Of(false)),
        (
            "of",
            "(ILjava/time/Month;I)Ljava/time/LocalDate;",
            Self::Of(true),
        ),
        ("ofYearDay", "(II)Ljava/time/LocalDate;", Self::OfYearDay),
        (
            "ofInstant",
            "(Ljava/time/Instant;Ljava/time/ZoneId;)Ljava/time/LocalDate;",
            Self::OfInstant,
        ),
        (
            "toEpochSecond",
            "(Ljava/time/LocalTime;Ljava/time/ZoneOffset;)J",
            Self::EpochSecond,
        ),
        (
            "datesUntil",
            "(Ljava/time/LocalDate;)Ljava/util/stream/Stream;",
            Self::DatesUntil(false),
        ),
        (
            "datesUntil",
            "(Ljava/time/LocalDate;Ljava/time/Period;)Ljava/util/stream/Stream;",
            Self::DatesUntil(true),
        ),
        ("ofEpochDay", "(J)Ljava/time/LocalDate;", Self::OfEpochDay),
        (
            "from",
            "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/LocalDate;",
            Self::From,
        ),
        (
            "parse",
            "(Ljava/lang/CharSequence;Ljava/time/format/DateTimeFormatter;)Ljava/time/LocalDate;",
            Self::ParseFormatted,
        ),
        (
            "parse",
            "(Ljava/lang/CharSequence;)Ljava/time/LocalDate;",
            Self::Parse,
        ),
        ("toString", "()Ljava/lang/String;", Self::Text),
        (
            "getChronology",
            "()Ljava/time/chrono/IsoChronology;",
            Self::Iso(false),
        ),
        (
            "getChronology",
            "()Ljava/time/chrono/Chronology;",
            Self::Iso(true),
        ),
        ("toEpochDay", "()J", Self::EpochDay),
        (
            "atStartOfDay",
            "()Ljava/time/LocalDateTime;",
            Self::AtTime(0),
        ),
        (
            "atTime",
            "(Ljava/time/LocalTime;)Ljava/time/LocalDateTime;",
            Self::AtTime(1),
        ),
        (
            "atTime",
            "(Ljava/time/OffsetTime;)Ljava/time/OffsetDateTime;",
            Self::AtOffsetTime,
        ),
        (
            "atStartOfDay",
            "(Ljava/time/ZoneId;)Ljava/time/ZonedDateTime;",
            Self::ZonedStart,
        ),
        ("atTime", "(II)Ljava/time/LocalDateTime;", Self::AtTime(2)),
        ("atTime", "(III)Ljava/time/LocalDateTime;", Self::AtTime(3)),
        ("atTime", "(IIII)Ljava/time/LocalDateTime;", Self::AtTime(4)),
        ("getYear", "()I", Self::Integer(abi::YEAR)),
        ("getMonthValue", "()I", Self::Integer(abi::MONTH)),
        ("getDayOfMonth", "()I", Self::Integer(abi::DAY_OF_MONTH)),
        ("getDayOfYear", "()I", Self::Integer(abi::DAY_OF_YEAR)),
        ("isLeapYear", "()Z", Self::Integer(abi::LEAP)),
        ("lengthOfMonth", "()I", Self::Integer(abi::MONTH_LENGTH)),
        ("lengthOfYear", "()I", Self::Integer(abi::YEAR_LENGTH)),
        (
            "getMonth",
            "()Ljava/time/Month;",
            Self::GetEnum(Class::Month, abi::MONTH),
        ),
        (
            "getDayOfWeek",
            "()Ljava/time/DayOfWeek;",
            Self::GetEnum(Class::DayOfWeek, abi::DAY_OF_WEEK),
        ),
        ("hashCode", "()I", Self::Integer(abi::HASH)),
        ("equals", "(Ljava/lang/Object;)Z", Self::Equal),
        (
            "isAfter",
            "(Ljava/time/chrono/ChronoLocalDate;)Z",
            Self::Relation(Relation::After),
        ),
        (
            "isBefore",
            "(Ljava/time/chrono/ChronoLocalDate;)Z",
            Self::Relation(Relation::Before),
        ),
        (
            "isEqual",
            "(Ljava/time/chrono/ChronoLocalDate;)Z",
            Self::Relation(Relation::Equal),
        ),
        (
            "compareTo",
            "(Ljava/time/chrono/ChronoLocalDate;)I",
            Self::Relation(Relation::Compare),
        ),
        (
            "compareTo",
            "(Ljava/lang/Object;)I",
            Self::Relation(Relation::Bridge),
        ),
        (
            "plusDays",
            "(J)Ljava/time/LocalDate;",
            Self::Change(abi::PLUS, abi::DAYS),
        ),
        (
            "plusWeeks",
            "(J)Ljava/time/LocalDate;",
            Self::Change(abi::PLUS, abi::WEEKS),
        ),
        (
            "plusMonths",
            "(J)Ljava/time/LocalDate;",
            Self::Change(abi::PLUS, abi::MONTHS),
        ),
        (
            "plusYears",
            "(J)Ljava/time/LocalDate;",
            Self::Change(abi::PLUS, abi::YEARS),
        ),
        (
            "minusDays",
            "(J)Ljava/time/LocalDate;",
            Self::Change(abi::MINUS, abi::DAYS),
        ),
        (
            "minusWeeks",
            "(J)Ljava/time/LocalDate;",
            Self::Change(abi::MINUS, abi::WEEKS),
        ),
        (
            "minusMonths",
            "(J)Ljava/time/LocalDate;",
            Self::Change(abi::MINUS, abi::MONTHS),
        ),
        (
            "minusYears",
            "(J)Ljava/time/LocalDate;",
            Self::Change(abi::MINUS, abi::YEARS),
        ),
        (
            "withYear",
            "(I)Ljava/time/LocalDate;",
            Self::Change(abi::WITH_YEAR, 0),
        ),
        (
            "withMonth",
            "(I)Ljava/time/LocalDate;",
            Self::Change(abi::WITH_MONTH, 0),
        ),
        (
            "withDayOfMonth",
            "(I)Ljava/time/LocalDate;",
            Self::Change(abi::WITH_DAY, 0),
        ),
        (
            "withDayOfYear",
            "(I)Ljava/time/LocalDate;",
            Self::Change(abi::WITH_YEAR_DAY, 0),
        ),
    ];
    const CHRONO: &[(&str, &str, Self)] = &[
        ("equals", "(Ljava/lang/Object;)Z", Self::Abstract),
        ("hashCode", "()I", Self::Abstract),
        ("toString", "()Ljava/lang/String;", Self::Abstract),
        ("timeLineOrder", "()Ljava/util/Comparator;", Self::Timeline),
        (
            "from",
            "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/ChronoLocalDate;",
            Self::From,
        ),
        (
            "format",
            "(Ljava/time/format/DateTimeFormatter;)Ljava/lang/String;",
            Self::Format,
        ),
        (
            "query",
            "(Ljava/time/temporal/TemporalQuery;)Ljava/lang/Object;",
            Self::Query,
        ),
        (
            "atTime",
            "(Ljava/time/LocalTime;)Ljava/time/chrono/ChronoLocalDateTime;",
            Self::Stamp(chrono_stamp::Op::AtTime),
        ),
        (
            "getEra",
            "()Ljava/time/chrono/Era;",
            Self::Era(era::Operation::Date),
        ),
        (
            "until",
            "(Ljava/time/chrono/ChronoLocalDate;)Ljava/time/chrono/ChronoPeriod;",
            Self::Abstract,
        ),
        (
            "getChronology",
            "()Ljava/time/chrono/Chronology;",
            Self::Abstract,
        ),
        ("toEpochDay", "()J", Self::Stamp(chrono_stamp::Op::Epoch)),
        ("lengthOfMonth", "()I", Self::Abstract),
        ("lengthOfYear", "()I", Self::Stamp(chrono_stamp::Op::Length)),
        ("isLeapYear", "()Z", Self::Stamp(chrono_stamp::Op::Leap)),
        (
            "isAfter",
            "(Ljava/time/chrono/ChronoLocalDate;)Z",
            Self::Relation(Relation::After),
        ),
        (
            "isBefore",
            "(Ljava/time/chrono/ChronoLocalDate;)Z",
            Self::Relation(Relation::Before),
        ),
        (
            "isEqual",
            "(Ljava/time/chrono/ChronoLocalDate;)Z",
            Self::Relation(Relation::Equal),
        ),
        (
            "compareTo",
            "(Ljava/time/chrono/ChronoLocalDate;)I",
            Self::Relation(Relation::Compare),
        ),
        (
            "compareTo",
            "(Ljava/lang/Object;)I",
            Self::Relation(Relation::Bridge),
        ),
    ];
    const MONTH: &[(&str, &str, Self)] = &[
        (
            "getDisplayName",
            super::zoned_date_time::DISPLAY_NAME,
            Self::Display,
        ),
        ("of", "(I)Ljava/time/Month;", Self::EnumOf),
        (
            "from",
            "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/Month;",
            Self::From,
        ),
        ("plus", "(J)Ljava/time/Month;", Self::Cycle(false)),
        ("minus", "(J)Ljava/time/Month;", Self::Cycle(true)),
        (
            "length",
            "(Z)I",
            Self::MonthInfo(calendar_enum::Info::Length),
        ),
        (
            "minLength",
            "()I",
            Self::MonthInfo(calendar_enum::Info::Min),
        ),
        (
            "maxLength",
            "()I",
            Self::MonthInfo(calendar_enum::Info::Max),
        ),
        (
            "firstDayOfYear",
            "(Z)I",
            Self::MonthInfo(calendar_enum::Info::FirstDay),
        ),
        (
            "firstMonthOfQuarter",
            "()Ljava/time/Month;",
            Self::MonthInfo(calendar_enum::Info::Quarter),
        ),
        ("getValue", "()I", Self::EnumValue),
        ("values", "()[Ljava/time/Month;", Self::EnumValues),
        (
            "valueOf",
            "(Ljava/lang/String;)Ljava/time/Month;",
            Self::EnumValueOf,
        ),
    ];
    const WEEKDAY: &[(&str, &str, Self)] = &[
        (
            "getDisplayName",
            super::zoned_date_time::DISPLAY_NAME,
            Self::Display,
        ),
        ("of", "(I)Ljava/time/DayOfWeek;", Self::EnumOf),
        ("plus", "(J)Ljava/time/DayOfWeek;", Self::Cycle(false)),
        ("minus", "(J)Ljava/time/DayOfWeek;", Self::Cycle(true)),
        (
            "adjustInto",
            "(Ljava/time/temporal/Temporal;)Ljava/time/temporal/Temporal;",
            Self::Era(era::Operation::Adjust),
        ),
        ("getValue", "()I", Self::EnumValue),
        ("values", "()[Ljava/time/DayOfWeek;", Self::EnumValues),
        (
            "valueOf",
            "(Ljava/lang/String;)Ljava/time/DayOfWeek;",
            Self::EnumValueOf,
        ),
    ];

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        class
            .methods()
            .find_map(|&(n, d, method)| ((name, descriptor) == (n, d)).then_some(method))
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        class
            .methods()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn since(self, kind: Class) -> u16 {
        match self {
            Self::Display
                if matches!(
                    kind,
                    Class::MinguoEra | Class::ThaiBuddhistEra | Class::HijrahEra
                ) =>
            {
                9
            }
            Self::Era(era::Operation::Date) if kind == Class::Date => 9,
            Self::Shifted(shifted::Op::IsoBased) => 19,
            Self::OfInstant | Self::EpochSecond | Self::DatesUntil(_) => 9,
            _ => 8,
        }
    }

    pub fn access(self, release: u16) -> u16 {
        PUBLIC
            | match self {
                Self::Now
                | Self::NowAt(_)
                | Self::Of(_)
                | Self::OfYearDay
                | Self::OfInstant
                | Self::OfEpochDay
                | Self::Timeline
                | Self::From
                | Self::ParseFormatted
                | Self::Parse
                | Self::EnumOf
                | Self::EnumValues
                | Self::YearLeap
                | Self::EnumValueOf => STATIC,
                Self::Shifted(op) => op.flags(),
                Self::Era(era::Operation::Of) => STATIC,
                Self::Era(era::Operation::Bridge) if release == 8 => 0,
                Self::Era(era::Operation::Bridge) | Self::Iso(true) => BRIDGE | SYNTHETIC,
                Self::Abstract => ABSTRACT,
                Self::AtTimeBridge | Self::Relation(Relation::Bridge) => BRIDGE | SYNTHETIC,
                _ => 0,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        kind: Class,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        if matches!(
            self,
            Self::Now
                | Self::Of(_)
                | Self::OfYearDay
                | Self::OfEpochDay
                | Self::Change(_, _)
                | Self::Parse
        ) {
            linker.builtin_instance(kind.builtin());
        }
        match self {
            Self::Iso(_) => super::zoned_date_time::iso(linker, &mut code),
            Self::Abstract => code.push(W::Unreachable),
            Self::OfInstant => {
                let of_day = super::instant::static_call(
                    class,
                    kind.builtin(),
                    "ofEpochDay",
                    "(J)Ljava/time/LocalDate;",
                    linker,
                )?;
                super::local_time::instant_parts(Some(0), Some(1), 2, linker, &mut code)?;
                locals.extend(super::local_time::INSTANT_LOCALS);
                super::local_time::floor_div(
                    2,
                    crate::wasm::archive_runtime::zoned_date_time::DAY_SECONDS,
                    &mut code,
                );
                code.push(W::Call(of_day));
            }
            Self::DatesUntil(step) => locals = ranges::emit(step, class, linker, &mut code)?,
            Self::EpochSecond => {
                super::local_time::require(1, "time", linker, &mut code);
                super::local_time::epoch_second(0, 1, 2, linker, &mut code)?;
            }
            Self::EpochDay => field(class, 0, 0, &mut code),
            Self::AtMonth | Self::WithMonth => {
                require_nonnull(1, "month", linker, &mut code);
                let (name, descriptor) = if matches!(self, Self::AtMonth) {
                    ("atMonth", "(I)Ljava/time/YearMonth;")
                } else {
                    ("withMonth", "(I)Ljava/time/MonthDay;")
                };
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Class::Month.builtin(),
                        "getValue",
                        "()I",
                        linker,
                    )?),
                    W::Call(virtual_call(kind.builtin(), name, descriptor, linker)?),
                ]);
            }
            Self::AtMonthDay | Self::ValidMonthDay => {
                let (name, descriptor) = if matches!(self, Self::ValidMonthDay) {
                    code.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                    ("isValidYear", "(I)Z")
                } else {
                    nonnull(1, linker, &mut code);
                    ("atYear", "(I)Ljava/time/LocalDate;")
                };
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::Call(virtual_call(kind.builtin(), "getValue", "()I", linker)?),
                    W::Call(virtual_call(
                        Class::MonthDay.builtin(),
                        name,
                        descriptor,
                        linker,
                    )?),
                ]);
            }
            Self::Combine(op, target) => {
                let mut date = vec![];
                field(class, 0, 0, &mut date);
                let ty = linker.builtin_instance(target.builtin());
                checked_date(
                    op,
                    [date, int(1).to_vec(), zero()],
                    2,
                    ty,
                    false,
                    linker,
                    &mut locals,
                    &mut code,
                )?;
            }
            Self::YearLeap | Self::ValidYear => {
                if matches!(self, Self::YearLeap) {
                    operation(abi::YEAR_LEAP, linker, &mut code);
                    code.extend([W::LocalGet(0), W::I64Const(0)]);
                } else {
                    operation(abi::VALID_YEAR, linker, &mut code);
                    field(class, 0, 0, &mut code);
                    code.extend(int(1));
                }
                code.extend([
                    W::I64Const(0),
                    W::Call(linker.import(Import::LocalDateOp)),
                    W::Drop,
                    W::I32WrapI64,
                ]);
            }
            Self::AtDay(end) => {
                let date = linker.builtin_instance(Class::Date.builtin());
                let mut first = vec![];
                field(class, 0, 0, &mut first);
                let (op, arg, params) = if end {
                    (abi::END_OF_MONTH, zero(), 1)
                } else {
                    (abi::WITH_DAY, int(1).to_vec(), 2)
                };
                checked_date(
                    op,
                    [first, arg, zero()],
                    params,
                    date,
                    false,
                    linker,
                    &mut locals,
                    &mut code,
                )?;
            }
            Self::ValidDay => {
                code.extend([W::LocalGet(1), W::I32Const(1), W::I32Sub]);
                operation(abi::MONTH_LENGTH, linker, &mut code);
                field(class, 0, 0, &mut code);
                code.extend([
                    W::I64Const(0),
                    W::I64Const(0),
                    W::Call(linker.import(Import::LocalDateOp)),
                    W::Drop,
                    W::I32WrapI64,
                    W::I32LtU,
                ]);
            }
            Self::AtOffsetTime => {
                nonnull(1, linker, &mut code);
                let at_date = virtual_call(
                    super::zoned_date_time::Class::OffsetTime.builtin(),
                    "atDate",
                    "(Ljava/time/LocalDate;)Ljava/time/OffsetDateTime;",
                    linker,
                )?;
                code.extend([W::LocalGet(1), W::LocalGet(0), W::Call(at_date)]);
            }
            Self::ZonedStart => {
                use super::zoned_date_time::Class::{ZoneId, ZoneOffsetTransition, ZoneRules};
                super::local_time::require(1, "zone", linker, &mut code);
                locals.extend([PAYLOAD; 2]);
                let midnight = virtual_call(
                    kind.builtin(),
                    "atStartOfDay",
                    "()Ljava/time/LocalDateTime;",
                    linker,
                )?;
                let rules = virtual_call(
                    ZoneId.builtin(),
                    "getRules",
                    "()Ljava/time/zone/ZoneRules;",
                    linker,
                )?;
                let transition = virtual_call(
                    ZoneRules.builtin(),
                    "getTransition",
                    "(Ljava/time/LocalDateTime;)Ljava/time/zone/ZoneOffsetTransition;",
                    linker,
                )?;
                let gap = virtual_call(ZoneOffsetTransition.builtin(), "isGap", "()Z", linker)?;
                let after = virtual_call(
                    ZoneOffsetTransition.builtin(),
                    "getDateTimeAfter",
                    "()Ljava/time/LocalDateTime;",
                    linker,
                )?;
                let resolve = virtual_call(
                    Builtin::LocalDateTime,
                    "atZone",
                    "(Ljava/time/ZoneId;)Ljava/time/ZonedDateTime;",
                    linker,
                )?;
                // A gap can begin before midnight. Pick its end instead of adding
                // the full gap duration to midnight as ordinary atZone would.
                code.extend([
                    W::LocalGet(0),
                    W::Call(midnight),
                    W::LocalSet(2),
                    W::LocalGet(1),
                    W::Call(rules),
                    W::LocalGet(2),
                    W::Call(transition),
                    W::LocalTee(3),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::Call(gap),
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::Call(after),
                    W::LocalSet(2),
                    W::End,
                    W::End,
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(resolve),
                ]);
            }
            Self::Query if kind == Class::Chrono => {
                super::zoned_date_time::chrono_local_query(false, linker, &mut code)?
            }
            Self::Query => super::zoned_date_time::default_query(linker, &mut code)?,
            Self::Format => super::local_time::format_with(linker, &mut code)?,
            Self::AtTimeBridge => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(super::local_date_time::compose(linker)?),
                ]);
            }
            Self::AtTime(count) => {
                code.push(W::LocalGet(0));
                match count {
                    0 => {
                        let time = linker.classes.load_builtin(Builtin::LocalTime);
                        let midnight = linker.object_constant(Builtin::LocalTime, "MIDNIGHT").index;
                        code.extend([W::Call(linker.initialize(time)), W::GlobalGet(midnight)]);
                    }
                    1 => code.push(W::LocalGet(1)),
                    _ => {
                        let descriptor = match count {
                            2 => "(II)Ljava/time/LocalTime;",
                            3 => "(III)Ljava/time/LocalTime;",
                            _ => "(IIII)Ljava/time/LocalTime;",
                        };
                        code.extend((1..=count).map(W::LocalGet));
                        code.push(W::Call(super::instant::static_call(
                            0,
                            Builtin::LocalTime,
                            "of",
                            descriptor,
                            linker,
                        )?));
                    }
                }
                code.push(W::Call(super::local_date_time::compose(linker)?));
            }
            Self::Now | Self::NowAt(_)
                if matches!(kind, Class::Year | Class::YearMonth | Class::MonthDay) =>
            {
                let descriptor = match self {
                    Self::Now => "()Ljava/time/LocalDate;",
                    Self::NowAt(true) => "(Ljava/time/Clock;)Ljava/time/LocalDate;",
                    Self::NowAt(false) => "(Ljava/time/ZoneId;)Ljava/time/LocalDate;",
                    _ => unreachable!(),
                };
                if matches!(self, Self::NowAt(_)) {
                    code.push(W::LocalGet(0));
                }
                code.extend([
                    W::Call(super::instant::static_call(
                        class,
                        Class::Date.builtin(),
                        "now",
                        descriptor,
                        linker,
                    )?),
                    W::Call(super::instant::static_call(
                        class,
                        kind.builtin(),
                        "from",
                        &format!("(Ljava/time/temporal/TemporalAccessor;)L{};", kind.name()),
                        linker,
                    )?),
                ]);
            }
            Self::NowAt(clock) => {
                let zoned = super::zoned_date_time::Class::Zoned.builtin();
                let desc = if clock {
                    "(Ljava/time/Clock;)Ljava/time/ZonedDateTime;"
                } else {
                    "(Ljava/time/ZoneId;)Ljava/time/ZonedDateTime;"
                };
                code.extend([
                    W::LocalGet(0),
                    W::Call(super::instant::static_call(
                        class, zoned, "now", desc, linker,
                    )?),
                    W::Call(virtual_call(
                        zoned,
                        "toLocalDate",
                        "()Ljava/time/LocalDate;",
                        linker,
                    )?),
                ]);
            }
            Self::Now => {
                operation(abi::NOW, linker, &mut code);
                code.extend([
                    W::I64Const(0),
                    W::I64Const(0),
                    W::I64Const(0),
                    W::Call(linker.import(Import::LocalDateOp)),
                    W::Drop,
                    W::StructNew(class),
                ]);
            }
            Self::Of(month_enum) => {
                let month_param = u32::from(kind != Class::MonthDay);
                if month_enum {
                    require_nonnull(month_param, "month", linker, &mut code);
                }
                let month = if month_enum {
                    let month = linker.classes.load_builtin(Class::Month.builtin());
                    let mut code = Vec::new();
                    field(month, 1, month_param, &mut code);
                    code.extend([W::I32Const(1), W::I32Add, W::I64ExtendI32S]);
                    code
                } else {
                    int(month_param).to_vec()
                };
                let one = || vec![W::I64Const(1)];
                let (op, args, count) = match kind {
                    Class::Year => (abi::OF, [int(0).to_vec(), one(), one()], 1),
                    Class::MonthDay => (abi::MONTH_DAY_OF, [month, int(1).to_vec(), zero()], 2),
                    Class::YearMonth => (abi::OF, [int(0).to_vec(), month, one()], 2),
                    _ => (abi::OF, [int(0).to_vec(), month, int(2).to_vec()], 3),
                };
                checked_date(
                    op,
                    args,
                    count,
                    class,
                    false,
                    linker,
                    &mut locals,
                    &mut code,
                )?;
            }
            Self::OfYearDay => checked_date(
                abi::OF_YEAR_DAY,
                [int(0).to_vec(), int(1).to_vec(), zero()],
                2,
                class,
                false,
                linker,
                &mut locals,
                &mut code,
            )?,
            Self::OfEpochDay => checked_date(
                abi::OF_EPOCH_DAY,
                [vec![W::LocalGet(0)], zero(), zero()],
                1,
                class,
                false,
                linker,
                &mut locals,
                &mut code,
            )?,
            Self::Change(op, unit) => {
                let mut date = Vec::new();
                field(class, 0, 0, &mut date);
                let amount = if matches!(op, abi::PLUS | abi::MINUS) {
                    vec![W::LocalGet(1)]
                } else {
                    int(1).to_vec()
                };
                checked_date(
                    op,
                    [date, amount, vec![W::I64Const(unit)]],
                    2,
                    class,
                    true,
                    linker,
                    &mut locals,
                    &mut code,
                )?;
            }
            Self::Integer(op) | Self::GetEnum(_, op) => {
                operation(op, linker, &mut code);
                field(class, 0, 0, &mut code);
                code.extend([
                    W::I64Const(0),
                    W::I64Const(0),
                    W::Call(linker.import(Import::LocalDateOp)),
                    W::Drop,
                    W::I32WrapI64,
                ]);
                if let Self::GetEnum(kind, _) = self {
                    locals.push(ValType::I32);
                    code.push(W::LocalSet(1));
                    enum_at(kind, 1, linker, &mut code);
                }
            }
            Self::BindZone => locals = super::zoned_date_time::custom::bind(linker, &mut code)?,
            Self::Stamp(op) => chrono_stamp::emit(op, class, linker, &mut code)?,
            Self::Shifted(op) => shifted::emit(op, kind, class, linker, &mut locals, &mut code)?,
            Self::Era(op) => return era::emit(op, kind, class, linker, code),
            Self::Display => {
                super::zoned_date_time::display_name(kind.builtin(), linker, &mut code)?
            }
            Self::EnumValue => {
                field(class, 1, 0, &mut code);
                code.extend([W::I32Const(1), W::I32Add]);
            }
            Self::Cycle(subtract) => {
                calendar_enum::cycle(kind, class, subtract, linker, &mut code);
                locals.push(ValType::I32);
            }
            Self::MonthInfo(info) => calendar_enum::month(info, class, linker, &mut code),
            Self::EnumOf => enum_at(kind, 0, linker, &mut code),
            Self::EnumValues | Self::EnumValueOf if kind == Class::JapaneseEra => {
                era::japanese_constants(
                    matches!(self, Self::EnumValueOf),
                    class,
                    linker,
                    &mut code,
                )?;
            }
            Self::EnumValues => super::enums::values(kind.builtin(), linker, &mut code)?,
            Self::EnumValueOf => super::enums::value_of(kind.builtin(), linker, &mut code),
            Self::From
                if matches!(
                    kind,
                    Class::Year | Class::YearMonth | Class::MonthDay | Class::Month
                ) =>
            {
                super::zoned_date_time::partial_from(kind.builtin(), class, linker, &mut code)?;
                locals.extend([PAYLOAD; 2]);
            }
            Self::From if kind == Class::Chrono => {
                super::zoned_date_time::chrono_from(kind.builtin(), linker, &mut code)?;
                locals.push(PAYLOAD);
            }
            Self::Timeline => super::zoned_date_time::ordering::factory(
                super::zoned_date_time::Class::DateOrder,
                linker,
                &mut code,
            ),
            Self::From => {
                super::local_time::from_temporal(kind.builtin(), linker, &mut code)?;
                locals.push(PAYLOAD);
            }
            Self::Equal => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                field(class, 0, 0, &mut code);
                field(class, 0, 1, &mut code);
                code.push(W::I64Eq);
            }
            Self::Relation(relation) => {
                if matches!(kind, Class::Date | Class::Chrono)
                    && matches!(relation, Relation::Compare | Relation::Bridge)
                {
                    locals.push(ValType::I32);
                }
                compare(kind, class, relation, linker, &mut code)?;
            }
            Self::Text => {
                field(class, 0, 0, &mut code);
                empty_chars(linker, &mut code)?;
                code.extend([
                    W::Call(linker.import(match kind {
                        Class::Year => Import::YearFormat,
                        Class::MonthDay => Import::MonthDayFormat,
                        Class::YearMonth => Import::YearMonthFormat,
                        _ => Import::LocalDateFormat,
                    })),
                    W::StructNew(linker.runtime_string()),
                ]);
            }
            Self::ParseFormatted => {
                locals = super::zoned_date_time::parse_formatted(
                    kind.builtin(),
                    class,
                    linker,
                    &mut code,
                )?
            }
            Self::Parse => parse(kind, class, linker, &mut locals, &mut code)?,
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn int(local: u32) -> [W<'static>; 2] {
    [W::LocalGet(local), W::I64ExtendI32S]
}
fn zero() -> Vec<W<'static>> {
    vec![W::I64Const(0)]
}

fn operation<R: Read + Seek>(operation: i32, linker: &Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::I32Const(operation),
    ]);
}

fn empty_chars<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let array = linker.classes.load("[C")?;
    code.push(W::ArrayNewFixed {
        array_type_index: array,
        array_size: 0,
    });
    Ok(())
}

fn checked_date<R: Read + Seek>(
    op: i32,
    arguments: [Vec<W<'static>>; 3],
    params: u32,
    class: u32,
    reuse: bool,
    linker: &mut Linker<R>,
    locals: &mut Vec<ValType>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    checked_value(op, arguments, params, linker, locals, code)?;
    let result = params + 4;
    if reuse {
        code.extend([
            W::LocalGet(params),
            W::LocalGet(result),
            W::I64Eq,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Return,
            W::End,
        ]);
    }
    code.extend([W::LocalGet(result), W::StructNew(class)]);
    Ok(())
}

fn checked_value<R: Read + Seek>(
    op: i32,
    arguments: [Vec<W<'static>>; 3],
    params: u32,
    linker: &mut Linker<R>,
    locals: &mut Vec<ValType>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let state = params + 3;
    let result = params + 4;
    let message = params + 5;
    locals.extend([ValType::I64; 3]);
    locals.extend([ValType::I32, ValType::I64, PAYLOAD]);
    operation(op, linker, code);
    for (local, argument) in (params..state).zip(arguments) {
        code.extend(argument);
        code.push(W::LocalTee(local));
    }
    code.extend([
        W::Call(linker.import(Import::LocalDateOp)),
        W::LocalSet(state),
        W::LocalSet(result),
        W::LocalGet(state),
        W::If(BlockType::Empty),
    ]);
    operation(op, linker, code);
    code.extend((params..state).map(W::LocalGet));
    empty_chars(linker, code)?;
    code.extend([
        W::Call(linker.import(Import::LocalDateMessage)),
        W::StructNew(linker.runtime_string()),
        W::LocalSet(message),
        W::LocalGet(state),
        W::I32Const(abi::OVERFLOW),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::ArithmeticException),
        W::LocalGet(message),
        code,
    );
    code.push(W::End);
    if matches!(op, abi::HIJRAH_OF | abi::HIJRAH_YEAR_DAY) {
        code.extend([
            W::LocalGet(state),
            W::I32Const(abi::HIJRAH_BOUNDS),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::ArrayIndexOutOfBoundsException),
            W::LocalGet(message),
            code,
        );
        code.push(W::End);
    }
    exceptions::throw_new_with_message(
        linker.exception(Builtin::DateTimeException),
        W::LocalGet(message),
        code,
    );
    code.push(W::End);
    Ok(())
}

fn require_nonnull<R: Read + Seek>(
    local: u32,
    label: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    let string = concat::word(label, linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(string),
        code,
    );
    code.push(W::End);
}

fn enum_at<R: Read + Seek>(
    kind: Class,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let builtin = kind.builtin();
    let class = linker.classes.load_builtin(builtin);
    code.push(W::Call(linker.initialize(class)));
    for (value, &name) in (1..).zip(kind.enum_names().expect("LocalDate enum")) {
        let slot = linker.object_constant(builtin, name).index;
        code.extend([
            W::LocalGet(local),
            W::I32Const(value),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::GlobalGet(slot),
            W::Return,
            W::End,
        ]);
    }
    throw(Builtin::DateTimeException, linker, code);
}

fn compare<R: Read + Seek>(
    kind: Class,
    class: u32,
    relation: Relation,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, linker, code);
    if matches!(kind, Class::YearMonth | Class::Year | Class::MonthDay) {
        if matches!(relation, Relation::Bridge) {
            code.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(class)),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::ClassCastException, linker, code);
            code.push(W::End);
        }
        operation(abi::COMPARE, linker, code);
        field(class, 0, 0, code);
        field(class, 0, 1, code);
        code.extend([
            W::I64Const(0),
            W::Call(linker.import(Import::LocalDateOp)),
            W::Drop,
            W::I32WrapI64,
        ]);
        match relation {
            Relation::Before => code.extend([W::I32Const(0), W::I32LtS]),
            Relation::After => code.extend([W::I32Const(0), W::I32GtS]),
            _ => {}
        }
        return Ok(());
    }
    if matches!(relation, Relation::Bridge) {
        let chrono = linker.classes.load_builtin(Class::Chrono.builtin());
        code.push(W::LocalGet(1));
        linker.type_test(chrono, code);
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        throw(Builtin::ClassCastException, linker, code);
        code.push(W::End);
    }
    if kind == Class::Date && matches!(relation, Relation::Compare | Relation::Bridge) {
        code.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::If(BlockType::Empty),
        ]);
        operation(abi::COMPARE, linker, code);
        field(class, 0, 0, code);
        field(class, 0, 1, code);
        code.extend([
            W::I64Const(0),
            W::Call(linker.import(Import::LocalDateOp)),
            W::Drop,
            W::I32WrapI64,
            W::Return,
            W::End,
        ]);
    }
    let epoch = virtual_call(Class::Chrono.builtin(), "toEpochDay", "()J", linker)?;
    if matches!(relation, Relation::Compare | Relation::Bridge) {
        super::zoned_date_time::ordering::timeline(false, 0, linker, code)?;
        return super::zoned_date_time::ordering::break_tie(Class::Chrono.builtin(), linker, code);
    }
    code.extend([
        W::LocalGet(0),
        W::Call(epoch),
        W::LocalGet(1),
        W::Call(epoch),
        match relation {
            Relation::After => W::I64GtS,
            Relation::Before => W::I64LtS,
            Relation::Equal => W::I64Eq,
            _ => unreachable!(),
        },
    ]);
    Ok(())
}

fn parse<R: Read + Seek>(
    kind: Class,
    class: u32,
    linker: &mut Linker<R>,
    locals: &mut Vec<ValType>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    let (text, day, index, message, cause) = (1, 2, 3, 4, 5);
    locals.extend([PAYLOAD, ValType::I64, ValType::I32, PAYLOAD, PAYLOAD]);
    require_nonnull(0, "text", linker, code);
    temporal::string_from_sequence(0, linker, code)?;
    code.push(W::LocalSet(text));
    field(string, 0, text, code);
    code.extend([
        W::RefCastNonNull(super::arrays::ARRAY_HEAP),
        W::Call(linker.import(match kind {
            Class::Year if linker.classes.target_release() <= 11 => Import::StrictYearParse,
            Class::Year => Import::YearParse,
            Class::MonthDay => Import::MonthDayParse,
            Class::YearMonth => Import::YearMonthParse,
            _ => Import::LocalDateParse,
        })),
        W::LocalSet(cause),
        W::LocalSet(message),
        W::LocalSet(index),
        W::LocalSet(day),
        W::LocalGet(index),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(message),
        W::StructNew(string),
        W::LocalSet(message),
        W::LocalGet(cause),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Else,
        W::LocalGet(cause),
        W::StructNew(string),
        W::LocalSet(cause),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::DateTimeException),
        W::RefNull(NULL_REF),
        W::LocalGet(cause),
        true,
    ));
    code.extend([W::LocalSet(cause), W::End]);
    temporal::throw_parse_error(
        linker.exception(Builtin::DateTimeParseException),
        W::LocalGet(message),
        W::LocalGet(text),
        W::LocalGet(index),
        W::LocalGet(cause),
        code,
    );
    code.extend([W::End, W::LocalGet(day), W::StructNew(class)]);
    Ok(())
}
