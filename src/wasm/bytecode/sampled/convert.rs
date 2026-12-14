//! PCM and G.711 stream adapters. Frames are transformed only when consumed.
use super::*;
pub(super) mod law;
pub(super) mod pcm;

// The adapter's flags indicate byte swapping and a sign-bit mask for each byte.
const FLAGS: u32 = 9;
const SWAP: i32 = 1 << 16;
fn is_pcm<T: Read + Seek>(local: u32, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    for encoding in &ENCODINGS[..2] {
        constant(ENC, encoding, l, c);
        c.extend([W::LocalGet(local), call(B(ENC), "equals", EQ, l)?]);
    }
    c.push(W::I32Or);
    Ok(())
}
pub(super) fn emit<T: Read + Seek>(
    n: &str,
    d: &str,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let format = d.starts_with("(Ljavax/sound/sampled/AudioFormat;");
    let convert = n == "getAudioInputStream";
    let fmt = l.builtin_instance(B(AudioFormat));
    let stream = l.builtin_instance(B(AudioInputStream));
    nonnull(0, l, c);
    nonnull(1, l, c);
    c.push(W::LocalGet(1));
    if convert {
        c.push(call(
            B(AudioInputStream),
            "getFormat",
            "()Ljavax/sound/sampled/AudioFormat;",
            l,
        )?);
    }
    c.push(W::LocalSet(2));
    field(fmt, 0, 2, c);
    c.push(W::LocalSet(3));
    if format {
        field(fmt, 0, 0, c);
    } else {
        c.push(W::LocalGet(0));
    }
    c.push(W::LocalSet(4));
    if format {
        c.extend([
            W::LocalGet(2),
            W::LocalGet(0),
            call(B(AudioFormat), "matches", MATCH, l)?,
        ]);
    } else {
        c.extend([
            W::LocalGet(3),
            W::LocalGet(4),
            call(B(ENC), "equals", EQ, l)?,
        ]);
    }
    c.extend([
        W::If(E),
        if convert {
            W::LocalGet(1)
        } else {
            W::I32Const(1)
        },
        W::Return,
        W::End,
    ]);
    law::conversion(format, convert, fmt, stream, l, c)?;
    is_pcm(3, l, c)?;
    is_pcm(4, l, c)?;
    c.push(W::I32And);
    field(fmt, 2, 2, c);
    c.extend([W::I32Const(8), W::I32Eq]);
    field(fmt, 2, 2, c);
    c.extend([W::I32Const(16), W::I32Eq]);
    field(fmt, 4, 2, c);
    c.extend([
        W::I32Const(1),
        W::I32And,
        W::I32Eqz,
        W::I32And,
        W::I32Or,
        W::I32And,
    ]);
    field(fmt, 4, 2, c);
    c.extend([W::I32Const(0), W::I32GtS, W::I32And]);
    if format {
        for i in 1..=5 {
            let float = matches!(i, 1 | 5);
            field(fmt, i, 0, c);
            field(fmt, i, 2, c);
            c.extend([if float { W::F32Eq } else { W::I32Eq }, W::I32And]);
        }
    }
    // Prefer the dedicated 8/16-bit PCM provider when it accepts this request.
    c.extend([W::I32Eqz, W::If(E)]);
    pcm::conversion(format, convert, fmt, stream, l, c)?;
    c.push(W::End);
    if !convert {
        c.push(W::I32Const(1));
        return Ok(vec![R, R, R, R, R, I, I]);
    }
    // Same-endian 16-bit sign-only requests change the metadata but pass
    // the bytes through unchanged in OpenJDK PCMtoPCMCodec.
    if format {
        c.push(W::LocalGet(0));
    } else {
        c.push(W::LocalGet(4));
        for i in 1..=6 {
            field(fmt, i, 2, c);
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
    ]);
    c.extend([W::LocalGet(6), cast(stream)]);
    field(fmt, 2, 2, c);
    c.extend([
        W::I32Const(8),
        W::I32Eq,
        W::If(BlockType::Result(I)),
        W::I32Const(128),
        W::Else,
    ]);
    field(fmt, 6, 2, c);
    field(fmt, 6, 5, c);
    c.extend([
        W::I32Ne,
        W::If(BlockType::Result(I)),
        W::I32Const(SWAP),
        W::LocalGet(3),
        W::LocalGet(4),
        call(B(ENC), "equals", EQ, l)?,
        W::If(BlockType::Result(I)),
        W::I32Const(0),
        W::Else,
    ]);
    field(fmt, 6, 5, c);
    c.extend([
        W::If(BlockType::Result(I)),
        W::I32Const(128),
        W::Else,
        W::I32Const(0x8000),
        W::End,
        W::End,
        W::I32Or,
        W::Else,
        W::I32Const(0),
        W::End,
        W::End,
        store(stream, FLAGS),
        W::LocalGet(6),
    ]);
    Ok(vec![R, R, R, R, R, I, I])
}
pub(super) fn apply(class: u32, bytes: u32, c: &mut Code) {
    // 1 destination, 2 original offset, 5 bytes returned, 6 index, 7 flags, 8 temporary byte.
    field(class, FLAGS, 0, c);
    c.extend([
        W::LocalTee(7),
        W::If(E),
        W::LocalGet(2),
        W::LocalSet(6),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(6),
        W::LocalGet(2),
        W::LocalGet(5),
        W::I32Add,
        W::I32GeU,
        W::BrIf(1),
    ]);
    let at = |delta| {
        [
            W::LocalGet(1),
            cast(bytes),
            W::LocalGet(6),
            W::I32Const(delta),
            W::I32Add,
        ]
    };
    c.extend(at(0));
    c.extend([
        W::ArrayGetU(bytes),
        W::LocalSet(8),
        W::LocalGet(7),
        W::I32Const(SWAP),
        W::I32And,
        W::If(E),
    ]);
    c.extend(at(0));
    c.extend(at(1));
    c.extend([
        W::ArrayGetU(bytes),
        W::LocalGet(7),
        W::I32Xor,
        W::ArraySet(bytes),
    ]);
    c.extend(at(1));
    c.extend([
        W::LocalGet(8),
        W::LocalGet(7),
        W::I32Const(8),
        W::I32ShrU,
        W::I32Xor,
        W::ArraySet(bytes),
        W::LocalGet(6),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(6),
        W::Else,
    ]);
    c.extend(at(0));
    c.extend([
        W::LocalGet(8),
        W::I32Const(128),
        W::I32Xor,
        W::ArraySet(bytes),
        W::LocalGet(6),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(6),
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
}
