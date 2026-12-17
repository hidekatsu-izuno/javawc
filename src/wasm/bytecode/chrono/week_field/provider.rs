//! Read an application's calendar through TemporalAccessor. All Java calls
//! run in the guest, including range lookups and moves to adjacent years.
use super::*;

const DOW: u32 = 4;
const YEAR: u32 = 5;
const DAY: u32 = 6;
const LOW: u32 = 7;
const HIGH: u32 = 8;
const KEY: u32 = 9;
const ACTION: u32 = 10;
const FIRST: u32 = 11;
const LAST: u32 = 12;
const OP: u32 = 13;

pub(super) fn locals(first: ValType) -> Vec<ValType> {
    use ValType::{I32, I64};
    vec![
        first, I64, I32, I32, I32, I32, I32, PAYLOAD, I32, I64, I64, I32,
    ]
}

pub(super) fn skip_builtin_dates<R: Read + Seek>(linker: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    use local_date::Class::*;
    for kind in [
        Date.builtin(),
        Builtin::LocalDateTime,
        zoned_date_time::Class::Zoned.builtin(),
        JapaneseDate.builtin(),
        HijrahDate.builtin(),
        MinguoDate.builtin(),
        ThaiBuddhistDate.builtin(),
    ] {
        c.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(linker.classes.load_builtin(kind))),
            W::BrIf(0),
        ]);
    }
}

pub(super) fn read<R: Read + Seek>(
    class: u32,
    limits: bool,
    linker: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use local_date::Class::*;
    let parsed = linker
        .classes
        .load_builtin(zoned_date_time::Class::Parsed.builtin());
    c.push(W::Block(BlockType::Empty));
    // Preserve the epoch-day path for built-in dates and parsed ISO fields.
    skip_builtin_dates(linker, c);
    c.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(parsed)),
        W::If(BlockType::Empty),
    ]);
    field(parsed, zoned_date_time::PROVIDER_DATE, 1, c);
    c.extend([W::RefIsNull, W::BrIf(1), W::Else]);
    for (i, ty) in [
        Chrono.builtin(),
        Builtin::ChronoLocalDateTime,
        zoned_date_time::Class::Chrono.builtin(),
    ]
    .into_iter()
    .enumerate()
    {
        c.push(W::LocalGet(1));
        let ty = linker.classes.load_builtin(ty);
        linker.type_test(ty, c);
        if i > 0 {
            c.push(W::I32Or);
        }
    }
    c.extend([W::I32Eqz, W::BrIf(1), W::End, W::Loop(BlockType::Empty)]);
    let get = virtual_call(ACCESSOR, "get", ACCESSOR_GET, linker)?;
    c.push(W::LocalGet(1));
    chrono_field(ChronoField::DayOfWeek, linker, c);
    c.extend([W::Call(get), W::LocalSet(DOW)]);
    test_kind(class, Field::WeekBasedYear, c);
    c.extend([W::If(BlockType::Empty), W::LocalGet(1)]);
    chrono_field(ChronoField::Year, linker, c);
    c.extend([W::Call(get), W::LocalSet(YEAR), W::End]);
    test_kind(class, Field::Month, c);
    c.push(W::If(BlockType::Result(PAYLOAD)));
    chrono_field(ChronoField::DayOfMonth, linker, c);
    c.push(W::Else);
    chrono_field(ChronoField::DayOfYear, linker, c);
    c.extend([
        W::End,
        W::LocalSet(KEY),
        W::LocalGet(1),
        W::LocalGet(KEY),
        W::Call(get),
        W::LocalSet(DAY),
        W::I32Const(if limits { abi::LIMITS } else { abi::VALUE }),
        W::LocalSet(OP),
        W::Loop(BlockType::Empty),
        W::LocalGet(OP),
    ]);
    field(class, KIND, 0, c);
    first_day(class, 0, linker, c);
    let owner = linker.classes.load_builtin(WeekFields);
    field(class, DEFINITION, 0, c);
    c.extend([
        cast(owner),
        W::StructGet {
            struct_type_index: owner,
            field_index: super::super::week_fields::MINIMUM,
        },
        W::LocalGet(DOW),
        W::LocalGet(YEAR),
        W::LocalGet(DAY),
        W::LocalGet(LOW),
        W::LocalGet(HIGH),
        W::Call(linker.import(Import::WeekProviderOp)),
        W::LocalSet(ACTION),
        W::LocalSet(LAST),
        W::LocalSet(FIRST),
        W::LocalGet(ACTION),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FIRST),
    ]);
    if limits {
        c.extend([
            W::LocalGet(FIRST),
            W::LocalGet(LAST),
            W::LocalGet(LAST),
            W::StructNew(linker.builtin_instance(Builtin::ValueRange)),
        ]);
    }
    c.extend([
        W::Return,
        W::End,
        W::LocalGet(ACTION),
        W::I32Const(abi::NEED_RANGE),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(KEY),
        W::Call(virtual_call(
            ACCESSOR,
            "range",
            "(Ljava/time/temporal/TemporalField;)Ljava/time/temporal/ValueRange;",
            linker,
        )?),
        W::LocalSet(KEY),
    ]);
    let range = linker.classes.load_builtin(Builtin::ValueRange);
    for (index, slot) in [(0, LOW), (3, HIGH)] {
        field(range, index, KEY, c);
        c.extend([W::I32WrapI64, W::LocalSet(slot)]);
    }
    c.extend([
        W::LocalGet(OP),
        W::I32Const(abi::HAS_RANGE),
        W::I32Or,
        W::LocalSet(OP),
        W::Br(1),
        W::End,
        W::End,
    ]);
    let cal = zoned_date_time::Class::Chronology.builtin();
    c.extend([
        W::LocalGet(1),
        W::Call(static_call(
            class,
            cal,
            "from",
            "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/Chronology;",
            linker,
        )?),
        W::LocalGet(1),
        W::Call(virtual_call(
            cal,
            "date",
            "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/ChronoLocalDate;",
            linker,
        )?),
        W::LocalSet(1),
        W::LocalGet(ACTION),
        W::I32Const(abi::PREVIOUS),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    for method in ["minus", "plus"] {
        if method == "plus" {
            c.push(W::Else);
        }
        c.extend([W::LocalGet(1), W::LocalGet(FIRST)]);
        chrono_unit(Unit::Days, linker, c);
        c.push(W::Call(virtual_call(
            Chrono.builtin(),
            method,
            "(JLjava/time/temporal/TemporalUnit;)Ljava/time/chrono/ChronoLocalDate;",
            linker,
        )?));
    }
    c.extend([W::End, W::LocalSet(1), W::Br(0), W::End, W::End]);
    Ok(())
}
