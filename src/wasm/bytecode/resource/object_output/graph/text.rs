//! Wire String values in short and long modified UTF form.

use super::*;

const CHARS: u32 = 2;
const COUNT: u32 = 3;
const INDEX: u32 = 4;
const UNIT: u32 = 5;
const LENGTH: u32 = 6;
const BUFFER: u32 = 7;
const WRITTEN: u32 = 8;
const CAPACITY: i32 = 1024;

pub(super) fn emit<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let bytes = linker.classes.load("[B")?;
    let mut code = Vec::new();
    field(string, 0, 1, &mut code);
    code.extend([
        W::LocalTee(CHARS),
        cast(chars),
        W::ArrayLen,
        W::LocalSet(COUNT),
    ]);
    start(chars, &mut code);
    code.push(W::LocalGet(LENGTH));
    ascii(&mut code);
    code.extend([
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(1),
        W::Else,
        W::I64Const(2),
        W::I64Const(3),
        W::LocalGet(UNIT),
        W::I32Const(2048),
        W::I32LtU,
        W::Select,
        W::End,
        W::I64Add,
        W::LocalSet(LENGTH),
    ]);
    next(&mut code);
    code.extend([
        W::LocalGet(LENGTH),
        W::I64Const(65535),
        W::I64LeU,
        W::If(BlockType::Empty),
    ]);
    tag(stream, 0x74, linker, &mut code)?;
    data(
        stream,
        0,
        "writeUTF",
        TEXT,
        [W::LocalGet(1)],
        linker,
        &mut code,
    )?;
    code.extend([W::Return, W::End]);

    tag(stream, 0x7c, linker, &mut code)?;
    data(
        stream,
        0,
        "writeLong",
        "(J)V",
        [W::LocalGet(LENGTH)],
        linker,
        &mut code,
    )?;
    code.extend([
        W::I32Const(CAPACITY),
        W::ArrayNewDefault(bytes),
        W::LocalSet(BUFFER),
        W::I32Const(0),
        W::LocalSet(INDEX),
    ]);
    start(chars, &mut code);
    code.extend([
        W::LocalGet(WRITTEN),
        W::I32Const(CAPACITY - 3),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    flush(stream, linker, &mut code)?;
    code.push(W::End);
    ascii(&mut code);
    code.push(W::If(BlockType::Empty));
    byte(bytes, [W::LocalGet(UNIT)], &mut code);
    code.push(W::Else);
    code.extend([
        W::LocalGet(UNIT),
        W::I32Const(2048),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    byte(
        bytes,
        [
            W::LocalGet(UNIT),
            W::I32Const(6),
            W::I32ShrU,
            W::I32Const(0xc0),
            W::I32Or,
        ],
        &mut code,
    );
    code.push(W::Else);
    byte(
        bytes,
        [
            W::LocalGet(UNIT),
            W::I32Const(12),
            W::I32ShrU,
            W::I32Const(0xe0),
            W::I32Or,
        ],
        &mut code,
    );
    continuation(bytes, 6, &mut code);
    code.push(W::End);
    continuation(bytes, 0, &mut code);
    code.push(W::End);
    next(&mut code);
    flush(stream, linker, &mut code)?;
    code.push(W::End);
    Ok((
        Signature {
            params: vec![Value::Ref(stream), Value::Ref(string)],
            result: None,
        },
        Body::new(
            [
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                ValType::I32,
                ValType::I64,
                PAYLOAD,
                ValType::I32,
            ],
            code,
        ),
    ))
}

fn start(chars: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(CHARS),
        cast(chars),
        W::LocalGet(INDEX),
        W::ArrayGetU(chars),
        W::LocalSet(UNIT),
    ]);
}

fn next(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

fn ascii(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(UNIT),
        W::I32Const(1),
        W::I32Sub,
        W::I32Const(127),
        W::I32LtU,
    ]);
}

fn byte(bytes: u32, value: impl IntoIterator<Item = W<'static>>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(BUFFER), cast(bytes), W::LocalGet(WRITTEN)]);
    code.extend(value);
    code.extend([
        W::ArraySet(bytes),
        W::LocalGet(WRITTEN),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(WRITTEN),
    ]);
}

fn continuation(bytes: u32, shift: i32, code: &mut Vec<W<'static>>) {
    byte(
        bytes,
        [
            W::LocalGet(UNIT),
            W::I32Const(shift),
            W::I32ShrU,
            W::I32Const(63),
            W::I32And,
            W::I32Const(0x80),
            W::I32Or,
        ],
        code,
    );
}

fn flush<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    data(
        stream,
        0,
        "write",
        RANGE,
        [W::LocalGet(BUFFER), W::I32Const(0), W::LocalGet(WRITTEN)],
        linker,
        code,
    )?;
    code.extend([W::I32Const(0), W::LocalSet(WRITTEN)]);
    Ok(())
}
