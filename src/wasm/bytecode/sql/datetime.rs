//! JDBC date and time values backed by the Java Date object layout.

use super::*;
use crate::{
    java::classfile::{BRIDGE, STATIC, SYNTHETIC},
    wasm::{
        archive_runtime::{Import, sql_date_time as abi},
        bytecode::{boxing::Primitive, date, instant::static_call},
    },
};

pub(super) const NANOS: u32 = date::PENDING + 1;
const GET_TIME: &str = "()J";
const SET_TIME: &str = "(J)V";
const INSTANT: &str = "()Ljava/time/Instant;";
const TIMESTAMP: Builtin = Builtin::Sql(Timestamp);
const TS_COMPARE: &str = "(Ljava/sql/Timestamp;)I";
const DATE_COMPARE: &str = "(Ljava/util/Date;)I";
const MILLIS_PER_SECOND: i64 = 1_000;
const NANOS_PER_MILLI: i32 = 1_000_000;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    SetTime(bool),
    TimestampTime,
    ReadNanos,
    WriteNanos,
    Unsupported(bool),
    ToInstant,
    FromInstant,
    Equals(bool),
    CompareTimestamp,
    CompareDate(bool),
    Relation(bool),
    Hash,
    Components(i32),
    Display(i32),
    Parse(i32),
    FromLocal(i32),
    ToLocal(i32),
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode) fn] class, name, descriptor => Self;
        (Date | Time | Timestamp, "<init>" | "setTime", SET_TIME) => Self::SetTime(class == Timestamp),
        (Timestamp, "getTime", GET_TIME) => Self::TimestampTime,
        (Timestamp, "getNanos", "()I") => Self::ReadNanos,
        (Timestamp, "setNanos", "(I)V") => Self::WriteNanos,
        (Date, "getHours" | "getMinutes" | "getSeconds", "()I") => Self::Unsupported(false),
        (Date, "setHours" | "setMinutes" | "setSeconds", "(I)V") => Self::Unsupported(false),
        (Time, "getYear" | "getMonth" | "getDate" | "getDay", "()I") => Self::Unsupported(false),
        (Time, "setYear" | "setMonth" | "setDate", "(I)V") => Self::Unsupported(false),
        (Date | Time, "toInstant", INSTANT) => Self::Unsupported(true),
        (Timestamp, "toInstant", INSTANT) => Self::ToInstant,
        (Timestamp, "from", "(Ljava/time/Instant;)Ljava/sql/Timestamp;") => Self::FromInstant,
        (Timestamp, "equals", "(Ljava/sql/Timestamp;)Z" | "(Ljava/lang/Object;)Z") =>
            Self::Equals(descriptor == "(Ljava/lang/Object;)Z"),
        (Timestamp, "compareTo", TS_COMPARE) => Self::CompareTimestamp,
        (Timestamp, "compareTo", DATE_COMPARE | "(Ljava/lang/Object;)I") => Self::CompareDate(descriptor != DATE_COMPARE),
        (Timestamp, "before" | "after", "(Ljava/sql/Timestamp;)Z") => Self::Relation(name == "after"),
        (Timestamp, "hashCode", "()I") => Self::Hash,
        (Date | Time, "<init>", "(III)V") => Self::Components(kind(class)),
        (Timestamp, "<init>", "(IIIIIII)V") => Self::Components(abi::TIMESTAMP),
        (Date | Time | Timestamp, "toString", "()Ljava/lang/String;") => Self::Display(kind(class)),
        (Date, "valueOf", "(Ljava/lang/String;)Ljava/sql/Date;") => Self::Parse(abi::DATE),
        (Time, "valueOf", "(Ljava/lang/String;)Ljava/sql/Time;") => Self::Parse(abi::TIME),
        (Timestamp, "valueOf", "(Ljava/lang/String;)Ljava/sql/Timestamp;") => Self::Parse(abi::TIMESTAMP),
        (Date, "valueOf", "(Ljava/time/LocalDate;)Ljava/sql/Date;") => Self::FromLocal(abi::DATE),
        (Time, "valueOf", "(Ljava/time/LocalTime;)Ljava/sql/Time;") => Self::FromLocal(abi::TIME),
        (Timestamp, "valueOf", "(Ljava/time/LocalDateTime;)Ljava/sql/Timestamp;") => Self::FromLocal(abi::TIMESTAMP),
        (Date, "toLocalDate", "()Ljava/time/LocalDate;") => Self::ToLocal(abi::DATE),
        (Time, "toLocalTime", "()Ljava/time/LocalTime;") => Self::ToLocal(abi::TIME),
        (Timestamp, "toLocalDateTime", "()Ljava/time/LocalDateTime;") => Self::ToLocal(abi::TIMESTAMP),
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::FromInstant | Self::FromLocal(_) | Self::Parse(_) => STATIC,
                Self::CompareDate(true) => BRIDGE | SYNTHETIC,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if matches!(
            self,
            Self::SetTime(_)
                | Self::TimestampTime
                | Self::ToInstant
                | Self::Display(_)
                | Self::ToLocal(_)
        ) {
            date::commit(class, code);
        }
        match self {
            Self::SetTime(false) => set(class, date::TIME, W::LocalGet(1), code),
            Self::SetTime(true) => {
                timestamp_parts(1, 2, code);
                set(class, date::TIME, W::LocalGet(1), code);
                set(class, NANOS, W::LocalGet(2), code);
                return Ok(vec![ValType::I32]);
            }
            Self::TimestampTime => {
                field(class, date::TIME, 0, code);
                field(class, NANOS, 0, code);
                code.extend([
                    W::I32Const(NANOS_PER_MILLI),
                    W::I32DivU,
                    W::I64ExtendI32U,
                    W::I64Add,
                ]);
            }
            Self::ReadNanos => field(class, NANOS, 0, code),
            Self::WriteNanos => {
                validate_nanos(1, linker, code);
                set(class, NANOS, W::LocalGet(1), code);
            }
            Self::Unsupported(instant) => {
                let kind = if instant {
                    Builtin::UnsupportedOperationException
                } else {
                    Builtin::IllegalArgumentException
                };
                code.extend(exceptions::throw_new(linker.exception(kind)));
            }
            Self::ToInstant => {
                field(class, date::TIME, 0, code);
                code.extend([W::I64Const(MILLIS_PER_SECOND), W::I64DivS]);
                field(class, NANOS, 0, code);
                code.extend([
                    W::I64ExtendI32S,
                    W::Call(static_call(
                        class,
                        Builtin::Instant,
                        "ofEpochSecond",
                        "(JJ)Ljava/time/Instant;",
                        linker,
                    )?),
                ]);
            }
            Self::FromInstant => return from_instant(linker, code),
            Self::Components(kind) => components(class, kind, linker, code),
            Self::Display(kind) => display(class, kind, linker, code)?,
            Self::Parse(kind) => return parse_value(kind, linker, code),
            Self::FromLocal(kind) => return from_local(kind, linker, code),
            Self::ToLocal(kind) => return to_local(class, kind, linker, code),
            Self::Equals(_) | Self::CompareTimestamp => {
                return compare_values(self, class, linker, code);
            }
            Self::CompareDate(bridge) => return compare_date(class, bridge, linker, code),
            Self::Relation(after) => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(TIMESTAMP, "compareTo", TS_COMPARE, linker)?),
                    W::I32Const(0),
                    if after { W::I32GtS } else { W::I32LtS },
                ]);
            }
            Self::Hash => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(TIMESTAMP, "getTime", GET_TIME, linker)?),
                    W::LocalTee(1),
                    W::LocalGet(1),
                    W::I64Const(32),
                    W::I64ShrU,
                    W::I64Xor,
                    W::I32WrapI64,
                ]);
                return Ok(vec![ValType::I64]);
            }
        }
        Ok(Vec::new())
    }
}

fn kind(class: Class) -> i32 {
    match class {
        Date => abi::DATE,
        Time => abi::TIME,
        Timestamp => abi::TIMESTAMP,
        _ => unreachable!("SQL date/time class"),
    }
}

fn set(class: u32, slot: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: slot,
        },
    ]);
}

fn validate_nanos<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(999_999_999),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(concat::word("nanos > 999999999 or < 0", linker)),
        code,
    );
    code.push(W::End);
}

fn components<R: Read + Seek>(
    class: u32,
    kind: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if kind == abi::TIMESTAMP {
        validate_nanos(7, linker, code);
    }
    code.extend([W::LocalGet(0), cast(class)]);
    if kind == abi::TIME {
        code.extend([W::I32Const(1970), W::I32Const(1), W::I32Const(1)]);
        code.extend((1..=3).map(W::LocalGet));
    } else {
        code.extend([
            W::LocalGet(1),
            W::I32Const(1900),
            W::I32Add,
            W::LocalGet(2),
            W::I32Const(1),
            W::I32Add,
            W::LocalGet(3),
        ]);
        if kind == abi::TIMESTAMP {
            code.extend((4..=6).map(W::LocalGet));
        } else {
            code.extend([W::I32Const(0), W::I32Const(0), W::I32Const(0)]);
        }
    }
    code.extend([
        W::Call(linker.import(Import::SqlDateTimeCompose)),
        W::StructSet {
            struct_type_index: class,
            field_index: date::TIME,
        },
    ]);
    if kind == abi::TIMESTAMP {
        set(class, NANOS, W::LocalGet(7), code);
    }
}

fn display<R: Read + Seek>(
    class: u32,
    kind: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    code.push(W::ArrayNewFixed {
        array_type_index: chars,
        array_size: 0,
    });
    field(class, date::TIME, 0, code);
    if kind == abi::TIMESTAMP {
        field(class, NANOS, 0, code);
    } else {
        code.push(W::I32Const(0));
    }
    code.extend([
        W::I32Const(kind),
        W::Call(linker.import(Import::SqlDateTimeText)),
        W::StructNew(linker.runtime_string()),
    ]);
    Ok(())
}

fn parse_value<R: Read + Seek>(
    kind: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TIME: u32 = 1;
    const PART: u32 = 2;
    const STATUS: u32 = 3;
    const ERROR: u32 = 4;

    let class = linker.builtin_instance(sql_type(kind));
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
    date_format_error(kind, true, linker, code);
    code.push(W::End);
    code.extend(crate::wasm::bytecode::standard::text(0, string, chars));
    code.extend([
        W::I32Const(kind),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::SqlDateTimeParse)),
        W::LocalSet(ERROR),
        W::LocalSet(STATUS),
        W::LocalSet(PART),
        W::LocalSet(TIME),
        W::LocalGet(STATUS),
        W::I32Const(abi::BAD_NUMBER),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(ERROR),
        W::StructNew(string),
        W::LocalSet(ERROR),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NumberFormatException),
        W::LocalGet(ERROR),
        code,
    );
    code.extend([W::End, W::LocalGet(STATUS), W::If(BlockType::Empty)]);
    date_format_error(kind, false, linker, code);
    code.extend([W::End, W::LocalGet(TIME), date::EMPTY_PENDING]);
    if kind == abi::TIMESTAMP {
        code.push(W::LocalGet(PART));
    }
    code.push(W::StructNew(class));
    Ok(vec![ValType::I64, ValType::I32, ValType::I32, PAYLOAD])
}

fn date_format_error<R: Read + Seek>(
    kind: i32,
    null: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let exception = linker.exception(Builtin::IllegalArgumentException);
    if kind == abi::TIMESTAMP {
        let message = if null {
            "null string"
        } else {
            "Timestamp format must be yyyy-mm-dd hh:mm:ss[.fffffffff]"
        };
        let message = concat::word(message, linker);
        exceptions::throw_new_with_message(exception, W::Call(message), code);
    } else {
        code.extend(exceptions::throw_new(exception));
    }
}

fn local_type(kind: i32) -> Builtin {
    match kind {
        abi::DATE => Builtin::LocalDate(crate::wasm::bytecode::local_date::Class::Date),
        abi::TIME => Builtin::LocalTime,
        _ => Builtin::LocalDateTime,
    }
}

fn sql_type(kind: i32) -> Builtin {
    Builtin::Sql(match kind {
        abi::DATE => Date,
        abi::TIME => Time,
        _ => Timestamp,
    })
}

fn from_local<R: Read + Seek>(
    kind: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.builtin_instance(sql_type(kind));
    crate::wasm::bytecode::documents::nonnull(0, linker, code);
    let local = local_type(kind);
    if kind == abi::TIME {
        code.extend([W::I32Const(1970), W::I32Const(1), W::I32Const(1)]);
    } else {
        for member in ["getYear", "getMonthValue", "getDayOfMonth"] {
            code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(local, member, "()I", linker)?),
            ]);
        }
    }
    if kind == abi::DATE {
        code.extend([W::I32Const(0), W::I32Const(0), W::I32Const(0)]);
    } else {
        for member in ["getHour", "getMinute", "getSecond"] {
            code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(local, member, "()I", linker)?),
            ]);
        }
    }
    code.push(W::Call(linker.import(Import::SqlDateTimeCompose)));
    if kind != abi::TIME {
        // Near the limits of long milliseconds, a wrapped conversion can
        // look like a valid date. Check the year in the same default zone.
        let year = virtual_call(local, "getYear", "()I", linker)?;
        code.extend([
            W::LocalSet(1),
            W::LocalGet(0),
            W::Call(year),
            W::I32Const(292_000_000),
            W::I32Add,
            W::I32Const(584_000_000),
            W::I32GtU,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Call(linker.import(Import::SqlDateTimeParts)),
            W::Drop, W::Drop, W::Drop, W::Drop, W::Drop,
            W::LocalGet(0),
            W::Call(year),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(linker.exception(Builtin::IllegalArgumentException)));
        code.extend([W::End, W::End, W::LocalGet(1)]);
    }
    code.push(date::EMPTY_PENDING);
    if kind == abi::TIMESTAMP {
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(local, "getNano", "()I", linker)?),
        ]);
    }
    code.push(W::StructNew(class));
    Ok(if kind == abi::TIME { vec![] } else { vec![ValType::I64] })
}

fn to_local<R: Read + Seek>(
    class: u32,
    kind: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, date::TIME, 0, code);
    code.push(W::Call(linker.import(Import::SqlDateTimeParts)));
    let (descriptor, locals) = match kind {
        abi::TIME => {
            code.extend([
                W::LocalSet(3),
                W::LocalSet(2),
                W::LocalSet(1),
                W::Drop,
                W::Drop,
                W::Drop,
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(3),
            ]);
            ("(III)Ljava/time/LocalTime;", vec![ValType::I32; 3])
        }
        abi::DATE => {
            code.extend([W::Drop, W::Drop, W::Drop]);
            ("(III)Ljava/time/LocalDate;", Vec::new())
        }
        _ => {
            field(class, NANOS, 0, code);
            ("(IIIIIII)Ljava/time/LocalDateTime;", Vec::new())
        }
    };
    code.push(W::Call(static_call(
        class,
        local_type(kind),
        "of",
        descriptor,
        linker,
    )?));
    Ok(locals)
}
fn timestamp_parts(millis: u32, nanos: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(millis),
        W::I64Const(MILLIS_PER_SECOND),
        W::I64RemS,
        W::I32WrapI64,
        W::LocalTee(nanos),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(nanos),
        W::I32Const(MILLIS_PER_SECOND as i32),
        W::I32Add,
        W::LocalSet(nanos),
        W::End,
        W::LocalGet(millis),
        W::LocalGet(nanos),
        W::I64ExtendI32S,
        W::I64Sub,
        W::LocalSet(millis),
        W::LocalGet(nanos),
        W::I32Const(NANOS_PER_MILLI),
        W::I32Mul,
        W::LocalSet(nanos),
    ]);
}

fn compare_values<R: Read + Seek>(
    method: Method,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if matches!(method, Method::Equals(_)) {
        code.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
        if matches!(method, Method::Equals(true)) {
            code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(
                    TIMESTAMP,
                    "equals",
                    "(Ljava/sql/Timestamp;)Z",
                    linker,
                )?),
            ]);
            return Ok(Vec::new());
        }
    } else {
        crate::wasm::bytecode::documents::nonnull(1, linker, code);
    }
    let get = virtual_call(TIMESTAMP, "getTime", GET_TIME, linker)?;
    code.extend([W::LocalGet(0), W::Call(get), W::LocalGet(1), W::Call(get)]);
    if matches!(method, Method::CompareTimestamp) {
        code.extend([
            W::Call(static_call(
                class,
                Builtin::Wrapper(Primitive::Long),
                "compare",
                "(JJ)I",
                linker,
            )?),
            W::LocalTee(2),
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::Return,
            W::End,
        ]);
        field(class, NANOS, 0, code);
        field(class, NANOS, 1, code);
        code.push(W::I32Sub);
        code.extend([
            W::LocalTee(2),
            W::I32Const(0),
            W::I32GtS,
            W::LocalGet(2),
            W::I32Const(0),
            W::I32LtS,
            W::I32Sub,
        ]);
        Ok(vec![ValType::I32])
    } else {
        code.push(W::I64Eq);
        field(class, NANOS, 0, code);
        field(class, NANOS, 1, code);
        code.extend([W::I32Eq, W::I32And]);
        Ok(Vec::new())
    }
}

fn compare_date<R: Read + Seek>(
    class: u32,
    bridge: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if bridge {
        let date = linker.classes.load_builtin(Builtin::Date);
        code.extend([W::LocalGet(0), W::LocalGet(1)]);
        linker.checked_cast(date, 1, code);
        code.push(W::Call(virtual_call(
            TIMESTAMP,
            "compareTo",
            DATE_COMPARE,
            linker,
        )?));
        return Ok(Vec::new());
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(1),
        W::Else,
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Date, "getTime", GET_TIME, linker)?),
        W::LocalSet(2),
    ]);
    timestamp_parts(2, 3, code);
    code.extend([
        W::LocalGet(2),
        date::EMPTY_PENDING,
        W::LocalGet(3),
        W::StructNew(class),
        W::End,
        W::Call(virtual_call(TIMESTAMP, "compareTo", TS_COMPARE, linker)?),
    ]);
    Ok(vec![ValType::I64, ValType::I32])
}

fn from_instant<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.builtin_instance(TIMESTAMP);
    let instant = linker.classes.load_builtin(Builtin::Instant);
    crate::wasm::bytecode::documents::nonnull(0, linker, code);
    if linker.classes.target_release() < 25 {
        field(instant, crate::wasm::bytecode::instant::SECONDS, 0, code);
        code.extend([W::I64Const(MILLIS_PER_SECOND), W::I64Mul, W::LocalSet(1)]);
        timestamp_parts(1, 2, code);
        code.push(W::LocalGet(1));
        code.push(date::EMPTY_PENDING);
        field(instant, crate::wasm::bytecode::instant::NANOS, 0, code);
        code.push(W::StructNew(class));
        return Ok(vec![ValType::I64, ValType::I32]);
    }
    let multiply = static_call(
        class,
        Builtin::Language(crate::wasm::bytecode::language::Class::Math),
        "multiplyExact",
        "(JJ)J",
        linker,
    )?;
    exceptions::open_catch(code);
    field(instant, crate::wasm::bytecode::instant::SECONDS, 0, code);
    code.extend([W::I64Const(MILLIS_PER_SECOND), W::Call(multiply)]);
    code.push(date::EMPTY_PENDING);
    field(instant, crate::wasm::bytecode::instant::NANOS, 0, code);
    code.extend([W::StructNew(class), W::Return]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(1));
    let message = concat::word("java.lang.ArithmeticException: long overflow", linker);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(1),
        W::Call(message),
        true,
    ));
    code.push(W::Throw(exceptions::TAG));
    Ok(vec![PAYLOAD])
}
