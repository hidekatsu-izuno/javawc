//! G.711 stream adapters. Encoders operate on signed 16-bit samples,
//! decoders produce signed 16-bit samples in the requested byte order.
use super::*;

// Above all flags used by the lossless PCM adapter.
const LAW: i32 = 1 << 20;
const ENCODE: i32 = 1 << 21;
const MU: i32 = 1 << 22;
const BIG: i32 = 1 << 23;
const INT: BlockType = BlockType::Result(I);

fn flag(class: u32, bit: i32, c: &mut Code) {
    field(class, FLAGS, 0, c);
    c.extend([W::I32Const(bit), W::I32And]);
}

// Arguments and locals are shared with convert::emit. The output stream
// retains the input frame size for alignment, mark, and available(), as in
// the OpenJDK AlawCodecStream and UlawCodecStream adapters.
pub(super) fn conversion<T: Read + Seek>(
    format: bool,
    convert: bool,
    fmt: u32,
    stream: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    let eq = call(B(ENC), "equals", EQ, l)?;
    for encode in [true, false] {
        let (pcm, companded) = if encode { (3, 4) } else { (4, 3) };
        constant(ENC, "PCM_SIGNED", l, c);
        c.extend([W::LocalGet(pcm), eq.clone()]);
        for name in ["ALAW", "ULAW"] {
            constant(ENC, name, l, c);
            c.extend([W::LocalGet(companded), eq.clone()]);
        }
        c.extend([W::I32Or, W::I32And]);
        field(fmt, 2, 2, c);
        c.extend([
            W::I32Const(if encode { 16 } else { 8 }),
            W::I32Eq,
            W::I32And,
            W::If(E),
        ]);
        if format {
            for i in [1, 2, 3, 4, 5] {
                field(fmt, i, 0, c);
                match i {
                    1 | 5 => field(fmt, 1, 2, c),
                    2 => c.push(W::I32Const(if encode { 8 } else { 16 })),
                    _ => {
                        field(fmt, 3, 2, c);
                        if i == 4 && !encode {
                            c.extend([W::I32Const(2), W::I32Mul]);
                        }
                    }
                }
                c.extend([if i == 1 || i == 5 { W::F32Ne } else { W::I32Ne }, W::If(E)]);
                if convert {
                    throw(Builtin::IllegalArgumentException, l, c);
                } else {
                    c.extend([W::I32Const(0), W::Return]);
                }
                c.push(W::End);
            }
        }
        if !convert {
            c.extend([W::I32Const(1), W::Return, W::End]);
            continue;
        }
        if format {
            c.push(W::LocalGet(0));
        } else {
            c.push(W::LocalGet(4));
            field(fmt, 1, 2, c);
            c.push(W::I32Const(if encode { 8 } else { 16 }));
            field(fmt, 3, 2, c);
            field(fmt, 3, 2, c);
            if !encode {
                c.extend([W::I32Const(2), W::I32Mul]);
            }
            field(fmt, 1, 2, c);
            if encode {
                c.push(W::I32Const(0));
            } else {
                field(fmt, 6, 2, c);
            }
            c.extend([NIL, W::StructNew(fmt)]);
        }
        c.extend([
            W::LocalSet(5),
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
            W::LocalGet(6),
            cast(stream),
        ]);
        field(stream, 2, 1, c);
        c.extend([
            store(stream, 2),
            W::LocalGet(6),
            cast(stream),
            W::I32Const(if encode { LAW | ENCODE } else { LAW }),
            W::I32Const(MU),
            W::I32Const(0),
        ]);
        constant(ENC, "ULAW", l, c);
        c.extend([
            W::LocalGet(companded),
            eq.clone(),
            W::Select,
            W::I32Or,
            W::I32Const(BIG),
            W::I32Const(0),
        ]);
        field(fmt, 6, if encode { 2 } else { 5 }, c);
        c.extend([
            W::Select,
            W::I32Or,
            store(stream, FLAGS),
            W::LocalGet(6),
            W::Return,
            W::End,
        ]);
    }
    Ok(())
}

pub(in crate::wasm::bytecode::sampled) fn single(class: u32, c: &mut Code) {
    // A single byte cannot contain a complete input/output pair. The two
    // providers have different return conventions for this case.
    flag(class, LAW, c);
    c.extend([W::If(E), W::I32Const(-1), W::I32Const(0)]);
    flag(class, MU, c);
    c.extend([W::Select, W::Return, W::End]);
}

pub(in crate::wasm::bytecode::sampled) fn skip<T: Read + Seek>(
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    flag(class, LAW, c);
    c.push(W::If(E));
    field(class, 4, 0, c);
    flag(class, ENCODE, c);
    c.extend([
        W::If(BlockType::Result(J)),
        W::LocalGet(1),
        W::I64Const(2),
        W::I64Mul,
        W::Else,
        W::LocalGet(1),
        W::I64Const(2),
        W::I64DivS,
        W::End,
        call(B(AudioInputStream), "skip", "(J)J", l)?,
        W::LocalSet(1),
    ]);
    flag(class, ENCODE, c);
    c.extend([
        W::If(BlockType::Result(J)),
        W::LocalGet(1),
        W::I64Const(2),
        W::I64DivS,
        W::Else,
        W::LocalGet(1),
        W::I64Const(2),
        W::I64Mul,
        W::End,
        W::Return,
        W::End,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode::sampled) const READ_LOCALS: [ValType; 7] = [R, I, I, I, I, I, I];
// Locals of AudioInputStream.read(byte[], off, len).
const DST: u32 = 1;
const OFF: u32 = 2;
const LEN: u32 = 3;
const FRAME: u32 = 4;
const COUNT: u32 = 5;
const INDEX: u32 = 6;
const POS: u32 = 7;
const SAMPLE: u32 = 8;
const TEMP: u32 = 9;
const SEG: u32 = 10;
const MASK: u32 = 11;
const BIG_ENDIAN: u32 = 12;
const MULAW: u32 = 13;
const WANT: u32 = 14;
const CHUNK: i32 = 64;

pub(in crate::wasm::bytecode::sampled) fn read<T: Read + Seek>(
    class: u32,
    bytes: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    flag(class, LAW, c);
    c.extend([
        W::If(E),
        W::LocalGet(OFF),
        W::LocalGet(DST),
        cast(bytes),
        W::ArrayLen,
        W::I32GtU,
        W::LocalGet(LEN),
        W::LocalGet(DST),
        cast(bytes),
        W::ArrayLen,
        W::LocalGet(OFF),
        W::I32Sub,
        W::I32GtU,
        W::I32Or,
        W::If(E),
    ]);
    throw(Builtin::IndexOutOfBoundsException, l, c);
    c.push(W::End);
    c.extend([
        W::LocalGet(LEN),
        W::LocalGet(LEN),
        W::LocalGet(FRAME),
        W::I32RemS,
        W::I32Sub,
        W::LocalSet(LEN),
        W::LocalGet(OFF),
        W::LocalSet(POS),
    ]);
    flag(class, BIG, c);
    c.extend([W::I32Eqz, W::I32Eqz, W::LocalSet(BIG_ENDIAN)]);
    flag(class, MU, c);
    c.push(W::LocalSet(MULAW));
    let source_read = call(B(AudioInputStream), "read", READ, l)?;
    flag(class, ENCODE, c);
    c.extend([
        W::If(E),
        W::I32Const(CHUNK),
        W::ArrayNewDefault(bytes),
        W::LocalSet(TEMP),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(LEN),
        W::I32Eqz,
        W::BrIf(1),
        W::I32Const(CHUNK),
        W::LocalGet(LEN),
        W::I32Const(2),
        W::I32Mul,
        W::LocalGet(LEN),
        W::I32Const(CHUNK / 2),
        W::I32GeU,
        W::Select,
        W::LocalSet(WANT),
    ]);
    field(class, 4, 0, c);
    c.extend([
        W::LocalGet(TEMP),
        W::I32Const(0),
        W::LocalGet(WANT),
        source_read.clone(),
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::I32LeS,
        W::If(E),
        W::LocalGet(POS),
        W::LocalGet(OFF),
        W::I32Eq,
        W::If(E),
        W::LocalGet(COUNT),
        W::Return,
        W::End,
        W::Br(2),
        W::End,
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
    ]);
    encode(bytes, c);
    c.extend([
        W::LocalGet(INDEX),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(INDEX),
        W::LocalGet(POS),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(POS),
        W::LocalGet(LEN),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(LEN),
        W::Br(0),
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::Else,
    ]);
    // Decode in place. Compressed data occupies the second half of the
    // requested range so the output cannot overwrite unread samples.
    c.extend([
        W::LocalGet(LEN),
        W::I32Const(1),
        W::I32ShrU,
        W::LocalTee(WANT),
        W::LocalGet(OFF),
        W::I32Add,
        W::LocalSet(INDEX),
    ]);
    field(class, 4, 0, c);
    c.extend([
        W::LocalGet(DST),
        W::LocalGet(INDEX),
        W::LocalGet(WANT),
        source_read,
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::I32LtS,
        W::If(E),
        W::I32Const(-1),
        W::Return,
        W::End,
        W::Block(E),
        W::Loop(E),
        W::LocalGet(COUNT),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    decode(bytes, c);
    c.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::LocalGet(POS),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(POS),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(COUNT),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::LocalGet(POS),
        W::LocalGet(OFF),
        W::I32Sub,
        W::Return,
        W::End,
    ]);
    Ok(())
}

fn encode(bytes: u32, c: &mut Code) {
    for high in [true, false] {
        c.extend([
            W::LocalGet(TEMP),
            cast(bytes),
            W::LocalGet(INDEX),
            W::LocalGet(BIG_ENDIAN),
        ]);
        if high {
            c.push(W::I32Eqz);
        }
        c.extend([W::I32Add, W::ArrayGetU(bytes)]);
        if high {
            c.extend([W::I32Const(8), W::I32Shl]);
        }
    }
    // G.711 inversion pattern plus the sign bit.
    c.extend([
        W::I32Or,
        W::I32Extend16S,
        W::LocalSet(SAMPLE),
        W::I32Const(0x7f),
        W::I32Const(0x55),
        W::LocalGet(MULAW),
        W::Select,
        W::I32Const(128),
        W::I32Const(0),
        W::LocalGet(SAMPLE),
        W::I32Const(0),
        W::I32GeS,
        W::Select,
        W::I32Or,
        W::LocalSet(MASK),
    ]);
    // Preserve Java's signed short overflow for the mu-law bias near full scale.
    c.extend([
        W::LocalGet(SAMPLE),
        W::I32Const(0),
        W::I32LtS,
        W::If(INT),
        W::I32Const(0),
        W::LocalGet(SAMPLE),
        W::I32Sub,
        W::I32Const(0),
        W::I32Const(8),
        W::LocalGet(MULAW),
        W::Select,
        W::I32Sub,
        W::Else,
        W::LocalGet(SAMPLE),
        W::End,
        W::I32Const(132),
        W::I32Const(0),
        W::LocalGet(MULAW),
        W::Select,
        W::I32Add,
        W::I32Extend16S,
        W::LocalSet(SAMPLE),
    ]);
    // Segment zero includes all samples up to 255. Each larger segment
    // doubles the quantization interval.
    c.extend([
        W::I32Const(0),
        W::I32Const(24),
        W::LocalGet(SAMPLE),
        W::I32Clz,
        W::I32Sub,
        W::LocalGet(SAMPLE),
        W::I32Const(256),
        W::I32LtS,
        W::Select,
        W::LocalSet(SEG),
        W::LocalGet(DST),
        cast(bytes),
        W::LocalGet(POS),
        W::LocalGet(SEG),
        W::I32Const(4),
        W::I32Shl,
        W::LocalGet(SAMPLE),
        W::I32Const(4),
        W::LocalGet(SEG),
        W::I32Const(3),
        W::I32Add,
        W::LocalGet(SEG),
        W::LocalGet(MULAW),
        W::I32Or,
        W::I32Eqz,
        W::Select,
        W::I32ShrS,
        W::I32Const(15),
        W::I32And,
        W::I32Or,
        W::LocalGet(MASK),
        W::I32Xor,
        W::ArraySet(bytes),
    ]);
}

fn decode(bytes: u32, c: &mut Code) {
    // Normalize both laws to the same sign / exponent / mantissa layout.
    c.extend([
        W::LocalGet(DST),
        cast(bytes),
        W::LocalGet(INDEX),
        W::ArrayGetU(bytes),
        W::I32Const(0x7f),
        W::I32Const(0x55),
        W::LocalGet(MULAW),
        W::Select,
        W::I32Xor,
        W::LocalTee(MASK),
        W::I32Const(4),
        W::I32ShrU,
        W::I32Const(7),
        W::I32And,
        W::LocalSet(SEG),
        W::LocalGet(MASK),
        W::I32Const(15),
        W::I32And,
        W::LocalSet(SAMPLE),
        W::LocalGet(MULAW),
        W::If(INT),
        W::LocalGet(SAMPLE),
        W::I32Const(3),
        W::I32Shl,
        W::I32Const(132),
        W::I32Add,
        W::LocalGet(SEG),
        W::I32Shl,
        W::I32Const(132),
        W::I32Sub,
        W::Else,
        W::LocalGet(SAMPLE),
        W::I32Const(4),
        W::I32Shl,
        W::I32Const(264),
        W::I32Const(8),
        W::LocalGet(SEG),
        W::Select,
        W::I32Add,
        W::LocalGet(SEG),
        W::I32Const(1),
        W::I32Sub,
        W::I32Const(0),
        W::LocalGet(SEG),
        W::Select,
        W::I32Shl,
        W::End,
        W::LocalTee(SAMPLE),
        W::I32Const(0),
        W::LocalGet(SAMPLE),
        W::I32Sub,
        W::LocalGet(MASK),
        W::I32Const(128),
        W::I32And,
        W::Select,
        W::LocalSet(SAMPLE),
    ]);
    for high in [true, false] {
        c.extend([
            W::LocalGet(DST),
            cast(bytes),
            W::LocalGet(POS),
            W::LocalGet(BIG_ENDIAN),
        ]);
        if high {
            c.push(W::I32Eqz);
        }
        c.extend([W::I32Add, W::LocalGet(SAMPLE)]);
        if high {
            c.extend([W::I32Const(8), W::I32ShrU]);
        }
        c.push(W::ArraySet(bytes));
    }
}
