//! Keep an independent threshold per observed object. The notification carries
//! the crossed threshold even when listeners see an already advanced limit.
use super::*;

pub(super) fn restart(ty: u32, row: u32, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(ROW), cast(row)]);
    field(ty, FIRST, OWNER, c);
    c.push(store(row, LIMIT));
    set_row(row, STATUS, W::I32Const(0), c);
    set_row(row, EXCEEDED, NULL, c);
}

pub(super) fn wrap<R: Read + Seek>(
    ty: u32,
    row: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let long = virtual_call(Builtin::Number, "longValue", "()J", l)?;
    field(row, EXCEEDED, ROW, c);
    c.extend([
        W::LocalTee(TEMP),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(row, GAUGE, ROW, c);
    c.extend([
        W::Call(long),
        W::LocalGet(TEMP),
        W::Call(long),
        W::I64LtS,
        W::If(BlockType::Empty),
    ]);
    restart(ty, row, c);
    c.extend([W::End, W::End]);
    Ok(())
}

pub(super) fn advance<R: Read + Seek>(
    ty: u32,
    row: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let long = virtual_call(Builtin::Number, "longValue", "()J", l)?;
    c.extend([W::LocalGet(VALUE), W::Call(long), W::LocalTee(DELTA)]);
    field(row, LIMIT, ROW, c);
    c.extend([
        W::Call(long),
        W::LocalTee(NEXT),
        W::I64GeS,
        W::If(BlockType::Empty),
    ]);
    field(row, STATUS, ROW, c);
    c.push(W::I32Eqz);
    field(ty, FOURTH, OWNER, c);
    c.extend([
        W::I32And,
        W::If(BlockType::Empty),
        W::Call(word("jmx.monitor.counter.threshold", l)),
        W::LocalSet(EVENT),
    ]);
    field(row, LIMIT, ROW, c);
    c.extend([W::LocalSet(TRIGGER), W::End]);
    field(ty, SECOND, OWNER, c);
    c.extend([
        W::Call(long),
        W::LocalTee(STEP),
        W::I64Const(0),
        W::I64GtS,
        W::If(BlockType::Empty),
    ]);
    // Jump over all crossed steps in constant time, including very large gaps.
    // Unsigned remainder handles a distance that exceeds Long.MAX_VALUE.
    c.extend([
        W::LocalGet(DELTA),
        W::LocalGet(STEP),
        W::LocalGet(DELTA),
        W::LocalGet(NEXT),
        W::I64Sub,
        W::LocalGet(STEP),
        W::I64RemU,
        W::I64Sub,
        W::I64Add,
        W::LocalSet(NEXT),
        W::Block(BlockType::Empty),
    ]);
    for p in [
        Primitive::Int,
        Primitive::Long,
        Primitive::Byte,
        Primitive::Short,
    ] {
        let wrapper = l.classes.load_builtin(Builtin::Wrapper(p));
        c.push(W::LocalGet(VALUE));
        l.type_test(wrapper, c);
        c.extend([
            W::If(BlockType::Empty),
            W::LocalGet(ROW),
            cast(row),
            W::LocalGet(NEXT),
        ]);
        if p != Primitive::Long {
            c.push(W::I32WrapI64);
        }
        match p {
            Primitive::Byte => c.push(W::I32Extend8S),
            Primitive::Short => c.push(W::I32Extend16S),
            _ => {}
        }
        c.extend([
            W::Call(l.wrapper_factory(p)),
            store(row, LIMIT),
            W::Br(1),
            W::End,
        ]);
    }
    c.push(W::End);
    set_row(row, STATUS, W::I32Const(0), c);
    field(ty, DIFFERENCE, OWNER, c);
    c.push(W::I32Eqz);
    field(ty, THIRD, OWNER, c);
    c.extend([
        W::Call(long),
        W::LocalTee(STEP),
        W::I64Const(0),
        W::I64GtS,
        W::I32And,
    ]);
    field(row, LIMIT, ROW, c);
    c.extend([
        W::Call(long),
        W::LocalGet(STEP),
        W::I64GtS,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    set_row(row, EXCEEDED, W::LocalGet(VALUE), c);
    c.extend([W::End, W::Else]);
    set_row(row, EXCEEDED, W::LocalGet(VALUE), c);
    field(ty, DIFFERENCE, OWNER, c);
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    set_row(row, STATUS, W::I32Const(1), c);
    c.extend([W::End, W::End, W::End]);
    Ok(())
}
