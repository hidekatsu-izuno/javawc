//! Calendar-specific period arithmetic for Chronology.period.
use super::*;
const API: Builtin = zoned_date_time::Class::Chronology.builtin();

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Combine(bool),
    Scale,
    Normalize,
    Apply(bool),
}

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match op {
        Op::Apply(subtract) => return apply(subtract, class, linker, code),
        Op::Normalize => return normalize(class, linker, code),
        Op::Combine(subtract) => {
            amount::nonnull(1, "amount", linker, code);
            code.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(class)),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::Call(word(
                    "Unable to obtain ChronoPeriod from TemporalAmount: ",
                    linker,
                )),
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::Object,
                    "getClass",
                    "()Ljava/lang/Class;",
                    linker,
                )?),
                W::Call(virtual_call(
                    Builtin::Class,
                    "toString",
                    "()Ljava/lang/String;",
                    linker,
                )?),
                W::Call(linker.concatenate_strings(2)),
                W::LocalSet(1),
            ]);
            exceptions::throw_new_with_message(
                linker.exception(Builtin::DateTimeException),
                W::LocalGet(1),
                code,
            );
            code.push(W::End);
            field(class, CALENDAR, 1, code);
            code.push(W::LocalSet(2));
            validate(class, Builtin::ClassCastException, linker, code)?;
            let call = static_call(
                class,
                MATH,
                if subtract {
                    "subtractExact"
                } else {
                    "addExact"
                },
                "(II)I",
                linker,
            )?;
            for slot in [YEARS, MONTHS, DAYS] {
                field(class, slot, 0, code);
                field(class, slot, 1, code);
                code.push(W::Call(call));
            }
        }
        Op::Scale => {
            components_or(class, code);
            code.extend([
                W::I32Eqz,
                W::LocalGet(1),
                W::I32Const(1),
                W::I32Eq,
                W::I32Or,
            ]);
            return_this_if(code);
            let mul = static_call(class, MATH, "multiplyExact", "(II)I", linker)?;
            for slot in [YEARS, MONTHS, DAYS] {
                field(class, slot, 0, code);
                code.extend([W::LocalGet(1), W::Call(mul)]);
            }
        }
    }
    field(class, CALENDAR, 0, code);
    code.push(W::StructNew(class));
    Ok(if matches!(op, Op::Scale) {
        vec![]
    } else {
        vec![PAYLOAD]
    })
}

// Local 2 contains the calendar supplied by the other operand.
fn validate<R: Read + Seek>(
    class: u32,
    error: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let id = virtual_call(API, "getId", "()Ljava/lang/String;", linker)?;
    field(class, CALENDAR, 0, code);
    code.extend([
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Object,
            "equals",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word("Chronology mismatch, expected: ", linker)),
    ]);
    field(class, CALENDAR, 0, code);
    code.extend([
        W::Call(id),
        W::Call(word(", actual: ", linker)),
        W::LocalGet(2),
        W::Call(id),
        W::Call(linker.concatenate_strings(4)),
        W::LocalSet(2),
    ]);
    exceptions::throw_new_with_message(linker.exception(error), W::LocalGet(2), code);
    code.push(W::End);
    Ok(())
}

// A variable month range cannot be used to convert years into months.
fn month_range<R: Read + Seek>(
    class: u32,
    temp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let month = linker.object_constant(Builtin::ChronoField, "MONTH_OF_YEAR");
    field(class, CALENDAR, 0, code);
    code.extend([
        W::Call(linker.initialize(month.owner)),
        W::GlobalGet(month.index),
        W::Call(virtual_call(
            API,
            "range",
            "(Ljava/time/temporal/ChronoField;)Ljava/time/temporal/ValueRange;",
            linker,
        )?),
        W::LocalTee(temp),
        W::Call(virtual_call(Builtin::ValueRange, "isFixed", "()Z", linker)?),
        W::LocalGet(temp),
        W::Call(virtual_call(
            Builtin::ValueRange,
            "isIntValue",
            "()Z",
            linker,
        )?),
        W::I32And,
        W::If(BlockType::Result(ValType::I64)),
        W::LocalGet(temp),
        W::Call(virtual_call(
            Builtin::ValueRange,
            "getMaximum",
            "()J",
            linker,
        )?),
        W::LocalGet(temp),
        W::Call(virtual_call(
            Builtin::ValueRange,
            "getMinimum",
            "()J",
            linker,
        )?),
        W::I64Sub,
        W::I64Const(1),
        W::I64Add,
        W::Else,
        W::I64Const(-1),
        W::End,
    ]);
    Ok(())
}

fn months(class: u32, range: u32, code: &mut Vec<W<'static>>) {
    field(class, YEARS, 0, code);
    code.extend([W::I64ExtendI32S, W::LocalGet(range), W::I64Mul]);
    field(class, MONTHS, 0, code);
    code.extend([W::I64ExtendI32S, W::I64Add]);
}

fn normalize<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    month_range(class, 1, linker, code)?;
    code.extend([W::LocalTee(2), W::I64Const(0), W::I64LeS]);
    return_this_if(code);
    months(class, 2, code);
    code.extend([
        W::LocalTee(3),
        W::LocalGet(2),
        W::I64DivS,
        W::Call(static_call(class, MATH, "toIntExact", "(J)I", linker)?),
        W::LocalSet(4),
        W::LocalGet(3),
        W::LocalGet(2),
        W::I64RemS,
        W::I32WrapI64,
        W::LocalSet(5),
    ]);
    field(class, YEARS, 0, code);
    code.extend([W::LocalGet(4), W::I32Eq]);
    field(class, MONTHS, 0, code);
    code.extend([W::LocalGet(5), W::I32Eq, W::I32And]);
    return_this_if(code);
    code.extend([W::LocalGet(4), W::LocalGet(5)]);
    field(class, DAYS, 0, code);
    field(class, CALENDAR, 0, code);
    code.push(W::StructNew(class));
    Ok(vec![
        PAYLOAD,
        ValType::I64,
        ValType::I64,
        ValType::I32,
        ValType::I32,
    ])
}

fn apply<R: Read + Seek>(
    subtract: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    amount::nonnull(1, "temporal", linker, code);
    let query = static_call(
        class,
        zoned_date_time::Class::Queries.builtin(),
        "chronology",
        "()Ljava/time/temporal/TemporalQuery;",
        linker,
    )?;
    code.extend([
        W::LocalGet(1),
        W::Call(query),
        W::Call(virtual_call(
            Builtin::Temporal(temporal::Class::Accessor),
            "query",
            "(Ljava/time/temporal/TemporalQuery;)Ljava/lang/Object;",
            linker,
        )?),
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    validate(class, Builtin::DateTimeException, linker, code)?;
    code.push(W::End);
    let adjust = virtual_call(
        TEMPORAL,
        if subtract { "minus" } else { "plus" },
        "(JLjava/time/temporal/TemporalUnit;)Ljava/time/temporal/Temporal;",
        linker,
    )?;
    let part = |slot: u32, combined: bool, linker: &mut Linker<R>, code: &mut Vec<W<'static>>| {
        let key = linker.object_constant(Builtin::ChronoUnit, UNIT_NAMES[slot as usize]);
        if !combined {
            field(class, slot, 0, code);
            code.push(W::If(BlockType::Empty));
        }
        code.push(W::LocalGet(1));
        if combined {
            months(class, 3, code);
        } else {
            field(class, slot, 0, code);
            code.push(W::I64ExtendI32S);
        }
        code.extend([
            W::Call(linker.initialize(key.owner)),
            W::GlobalGet(key.index),
            W::Call(adjust),
            W::LocalSet(1),
        ]);
        if !combined {
            code.push(W::End);
        }
    };
    // Compute the range only when a month component is present.
    field(class, MONTHS, 0, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    part(YEARS, false, linker, code);
    code.push(W::Else);
    month_range(class, 2, linker, code)?;
    code.extend([
        W::LocalTee(3),
        W::I64Const(0),
        W::I64GtS,
        W::If(BlockType::Empty),
    ]);
    part(MONTHS, true, linker, code);
    code.push(W::Else);
    part(YEARS, false, linker, code);
    part(MONTHS, false, linker, code);
    code.extend([W::End, W::End]);
    part(DAYS, false, linker, code);
    code.push(W::LocalGet(1));
    Ok(vec![PAYLOAD, ValType::I64])
}
