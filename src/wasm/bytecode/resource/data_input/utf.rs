//! Modified UTF-8 in DataInput's wire format, retaining UTF-16 code units.

use super::*;
use crate::wasm::bytecode::concat;

const LENGTH: u32 = 1;
const INPUT: u32 = 2;
const OUTPUT: u32 = 3;
const OFFSET: u32 = 4;
const WRITTEN: u32 = 5;
const LEAD: u32 = 6;
const SECOND: u32 = 7;
const THIRD: u32 = 8;
const WIDTH: u32 = 9;
const END: u32 = 10;
const UNIT: u32 = 11;
const STREAM_INPUT: u32 = 12;
const REUSED: u32 = 13;
const CLIPPED: u32 = 14;
const UTF_ERROR: Builtin = Builtin::UtfDataFormatException;

pub(super) fn read_utf<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = linker.classes.load("[B")?;
    let chars = linker.classes.load("[C")?;
    let unsigned = virtual_call(DATA_INPUT, "readUnsignedShort", SINGLE, linker)?;
    let read = virtual_call(DATA_INPUT, "readFully", FULLY, linker)?;
    let recent = linker.classes.target_release() >= 25;

    code.extend([
        W::LocalGet(0),
        W::Call(unsigned),
        W::LocalTee(LENGTH),
        W::I32Const(0),
        W::I32LtS,
    ]);
    reject(Builtin::NegativeArraySizeException, linker, code);
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::LocalTee(STREAM_INPUT),
        W::If(BlockType::Empty),
    ]);
    field(class, UTF_BUFFER, 0, code);
    code.extend([
        W::LocalSet(INPUT),
        W::LocalGet(INPUT),
        cast(bytes),
        W::ArrayLen,
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::LocalSet(REUSED),
        W::End,
    ]);
    code.extend([
        W::LocalGet(REUSED),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(LENGTH),
    ]);
    if !recent {
        code.extend([W::LocalGet(STREAM_INPUT), W::I32Shl]);
    }
    code.extend([W::ArrayNewDefault(bytes), W::LocalSet(INPUT)]);
    if !recent {
        code.extend([W::LocalGet(STREAM_INPUT), W::If(BlockType::Empty)]);
        store(class, 0, UTF_BUFFER, [W::LocalGet(INPUT)], code);
        code.push(W::End);
    }
    code.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(INPUT),
        W::I32Const(0),
        W::LocalGet(LENGTH),
        W::Call(read),
        W::LocalGet(LENGTH),
        W::ArrayNewDefault(chars),
        W::LocalSet(OUTPUT),
    ]);

    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(OFFSET),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    byte(bytes, [W::LocalGet(OFFSET)], code);
    code.extend([
        W::LocalTee(LEAD),
        W::I32Const(128),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(LEAD),
        W::LocalSet(UNIT),
        W::LocalGet(OFFSET),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(OFFSET),
        W::Else,
    ]);
    if recent {
        // Modern OpenJDK keeps the new byte array for subsequent non-ASCII reads.
        code.extend([
            W::LocalGet(STREAM_INPUT),
            W::LocalGet(REUSED),
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        store(class, 0, UTF_BUFFER, [W::LocalGet(INPUT)], code);
        code.extend([W::I32Const(1), W::LocalSet(REUSED), W::End]);
    }
    multibyte(class, bytes, linker, code)?;
    code.extend([
        W::End,
        W::LocalGet(OUTPUT),
        cast(chars),
        W::LocalGet(WRITTEN),
        W::LocalGet(UNIT),
        W::ArraySet(chars),
        W::LocalGet(WRITTEN),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(WRITTEN),
        W::Br(0),
        W::End,
        W::End,
    ]);

    code.extend([
        W::LocalGet(WRITTEN),
        W::LocalGet(LENGTH),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(WRITTEN),
        W::ArrayNewDefault(chars),
        W::LocalTee(CLIPPED),
        cast(chars),
        W::I32Const(0),
        W::LocalGet(OUTPUT),
        cast(chars),
        W::I32Const(0),
        W::LocalGet(WRITTEN),
        W::ArrayCopy {
            array_type_index_dst: chars,
            array_type_index_src: chars,
        },
        W::LocalGet(CLIPPED),
        W::LocalSet(OUTPUT),
        W::End,
        W::LocalGet(OUTPUT),
        W::StructNew(linker.runtime_string()),
    ]);

    let mut locals = vec![ValType::I32, PAYLOAD, PAYLOAD];
    locals.extend([ValType::I32; (REUSED - OFFSET + 1) as usize]);
    locals.push(PAYLOAD);
    Ok(locals)
}

fn multibyte<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(LEAD),
        W::I32Const(192),
        W::I32LtU,
        W::LocalGet(LEAD),
        W::I32Const(240),
        W::I32GeU,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    malformed(class, [W::LocalGet(OFFSET)], linker, code)?;
    code.push(W::End);

    code.extend([
        W::I32Const(2),
        W::I32Const(3),
        W::LocalGet(LEAD),
        W::I32Const(224),
        W::I32LtU,
        W::Select,
        W::LocalTee(WIDTH),
        W::LocalGet(OFFSET),
        W::I32Add,
        W::LocalTee(END),
        W::LocalGet(LENGTH),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    let error = concat::word("malformed input: partial character at end", linker);
    exceptions::throw_new_with_message(linker.exception(UTF_ERROR), W::Call(error), code);
    code.push(W::End);

    byte(
        bytes,
        [W::LocalGet(OFFSET), W::I32Const(1), W::I32Add],
        code,
    );
    code.extend([
        W::LocalSet(SECOND),
        W::LocalGet(WIDTH),
        W::I32Const(3),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    byte(
        bytes,
        [W::LocalGet(OFFSET), W::I32Const(2), W::I32Add],
        code,
    );
    code.extend([W::LocalSet(THIRD), W::End]);
    invalid_continuation(SECOND, code);
    code.extend([W::LocalGet(WIDTH), W::I32Const(3), W::I32Eq]);
    invalid_continuation(THIRD, code);
    code.extend([W::I32And, W::I32Or, W::If(BlockType::Empty)]);
    malformed(
        class,
        [
            W::LocalGet(END),
            W::LocalGet(WIDTH),
            W::I32Const(3),
            W::I32Eq,
            W::I32Sub,
        ],
        linker,
        code,
    )?;
    code.push(W::End);

    code.extend([
        W::LocalGet(WIDTH),
        W::I32Const(2),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(LEAD),
        W::I32Const(31),
        W::I32And,
        W::I32Const(6),
        W::I32Shl,
        W::LocalGet(SECOND),
        W::I32Const(63),
        W::I32And,
        W::I32Or,
        W::Else,
        W::LocalGet(LEAD),
        W::I32Const(15),
        W::I32And,
        W::I32Const(12),
        W::I32Shl,
        W::LocalGet(SECOND),
        W::I32Const(63),
        W::I32And,
        W::I32Const(6),
        W::I32Shl,
        W::I32Or,
        W::LocalGet(THIRD),
        W::I32Const(63),
        W::I32And,
        W::I32Or,
        W::End,
        W::LocalSet(UNIT),
        W::LocalGet(END),
        W::LocalSet(OFFSET),
    ]);
    Ok(())
}

fn byte(bytes: u32, offset: impl IntoIterator<Item = W<'static>>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(INPUT), cast(bytes)]);
    code.extend(offset);
    code.push(W::ArrayGetU(bytes));
}

fn invalid_continuation(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(192),
        W::I32And,
        W::I32Const(128),
        W::I32Ne,
    ]);
}

fn malformed<R: Read + Seek>(
    class: u32,
    offset: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let prefix = concat::word("malformed input around byte ", linker);
    let number = linker.call(
        class,
        &MethodRef {
            class: Builtin::String.name().into(),
            name: "valueOf".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )?;
    code.push(W::Call(prefix));
    code.extend(offset);
    code.extend([
        W::Call(number),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(CLIPPED),
    ]);
    exceptions::throw_new_with_message(linker.exception(UTF_ERROR), W::LocalGet(CLIPPED), code);
    Ok(())
}
