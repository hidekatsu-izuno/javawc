//! Resolve day-of-quarter and ISO week triples supplied by a parser.
use super::*;
use crate::wasm::bytecode::link::NULL_REF;
const MAP: Builtin = Builtin::Collections(collections::Class::Map);
const LONG: Builtin = Builtin::Wrapper(Primitive::Long);
const DATE: Builtin = Builtin::LocalDate(local_date::Class::Date);
const MATH: Builtin = Builtin::Language(language::Class::Math);
const OBJECT: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const ADD: &str = "(J)Ljava/time/LocalDate;";
const YEAR_KEY: u32 = 4;
const OTHER_KEY: u32 = 5;
const YEAR: u32 = 6;
const OTHER: u32 = 7;
const VALUE: u32 = 8;
const ORIGIN: u32 = 9;
const TMP: u32 = 10;

fn lookup<R: Read + Seek>(key: u32, slot: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        LocalGet(1),
        LocalGet(key),
        Call(virtual_call(MAP, "get", OBJECT, l)?),
        LocalTee(TMP),
        RefIsNull,
        If(EMPTY),
    ]);
    if key == 0 {
        c.extend(exceptions::throw_new(
            l.exception(Builtin::NullPointerException),
        ));
    } else {
        c.extend([RefNull(NULL_REF), Return]);
    }
    c.extend([End, LocalGet(TMP)]);
    let ty = l.classes.load_builtin(LONG);
    l.checked_cast(ty, TMP, c);
    c.extend([
        Call(virtual_call(LONG, "longValue", "()J", l)?),
        LocalSet(slot),
    ]);
    Ok(())
}

fn validate<R: Read + Seek>(key: u32, slot: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        LocalGet(key),
        Call(virtual_call(FIELD, "range", RANGE, l)?),
        LocalGet(slot),
        LocalGet(key),
        Call(virtual_call(
            Builtin::ValueRange,
            "checkValidIntValue",
            RANGE_CHECK_INT,
            l,
        )?),
        Drop,
    ]);
    Ok(())
}
fn style<R: Read + Seek>(name: &str, l: &mut Linker<R>, c: &mut Code) {
    let slot = l.object_constant(Zoned::ResolverStyle.builtin(), name);
    c.extend([
        Call(l.initialize(slot.owner)),
        LocalGet(3),
        GlobalGet(slot.index),
        RefEq,
    ]);
}
fn resolve<R: Read + Seek>(class: u32, week: bool, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    nonnull(1, l, c);
    let sibling = l.object_constant(
        IsoField,
        CONSTANTS[if week { Year } else { Quarter } as usize],
    );
    if week {
        c.push(GlobalGet(sibling.index));
        chrono_field(Field::DayOfWeek, l, c);
    } else {
        chrono_field(Field::Year, l, c);
        c.push(GlobalGet(sibling.index));
    }
    c.extend([LocalSet(OTHER_KEY), LocalSet(YEAR_KEY)]);
    lookup(YEAR_KEY, YEAR, l, c)?;
    lookup(OTHER_KEY, OTHER, l, c)?;
    validate(YEAR_KEY, YEAR, l, c)?;
    lookup(0, VALUE, l, c)?;
    is_iso(class, 2, l, c)?;
    c.extend([I32Eqz, If(EMPTY)]);
    let cal = Zoned::Chronology.builtin();
    word(
        if l.classes.target_release() >= 21 {
            "Resolve requires ISO based chronology: "
        } else {
            "Resolve requires IsoChronology: "
        },
        l,
        c,
    );
    c.extend([
        LocalGet(2),
        Call(static_call(
            class,
            cal,
            "from",
            "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/Chronology;",
            l,
        )?),
        Call(virtual_call(
            Builtin::Object,
            "toString",
            "()Ljava/lang/String;",
            l,
        )?),
        Call(l.concatenate_strings(2)),
        LocalSet(TMP),
    ]);
    exceptions::throw_new_with_message(l.exception(Builtin::DateTimeException), LocalGet(TMP), c);
    // January 4 is always in week one. A quarter starts on the first
    // day of January plus a multiple of three months.
    c.extend([
        End,
        LocalGet(YEAR),
        I32WrapI64,
        I32Const(1),
        I32Const(if week { 4 } else { 1 }),
        Call(static_call(
            class,
            DATE,
            "of",
            "(III)Ljava/time/LocalDate;",
            l,
        )?),
        LocalSet(ORIGIN),
    ]);
    style("LENIENT", l, c);
    c.extend([I32Eqz, If(EMPTY)]);
    validate(OTHER_KEY, OTHER, l, c)?;
    c.push(End);
    let sub = static_call(class, MATH, "subtractExact", "(JJ)J", l)?;
    let mul = static_call(class, MATH, "multiplyExact", "(JJ)J", l)?;
    if !week {
        c.extend([
            LocalGet(ORIGIN),
            LocalGet(OTHER),
            I64Const(1),
            Call(sub),
            I64Const(3),
            Call(mul),
            Call(virtual_call(DATE, "plusMonths", ADD, l)?),
            LocalSet(ORIGIN),
        ]);
    }
    style("LENIENT", l, c);
    c.extend([I32Eqz, If(EMPTY)]);
    style("STRICT", l, c);
    c.extend([
        If(BlockType::Result(PAYLOAD)),
        LocalGet(0),
        LocalGet(ORIGIN),
        Call(virtual_call(FIELD, "rangeRefinedBy", REFINE, l)?),
        Else,
    ]);
    field(class, LIMITS, 0, c);
    c.extend([
        End,
        LocalGet(VALUE),
        LocalGet(0),
        Call(virtual_call(
            Builtin::ValueRange,
            "checkValidValue",
            RANGE_CHECK,
            l,
        )?),
        Drop,
        End,
    ]);
    if week {
        // Normalize a lenient day of week relative to the first Monday.
        let plus = virtual_call(DATE, "plusWeeks", ADD, l)?;
        c.extend([
            LocalGet(ORIGIN),
            LocalGet(OTHER),
            I64Const(1),
            I64LtS,
            If(BlockType::Result(ValType::I64)),
            LocalGet(OTHER),
            I64Const(7),
            Call(sub),
            Else,
            LocalGet(OTHER),
            I64Const(1),
            I64Sub,
            End,
            I64Const(7),
            I64DivS,
            Call(plus),
            LocalGet(VALUE),
            I64Const(1),
            Call(sub),
            Call(plus),
        ]);
        chrono_field(Field::DayOfWeek, l, c);
        c.extend([
            LocalGet(OTHER),
            I64Const(1),
            I64Sub,
            I64Const(7),
            I64RemS,
            I64Const(7),
            I64Add,
            I64Const(7),
            I64RemS,
            I64Const(1),
            I64Add,
            Call(virtual_call(TEMPORAL, "with", WITH, l)?),
            LocalSet(ORIGIN),
        ]);
    } else {
        c.extend([LocalGet(VALUE), I64Const(1), Call(sub), LocalSet(VALUE)]);
    }
    let remove = virtual_call(MAP, "remove", OBJECT, l)?;
    for key in [0, YEAR_KEY, OTHER_KEY] {
        c.extend([LocalGet(1), LocalGet(key), Call(remove), Drop]);
    }
    c.push(LocalGet(ORIGIN));
    if !week {
        c.extend([
            LocalGet(VALUE),
            Call(virtual_call(DATE, "plusDays", ADD, l)?),
        ]);
    }
    c.push(Return);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    for kind in [Day, Week] {
        when(kind, class, c);
        resolve(class, kind == Week, l, c)?;
        c.push(End);
    }
    c.push(RefNull(NULL_REF));
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I64,
        ValType::I64,
        ValType::I64,
        PAYLOAD,
        PAYLOAD,
    ])
}
