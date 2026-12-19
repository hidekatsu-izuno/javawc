//! Resolve a localized week through the effective chronology. Date construction
//! and arithmetic must stay visible to application implementations.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, collections, link::NULL_REF};
use W::*;

pub(super) const DESC: &str = "(Ljava/util/Map;Ljava/time/temporal/TemporalAccessor;Ljava/time/format/ResolverStyle;)Ljava/time/temporal/TemporalAccessor;";
const MAP: Builtin = Builtin::Collections(collections::Class::Map);
const BOXED: Builtin = Builtin::Wrapper(Primitive::Long);
const DATE: Builtin = Builtin::LocalDate(local_date::Class::Chrono);
const CAL: Builtin = Builtin::ZonedDateTime(zoned_date_time::Class::Chronology);
const OBJ: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const ADD: &str = "(JLjava/time/temporal/TemporalUnit;)Ljava/time/chrono/ChronoLocalDate;";
const YMD: &str = "(III)Ljava/time/chrono/ChronoLocalDate;";
const CHECK: &str = "(JLjava/time/temporal/TemporalField;)I";
const EMPTY: BlockType = BlockType::Empty;
use crate::wasm::bytecode::Code;
const CHRONO: u32 = 4;
const RESULT: u32 = 5;
const DOW: u32 = 6;
const WEEK: u32 = 7;
const YEAR: u32 = 8;
const MODE: u32 = 9;
const YKEY: u32 = 10;
const WKEY: u32 = 11;
const MONTH: u32 = 12;
const RAW: u32 = 13;
const TEMP: u32 = 14;

pub(super) fn adjust_locals() -> Vec<ValType> {
    use ValType::*;
    vec![I64, PAYLOAD, PAYLOAD, I32, I32, I32]
}

fn sibling<R: Read + Seek>(class: u32, name: &str, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    field(class, DEFINITION, 0, c);
    c.push(Call(virtual_call(
        WeekFields,
        name,
        "()Ljava/time/temporal/TemporalField;",
        l,
    )?));
    Ok(())
}

fn chronology<R: Read + Seek>(
    class: u32,
    source: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        LocalGet(source),
        Call(static_call(
            class,
            CAL,
            "from",
            "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/Chronology;",
            l,
        )?),
        LocalSet(CHRONO),
    ]);
    Ok(())
}

fn week_date<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        LocalGet(CHRONO),
        LocalGet(YEAR),
        I32Const(1),
        I32Const(1),
        Call(virtual_call(CAL, "date", YMD, l)?),
        LocalTee(RESULT),
    ]);
    first_day(class, 0, l, c);
    let owner = l.classes.load_builtin(WeekFields);
    field(class, DEFINITION, 0, c);
    c.extend([
        cast(owner),
        StructGet {
            struct_type_index: owner,
            field_index: super::super::week_fields::MINIMUM,
        },
        LocalGet(RESULT),
    ]);
    chrono_field(ChronoField::DayOfWeek, l, c);
    c.extend([
        Call(virtual_call(ACCESSOR, "get", ACCESSOR_GET, l)?),
        LocalGet(RESULT),
        Call(virtual_call(DATE, "lengthOfYear", "()I", l)?),
        LocalGet(WEEK),
        LocalGet(DOW),
        Call(l.import(Import::WeekYearDays)),
    ]);
    add(Unit::Days, l, c)
}

fn add<R: Read + Seek>(unit: Unit, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    chrono_unit(unit, l, c);
    c.extend([Call(virtual_call(DATE, "plus", ADD, l)?), LocalSet(RESULT)]);
    Ok(())
}

pub(super) fn adjust<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let get = virtual_call(ACCESSOR, "get", ACCESSOR_GET, l)?;
    for (name, slot) in [("dayOfWeek", DOW), ("weekOfWeekBasedYear", WEEK)] {
        c.push(LocalGet(1));
        sibling(class, name, l, c)?;
        c.extend([Call(get), LocalSet(slot)]);
    }
    chronology(class, 1, l, c)?;
    c.extend([LocalGet(2), I32WrapI64, LocalSet(YEAR)]);
    week_date(class, l, c)?;
    c.extend([LocalGet(RESULT), Return]);
    Ok(())
}

#[derive(Clone, Copy)]
enum Key {
    Local(u32),
    Standard(ChronoField),
}

fn push<R: Read + Seek>(key: Key, l: &mut Linker<R>, c: &mut Code) {
    match key {
        Key::Local(index) => c.push(LocalGet(index)),
        Key::Standard(f) => chrono_field(f, l, c),
    }
}

fn lookup<R: Read + Seek>(key: Key, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.push(LocalGet(1));
    push(key, l, c);
    c.push(Call(virtual_call(MAP, "get", OBJ, l)?));
    Ok(())
}

fn remove<R: Read + Seek>(key: Key, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.push(LocalGet(1));
    push(key, l, c);
    c.extend([Call(virtual_call(MAP, "remove", OBJ, l)?), Drop]);
    Ok(())
}

fn require<R: Read + Seek>(key: Key, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    lookup(key, l, c)?;
    c.extend([
        LocalTee(TEMP),
        RefIsNull,
        If(EMPTY),
        RefNull(NULL_REF),
        Return,
        End,
        LocalGet(TEMP),
        Call(virtual_call(BOXED, "longValue", "()J", l)?),
    ]);
    Ok(())
}

fn strict<R: Read + Seek>(reason: &'static str, l: &mut Linker<R>, c: &mut Code) {
    c.push(If(EMPTY));
    let message = Call(word(reason, l));
    exceptions::throw_new_with_message(l.exception(Builtin::DateTimeException), message, c);
    c.push(End);
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    use Key::{Local, Standard};
    let check = virtual_call(Builtin::ValueRange, "checkValidIntValue", CHECK, l)?;
    let standard_check = virtual_call(Builtin::ChronoField, "checkValidIntValue", "(J)I", l)?;
    let get = virtual_call(ACCESSOR, "get", ACCESSOR_GET, l)?;
    let dow = Standard(ChronoField::DayOfWeek);
    let year = Standard(ChronoField::Year);
    let month = Standard(ChronoField::MonthOfYear);
    lookup(Local(0), l, c)?;
    let math = Builtin::Language(crate::wasm::bytecode::language::Class::Math);
    c.extend([
        Call(virtual_call(BOXED, "longValue", "()J", l)?),
        LocalTee(RAW),
        Call(static_call(class, math, "toIntExact", "(J)I", l)?),
        LocalSet(WEEK),
    ]);
    // Localized weekdays always resolve first, even in lenient mode.
    test_kind(class, Field::Day, c);
    c.push(If(EMPTY));
    field(class, RANGE, 0, c);
    c.extend([LocalGet(RAW), LocalGet(0), Call(check)]);
    first_day(class, 0, l, c);
    c.extend([
        I32Add,
        I32Const(2),
        I32Sub,
        I32Const(7),
        I32RemU,
        I32Const(1),
        I32Add,
        LocalSet(DOW),
    ]);
    remove(Local(0), l, c)?;
    c.push(LocalGet(1));
    push(dow, l, c);
    c.extend([
        LocalGet(DOW),
        I64ExtendI32S,
        Call(static_call(
            class,
            BOXED,
            "valueOf",
            "(J)Ljava/lang/Long;",
            l,
        )?),
        Call(virtual_call(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        Drop,
        RefNull(NULL_REF),
        Return,
        End,
    ]);
    push(dow, l, c);
    require(dow, l, c)?;
    c.extend([Call(standard_check), I32Const(7), I32Add]);
    first_day(class, 0, l, c);
    c.extend([
        I32Sub,
        I32Const(7),
        I32RemU,
        I32Const(1),
        I32Add,
        LocalSet(DOW),
        LocalGet(3),
        Call(virtual_call(Builtin::Enum, "ordinal", "()I", l)?),
        LocalSet(MODE),
    ]);
    chronology(class, 2, l, c)?;
    lookup(year, l, c)?;
    c.extend([RefIsNull, If(EMPTY)]);
    test_kind(class, Field::WeekBasedYear, c);
    test_kind(class, Field::WeekBased, c);
    c.extend([I32Or, I32Eqz, If(EMPTY), RefNull(NULL_REF), Return, End]);
    for (key, name) in [(YKEY, "weekBasedYear"), (WKEY, "weekOfWeekBasedYear")] {
        sibling(class, name, l, c)?;
        c.push(LocalSet(key));
    }
    let tf = Builtin::Temporal(temporal::Class::Field);
    c.extend([
        LocalGet(YKEY),
        Call(virtual_call(tf, "range", RANGE_DESC, l)?),
    ]);
    require(Local(YKEY), l, c)?;
    c.extend([LocalGet(YKEY), Call(check), LocalSet(YEAR)]);
    require(Local(WKEY), l, c)?;
    c.extend([
        LocalSet(RAW),
        LocalGet(MODE),
        I32Const(2),
        I32Eq,
        If(EMPTY),
        I32Const(1),
        LocalSet(WEEK),
        Else,
        LocalGet(WKEY),
    ]);
    if l.classes.target_release() >= 21 {
        c.extend([
            LocalGet(YEAR),
            I32Const(7),
            I32Const(2),
            Call(static_call(
                class,
                local_date::Class::Date.builtin(),
                "of",
                "(III)Ljava/time/LocalDate;",
                l,
            )?),
            Call(virtual_call(tf, "rangeRefinedBy", REFINE, l)?),
        ]);
    } else {
        c.push(Call(virtual_call(tf, "range", RANGE_DESC, l)?));
    }
    c.extend([
        LocalGet(RAW),
        LocalGet(WKEY),
        Call(check),
        LocalSet(WEEK),
        End,
    ]);
    week_date(class, l, c)?;
    c.extend([
        LocalGet(MODE),
        I32Const(2),
        I32Eq,
        If(EMPTY),
        LocalGet(RESULT),
        LocalGet(RAW),
        I64Const(1),
        Call(static_call(class, math, "subtractExact", "(JJ)J", l)?),
    ]);
    add(Unit::Weeks, l, c)?;
    c.extend([
        End,
        LocalGet(MODE),
        I32Eqz,
        If(EMPTY),
        LocalGet(RESULT),
        LocalGet(YKEY),
        Call(get),
        LocalGet(YEAR),
        I32Ne,
    ]);
    strict(
        "Strict mode rejected resolved date as it is in a different week-based-year",
        l,
        c,
    );
    c.push(End);
    remove(Local(YKEY), l, c)?;
    remove(Local(WKEY), l, c)?;
    c.push(Else);
    // Week of month/year is relative to day one, which can be in week zero.
    push(year, l, c);
    require(year, l, c)?;
    c.extend([Call(standard_check), LocalSet(YEAR)]);
    test_kind(class, Field::Month, c);
    c.push(If(EMPTY));
    require(month, l, c)?;
    c.extend([
        LocalSet(RAW),
        LocalGet(MODE),
        I32Const(2),
        I32Eq,
        If(BlockType::Result(ValType::I32)),
        I32Const(1),
        Else,
    ]);
    push(month, l, c);
    c.extend([
        LocalGet(RAW),
        Call(standard_check),
        End,
        LocalSet(MONTH),
        Else,
    ]);
    test_kind(class, Field::Year, c);
    c.extend([
        I32Eqz,
        If(EMPTY),
        RefNull(NULL_REF),
        Return,
        End,
        I32Const(1),
        LocalSet(MONTH),
        End,
        LocalGet(CHRONO),
        LocalGet(YEAR),
        LocalGet(MONTH),
        I32Const(1),
        Call(virtual_call(CAL, "date", YMD, l)?),
        LocalSet(RESULT),
        LocalGet(MODE),
        I32Const(2),
        I32Eq,
        If(EMPTY),
    ]);
    test_kind(class, Field::Month, c);
    c.extend([
        If(EMPTY),
        LocalGet(RESULT),
        LocalGet(RAW),
        I64Const(1),
        Call(static_call(class, math, "subtractExact", "(JJ)J", l)?),
    ]);
    add(Unit::Months, l, c)?;
    c.extend([End, Else]);
    field(class, RANGE, 0, c);
    c.extend([
        LocalGet(WEEK),
        I64ExtendI32S,
        LocalGet(0),
        Call(check),
        Drop,
        End,
        LocalGet(RESULT),
        LocalGet(WEEK),
        I64ExtendI32S,
        LocalGet(0),
        LocalGet(RESULT),
        Call(virtual_call(tf, "getFrom", GET, l)?),
        I64Sub,
        I64Const(7),
        I64Mul,
        LocalGet(DOW),
        LocalGet(RESULT),
    ]);
    sibling(class, "dayOfWeek", l, c)?;
    c.extend([Call(get), I32Sub, I64ExtendI32S, I64Add]);
    add(Unit::Days, l, c)?;
    test_kind(class, Field::Month, c);
    c.push(If(EMPTY));
    for (key, slot, reason) in [
        (
            month,
            MONTH,
            "Strict mode rejected resolved date as it is in a different month",
        ),
        (
            year,
            YEAR,
            "Strict mode rejected resolved date as it is in a different year",
        ),
    ] {
        c.extend([LocalGet(MODE), I32Eqz, If(EMPTY), LocalGet(RESULT)]);
        push(key, l, c);
        c.extend([
            Call(virtual_call(ACCESSOR, "getLong", ACCESSOR_LONG, l)?),
            LocalGet(slot),
            I64ExtendI32S,
            I64Ne,
        ]);
        strict(reason, l, c);
        c.push(End);
        if slot == MONTH {
            remove(month, l, c)?;
            c.push(Else);
        }
    }
    c.push(End);
    remove(Local(0), l, c)?;
    remove(year, l, c)?;
    c.push(End);
    remove(dow, l, c)?;
    c.push(LocalGet(RESULT));
    use ValType::I32;
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        I32,
        I32,
        I32,
        I32,
        PAYLOAD,
        PAYLOAD,
        I32,
        ValType::I64,
        PAYLOAD,
    ])
}
