//! Standard MIDI File type 0/1 writer. Track chunks are buffered independently
//! to determine their length without seeking on the application's stream.
use super::super::exceptions;
use super::*;
const STREAM: &str = "(Ljavax/sound/midi/Sequence;ILjava/io/OutputStream;)I";
const HEADER: u32 = 3;
const CHUNK: u32 = 4;
const TRACKS: u32 = 5;
const TRACK: u32 = 6;
const EVENT: u32 = 7;
const PACKET: u32 = 8;
const TRACK_INDEX: u32 = 9;
const EVENT_INDEX: u32 = 10;
const STATUS: u32 = 11;
const RUNNING: u32 = 12;
const TICK: u32 = 13;
const DELTA: u32 = 14;
const INT: u32 = 15;
const RESULT: u32 = 16;

fn be(count: u32, byte: u32, c: &mut Code) {
    c.push(W::LocalSet(INT));
    for shift in (0..count).rev() {
        c.extend([
            W::LocalGet(HEADER),
            W::LocalGet(INT),
            W::I32Const(8 * shift as i32),
            W::I32ShrU,
            W::Call(byte),
        ]);
    }
}
fn variable(byte: u32, c: &mut Code) {
    // MIDI VLQ stores the most significant non-zero group first.
    for group in (0..10).rev() {
        let shift = group * 7;
        c.extend([
            W::LocalGet(DELTA),
            W::I64Const(shift),
            W::I64ShrU,
            W::I32WrapI64,
            W::LocalSet(INT),
        ]);
        if shift > 0 {
            c.extend([
                W::LocalGet(DELTA),
                W::I64Const(shift),
                W::I64ShrU,
                W::I64Eqz,
                W::I32Eqz,
                W::If(E),
            ]);
        }
        c.extend([
            W::LocalGet(CHUNK),
            W::LocalGet(INT),
            W::I32Const(127),
            W::I32And,
            W::I32Const(if shift > 0 { 128 } else { 0 }),
            W::I32Or,
            W::Call(byte),
        ]);
        if shift > 0 {
            c.push(W::End);
        }
    }
}
pub(super) fn emit<T: Read + Seek>(
    m: Method,
    id: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    nonnull(0, l, c);
    nonnull(2, l, c);
    if m.1.1 != STREAM {
        let file = Builtin::by_name("java/io/FileOutputStream").unwrap();
        let stream = l.builtin_instance(file);
        let close = call(file, "close", "()V", l)?;
        c.extend([
            W::StructNewDefault(stream),
            W::LocalTee(3),
            W::LocalGet(2),
            ctor(id, stream, stream, file, "(Ljava/io/File;)V", l)?,
        ]);
        exceptions::open_catch(c);
        c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(3),
            W::Call(static_call(id, B(MidiSystem), "write", STREAM, l)?),
            W::LocalSet(4),
            W::LocalGet(3),
            W::Call(close),
            W::LocalGet(4),
            W::Return,
        ]);
        exceptions::close_catch(c);
        c.extend([
            W::LocalSet(5),
            W::LocalGet(3),
            W::Call(close),
            W::LocalGet(5),
            W::Throw(exceptions::TAG),
        ]);
        return Ok(vec![R, I, R]);
    }
    let output = Builtin::by_name("java/io/ByteArrayOutputStream").unwrap();
    let stream = l.builtin_instance(output);
    let byte = call(output, "write", "(I)V", l)?;
    let write_to = call(output, "writeTo", "(Ljava/io/OutputStream;)V", l)?;
    let size = call(output, "size", "()I", l)?;
    let bytes = l.classes.load("[B")?;
    let tracks = l.classes.load("[Ljavax/sound/midi/Track;")?;
    c.extend([
        W::LocalGet(0),
        W::Call(call(
            B(Sequence),
            "getTracks",
            "()[Ljavax/sound/midi/Track;",
            l,
        )?),
        W::LocalTee(TRACKS),
        cast(tracks),
        W::ArrayLen,
        W::I32Eqz,
        W::LocalGet(1),
        W::I32Const(1),
        W::I32GtU,
        W::I32Or,
        W::LocalGet(1),
        W::I32Eqz,
        W::LocalGet(TRACKS),
        cast(tracks),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Ne,
        W::I32And,
        W::I32Or,
    ]);
    check(Builtin::IllegalArgumentException, l, c);
    for local in [HEADER, CHUNK] {
        c.extend([
            W::StructNewDefault(stream),
            W::LocalTee(local),
            ctor(id, stream, stream, output, "()V", l)?,
        ]);
    }
    c.push(W::I32Const(i32::from_be_bytes(*b"MThd")));
    be(4, byte, c);
    c.push(W::I32Const(6));
    be(4, byte, c);
    c.push(W::LocalGet(1));
    be(2, byte, c);
    c.extend([W::LocalGet(TRACKS), cast(tracks), W::ArrayLen]);
    be(2, byte, c);
    c.extend([
        W::LocalGet(0),
        W::Call(call(B(Sequence), "getResolution", "()I", l)?),
        W::LocalSet(INT),
    ]);
    let division = call(B(Sequence), "getDivisionType", "()F", l)?;
    for (rate, count) in [(24f32, 24), (25., 25), (29.97, 29), (30., 30)] {
        c.extend([
            W::LocalGet(0),
            W::Call(division),
            W::F32Const(rate.into()),
            W::F32Eq,
            W::If(E),
            W::LocalGet(INT),
            W::I32Const(255),
            W::I32And,
            W::I32Const(-count << 8),
            W::I32Or,
            W::LocalSet(INT),
            W::End,
        ]);
    }
    c.push(W::LocalGet(INT));
    be(2, byte, c);
    c.extend([
        W::Block(E),
        W::Loop(E),
        W::LocalGet(TRACK_INDEX),
        W::LocalGet(TRACKS),
        cast(tracks),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(TRACKS),
        cast(tracks),
        W::LocalGet(TRACK_INDEX),
        W::ArrayGet(tracks),
        W::LocalSet(TRACK),
        W::LocalGet(CHUNK),
        W::Call(call(output, "reset", "()V", l)?),
        W::I32Const(0),
        W::LocalSet(EVENT_INDEX),
        W::I32Const(-1),
        W::LocalSet(RUNNING),
        W::I64Const(0),
        W::LocalSet(TICK),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(EVENT_INDEX),
        W::LocalGet(TRACK),
        W::Call(call(B(Track), "size", "()I", l)?),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(TRACK),
        W::LocalGet(EVENT_INDEX),
        W::Call(call(B(Track), "get", "(I)Ljavax/sound/midi/MidiEvent;", l)?),
        W::LocalTee(EVENT),
        W::Call(call(B(MidiEvent), "getTick", "()J", l)?),
        W::LocalGet(TICK),
        W::I64Sub,
        W::LocalSet(DELTA),
        W::LocalGet(EVENT),
        W::Call(call(B(MidiEvent), "getTick", "()J", l)?),
        W::LocalSet(TICK),
        W::LocalGet(EVENT_INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(EVENT_INDEX),
        W::LocalGet(EVENT),
        W::Call(call(
            B(MidiEvent),
            "getMessage",
            "()Ljavax/sound/midi/MidiMessage;",
            l,
        )?),
        W::LocalSet(PACKET),
    ]);
    nonnull(PACKET, l, c);
    c.extend([
        W::LocalGet(PACKET),
        W::Call(call(B(MidiMessage), "getMessage", "()[B", l)?),
        W::LocalTee(PACKET),
        cast(bytes),
        W::ArrayLen,
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(PACKET),
        cast(bytes),
        W::I32Const(0),
        W::ArrayGetU(bytes),
        W::LocalTee(STATUS),
        W::I32Const(240),
        W::I32GtU,
        W::LocalGet(STATUS),
        W::I32Const(247),
        W::I32Ne,
        W::I32And,
        W::LocalGet(STATUS),
        W::I32Const(255),
        W::I32Ne,
        W::I32And,
        W::BrIf(0),
    ]);
    variable(byte, c);
    c.extend([
        W::LocalGet(STATUS),
        W::LocalGet(RUNNING),
        W::I32Ne,
        W::LocalGet(STATUS),
        W::I32Const(240),
        W::I32GeU,
        W::I32Or,
        W::If(E),
        W::LocalGet(CHUNK),
        W::LocalGet(STATUS),
        W::Call(byte),
        W::LocalGet(STATUS),
        W::LocalSet(RUNNING),
        W::End,
        W::LocalGet(STATUS),
        W::I32Const(240),
        W::I32Eq,
        W::LocalGet(STATUS),
        W::I32Const(247),
        W::I32Eq,
        W::I32Or,
        W::If(E),
        W::LocalGet(PACKET),
        cast(bytes),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Sub,
        W::I64ExtendI32U,
        W::LocalSet(DELTA),
    ]);
    variable(byte, c);
    c.extend([
        W::End,
        W::LocalGet(CHUNK),
        W::LocalGet(PACKET),
        W::I32Const(1),
        W::LocalGet(PACKET),
        cast(bytes),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Sub,
        W::Call(call(output, "write", "([BII)V", l)?),
        W::Br(0),
        W::End,
        W::End,
    ]);
    c.push(W::I32Const(i32::from_be_bytes(*b"MTrk")));
    be(4, byte, c);
    c.extend([W::LocalGet(CHUNK), W::Call(size)]);
    be(4, byte, c);
    for local in [HEADER, CHUNK] {
        c.extend([
            W::LocalGet(local),
            W::LocalGet(2),
            W::Call(write_to),
            W::LocalGet(RESULT),
            W::LocalGet(local),
            W::Call(size),
            W::I32Add,
            W::LocalSet(RESULT),
        ]);
    }
    c.extend([
        W::LocalGet(HEADER),
        W::Call(call(output, "reset", "()V", l)?),
        W::LocalGet(TRACK_INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(TRACK_INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(RESULT),
    ]);
    Ok(vec![R, R, R, R, R, R, I, I, I, I, J, J, I, I])
}
