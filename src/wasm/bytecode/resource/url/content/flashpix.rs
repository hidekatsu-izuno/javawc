//! A compound file can contain a FlashPix image. Inspect the root storage
//! class identifier without assuming a seekable or fully buffered stream.
use super::*;

const STREAM: u32 = 0;
const BUFFER: u32 = 1;
const LITTLE: u32 = 2; // reuse the prefix loop index
const SHIFT: u32 = 3;
const LEFT: u32 = 4;
const STEP: u32 = 5;
pub(super) const LOCALS: [ValType; 3] = [ValType::I32, ValType::I64, ValType::I64];

fn unit(array: u32, i: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(BUFFER),
        cast(array),
        W::I32Const(i),
        W::ArrayGetU(array),
    ]);
}

fn matches(array: u32, start: i32, pattern: &[i32], code: &mut Vec<W<'static>>) {
    for (i, &byte) in pattern.iter().enumerate() {
        if byte < 0 {
            continue;
        }
        unit(array, start + i as i32, code);
        code.extend([W::I32Const(byte), W::I32Eq]);
        if i != 0 {
            code.push(W::I32And);
        }
    }
}

fn number(array: u32, width: i32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(LITTLE), W::If(BlockType::Result(ValType::I32))]);
    for little in [true, false] {
        if !little {
            code.push(W::Else);
        }
        for i in 0..width {
            unit(array, if little { i } else { width - 1 - i }, code);
            if i > 0 {
                code.extend([W::I32Const(i * 8), W::I32Shl, W::I32Or]);
            }
        }
    }
    code.push(W::End);
}

struct Input {
    bytes: u32,
    reset: u32,
    skip: u32,
    read: u32,
    bulk: u32,
}

impl Input {
    fn failed(&self, code: &mut Vec<W<'static>>) {
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(STREAM),
            W::Call(self.reset),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
    }

    // Distance is on the stack. An InputStream may skip fewer bytes, or
    // zero even before EOF. Make progress with a single read in that case.
    fn advance(&self, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalSet(LEFT),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(LEFT),
            W::I64Eqz,
            W::BrIf(1),
            W::LocalGet(STREAM),
            W::LocalGet(LEFT),
            W::Call(self.skip),
            W::LocalTee(STEP),
            W::I64Const(0),
            W::I64LeS,
            W::If(BlockType::Empty),
            W::LocalGet(STREAM),
            W::Call(self.read),
            W::I32Const(-1),
            W::I32Eq,
        ]);
        self.failed(code);
        code.extend([
            W::I64Const(1),
            W::LocalSet(STEP),
            W::End,
            W::LocalGet(STEP),
            W::LocalGet(LEFT),
            W::I64GtU,
        ]);
        self.failed(code);
        code.extend([
            W::LocalGet(LEFT),
            W::LocalGet(STEP),
            W::I64Sub,
            W::LocalSet(LEFT),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }

    // A short bulk read is inconclusive, even if more bytes remain.
    fn load(&self, size: i32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(STREAM),
            W::I32Const(size),
            W::ArrayNewDefault(self.bytes),
            W::LocalTee(BUFFER),
            W::I32Const(0),
            W::I32Const(size),
            W::Call(self.bulk),
            W::I32Const(size),
            W::I32LtS,
        ]);
        self.failed(code);
    }
}

pub(super) fn probe<R: Read + Seek>(
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let input = Builtin::InputStream;
    let mark = virtual_call(input, "mark", "(I)V", linker)?;
    let reader = Input {
        bytes: linker.classes.load("[B")?,
        reset: virtual_call(input, "reset", "()V", linker)?,
        skip: virtual_call(input, "skip", "(J)J", linker)?,
        read: virtual_call(input, "read", "()I", linker)?,
        bulk: virtual_call(input, "read", "([BII)I", linker)?,
    };
    matches(
        chars,
        0,
        &[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1],
        code,
    );
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(STREAM),
        W::I32Const(256),
        W::Call(mark),
        W::I64Const(28),
    ]);
    reader.advance(code);
    reader.load(2, code);
    unit(reader.bytes, 0, code);
    code.extend([W::I32Const(0xfe), W::I32Eq, W::LocalSet(LITTLE)]);
    reader.load(2, code);
    number(reader.bytes, 2, code);
    code.extend([W::LocalSet(SHIFT), W::I64Const(16)]);
    reader.advance(code);
    reader.load(4, code);
    code.extend([W::LocalGet(STREAM), W::Call(reader.reset)]);
    // Header + first directory sector * sector size + CLSID field.
    number(reader.bytes, 4, code);
    code.extend([
        W::I64ExtendI32S,
        W::I32Const(1),
        W::LocalGet(SHIFT),
        W::I32Shl,
        W::I64ExtendI32S,
        W::I64Mul,
        W::I64Const(512 + 80),
        W::I64Add,
        W::LocalTee(LEFT),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(STREAM),
        W::LocalGet(LEFT),
        W::I32WrapI64,
        W::I32Const(48),
        W::I32Add,
        W::Call(mark),
        W::LocalGet(LEFT),
    ]);
    reader.advance(code);
    reader.load(16, code);
    code.extend([
        W::LocalGet(STREAM),
        W::Call(reader.reset),
        W::LocalGet(LITTLE),
    ]);
    // The variable byte identifies the FlashPix component. The last
    // eight bytes have the same representation in either byte order.
    matches(
        reader.bytes,
        0,
        &[0, -1, 0x61, 0x56, 0x54, 0xc1, 0xce, 0x11],
        code,
    );
    code.push(W::I32And);
    matches(
        reader.bytes,
        0,
        &[0x56, 0x61, -1, 0, 0xc1, 0x54, 0x11, 0xce],
        code,
    );
    code.push(W::I32Or);
    matches(
        reader.bytes,
        8,
        &[0x85, 0x53, 0, 0xaa, 0, 0xa1, 0xf9, 0x5b],
        code,
    );
    code.extend([
        W::I32And,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("image/vnd.fpx", linker)),
        W::Else,
        W::RefNull(NULL_REF),
        W::End,
        W::Return,
        W::End,
    ]);
    Ok(())
}
