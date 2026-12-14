//! Keep the interpolation cursor and immutable source blocks in WasmGC.
//! A mark can retain an old block while later reads replace the live one.
use super::*;
const PITCH: u32 = 15;
const BLOCK: u32 = 16;
const INDEX: u32 = 17;
const LENGTH: u32 = 18;
const FRAMES: i32 = 512;
const PAD: i32 = 2;
const WINDOW: i32 = FRAMES + 2 * PAD;
const INT: BlockType = BlockType::Result(I);
fn active(class: u32, c: &mut Code) {
    field(class, PITCH, 0, c);
    c.extend([W::F32Const(0f32.into()), W::F32Ne, W::If(E)]);
}
pub(super) fn init<T: Read + Seek>(class: u32, fmt: u32, l: &mut Linker<T>, c: &mut Code) {
    field(fmt, 1, 2, c);
    field(fmt, 1, 5, c);
    c.extend([
        W::F32Sub,
        W::F32Abs,
        W::F32Const(0.000001f32.into()),
        W::F32Gt,
        W::If(E),
    ]);
    field(class, INPUT_FRAME, 6, c);
    c.extend([W::I32Const(i32::MAX / WINDOW), W::I32GtU, W::If(E)]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.extend([W::End, W::LocalGet(6), cast(class)]);
    field(fmt, 1, 2, c);
    field(fmt, 1, 5, c);
    c.extend([W::F32Div, store(class, PITCH)]);
    for (slot, value) in [
        (1, W::I64Const(-1)),
        (INDEX, W::F32Const((PAD as f32).into())),
        (INDEX + 3, W::F32Const((PAD as f32).into())),
    ] {
        c.extend([W::LocalGet(6), cast(class), value, store(class, slot)]);
    }
    c.push(W::End);
}
pub(in crate::wasm::bytecode::sampled) fn available(class: u32, c: &mut Code) {
    active(class, c);
    c.extend([W::I32Const(0), W::Return, W::End]);
}
pub(in crate::wasm::bytecode::sampled) fn mark(class: u32, save: bool, c: &mut Code) {
    active(class, c);
    for slot in BLOCK..=LENGTH {
        let (from, to) = if save {
            (slot, slot + 3)
        } else {
            (slot + 3, slot)
        };
        c.extend([W::LocalGet(0), cast(class)]);
        field(class, from, 0, c);
        c.push(store(class, to));
    }
    c.push(W::End);
}

// read locals shared with the G.711 branch (which has already returned).
const DONE: u32 = 5;
const END: u32 = 6;
const DATA: u32 = 9;
const FRAME: u32 = 10;
const SIZE: u32 = 11;
const OFFSET: u32 = 12;
const COUNT: u32 = 13;
const STEP: u32 = 14;
const EMPTY_READS: u32 = 15;
const NEXT: u32 = 16;

fn refill<T: Read + Seek>(class: u32, bytes: u32, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    field(class, INPUT_FRAME, 0, c);
    c.extend([
        W::LocalTee(FRAME),
        W::I32Const(WINDOW),
        W::I32Mul,
        W::LocalTee(SIZE),
        W::ArrayNewDefault(bytes),
        W::LocalSet(DATA),
    ]);
    // A silent unsigned sample has only its most significant bit set.
    field(class, SOURCE, 0, c);
    c.extend([W::I32Const(256), W::I32And, W::If(E)]);
    field(class, SOURCE, 0, c);
    c.extend([
        W::I32Const(255),
        W::I32And,
        W::I32Const(3),
        W::I32ShrU,
        W::LocalSet(STEP),
    ]);
    field(class, SOURCE, 0, c);
    c.extend([
        W::I32Const(1024),
        W::I32And,
        W::If(INT),
        W::I32Const(0),
        W::Else,
        W::LocalGet(STEP),
        W::I32Const(1),
        W::I32Sub,
        W::End,
        W::LocalSet(OFFSET),
        W::Loop(E),
        W::LocalGet(DATA),
        cast(bytes),
        W::LocalGet(OFFSET),
        W::I32Const(128),
        W::ArraySet(bytes),
        W::LocalGet(OFFSET),
        W::LocalGet(STEP),
        W::I32Add,
        W::LocalTee(OFFSET),
        W::LocalGet(SIZE),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    field(class, BLOCK, 0, c);
    c.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        W::LocalGet(DATA),
        cast(bytes),
        W::I32Const(0),
    ]);
    field(class, BLOCK, 0, c);
    c.push(cast(bytes));
    field(class, LENGTH, 0, c);
    c.extend([
        W::LocalGet(FRAME),
        W::I32Mul,
        W::LocalGet(FRAME),
        W::I32Const(2 * PAD),
        W::I32Mul,
        W::ArrayCopy {
            array_type_index_src: bytes,
            array_type_index_dst: bytes,
        },
        W::End,
    ]);
    c.extend([W::LocalGet(0), cast(class)]);
    field(class, INDEX, 0, c);
    field(class, LENGTH, 0, c);
    c.extend([W::F32ConvertI32S, W::F32Sub, store(class, INDEX)]);
    put(class, BLOCK, W::LocalGet(DATA), c);
    c.extend([
        W::LocalGet(FRAME),
        W::I32Const(2 * PAD),
        W::I32Mul,
        W::LocalSet(OFFSET),
        W::Block(E),
        W::Loop(E),
    ]);
    field(class, 4, 0, c);
    c.extend([
        W::LocalGet(DATA),
        W::LocalGet(OFFSET),
        W::LocalGet(SIZE),
        W::LocalGet(OFFSET),
        W::I32Sub,
        call(Builtin::InputStream, "read", READ, l)?,
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
        // A partial source frame can return zero, but a stalled provider
        // must not spin indefinitely while the resampler waits for input.
        W::LocalGet(COUNT),
        W::If(E),
        W::I32Const(0),
        W::LocalSet(EMPTY_READS),
        W::Else,
        W::LocalGet(EMPTY_READS),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(EMPTY_READS),
        W::LocalGet(FRAME),
        W::I32GtU,
        W::If(E),
    ]);
    throw(Builtin::IOException, l, c);
    c.extend([
        W::End,
        W::End,
        W::LocalGet(OFFSET),
        W::LocalGet(COUNT),
        W::I32Add,
        W::LocalTee(OFFSET),
        W::LocalGet(SIZE),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(OFFSET),
        W::LocalGet(FRAME),
        W::I32DivU,
        W::I32Const(2 * PAD),
        W::I32Sub,
        W::LocalTee(COUNT),
        W::If(INT),
        W::LocalGet(COUNT),
        W::Else,
        W::I32Const(-1),
        W::End,
        store(class, LENGTH),
    ]);
    Ok(())
}
pub(super) fn read<T: Read + Seek>(
    class: u32,
    bytes: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    active(class, c);
    field(class, LENGTH, 0, c);
    c.extend([
        W::I32Const(0),
        W::I32LtS,
        W::If(E),
        W::I32Const(-1),
        W::Return,
        W::End,
        W::Block(E),
        W::Loop(E),
        W::LocalGet(DONE),
        W::LocalGet(3),
        W::I32GeU,
        W::BrIf(1),
    ]);
    field(class, INDEX, 0, c);
    field(class, LENGTH, 0, c);
    c.extend([
        W::I32Const(PAD),
        W::I32Add,
        W::F32ConvertI32S,
        W::F32Ge,
        W::If(E),
    ]);
    field(class, LENGTH, 0, c);
    c.extend([W::I32Const(0), W::I32GeS, W::If(E)]);
    refill(class, bytes, l, c)?;
    c.extend([W::End, W::End]);
    field(class, LENGTH, 0, c);
    c.extend([
        W::I32Const(0),
        W::I32LtS,
        W::If(INT),
        W::I32Const(2 * PAD),
        W::Else,
    ]);
    field(class, LENGTH, 0, c);
    c.extend([W::I32Const(PAD), W::I32Add, W::End, W::LocalSet(END)]);
    field(class, INDEX, 0, c);
    c.extend([W::LocalGet(END), W::F32ConvertI32S, W::F32Ge, W::If(E)]);
    field(class, LENGTH, 0, c);
    c.extend([W::I32Const(0), W::I32LtS, W::BrIf(2), W::Br(1), W::End]);
    c.extend([W::LocalGet(0), cast(class)]);
    field(class, BLOCK, 0, c);
    c.push(cast(bytes));
    for slot in [SOURCE, TARGET, FROM, TO, PITCH, INDEX] {
        field(class, slot, 0, c);
    }
    c.extend([
        W::LocalGet(END),
        W::LocalGet(1),
        cast(bytes),
        W::LocalGet(2),
        W::LocalGet(DONE),
        W::I32Add,
        W::LocalGet(3),
        W::LocalGet(DONE),
        W::I32Sub,
        W::Call(l.import(Import::SampledResample)),
        W::LocalSet(NEXT),
        W::LocalSet(COUNT),
        W::LocalGet(NEXT),
        store(class, INDEX),
        W::LocalGet(COUNT),
        W::I32Const(0),
        W::I32LeS,
        W::If(E),
    ]);
    throw(Builtin::IOException, l, c);
    c.extend([
        W::End,
        W::LocalGet(DONE),
        W::LocalGet(COUNT),
        W::I32Add,
        W::LocalSet(DONE),
        W::Br(0),
        W::End,
        W::End,
    ]);
    super::super::super::stream::advance(class, DONE, true, c);
    c.extend([W::LocalGet(DONE), W::Return, W::End]);
    Ok(())
}
pub(in crate::wasm::bytecode::sampled) fn skip<T: Read + Seek>(
    class: u32,
    bytes: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    active(class, c);
    field(class, 2, 0, c);
    c.extend([
        W::I32Const(8192),
        W::I32LtU,
        W::If(INT),
        W::I32Const(8192),
        W::Else,
    ]);
    field(class, 2, 0, c);
    c.extend([
        W::End,
        W::ArrayNewDefault(bytes),
        W::LocalSet(3),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(2),
        W::LocalGet(1),
        W::I64GeS,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(3),
        W::I32Const(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::I64Sub,
        W::LocalGet(3),
        cast(bytes),
        W::ArrayLen,
        W::I64ExtendI32S,
        W::I64LtU,
        W::If(INT),
        W::LocalGet(1),
        W::LocalGet(2),
        W::I64Sub,
        W::I32WrapI64,
        W::Else,
        W::LocalGet(3),
        cast(bytes),
        W::ArrayLen,
        W::End,
        call(B(AudioInputStream), "read", READ, l)?,
        W::LocalTee(4),
        W::I32Const(0),
        W::I32LeS,
        W::BrIf(1),
        W::LocalGet(2),
        W::LocalGet(4),
        W::I64ExtendI32S,
        W::I64Add,
        W::LocalSet(2),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(2),
        W::Return,
        W::End,
    ]);
    Ok(())
}
