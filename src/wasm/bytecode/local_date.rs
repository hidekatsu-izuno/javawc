//! Immutable guest storage and bytecode entry points for java.time.LocalDate.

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
    Month,
    DayOfWeek,
}

impl Class {
    pub const ALL: [Self; 7] = [
        Self::Year,
        Self::MonthDay,
        Self::Date,
        Self::YearMonth,
        Self::Chrono,
        Self::Month,
        Self::DayOfWeek,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Date => "java/time/LocalDate",
            Self::Year => "java/time/Year",
            Self::MonthDay => "java/time/MonthDay",
            Self::YearMonth => "java/time/YearMonth",
            Self::Chrono => "java/time/chrono/ChronoLocalDate",
            Self::Month => "java/time/Month",
            Self::DayOfWeek => "java/time/DayOfWeek",
        }
    }

    pub fn builtin(self) -> Builtin {
        Builtin::LocalDate(self)
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::Month | Self::DayOfWeek => Builtin::Enum,
            _ => Builtin::Object,
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Date | Self::Year | Self::MonthDay | Self::YearMonth => PUBLIC | FINAL,
            Self::Chrono => PUBLIC | ABSTRACT | INTERFACE,
            Self::Month | Self::DayOfWeek => PUBLIC | FINAL | ENUM,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        if matches!(
            self,
            Self::Date | Self::YearMonth | Self::Year | Self::MonthDay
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
            Self::Date => vec![
                Builtin::Temporal(Temporal),
                Builtin::Temporal(Adjuster),
                Self::Chrono.builtin(),
                Builtin::Serializable,
            ],
            Self::Chrono => vec![
                Builtin::Temporal(Temporal),
                Builtin::Temporal(Adjuster),
                Builtin::Sam(super::sam::COMPARABLE),
            ],
            Self::Month | Self::DayOfWeek => {
                vec![Builtin::Temporal(Accessor), Builtin::Temporal(Adjuster)]
            }
        }
    }

    pub fn enum_names(self) -> Option<&'static [&'static str]> {
        match self {
            Self::Month => Some(&abi::MONTH_NAMES),
            Self::DayOfWeek => Some(&abi::WEEKDAY_NAMES),
            _ => None,
        }
    }

    pub fn constants(self, release: u16) -> Option<&'static [&'static str]> {
        match self {
            Self::Date if release >= 9 => Some(&["MIN", "MAX", "EPOCH"]),
            Self::Date => Some(&["MIN", "MAX"]),
            _ => self.enum_names(),
        }
    }

    fn methods(self) -> &'static [(&'static str, &'static str, Method)] {
        match self {
            Self::Year => Method::YEAR,
            Self::MonthDay => Method::MONTH_DAY,
            Self::YearMonth => Method::YEAR_MONTH,
            Self::Date => Method::DATE,
            Self::Chrono => Method::CHRONO,
            Self::Month => Method::MONTH,
            Self::DayOfWeek => Method::WEEKDAY,
        }
    }
}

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
    Of(bool),
    OfYearDay,
    OfEpochDay,
    EpochDay,
    From,
    Parse,
    ParseFormatted,
    Text,
    Integer(i32),
    GetEnum(Class, i32),
    EnumOf,
    EnumValue,
    EnumValues,
    EnumValueOf,
    Change(i32, i64),
    AtTime(u32),
    AtDay(bool),
    ValidDay,
    ValidYear,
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
        ("now", "()Ljava/time/LocalDate;", Self::Now),
        ("of", "(III)Ljava/time/LocalDate;", Self::Of(false)),
        (
            "of",
            "(ILjava/time/Month;I)Ljava/time/LocalDate;",
            Self::Of(true),
        ),
        ("ofYearDay", "(II)Ljava/time/LocalDate;", Self::OfYearDay),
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
        (
            "getChronology",
            "()Ljava/time/chrono/Chronology;",
            Self::Abstract,
        ),
        ("toEpochDay", "()J", Self::Abstract),
        ("lengthOfMonth", "()I", Self::Abstract),
        ("lengthOfYear", "()I", Self::Abstract),
        ("isLeapYear", "()Z", Self::Abstract),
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
        ("of", "(I)Ljava/time/Month;", Self::EnumOf),
        ("getValue", "()I", Self::EnumValue),
        ("values", "()[Ljava/time/Month;", Self::EnumValues),
        (
            "valueOf",
            "(Ljava/lang/String;)Ljava/time/Month;",
            Self::EnumValueOf,
        ),
    ];
    const WEEKDAY: &[(&str, &str, Self)] = &[
        ("of", "(I)Ljava/time/DayOfWeek;", Self::EnumOf),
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
            .iter()
            .find_map(|&(n, d, method)| ((name, descriptor) == (n, d)).then_some(method))
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        class
            .methods()
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Now
                | Self::Of(_)
                | Self::OfYearDay
                | Self::OfEpochDay
                | Self::From
                | Self::ParseFormatted
                | Self::Parse
                | Self::EnumOf
                | Self::EnumValues
                | Self::YearLeap
                | Self::EnumValueOf => STATIC,
                Self::Iso(true) => BRIDGE | SYNTHETIC,
                Self::Abstract => ABSTRACT,
                Self::Relation(Relation::Bridge) => BRIDGE | SYNTHETIC,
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
            Self::EpochDay => field(class, 0, 0, &mut code),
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
            Self::EnumValue => {
                field(class, 1, 0, &mut code);
                code.extend([W::I32Const(1), W::I32Add]);
            }
            Self::EnumOf => enum_at(kind, 0, linker, &mut code),
            Self::EnumValues => super::enums::values(kind.builtin(), linker, &mut code)?,
            Self::EnumValueOf => super::enums::value_of(kind.builtin(), linker, &mut code),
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
            Self::Relation(relation) => compare(kind, class, relation, linker, &mut code)?,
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
    exceptions::throw_new_with_message(
        linker.exception(Builtin::DateTimeException),
        W::LocalGet(message),
        code,
    );
    code.push(W::End);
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
    let mut operands = Vec::new();
    if kind == Class::Date {
        field(class, 0, 0, &mut operands);
    } else {
        operands.extend([W::LocalGet(0), W::Call(epoch)]);
    }
    operands.extend([W::LocalGet(1), W::Call(epoch)]);
    code.extend(operands.iter().cloned());
    match relation {
        Relation::After => code.push(W::I64GtS),
        Relation::Before => code.push(W::I64LtS),
        Relation::Equal => code.push(W::I64Eq),
        Relation::Compare | Relation::Bridge => {
            code.push(W::I64GtS);
            code.extend(operands);
            code.extend([W::I64LtS, W::I32Sub]);
        }
    }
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
