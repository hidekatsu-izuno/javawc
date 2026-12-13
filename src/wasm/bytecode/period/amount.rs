//! Period conversion, ChronoPeriod defaults, and calendar arithmetic.
use super::*;

pub(super) fn nonnull<R: Read + Seek>(
    index: u32,
    label: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(index), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(word(label, linker)),
        code,
    );
    code.push(W::End);
}

fn invalid<R: Read + Seek>(
    label: &str,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Call(word(label, linker)));
    object_string(local, linker, code)?;
    code.extend([W::Call(linker.concatenate_strings(2)), W::LocalSet(local)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::DateTimeException),
        W::LocalGet(local),
        code,
    );
    Ok(())
}

pub(super) fn read<R: Read + Seek>(
    method: Method,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITERATOR: Builtin = Builtin::Collections(collections::Class::Iterator);
    let converting = matches!(method, Method::From);
    if converting {
        nonnull(0, "amount", linker, code);
        code.push(W::LocalGet(0));
        linker.type_test(class, code);
        return_this_if(code);
        let chrono = linker.classes.load_builtin(CHRONO);
        code.push(W::LocalGet(0));
        linker.type_test(chrono, code);
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(virtual_call(CHRONO, "getChronology", CHRONOLOGY, linker)?),
        ]);
        zoned_date_time::iso(linker, code);
        code.extend([W::RefEq, W::I32Eqz, W::If(BlockType::Empty)]);
        invalid("Period requires ISO chronology: ", 0, linker, code)?;
        code.extend([W::End, W::End]);
    }
    let source = if converting { AMOUNT } else { CHRONO };
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            source,
            "getUnits",
            "()Ljava/util/List;",
            linker,
        )?),
        W::Call(virtual_call(
            Builtin::Collections(collections::Class::List),
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?),
        W::LocalSet(1),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(ITERATOR, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        W::Call(virtual_call(
            ITERATOR,
            "next",
            "()Ljava/lang/Object;",
            linker,
        )?),
    ]);
    let unit = linker
        .classes
        .load_builtin(Builtin::Temporal(temporal::Class::Unit));
    linker.checked_cast(unit, 2, code);
    code.extend([
        W::LocalSet(2),
        W::LocalGet(0),
        W::LocalGet(2),
        W::Call(virtual_call(
            source,
            "get",
            "(Ljava/time/temporal/TemporalUnit;)J",
            linker,
        )?),
    ]);
    if let Method::ChronoSign(negative) = method {
        if negative {
            code.extend([W::I64Const(0), W::I64LtS, W::I32Eqz]);
        } else {
            code.push(W::I64Eqz);
        }
        code.extend([
            W::BrIf(0),
            W::I32Const(i32::from(negative)),
            W::Return,
            W::End,
            W::End,
            W::I32Const(i32::from(!negative)),
        ]);
        return Ok(vec![PAYLOAD; 2]);
    }
    code.push(W::LocalSet(3));
    let exact = static_call(class, MATH, "toIntExact", "(J)I", linker)?;
    for (slot, name) in UNIT_NAMES.into_iter().enumerate() {
        let key = linker.object_constant(Builtin::ChronoUnit, name);
        code.extend([
            W::Call(linker.initialize(key.owner)),
            W::LocalGet(2),
            W::GlobalGet(key.index),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(3),
            W::Call(exact),
            W::LocalSet(4 + slot as u32),
            W::Br(1),
            W::End,
        ]);
    }
    invalid(
        "Unit must be Years, Months or Days, but was ",
        2,
        linker,
        code,
    )?;
    code.extend([
        W::End,
        W::End,
        W::LocalGet(4),
        W::LocalGet(5),
        W::LocalGet(6),
    ]);
    create(class, linker, code)?;
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I64,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

pub(super) fn combine<R: Read + Seek>(
    class: u32,
    subtract: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let op = static_call(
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
    code.extend([
        W::LocalGet(1),
        W::Call(static_call(class, Builtin::Period, "from", FROM, linker)?),
        W::LocalSet(1),
    ]);
    for slot in [YEARS, MONTHS, DAYS] {
        field(class, slot, 0, code);
        field(class, slot, 1, code);
        code.push(W::Call(op));
    }
    create(class, linker, code)
}

pub(super) fn apply<R: Read + Seek>(
    class: u32,
    subtract: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, "temporal", linker, code);
    let query = static_call(
        class,
        zoned_date_time::Class::Queries.builtin(),
        "chronology",
        "()Ljava/time/temporal/TemporalQuery;",
        linker,
    )?;
    let accessor = Builtin::Temporal(temporal::Class::Accessor);
    code.extend([
        W::LocalGet(1),
        W::Call(query),
        W::Call(virtual_call(
            accessor,
            "query",
            "(Ljava/time/temporal/TemporalQuery;)Ljava/lang/Object;",
            linker,
        )?),
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
    ]);
    zoned_date_time::iso(linker, code);
    code.extend([
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(virtual_call(
            zoned_date_time::Class::Chronology.builtin(),
            "getId",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(2),
    ]);
    invalid(
        "Chronology mismatch, expected: ISO, actual: ",
        2,
        linker,
        code,
    )?;
    code.extend([W::End, W::End]);
    let call = virtual_call(
        TEMPORAL,
        if subtract { "minus" } else { "plus" },
        "(JLjava/time/temporal/TemporalUnit;)Ljava/time/temporal/Temporal;",
        linker,
    )?;
    // If months are present, adjust once to avoid rounding a leap day twice.
    field(class, MONTHS, 0, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    for (slot, name) in UNIT_NAMES.into_iter().enumerate() {
        match slot as u32 {
            MONTHS => {
                code.push(W::Else);
                total_months(class, code);
            }
            index => {
                if index == DAYS {
                    code.push(W::End);
                }
                field(class, index, 0, code);
                code.push(W::I64ExtendI32S);
            }
        }
        let key = linker.object_constant(Builtin::ChronoUnit, name);
        code.extend([
            W::LocalTee(3),
            W::I64Eqz,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::LocalGet(3),
            W::Call(linker.initialize(key.owner)),
            W::GlobalGet(key.index),
            W::Call(call),
            W::LocalSet(1),
            W::End,
        ]);
    }
    code.push(W::LocalGet(1));
    Ok(vec![PAYLOAD, ValType::I64])
}
