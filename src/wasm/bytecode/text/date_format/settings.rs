use super::*;

pub(super) fn symbols<R: Read + Seek>(
    c: u32,
    source: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) {
    b.extend([
        W::LocalGet(0),
        cast(c),
        W::LocalGet(source),
        W::Call(l.object_clone()),
        write(c, SYMBOLS),
        W::LocalGet(0),
        cast(c),
    ]);
    read(c, 0, PROGRAM, b);
    b.push(W::RefAsNonNull);
    b.extend([
        W::LocalGet(source),
        cast(l.builtin_instance(DateSymbols.builtin())),
        W::Call(l.import(Import::DateSymbolsApply)),
        write(c, PROGRAM),
    ]);
}

pub(super) fn translate<R: Read + Seek>(
    c: u32,
    set: bool,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let a = l.classes.load("[C")?;
    let s = l.runtime_string();
    let tmp = if set { 2 } else { 1 };
    if set {
        nonnull(1, l, b);
        b.push(W::LocalGet(1));
    } else {
        read(c, 0, PATTERN, b);
    }
    b.push(W::LocalSet(tmp));
    b.extend(standard::text(tmp, s, a));
    read(c, 0, SYMBOLS, b);
    b.extend([
        W::Call(virtual_call(
            DateSymbols.builtin(),
            "getLocalPatternChars",
            STRING,
            l,
        )?),
        W::LocalSet(tmp),
    ]);
    b.extend(standard::text(tmp, s, a));
    b.extend([
        W::I32Const(i32::from(set)),
        W::Call(l.import(Import::DateTranslate)),
        W::LocalSet(tmp + 1),
        W::StructNew(s),
        W::LocalSet(tmp),
        W::LocalGet(tmp + 1),
        W::If(BlockType::Empty),
    ]);
    throw_message(Builtin::IllegalArgumentException, W::LocalGet(tmp), l, b);
    b.push(W::End);
    if set {
        b.extend([
            W::LocalGet(0),
            W::LocalGet(tmp),
            W::Call(virtual_call(
                SimpleDateFormat.builtin(),
                "applyPattern",
                STRING_ARG,
                l,
            )?),
        ]);
    } else {
        b.push(W::LocalGet(tmp));
    }
    Ok(vec![PAYLOAD, ValType::I32])
}

pub(super) fn describe<R: Read + Seek>(
    c: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let locale = Builtin::Collections(crate::wasm::bytecode::collections::Class::Locale);
    b.push(W::Call(concat::word("SimpleDateFormat [locale: ", l)));
    read(c, 0, LOCATION, b);
    b.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("null", l)),
        W::Else,
        W::Call(concat::word("\"", l)),
    ]);
    read(c, 0, LOCATION, b);
    b.extend([
        W::Call(virtual_call(locale, "getDisplayName", STRING, l)?),
        W::Call(concat::word("\"", l)),
        W::Call(l.concatenate_strings(3)),
        W::End,
        W::Call(concat::word(", pattern: \"", l)),
    ]);
    read(c, 0, PATTERN, b);
    b.extend([
        W::Call(concat::word("\"]\n", l)),
        W::Call(l.concatenate_strings(5)),
    ]);
    Ok(vec![])
}

pub(super) fn equals<R: Read + Seek>(
    c: u32,
    simple: bool,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    collator::exact_class(l, b)?;
    b.push(W::I32Const(1));
    for (slot, owner, name, desc) in [
        (CALENDAR, CALENDAR_TYPE, "getFirstDayOfWeek", "()I"),
        (CALENDAR, CALENDAR_TYPE, "getMinimalDaysInFirstWeek", "()I"),
        (CALENDAR, CALENDAR_TYPE, "isLenient", "()Z"),
        (CALENDAR, CALENDAR_TYPE, "getTimeZone", ZONE_GET),
        (NUMBER, NumberFormat.builtin(), "isGroupingUsed", "()Z"),
        (NUMBER, NumberFormat.builtin(), "isParseIntegerOnly", "()Z"),
        (
            NUMBER,
            NumberFormat.builtin(),
            "getMinimumIntegerDigits",
            "()I",
        ),
        (
            NUMBER,
            NumberFormat.builtin(),
            "getMaximumIntegerDigits",
            "()I",
        ),
        (
            NUMBER,
            NumberFormat.builtin(),
            "getMinimumFractionDigits",
            "()I",
        ),
        (
            NUMBER,
            NumberFormat.builtin(),
            "getMaximumFractionDigits",
            "()I",
        ),
    ] {
        let call = virtual_call(owner, name, desc, l)?;
        for index in 0..2 {
            read(c, index, slot, b);
            b.push(W::Call(call));
        }
        if desc == ZONE_GET {
            b.push(W::Call(virtual_call(
                Builtin::Object,
                "equals",
                "(Ljava/lang/Object;)Z",
                l,
            )?));
        } else {
            b.push(W::I32Eq);
        }
        b.push(W::I32And);
    }
    if simple {
        for (slot, owner) in [(PATTERN, Builtin::String), (SYMBOLS, DateSymbols.builtin())] {
            for index in 0..2 {
                read(c, index, slot, b);
            }
            b.extend([
                W::Call(virtual_call(owner, "equals", "(Ljava/lang/Object;)Z", l)?),
                W::I32And,
            ]);
        }
    }
    Ok(vec![])
}
