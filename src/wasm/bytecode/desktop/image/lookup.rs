//! Lookup tables share their component arrays with the caller, but copy
//! the supplied outer array so replacing a row does not change the table.
use super::*;
use crate::wasm::bytecode::{
    crypto::clone_array,
    documents::{cast, nonnull},
};

pub(super) const OFFSET: u32 = 0;
pub(super) const COMPONENTS: u32 = 1;
pub(super) const TABLE: u32 = 2;
const INT: ValType = ValType::I32;

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    count: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    for (slot, min, message) in [
        (1, 0, "Offset must be greater than 0"),
        (count, 1, "Number of components must  be at least 1"),
    ] {
        c.extend([
            W::LocalGet(slot),
            W::I32Const(min),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            l.exception(Builtin::IllegalArgumentException),
            literal(message, l),
            c,
        );
        c.push(W::End);
    }
    write(class, OFFSET, [W::LocalGet(1)], c);
    write(class, COMPONENTS, [W::LocalGet(count)], c);
}

fn arrays<R: Read + Seek>(short: bool, l: &mut Linker<R>) -> Result<(u32, u32)> {
    let row = l.classes.load(if short { "[S" } else { "[B" })?;
    let table = l.classes.load(if short { "[[S" } else { "[[B" })?;
    Ok((row, table))
}

pub(super) fn table<R: Read + Seek>(
    class: u32,
    short: bool,
    multi: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LENGTH: u32 = 3;
    const DATA: u32 = 4;
    let (row, table) = arrays(short, l)?;
    nonnull(2, l, c);
    c.extend([
        W::LocalGet(2),
        cast(if multi { table } else { row }),
        W::ArrayLen,
        W::LocalSet(LENGTH),
    ]);
    initialize(class, LENGTH, l, c);
    if multi {
        // JDK constructors consult the first row, leaving later rows lazy.
        c.extend([
            W::LocalGet(2),
            cast(table),
            W::I32Const(0),
            W::ArrayGet(table),
            W::LocalSet(DATA),
        ]);
        nonnull(DATA, l, c);
        clone_array(table, 2, DATA, LENGTH, false, c);
    } else {
        write(class, COMPONENTS, [W::I32Const(1)], c);
        c.extend([
            W::LocalGet(2),
            W::ArrayNewFixed {
                array_type_index: table,
                array_size: 1,
            },
            W::LocalSet(DATA),
        ]);
    }
    write(class, TABLE, [W::LocalGet(DATA)], c);
    Ok(vec![INT, PAYLOAD])
}

pub(super) fn pixel<R: Read + Seek>(
    class: u32,
    short: bool,
    integer: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LEN: u32 = 3;
    const I: u32 = 4;
    const INDEX: u32 = 5;
    const BAND: u32 = 6;
    const LIMIT: u32 = 7;
    const ROW: u32 = 8;
    let (row, table) = arrays(short, l)?;
    let samples = if integer { l.classes.load("[I")? } else { row };
    nonnull(1, l, c);
    c.extend([
        W::LocalGet(1),
        cast(samples),
        W::ArrayLen,
        W::LocalSet(LEN),
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(LEN),
        W::ArrayNewDefault(samples),
        W::LocalSet(2),
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(LEN),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        cast(samples),
        W::LocalGet(I),
    ]);
    if integer {
        c.push(W::ArrayGet(samples));
        // Only ShortLookupTable masks integer inputs to the sample width.
        if short {
            c.extend([W::I32Const(65535), W::I32And]);
        }
    } else {
        c.push(W::ArrayGetU(samples));
    }
    read(class, OFFSET, c);
    c.extend([
        W::I32Sub,
        W::LocalTee(INDEX),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        literal("src[", l),
        W::LocalGet(I),
        W::Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(I)Ljava/lang/String;",
            l,
        )?),
        literal("]-offset is less than zero", l),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(ROW),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::ArrayIndexOutOfBoundsException),
        W::LocalGet(ROW),
        c,
    );
    c.extend([W::End, W::I32Const(0), W::LocalGet(I)]);
    read(class, COMPONENTS, c);
    c.extend([
        W::LocalTee(LIMIT),
        W::I32Const(1),
        W::I32Eq,
        W::Select,
        W::LocalTee(BAND),
        W::LocalGet(LIMIT),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    throw_array_index(BAND, LIMIT, l, c)?;
    c.push(W::End);
    read(class, TABLE, c);
    c.extend([
        cast(table),
        W::LocalGet(BAND),
        W::ArrayGet(table),
        W::LocalSet(ROW),
    ]);
    nonnull(ROW, l, c);
    for (index, array, ty) in [(INDEX, ROW, row), (I, 2, samples)] {
        c.extend([
            W::LocalGet(index),
            W::LocalGet(array),
            cast(ty),
            W::ArrayLen,
            W::LocalTee(LIMIT),
            W::I32GeU,
            W::If(BlockType::Empty),
        ]);
        throw_array_index(index, LIMIT, l, c)?;
        c.push(W::End);
    }
    // Java widens table values to signed integers even for unsigned indices.
    c.extend([
        W::LocalGet(2),
        cast(samples),
        W::LocalGet(I),
        W::LocalGet(ROW),
        cast(row),
        W::LocalGet(INDEX),
        W::ArrayGetS(row),
        W::ArraySet(samples),
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(I),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(2),
    ]);
    Ok(vec![INT, INT, INT, INT, INT, PAYLOAD])
}
