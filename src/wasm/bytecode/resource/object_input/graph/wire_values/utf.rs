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
const BATCH: i32 = 1024;

pub(in crate::wasm::bytecode) fn read<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let bytes = linker.classes.load("[B")?;
    let string = linker.runtime_string();
    let builder = linker.builtin_instance(Builtin::StringBuilder);
    let init = linker
        .construct(
            stream,
            &MethodRef {
                class: Builtin::StringBuilder.name().into(),
                name: "<init>".into(),
                descriptor: VOID.into(),
            },
            builder,
            builder,
        )?
        .expect("StringBuilder has a no-arg constructor");
    let append = virtual_call(
        Builtin::StringBuilder,
        "append",
        "(C)Ljava/lang/StringBuilder;",
        linker,
    )?;
    let finish = virtual_call(
        Builtin::StringBuilder,
        "toString",
        "()Ljava/lang/String;",
        linker,
    )?;
    let mut code = vec![W::LocalGet(1), W::If(BlockType::Result(ValType::I64))];
    raw(stream, 8, linker, &mut code)?;
    code.push(W::Else);
    raw(stream, 2, linker, &mut code)?;
    code.extend([
        W::End,
        W::LocalSet(REMAINING),
        W::I32Const(BATCH),
        W::ArrayNewDefault(bytes),
        W::LocalSet(BUFFER),
        W::StructNewDefault(builder),
        W::LocalTee(OUTPUT),
        W::Call(init),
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
        W::LocalGet(OUTPUT),
        W::LocalGet(UNIT),
        W::Call(append),
        W::Drop,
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
        W::LocalGet(OUTPUT),
        W::Call(finish),
        W::End,
    ]);
    let mut locals = vec![ValType::I64, PAYLOAD, PAYLOAD];
    locals.extend([ValType::I32; 7]);
    Ok((
        Signature {
            params: vec![Value::Ref(stream), Value::Int],
            result: Some(Value::Ref(string)),
        },
        Body::new(locals, code),
    ))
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
