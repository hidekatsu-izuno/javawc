//! SoundFont 2 RIFF metadata and patch lookup. Sample playback is independent
//! of this parser and requires no device to enumerate the bank.
use super::*;
use crate::wasm::archive_runtime::Import;
use wasm_encoder::{HeapType, RefType};

const DATA: u32 = 1;
const BANK: u32 = 4;
const POS: u32 = 5;
const END: u32 = 6;
const LIST_END: u32 = 7;
const CHUNK_END: u32 = 8;
const LIST: u32 = 9;
const ID: u32 = 10;
const SIZE: u32 = 11;
const LEN: u32 = 12;
const TEXT: u32 = 13;
const K: u32 = 14;
const TABLE: u32 = 15;
const ROW: u32 = 16;
const INDEX: u32 = 17;
const NUMBER: u32 = 18;
const PROGRAM: u32 = 19;
const KEY: u32 = 20;
const OFFSET: u32 = 21;
const SAMPLES: u32 = 22;
const SAMPLE_COUNT: u32 = 23;
const INSTRUMENTS: &str = "[Ljavax/sound/midi/Instrument;";
const RESOURCES: &str = "[Ljavax/sound/midi/SoundbankResource;";

pub(super) fn emit<T: Read + Seek>(
    m: Method,
    id: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let Method(_, (name, d, _, _)) = m;
    match name {
        "getSoundbank" => return parse(id, d, l, c),
        "getData" if m.0 == SfResource => {
            let format = Builtin::by_name("javax/sound/sampled/AudioFormat").unwrap();
            let input = Builtin::by_name("javax/sound/sampled/AudioInputStream").unwrap();
            let fmt = l.builtin_instance(format);
            let audio = l.builtin_instance(input);
            // Layers have no data. Each sample access gets its own stream cursor.
            field(id, 3, 0, c);
            c.extend([
                W::RefIsNull,
                W::If(E),
                NIL,
                W::Return,
                W::End,
                W::StructNewDefault(fmt),
                W::LocalTee(1),
            ]);
            field(id, 6, 0, c);
            c.extend([
                W::F32ConvertI32U,
                W::I32Const(16),
                W::I32Const(1),
                W::I32Const(1),
                W::I32Const(0),
                ctor(id, fmt, fmt, format, "(FIIZZ)V", l)?,
                W::StructNewDefault(audio),
                W::LocalTee(2),
            ]);
            for f in [3, 4, 5, 4] {
                field(id, f, 0, c);
            }
            c.extend([
                W::StructNew(l.builtin_instance(Builtin::ByteArrayInputStream)),
                W::LocalGet(1),
            ]);
            field(id, 5, 0, c);
            field(id, 4, 0, c);
            // SF2Sample supplies the byte capacity as its AudioInputStream frame length.
            c.extend([
                W::I32Sub,
                W::I64ExtendI32U,
                ctor(
                    id,
                    audio,
                    audio,
                    input,
                    "(Ljava/io/InputStream;Ljavax/sound/sampled/AudioFormat;J)V",
                    l,
                )?,
                W::LocalGet(2),
            ]);
            return Ok(vec![R, R]);
        }
        "getData" => c.push(NIL),
        "getInstrument" => {
            nonnull(1, l, c);
            let a = l.classes.load(INSTRUMENTS)?;
            let patch = l.classes.load_builtin(B(Patch));
            let drum = l.classes.load_builtin(B(SfDrumPatch));
            let inst = l.classes.load_builtin(B(Instrument));
            field(id, 4, 0, c);
            c.extend([
                W::LocalSet(2),
                W::Block(E),
                W::Loop(E),
                W::LocalGet(3),
                W::LocalGet(2),
                cast(a),
                W::ArrayLen,
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(2),
                cast(a),
                W::LocalGet(3),
                W::ArrayGet(a),
                W::LocalSet(4),
            ]);
            field(inst, 3, 4, c);
            c.push(W::LocalSet(5));
            for v in [1, 5] {
                c.extend([W::LocalGet(v), W::RefTestNonNull(HeapType::Concrete(drum))]);
            }
            c.push(W::I32Eq);
            for (i, n) in ["getBank", "getProgram"].into_iter().enumerate() {
                field(patch, i as u32, 5, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(call(B(Patch), n, "()I", l)?),
                    W::I32Eq,
                    W::I32And,
                ]);
            }
            c.extend([W::If(E), W::LocalGet(4), W::Return, W::End]);
            advance(3, 1, c);
            c.extend([W::Br(0), W::End, W::End, NIL]);
            return Ok(vec![R, I, R, R]);
        }
        "getInstruments" | "getResources" => {
            let (f, arr) = if name == "getInstruments" {
                (4, INSTRUMENTS)
            } else {
                (5, RESOURCES)
            };
            let a = l.classes.load(arr)?;
            field(id, f, 0, c);
            c.extend([
                W::LocalTee(1),
                cast(a),
                W::ArrayLen,
                W::LocalTee(2),
                W::ArrayNewDefault(a),
                W::LocalTee(3),
                cast(a),
                W::I32Const(0),
                W::LocalGet(1),
                cast(a),
                W::I32Const(0),
                W::LocalGet(2),
                copy(a),
                W::LocalGet(3),
            ]);
            return Ok(vec![R, I, R]);
        }
        _ => field(
            id,
            match name {
                "getName" => 0,
                "getVersion" => 1,
                "getVendor" => 2,
                "getDescription" => 3,
                _ => unreachable!(),
            },
            0,
            c,
        ),
    }
    Ok(vec![])
}
fn copy(a: u32) -> W<'static> {
    W::ArrayCopy {
        array_type_index_src: a,
        array_type_index_dst: a,
    }
}
fn advance(local: u32, n: i32, c: &mut Code) {
    c.extend([
        W::LocalGet(local),
        W::I32Const(n),
        W::I32Add,
        W::LocalSet(local),
    ]);
}
fn uint(bytes: u32, offset: i32, width: i32, c: &mut Code) {
    for i in 0..width {
        c.extend([
            W::LocalGet(DATA),
            cast(bytes),
            W::LocalGet(POS),
            W::I32Const(offset + i),
            W::I32Add,
            W::ArrayGetU(bytes),
        ]);
        if i > 0 {
            c.extend([W::I32Const(i * 8), W::I32Shl, W::I32Or]);
        }
    }
}
fn tag(name: &[u8; 4]) -> W<'static> {
    W::I32Const(i32::from_le_bytes(*name))
}
fn begin<T: Read + Seek>(bytes: u32, parent: u32, end: u32, l: &mut Linker<T>, c: &mut Code) {
    c.extend([
        W::Block(E),
        W::Loop(E),
        W::LocalGet(POS),
        W::LocalGet(parent),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(parent),
        W::LocalGet(POS),
        W::I32Sub,
        W::I32Const(8),
        W::I32LtU,
    ]);
    check(INVALID, l, c);
    uint(bytes, 0, 4, c);
    c.push(W::LocalSet(ID));
    uint(bytes, 4, 4, c);
    c.push(W::LocalSet(SIZE));
    advance(POS, 8, c);
    c.extend([
        W::LocalGet(SIZE),
        W::LocalGet(parent),
        W::LocalGet(POS),
        W::I32Sub,
        W::I32GtU,
    ]);
    check(INVALID, l, c);
    c.extend([
        W::LocalGet(POS),
        W::LocalGet(SIZE),
        W::I32Add,
        W::LocalSet(end),
    ]);
}
fn next(end: u32, c: &mut Code) {
    // RIFF chunk sizes exclude the optional even-byte padding.
    c.extend([
        W::LocalGet(end),
        W::LocalGet(end),
        W::I32Const(1),
        W::I32And,
        W::I32Add,
        W::LocalSet(POS),
        W::Br(0),
        W::End,
        W::End,
    ]);
}
fn label<T: Read + Seek>(a: u32, bound: W<'static>, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    let chars = l.classes.load("[C")?;
    c.extend([
        W::I32Const(0),
        W::LocalSet(LEN),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(LEN),
        bound,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(DATA),
        cast(a),
        W::LocalGet(POS),
        W::LocalGet(LEN),
        W::I32Add,
        W::ArrayGetU(a),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    advance(LEN, 1, c);
    c.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(LEN),
        W::ArrayNewDefault(chars),
        W::LocalSet(TEXT),
        W::I32Const(0),
        W::LocalSet(K),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(K),
        W::LocalGet(LEN),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(TEXT),
        cast(chars),
        W::LocalGet(K),
        W::LocalGet(DATA),
        cast(a),
        W::LocalGet(POS),
        W::LocalGet(K),
        W::I32Add,
        W::ArrayGetU(a),
        W::LocalTee(NUMBER),
        W::I32Const(128),
        W::I32GeU,
        W::If(BlockType::Result(I)),
        W::I32Const(0xfffd),
        W::Else,
        W::LocalGet(NUMBER),
        W::End,
        W::ArraySet(chars),
    ]);
    advance(K, 1, c);
    c.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TEXT),
        cast(chars),
        W::StructNew(l.runtime_string()),
    ]);
    Ok(())
}
fn parse<T: Read + Seek>(
    id: u32,
    d: &str,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let stream = d.starts_with("(Ljava/io/InputStream;");
    let a = l.classes.load("[B")?;
    let bank = l.builtin_instance(B(SfBank));
    smf::source(id, d.starts_with("(Ljava/io/File;"), stream, l, c)?;
    if stream {
        c.extend([
            W::LocalGet(0),
            W::I32Const(512),
            W::Call(call(Builtin::InputStream, "mark", "(I)V", l)?),
        ]);
    }
    super::super::documents::read_stream(0, DATA, false, l, c)?;
    c.extend([
        W::LocalGet(DATA),
        cast(a),
        W::Call(l.import(Import::StreamBufferBytes)),
        W::LocalSet(DATA),
    ]);
    if !stream {
        c.extend([
            W::LocalGet(0),
            W::Call(call(Builtin::InputStream, "close", "()V", l)?),
        ]);
    }
    // Like RIFFReader, skip leading padding. A partial RIFF header is an
    // I/O error, while an unknown file type leaves the stream reset.
    c.extend([
        W::Block(E),
        W::LocalGet(DATA),
        cast(a),
        W::ArrayLen,
        W::LocalSet(LEN),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(POS),
        W::LocalGet(LEN),
        W::I32GeU,
        W::BrIf(2),
    ]);
    uint(a, 0, 1, c);
    c.push(W::BrIf(1));
    advance(POS, 1, c);
    c.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(LEN),
        W::LocalGet(POS),
        W::I32Sub,
        W::LocalTee(LEN),
        W::I32Const(8),
        W::I32LtU,
    ]);
    check(Builtin::EOFException, l, c);
    uint(a, 0, 4, c);
    c.extend([
        tag(b"RIFF"),
        W::I32Ne,
        W::BrIf(0),
        W::LocalGet(LEN),
        W::I32Const(12),
        W::I32LtU,
    ]);
    check(Builtin::EOFException, l, c);
    uint(a, 8, 4, c);
    c.extend([tag(b"sfbk"), W::I32Ne, W::BrIf(0)]);
    uint(a, 4, 4, c);
    c.extend([
        W::LocalTee(END),
        W::I32Const(4),
        W::I32LtU,
        W::BrIf(0),
        W::LocalGet(END),
        W::LocalGet(LEN),
        W::I32Const(8),
        W::I32Sub,
        W::I32GtU,
    ]);
    check(Builtin::EOFException, l, c);
    c.extend([
        W::LocalGet(END),
        W::LocalGet(POS),
        W::I32Add,
        W::LocalSet(END),
    ]);
    advance(END, 8, c);
    advance(POS, 12, c);
    c.extend([
        W::Call(word("untitled", l)),
        W::Call(word("2.1", l)),
        NIL,
        NIL,
        W::I32Const(0),
        W::ArrayNewDefault(l.classes.load(INSTRUMENTS)?),
        W::I32Const(0),
        W::ArrayNewDefault(l.classes.load(RESOURCES)?),
        W::StructNew(bank),
        W::LocalSet(BANK),
    ]);
    begin(a, END, LIST_END, l, c);
    c.extend([
        W::LocalGet(ID),
        tag(b"LIST"),
        W::I32Eq,
        W::If(E),
        W::LocalGet(SIZE),
        W::I32Const(4),
        W::I32LtU,
    ]);
    check(INVALID, l, c);
    uint(a, 0, 4, c);
    c.push(W::LocalSet(LIST));
    advance(POS, 4, c);
    begin(a, LIST_END, CHUNK_END, l, c);
    c.extend([
        W::LocalGet(LIST),
        tag(b"sdta"),
        W::I32Eq,
        W::LocalGet(ID),
        tag(b"smpl"),
        W::I32Eq,
        W::I32And,
        W::If(E),
        W::LocalGet(POS),
        W::LocalSet(SAMPLES),
        W::LocalGet(SIZE),
        W::I32Const(1),
        W::I32ShrU,
        W::LocalSet(SAMPLE_COUNT),
        W::End,
    ]);
    c.extend([W::LocalGet(LIST), tag(b"INFO"), W::I32Eq, W::If(E)]);
    for (f, key) in [b"INAM", b"ifil", b"IENG", b"ICMT"].into_iter().enumerate() {
        c.extend([
            W::LocalGet(ID),
            tag(key),
            W::I32Eq,
            W::If(E),
            W::LocalGet(BANK),
            cast(bank),
        ]);
        if key == b"ifil" {
            c.extend([W::LocalGet(SIZE), W::I32Const(4), W::I32LtU]);
            check(INVALID, l, c);
            let value = static_call(id, Builtin::String, "valueOf", "(I)Ljava/lang/String;", l)?;
            uint(a, 0, 2, c);
            c.extend([W::Call(value), W::Call(word(".", l))]);
            uint(a, 2, 2, c);
            c.extend([W::Call(value), W::Call(l.concatenate_strings(3))]);
        } else {
            label(a, W::LocalGet(SIZE), l, c)?;
        }
        c.extend([put(bank, f as u32), W::End]);
    }
    c.extend([W::End, W::LocalGet(LIST), tag(b"pdta"), W::I32Eq, W::If(E)]);
    for (key, width) in [(b"phdr", 38), (b"inst", 22), (b"shdr", 46)] {
        c.extend([W::LocalGet(ID), tag(key), W::I32Eq, W::If(E)]);
        table(a, bank, width, l, c)?;
        c.push(W::End);
    }
    c.push(W::End);
    next(CHUNK_END, c);
    c.push(W::End);
    next(LIST_END, c);
    c.extend([W::LocalGet(BANK), W::Return, W::End]);
    if stream {
        c.extend([
            W::LocalGet(0),
            W::Call(call(Builtin::InputStream, "reset", "()V", l)?),
        ]);
    }
    let msg = W::Call(word("cannot get soundbank from stream", l));
    super::super::exceptions::throw_new_with_message(l.exception(INVALID), msg, c);
    Ok(vec![
        R,
        ValType::Ref(RefType::EXTERNREF),
        I,
        R,
        I,
        I,
        I,
        I,
        I,
        I,
        I,
        I,
        R,
        I,
        R,
        I,
        I,
        I,
        I,
        I,
        I,
        I,
        I,
    ])
}
// Preset, layer and sample tables end in a mandatory sentinel record.
fn table<T: Read + Seek>(
    bytes: u32,
    bank: u32,
    width: i32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    let presets = width == 38;
    let f = if presets { 4 } else { 5 };
    let a = l
        .classes
        .load(if presets { INSTRUMENTS } else { RESOURCES })?;
    c.extend([
        W::LocalGet(SIZE),
        W::I32Const(width),
        W::I32RemU,
        W::LocalGet(SIZE),
        W::I32Eqz,
        W::I32Or,
    ]);
    check(INVALID, l, c);
    field(bank, f, BANK, c);
    c.extend([
        cast(a),
        W::ArrayLen,
        W::LocalTee(OFFSET),
        W::LocalGet(SIZE),
        W::I32Const(width),
        W::I32DivU,
        W::I32Add,
        W::I32Const(1),
        W::I32Sub,
        W::ArrayNewDefault(a),
        W::LocalTee(TABLE),
        cast(a),
        W::I32Const(0),
    ]);
    field(bank, f, BANK, c);
    c.extend([
        cast(a),
        W::I32Const(0),
        W::LocalGet(OFFSET),
        copy(a),
        W::LocalGet(BANK),
        cast(bank),
        W::LocalGet(TABLE),
        put(bank, f),
        W::LocalGet(OFFSET),
        W::LocalSet(ROW),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(ROW),
        W::LocalGet(TABLE),
        cast(a),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ROW),
        W::LocalSet(INDEX),
    ]);
    if presets {
        let inst = l.builtin_instance(B(SfInstrument));
        uint(bytes, 22, 2, c);
        c.push(W::LocalSet(NUMBER));
        uint(bytes, 20, 2, c);
        c.extend([
            W::LocalSet(PROGRAM),
            W::LocalGet(NUMBER),
            W::I32Const(14),
            W::I32Shl,
            W::LocalGet(PROGRAM),
            W::I32Add,
            W::LocalSet(KEY),
        ]);
        // Insert after equal keys. ModelPatch puts percussion after melodic banks.
        c.extend([
            W::Block(E),
            W::Loop(E),
            W::LocalGet(INDEX),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(TABLE),
            cast(a),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Sub,
            W::ArrayGet(a),
            cast(inst),
            W::StructGet {
                struct_type_index: inst,
                field_index: 4,
            },
            W::LocalGet(KEY),
            W::I32LeU,
            W::BrIf(1),
        ]);
        advance(INDEX, -1, c);
        c.extend([
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(TABLE),
            cast(a),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalGet(TABLE),
            cast(a),
            W::LocalGet(INDEX),
            W::LocalGet(ROW),
            W::LocalGet(INDEX),
            W::I32Sub,
            copy(a),
        ]);
    }
    c.extend([
        W::LocalGet(TABLE),
        cast(a),
        W::LocalGet(INDEX),
        W::LocalGet(BANK),
    ]);
    label(bytes, W::I32Const(20), l, c)?;
    if presets {
        uint(bytes, 22, 2, c);
        c.extend([
            W::LocalTee(NUMBER),
            W::I32Const(128),
            W::I32Eq,
            W::If(BlockType::Result(R)),
            W::I32Const(0),
            W::LocalGet(PROGRAM),
            W::StructNew(l.builtin_instance(B(SfDrumPatch))),
            W::Else,
            W::LocalGet(NUMBER),
            W::I32Const(7),
            W::I32Shl,
            W::LocalGet(PROGRAM),
            W::StructNew(l.builtin_instance(B(Patch))),
            W::End,
            W::LocalSet(TEXT),
            NIL,
            W::LocalGet(TEXT),
            W::LocalGet(KEY),
            W::StructNew(l.builtin_instance(B(SfInstrument))),
        ]);
    } else {
        if width == 46 {
            let audio = l.classes.load("javax/sound/sampled/AudioInputStream")?;
            c.extend([W::Call(l.class_mirror(audio).1), W::LocalGet(DATA)]);
            for (offset, slot) in [(20, NUMBER), (24, PROGRAM)] {
                uint(bytes, offset, 4, c);
                c.extend([W::LocalTee(slot), W::LocalGet(SAMPLE_COUNT), W::I32GtU]);
                check(INVALID, l, c);
                c.extend([
                    W::LocalGet(SAMPLES),
                    W::LocalGet(slot),
                    W::I32Const(1),
                    W::I32Shl,
                    W::I32Add,
                ]);
            }
            c.extend([W::LocalGet(NUMBER), W::LocalGet(PROGRAM), W::I32GtU]);
            check(INVALID, l, c);
            uint(bytes, 36, 4, c);
        } else {
            c.extend([NIL, NIL, W::I32Const(0), W::I32Const(0), W::I32Const(0)]);
        }
        c.push(W::StructNew(l.builtin_instance(B(SfResource))));
    }
    c.push(W::ArraySet(a));
    advance(POS, width, c);
    advance(ROW, 1, c);
    c.extend([W::Br(0), W::End, W::End]);
    Ok(())
}
