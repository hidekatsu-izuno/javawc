//! Buffered stream modified UTF, with a signed 64-bit byte count for long strings.

use super::super::*;

const REMAINING: u32 = 2;
const BUFFER: u32 = 3;
const OUTPUT: u32 = 4;
const POSITION: u32 = 5;
const END: u32 = 6;
const AVAILABLE: u32 = 7;
const UNIT: u32 = 8;
const WIDTH: u32 = 9;
const OFFSET: u32 = 10;
const NEXT: u32 = 11;
const USED: u32 = 12;
const CAPACITY: u32 = 13;
const REPLACEMENT: u32 = 14;
const BATCH: i32 = 1024;

pub(in crate::wasm::bytecode) fn read<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let bytes = linker.classes.load("[B")?;
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let mut code = vec![W::LocalGet(1), W::If(BlockType::Result(ValType::I64))];
    raw(stream, 8, linker, &mut code)?;
    code.push(W::Else);
    raw(stream, 2, linker, &mut code)?;
    code.extend([
        W::End,
        W::LocalTee(REMAINING),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::StructNew(string),
        W::Return,
        W::End,
        // Never allocate from an untrusted long length beyond one input batch.
        W::LocalGet(REMAINING),
        W::I32WrapI64,
        W::I32Const(BATCH),
        W::LocalGet(REMAINING),
        W::I64Const(i64::from(BATCH)),
        W::I64LtU,
        W::Select,
        W::LocalTee(CAPACITY),
        W::ArrayNewDefault(bytes),
        W::LocalSet(BUFFER),
        W::LocalGet(CAPACITY),
        W::ArrayNewDefault(chars),
        W::LocalSet(OUTPUT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(REMAINING),
        W::I64Const(0),
        W::I64LeS,
        W::BrIf(1),
    ]);

    refill(stream, bytes, linker, &mut code)?;
    byte(bytes, [W::LocalGet(POSITION)], &mut code);
    code.extend([
        W::LocalTee(UNIT),
        W::I32Const(0x80),
        W::I32LtU,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(UNIT),
        W::I32Const(0xc0),
        W::I32LtU,
        W::LocalGet(UNIT),
        W::I32Const(0xf0),
        W::I32GeU,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    raise(Builtin::UtfDataFormatException, linker, &mut code);
    code.extend([
        W::End,
        W::I32Const(2),
        W::I32Const(3),
        W::LocalGet(UNIT),
        W::I32Const(0xe0),
        W::I32LtU,
        W::Select,
        W::End,
        W::LocalTee(WIDTH),
        W::I64ExtendI32U,
        W::LocalGet(REMAINING),
        W::I64GtU,
        W::If(BlockType::Empty),
    ]);
    raise(Builtin::UtfDataFormatException, linker, &mut code);
    code.extend([
        W::End,
        W::LocalGet(WIDTH),
        W::I32Const(1),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(UNIT),
        W::I32Const(0x7f),
        W::LocalGet(WIDTH),
        W::I32ShrU,
        W::I32And,
        W::LocalSet(UNIT),
        W::I32Const(1),
        W::LocalSet(OFFSET),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(OFFSET),
        W::LocalGet(WIDTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    byte(
        bytes,
        [W::LocalGet(POSITION), W::LocalGet(OFFSET), W::I32Add],
        &mut code,
    );
    code.extend([
        W::LocalTee(NEXT),
        W::I32Const(0xc0),
        W::I32And,
        W::I32Const(0x80),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    raise(Builtin::UtfDataFormatException, linker, &mut code);
    code.extend([
        W::End,
        W::LocalGet(UNIT),
        W::I32Const(6),
        W::I32Shl,
        W::LocalGet(NEXT),
        W::I32Const(0x3f),
        W::I32And,
        W::I32Or,
        W::LocalSet(UNIT),
        W::LocalGet(OFFSET),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(OFFSET),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::LocalGet(USED),
        W::LocalGet(CAPACITY),
        W::I32Eq,
        W::If(BlockType::Empty),
        // At most one more code unit per remaining byte. Limit growth
        // to doubling and clamp the sum to the Java array length limit.
        W::LocalGet(CAPACITY),
        W::I32Const(i32::MAX),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    raise(Builtin::OutOfMemoryError, linker, &mut code);
    code.extend([
        W::End,
        W::LocalGet(CAPACITY),
        W::LocalGet(REMAINING),
        W::I32WrapI64,
        W::LocalGet(CAPACITY),
        W::LocalGet(REMAINING),
        W::LocalGet(CAPACITY),
        W::I64ExtendI32U,
        W::I64LtU,
        W::Select,
        W::I32Add,
        W::LocalTee(CAPACITY),
        W::I32Const(i32::MAX),
        W::LocalGet(CAPACITY),
        W::I32Const(0),
        W::I32GeS,
        W::Select,
        W::LocalTee(CAPACITY),
    ]);
    resize(chars, &mut code);
    code.extend([
        W::End,
        W::LocalGet(OUTPUT),
        cast(chars),
        W::LocalGet(USED),
        W::LocalGet(UNIT),
        W::ArraySet(chars),
        W::LocalGet(USED),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(USED),
        W::LocalGet(POSITION),
        W::LocalGet(WIDTH),
        W::I32Add,
        W::LocalSet(POSITION),
        W::LocalGet(REMAINING),
        W::LocalGet(WIDTH),
        W::I64ExtendI32U,
        W::I64Sub,
        W::LocalSet(REMAINING),
        W::Br(0),
        W::End,
        W::End,
        // The private array can become the String backing when exactly full.
        W::LocalGet(USED),
        W::LocalGet(CAPACITY),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(USED),
    ]);
    resize(chars, &mut code);
    code.extend([
        W::End,
        W::LocalGet(OUTPUT),
        cast(chars),
        W::StructNew(string),
        W::End,
    ]);
    let mut locals = vec![ValType::I64, PAYLOAD, PAYLOAD];
    locals.extend([ValType::I32; 9]);
    locals.push(PAYLOAD);
    Ok((
        Signature {
            params: vec![Value::Ref(stream), Value::Int],
            result: Some(Value::Ref(string)),
        },
        Body::new(locals, code),
    ))
}

// The new capacity is on the stack. Copy only validated code units.
fn resize(chars: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::ArrayNewDefault(chars),
        W::LocalTee(REPLACEMENT),
        cast(chars),
        W::I32Const(0),
        W::LocalGet(OUTPUT),
        cast(chars),
        W::I32Const(0),
        W::LocalGet(USED),
        W::ArrayCopy {
            array_type_index_dst: chars,
            array_type_index_src: chars,
        },
        W::LocalGet(REPLACEMENT),
        W::LocalSet(OUTPUT),
    ]);
}

fn refill<R: Read + Seek>(
    stream: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(END),
        W::LocalGet(POSITION),
        W::I32Sub,
        W::LocalTee(AVAILABLE),
        W::I32Const(3),
        W::I32LtU,
        W::LocalGet(REMAINING),
        W::LocalGet(AVAILABLE),
        W::I64ExtendI32U,
        W::I64GtU,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(BUFFER),
        cast(bytes),
        W::I32Const(0),
        W::LocalGet(BUFFER),
        cast(bytes),
        W::LocalGet(POSITION),
        W::LocalGet(AVAILABLE),
        W::ArrayCopy {
            array_type_index_dst: bytes,
            array_type_index_src: bytes,
        },
        W::LocalGet(REMAINING),
        W::I64Const(i64::from(BATCH)),
        W::I64LtU,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(REMAINING),
        W::I32WrapI64,
        W::Else,
        W::I32Const(BATCH),
        W::End,
        W::LocalSet(END),
    ]);
    field(stream, FRAMING, 0, code);
    code.extend([
        W::LocalGet(BUFFER),
        W::LocalGet(AVAILABLE),
        W::LocalGet(END),
        W::LocalGet(AVAILABLE),
        W::I32Sub,
        W::Call(block_call(stream, "readRawFully", FULLY, linker)?),
        W::I32Const(0),
        W::LocalSet(POSITION),
        W::End,
    ]);
    Ok(())
}

fn byte(bytes: u32, address: impl IntoIterator<Item = W<'static>>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(BUFFER), cast(bytes)]);
    code.extend(address);
    code.push(W::ArrayGetU(bytes));
}
