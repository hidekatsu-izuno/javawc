//! Setter-specific invalidation preserves the last displayed gauge and does
//! not discard difference samples when changing just a threshold or period.
use super::*;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Reset {
    Series,
    Compare,
    Limits,
    Threshold,
    Modulus,
    Offset,
    Attribute,
    Objects,
}

pub(in super::super) fn unchanged<R: Read + Seek>(
    class: u32,
    slot: u32,
    arg: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, slot, 0, c);
    c.extend([
        W::LocalGet(arg),
        W::Call(virtual_call(
            Builtin::Object,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
    ]);
    Ok(())
}
pub(in super::super) fn reset<R: Read + Seek>(
    class: u32,
    why: Reset,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let i = if why == Reset::Limits { 3 } else { 2 };
    let row = i + 1;
    if why == Reset::Objects {
        // Rebuild only on membership changes. Existing rows retain their flags.
        c.extend([W::LocalGet(0), cast(class)]);
        field(class, OBJECTS, 0, c);
        c.extend([
            W::Call(virtual_call(LIST, "size", "()I", l)?),
            store(class, COUNT),
            W::LocalGet(0),
            cast(class),
            W::I32Const(0),
            store(class, NOTIFIED),
            W::LocalGet(0),
            cast(class),
        ]);
        field(class, COUNT, 0, c);
        c.extend([
            W::ArrayNewDefault(l.classes.load("[I")?),
            store(class, FLAGS),
        ]);
    }
    let reading = l.classes.load_builtin(builtin(Reading));
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(i),
    ]);
    field(class, OBJECTS, 0, c);
    c.extend([
        W::Call(virtual_call(LIST, "size", "()I", l)?),
        W::I32GeU,
        W::BrIf(1),
    ]);
    field(class, READINGS, 0, c);
    field(class, OBJECTS, 0, c);
    c.extend([
        W::LocalGet(i),
        W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
        W::Call(virtual_call(MAP, "get", GET, l)?),
        W::LocalSet(row),
    ]);
    let clear = |slot, val, c: &mut Vec<_>| {
        c.extend([W::LocalGet(row), cast(reading), val, store(reading, slot)])
    };
    if why == Reset::Series {
        clear(PRIOR, NULL, c);
    }
    if matches!(
        why,
        Reset::Series | Reset::Compare | Reset::Limits | Reset::Threshold
    ) {
        clear(STATUS, W::I32Const(0), c);
    }
    if matches!(why, Reset::Series | Reset::Threshold | Reset::Modulus) {
        clear(EXCEEDED, NULL, c);
    }
    if why == Reset::Threshold
        || (why == Reset::Series && class == l.classes.load_builtin(builtin(CounterMonitor)))
    {
        c.extend([W::LocalGet(row), cast(reading)]);
        field(class, FIRST, 0, c);
        c.push(store(reading, LIMIT));
    }
    let mask = match why {
        Reset::Attribute => alarm::ATTRIBUTE_ERROR | alarm::TYPE_ERROR,
        Reset::Threshold | Reset::Limits | Reset::Modulus | Reset::Offset => alarm::THRESHOLD_ERROR,
        _ => 0,
    };
    if mask != 0 {
        c.extend([W::LocalGet(row), cast(reading)]);
        field(reading, ERRORS, row, c);
        c.extend([W::I32Const(!mask), W::I32And, store(reading, ERRORS)]);
    }
    if why == Reset::Objects {
        clear(POSITION, W::LocalGet(i), c);
    }
    if mask != 0 || why == Reset::Objects {
        mirror_flags(class, 0, row, i, l, c)?;
    }
    c.extend([
        W::LocalGet(i),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(i),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![INT, PAYLOAD])
}

pub(in super::super) fn threshold<R: Read + Seek>(
    class: u32,
    named: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if !named {
        c.extend([
            W::LocalGet(0),
            W::LocalGet(0),
            W::Call(virtual_call(BASE, "getObservedObject", OBJECT, l)?),
            W::Call(virtual_call(
                builtin(CounterMonitor),
                "getThreshold",
                NUMBER_FOR,
                l,
            )?),
        ]);
        return Ok(vec![]);
    }
    let row = l.classes.load_builtin(builtin(Reading));
    let long = virtual_call(Builtin::Number, "longValue", "()J", l)?;
    field(class, READINGS, 0, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(MAP, "get", GET, l)?),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        NULL,
        W::Return,
        W::End,
    ]);
    for slot in [SECOND, THIRD] {
        field(class, slot, 0, c);
        c.extend([W::Call(long), W::I64Const(0), W::I64GtS]);
    }
    c.push(W::I32And);
    field(row, LIMIT, 2, c);
    c.push(W::Call(long));
    field(class, THIRD, 0, c);
    c.extend([
        W::Call(long),
        W::I64GtS,
        W::I32And,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(class, FIRST, 0, c);
    c.push(W::Else);
    field(row, LIMIT, 2, c);
    c.push(W::End);
    Ok(vec![PAYLOAD])
}
