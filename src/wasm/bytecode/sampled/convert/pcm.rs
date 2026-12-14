//! Packed PCM conversions with an intermediate float per sample.
use super::*;
#[path = "resample.rs"]
pub(in crate::wasm::bytecode::sampled) mod resample;
const SOURCE: u32 = 10;
const TARGET: u32 = 11;
const INPUT_FRAME: u32 = 12;
const FROM: u32 = 13;
const TO: u32 = 14;

// Match runtime_cli::archive::sampled::pcm. Zero denotes an unsupported layout.
fn code<T: Read + Seek>(
    fmt: u32,
    local: u32,
    encoding: u32,
    dest: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    for (index, name) in ENCODINGS[..3].iter().enumerate() {
        constant(ENC, name, l, c);
        c.extend([W::LocalGet(encoding), call(B(ENC), "equals", EQ, l)?]);
        let widths: &[i32] = if index == 2 {
            &[32, 64]
        } else {
            &[8, 16, 24, 32, 64]
        };
        for (i, width) in widths.iter().enumerate() {
            field(fmt, 2, local, c);
            c.extend([W::I32Const(*width), W::I32Eq]);
            if i != 0 {
                c.push(W::I32Or);
            }
        }
        c.extend([W::I32And, W::If(E)]);
        field(fmt, 2, local, c);
        c.extend([W::I32Const((index as i32) << 8), W::I32Or]);
        field(fmt, 6, local, c);
        c.extend([
            W::I32Const(10),
            W::I32Shl,
            W::I32Or,
            W::LocalSet(dest),
            W::End,
        ]);
    }
    field(fmt, 3, local, c);
    c.extend([W::I32Const(0), W::I32GtS]);
    field(fmt, 4, local, c);
    c.push(W::I64ExtendI32S);
    field(fmt, 3, local, c);
    c.push(W::I64ExtendI32S);
    field(fmt, 2, local, c);
    c.extend([
        W::I32Const(3),
        W::I32ShrU,
        W::I64ExtendI32S,
        W::I64Mul,
        W::I64Eq,
        W::I32And,
        W::LocalGet(dest),
        W::I32Eqz,
        W::I32Eqz,
        W::I32And,
    ]);
    Ok(())
}

pub(super) fn conversion<T: Read + Seek>(
    format: bool,
    convert: bool,
    fmt: u32,
    stream: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    if format {
        c.extend([W::LocalGet(0), W::LocalSet(5)]);
    } else {
        // Encoding-only requests preserve the sample width except when converting to float.
        constant(ENC, "PCM_FLOAT", l, c);
        c.extend([
            W::LocalGet(4),
            call(B(ENC), "equals", EQ, l)?,
            W::If(BlockType::Result(I)),
            W::I32Const(32),
            W::Else,
        ]);
        field(fmt, 2, 2, c);
        c.extend([W::End, W::LocalSet(7), W::LocalGet(4)]);
        field(fmt, 1, 2, c);
        c.push(W::LocalGet(7));
        field(fmt, 3, 2, c);
        field(fmt, 3, 2, c);
        c.extend([W::LocalGet(7), W::I32Const(3), W::I32ShrU, W::I32Mul]);
        field(fmt, 1, 2, c);
        field(fmt, 6, 2, c);
        c.extend([
            NIL,
            W::StructNew(fmt),
            W::LocalSet(5),
            W::I32Const(0),
            W::LocalSet(7),
        ]);
    }
    code(fmt, 2, 3, 7, l, c)?;
    code(fmt, 5, 4, 8, l, c)?;
    c.push(W::I32And);
    field(fmt, 1, 2, c);
    field(fmt, 1, 5, c);
    c.push(W::F32Eq);
    for local in [2, 5] {
        field(fmt, 1, local, c);
        c.extend([W::F32Const(0f32.into()), W::F32Gt]);
    }
    c.extend([W::I32And, W::I32Or, W::I32And]);
    if !convert {
        c.push(W::Return);
        return Ok(());
    }
    c.extend([W::I32Eqz, W::If(E)]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.extend([
        W::End,
        W::StructNewDefault(stream),
        W::LocalTee(6),
        W::LocalGet(1),
        W::LocalGet(5),
        W::LocalGet(1),
        call(B(AudioInputStream), "getFrameLength", "()J", l)?,
        ctor(
            B(AudioInputStream),
            stream,
            "(Ljava/io/InputStream;Ljavax/sound/sampled/AudioFormat;J)V",
            l,
        )?,
    ]);
    for (slot, local) in [(SOURCE, 7), (TARGET, 8)] {
        c.extend([
            W::LocalGet(6),
            cast(stream),
            W::LocalGet(local),
            store(stream, slot),
        ]);
    }
    for (slot, index, local) in [(INPUT_FRAME, 4, 2), (FROM, 3, 2), (TO, 3, 5)] {
        c.extend([W::LocalGet(6), cast(stream)]);
        field(fmt, index, local, c);
        c.push(store(stream, slot));
    }
    resample::init(stream, fmt, l, c);
    c.extend([W::LocalGet(6), W::Return]);
    Ok(())
}

pub(in crate::wasm::bytecode::sampled) fn read<T: Read + Seek>(
    class: u32,
    bytes: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    // Stream locals 9 and 10 hold the input byte array and byte count.
    field(class, SOURCE, 0, c);
    c.push(W::If(E));
    for local in [2, 3] {
        c.extend([W::LocalGet(local), W::I32Const(0), W::I32LtS, W::If(E)]);
        throw(Builtin::IndexOutOfBoundsException, l, c);
        c.push(W::End);
    }
    c.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        cast(bytes),
        W::ArrayLen,
        W::LocalGet(3),
        W::I32Sub,
        W::I32GtS,
        W::If(E),
    ]);
    throw(Builtin::IndexOutOfBoundsException, l, c);
    c.push(W::End);
    resample::read(class, bytes, l, c)?;
    // Bound temporary storage for large requests. Always read at least one whole frame.
    c.extend([
        W::LocalGet(3),
        W::LocalGet(4),
        W::I32DivU,
        W::LocalSet(10),
        W::I32Const(65536),
    ]);
    field(class, INPUT_FRAME, 0, c);
    c.extend([
        W::I32DivU,
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(6),
        W::LocalGet(10),
        W::I32LtU,
        W::If(E),
        W::LocalGet(6),
        W::LocalSet(10),
        W::End,
        W::LocalGet(10),
    ]);
    field(class, INPUT_FRAME, 0, c);
    c.extend([
        W::I32Mul,
        W::LocalTee(10),
        W::ArrayNewDefault(bytes),
        W::LocalSet(9),
    ]);
    field(class, 4, 0, c);
    c.extend([
        W::LocalGet(9),
        W::I32Const(0),
        W::LocalGet(10),
        call(Builtin::InputStream, "read", READ, l)?,
        W::LocalTee(10),
        W::I32Const(0),
        W::I32LeS,
        W::If(E),
        W::LocalGet(10),
        W::Return,
        W::End,
        W::LocalGet(9),
        cast(bytes),
        W::LocalGet(10),
    ]);
    for slot in [SOURCE, TARGET, FROM, TO] {
        field(class, slot, 0, c);
    }
    c.extend([
        W::LocalGet(1),
        cast(bytes),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(l.import(Import::SampledConvert)),
        W::LocalTee(5),
        W::I32Const(0),
        W::I32LtS,
        W::If(E),
    ]);
    throw(Builtin::IOException, l, c);
    c.push(W::End);
    super::super::stream::advance(class, 5, true, c);
    c.extend([W::LocalGet(5), W::Return, W::End]);
    Ok(())
}

// Translate byte counts via complete frames without overflowing a Java long.
pub(in crate::wasm::bytecode::sampled) fn scale(
    class: u32,
    local: u32,
    from_input: bool,
    int: bool,
    c: &mut Code,
) {
    let (from, to) = if from_input {
        (INPUT_FRAME, 2)
    } else {
        (2, INPUT_FRAME)
    };
    field(class, SOURCE, 0, c);
    c.extend([W::If(E), W::LocalGet(local)]);
    if int {
        c.push(W::I64ExtendI32S);
    }
    field(class, from, 0, c);
    c.extend([W::I64ExtendI32S, W::I64DivS]);
    if !int {
        c.extend([
            W::LocalSet(local),
            W::LocalGet(local),
            W::I64Const(i64::MAX),
        ]);
        field(class, to, 0, c);
        c.extend([
            W::I64ExtendI32S,
            W::I64DivS,
            W::I64GtS,
            W::If(BlockType::Result(J)),
            W::I64Const(i64::MAX),
        ]);
        field(class, to, 0, c);
        c.extend([
            W::I64ExtendI32S,
            W::I64DivS,
            W::Else,
            W::LocalGet(local),
            W::End,
        ]);
    }
    field(class, to, 0, c);
    c.extend([W::I64ExtendI32S, W::I64Mul]);
    if int {
        c.push(W::I32WrapI64);
    }
    c.extend([W::LocalSet(local), W::End]);
}
