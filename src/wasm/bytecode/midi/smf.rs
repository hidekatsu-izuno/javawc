//! Read Standard MIDI Files into the same WasmGC objects used by MidiSystem.write.
use super::*;
use crate::wasm::archive_runtime::Import;
const DATA: u32 = 1;
const FORMAT: u32 = 4;
const DIVISION: u32 = 5;
const RESOLUTION: u32 = 6;
const TRACKS: u32 = 7;
const POS: u32 = 8;
const RESULT: u32 = 9;
const CURRENT: u32 = 10;
const END: u32 = 11;
const STATUS: u32 = 12;
const TICK: u32 = 13;
const DELTA: u32 = 14;
const LENGTH: u32 = 15;
const PACKET: u32 = 16;

pub(super) fn read<T: Read + Seek>(
    m: Method,
    id: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let Method(_, (name, d, _, _)) = m;
    let info = name == "getMidiFileFormat";
    let file = d.starts_with("(Ljava/io/File;");
    let stream = d.starts_with("(Ljava/io/InputStream;");
    let bytes = l.classes.load("[B")?;
    let mut locals = vec![
        R,
        ValType::Ref(wasm_encoder::RefType::EXTERNREF),
        I,
        I,
        I,
        I,
        I,
        I,
        R,
    ];
    source(id, file, stream, l, c)?;
    if info && stream {
        c.extend([
            W::LocalGet(0),
            W::I32Const(14),
            W::Call(call(Builtin::InputStream, "mark", "(I)V", l)?),
        ]);
    }
    if info && !file {
        // Only consume the fixed header of a caller-owned stream.
        c.extend([
            W::I32Const(14),
            W::ArrayNewDefault(bytes),
            W::LocalSet(DATA),
            W::Block(E),
            W::Loop(E),
            W::LocalGet(3),
            W::I32Const(14),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(0),
            W::Call(call(Builtin::InputStream, "read", "()I", l)?),
            W::LocalTee(FORMAT),
            W::I32Const(0),
            W::I32LtS,
            W::BrIf(1),
            W::LocalGet(DATA),
            cast(bytes),
            W::LocalGet(3),
            W::LocalGet(FORMAT),
            W::ArraySet(bytes),
            W::LocalGet(3),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(3),
            W::Br(0),
            W::End,
            W::End,
        ]);
    } else {
        super::super::documents::read_stream(0, DATA, false, l, c)?;
        c.extend([
            W::LocalGet(DATA),
            cast(bytes),
            W::Call(l.import(Import::StreamBufferBytes)),
            W::LocalSet(DATA),
        ]);
    }
    if !stream || info {
        c.extend([
            W::LocalGet(0),
            W::Call(call(
                Builtin::InputStream,
                if stream { "reset" } else { "close" },
                "()V",
                l,
            )?),
        ]);
    }
    if info && !file {
        c.extend([W::LocalGet(3), W::I32Const(14), W::I32LtU]);
        check(Builtin::EOFException, l, c);
    }
    c.extend([
        W::LocalGet(DATA),
        cast(bytes),
        W::Call(l.import(Import::MidiHeader)),
        W::LocalSet(POS),
        W::LocalSet(TRACKS),
        W::LocalSet(RESOLUTION),
        W::LocalSet(DIVISION),
        W::LocalTee(FORMAT),
        W::I32Const(0),
        W::I32LtS,
    ]);
    check(INVALID, l, c);
    let ty = B(if info { MidiFileFormat } else { Sequence });
    let out = l.builtin_instance(ty);
    if !info {
        c.extend([W::LocalGet(FORMAT), W::I32Const(1), W::I32GtU]);
        check(INVALID, l, c);
    }
    c.extend([W::StructNewDefault(out), W::LocalTee(RESULT)]);
    if info {
        c.push(W::LocalGet(FORMAT));
    }
    c.extend([
        W::LocalGet(DIVISION),
        W::F32ReinterpretI32,
        W::LocalGet(RESOLUTION),
    ]);
    if info {
        if file {
            c.extend([W::LocalGet(DATA), cast(bytes), W::ArrayLen]);
        } else {
            c.push(W::I32Const(-1));
        }
        c.extend([
            W::I64Const(-1),
            ctor(id, out, out, ty, "(IFIIJ)V", l)?,
            W::LocalGet(RESULT),
        ]);
        return Ok(locals);
    }
    locals.extend([R, I, I, J, I, I, R]);
    c.extend([
        ctor(id, out, out, ty, "(FI)V", l)?,
        W::Block(E),
        W::Loop(E),
        W::LocalGet(TRACKS),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(DATA),
        cast(bytes),
        W::LocalGet(POS),
        W::Call(l.import(Import::MidiTrack)),
        W::LocalSet(END),
        W::LocalTee(POS),
        W::I32Const(0),
        W::I32LtS,
    ]);
    check(INVALID, l, c);
    c.extend([
        W::LocalGet(RESULT),
        W::Call(call(ty, "createTrack", "()Ljavax/sound/midi/Track;", l)?),
        W::LocalSet(CURRENT),
        W::I32Const(0),
        W::LocalSet(STATUS),
        W::I64Const(0),
        W::LocalSet(TICK),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(POS),
        W::LocalGet(END),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(DATA),
        cast(bytes),
        W::LocalGet(POS),
        W::LocalGet(END),
        W::LocalGet(STATUS),
        W::Call(l.import(Import::MidiPacket)),
        W::LocalSet(PACKET),
        W::LocalSet(LENGTH),
        W::LocalSet(STATUS),
        W::LocalSet(DELTA),
        W::LocalTee(POS),
        W::I32Const(0),
        W::I32LtS,
    ]);
    check(INVALID, l, c);
    c.extend([
        W::LocalGet(TICK),
        W::LocalGet(DELTA),
        W::I64ExtendI32U,
        W::I64Add,
        W::LocalSet(TICK),
        W::LocalGet(CURRENT),
        W::LocalGet(STATUS),
        W::I32Const(255),
        W::I32Eq,
        W::If(BlockType::Result(R)),
    ]);
    for k in [MetaMessage, SysexMessage, ShortMessage] {
        c.extend([
            W::LocalGet(PACKET),
            W::LocalGet(PACKET),
            cast(bytes),
            W::ArrayLen,
        ]);
        if k == MetaMessage {
            c.push(W::LocalGet(LENGTH));
        }
        c.push(W::StructNew(l.builtin_instance(B(k))));
        match k {
            MetaMessage => c.extend([
                W::Else,
                W::LocalGet(STATUS),
                W::I32Const(240),
                W::I32GeU,
                W::If(BlockType::Result(R)),
            ]),
            SysexMessage => c.push(W::Else),
            _ => c.extend([W::End, W::End]),
        }
    }
    c.extend([
        W::LocalGet(TICK),
        W::StructNew(l.builtin_instance(B(MidiEvent))),
        W::Call(call(B(Track), "add", "(Ljavax/sound/midi/MidiEvent;)Z", l)?),
        W::Drop,
        W::LocalGet(STATUS),
        W::I32Const(255),
        W::I32Eq,
        W::If(E),
        W::LocalGet(PACKET),
        cast(bytes),
        W::I32Const(1),
        W::ArrayGetU(bytes),
        W::I32Const(47),
        W::I32Eq,
        W::BrIf(2),
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(END),
        W::LocalSet(POS),
        W::LocalGet(TRACKS),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(TRACKS),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(RESULT),
    ]);
    Ok(locals)
}

pub(super) fn source<T: Read + Seek>(
    id: u32,
    file: bool,
    stream: bool,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    nonnull(0, l, c);
    if file {
        let ty = Builtin::by_name("java/io/FileInputStream").unwrap();
        let src = l.builtin_instance(ty);
        c.extend([
            W::StructNewDefault(src),
            W::LocalTee(DATA),
            W::LocalGet(0),
            ctor(id, src, src, ty, "(Ljava/io/File;)V", l)?,
            W::LocalGet(DATA),
            W::LocalSet(0),
        ]);
    } else if !stream {
        c.extend([
            W::LocalGet(0),
            W::Call(call(
                Builtin::by_name("java/net/URL").unwrap(),
                "openStream",
                "()Ljava/io/InputStream;",
                l,
            )?),
            W::LocalSet(0),
        ]);
    }
    Ok(())
}
