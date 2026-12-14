//! OutputStreamWriter backed by the application's own CharsetEncoder.

use super::*;
use crate::wasm::bytecode::{instant::static_call, language, nio};

const ENCODER: Builtin = Builtin::Nio(nio::Class::Encoder(nio::charset_encoder::Kind::Base));
const CHARSET: Builtin = Builtin::Document(documents::Class::Charset);
const CHARS: Builtin = Builtin::Nio(nio::Class::CharBuffer);
const BYTES: Builtin = Builtin::Nio(nio::Class::ByteBuffer);
const BUFFER: Builtin = Builtin::Nio(nio::Class::Buffer);
const RESULT: Builtin = Builtin::Nio(nio::Class::CoderResult);
const MATH: Builtin = Builtin::Language(language::Class::Math);
const WRAP: &str = "([CII)Ljava/nio/CharBuffer;";
const ALLOCATE: &str = "(I)Ljava/nio/ByteBuffer;";
const ENCODE: &str = "(Ljava/nio/CharBuffer;Ljava/nio/ByteBuffer;Z)Ljava/nio/charset/CoderResult;";
const FLUSH: &str = "(Ljava/nio/ByteBuffer;)Ljava/nio/charset/CoderResult;";
const CAPACITY: i32 = 8192;

pub(super) const ENCODER_OBJECT: u32 = OUT + 2;
const BYTE_BUFFER: u32 = OUT + 3;
const LEFTOVER: u32 = OUT + 4;
const FIXED_BUFFER: u32 = OUT + 5;
pub(super) const MONITOR: u32 = OUT + 6;
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    EXTERN,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    PAYLOAD, // Java 21 only
];

pub(super) fn empty_fields() -> [W<'static>; 4] {
    [
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::I32Const(0),
    ]
}

// Charset and name constructors select replacement on both errors.
// A caller-supplied encoder retains its own configured actions.
pub(super) fn factory<R: Read + Seek>(
    class: u32,
    cs: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let replace = linker.object_constant(
        Builtin::Nio(nio::Class::Decoder(nio::charset_decoder::Class::Action)),
        "REPLACE",
    );
    let configure = "(Ljava/nio/charset/CodingErrorAction;)Ljava/nio/charset/CharsetEncoder;";
    code.extend([
        W::LocalGet(cs),
        W::Call(call(
            class,
            CHARSET,
            "newEncoder",
            "()Ljava/nio/charset/CharsetEncoder;",
            linker,
        )?),
        W::Call(linker.initialize(replace.owner)),
        W::GlobalGet(replace.index),
        W::Call(call(class, ENCODER, "onMalformedInput", configure, linker)?),
        W::GlobalGet(replace.index),
        W::Call(call(
            class,
            ENCODER,
            "onUnmappableCharacter",
            configure,
            linker,
        )?),
        W::LocalSet(2),
    ]);
    init(class, linker, code)?;
    Ok(())
}

pub(super) fn init<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    documents::nonnull(1, linker, code);
    code.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
    let error = linker.exception(Builtin::NullPointerException);
    exceptions::throw_new_with_message(
        error,
        W::Call(concat::word("charset encoder", linker)),
        code,
    );
    code.push(W::End);
    encoder::init_monitor(class, linker, code);
    store(class, OUT, [W::LocalGet(1)], code);
    store(class, ENCODER_OBJECT, [W::LocalGet(2)], code);
    let allocate = static_call(class, BYTES, "allocate", ALLOCATE, linker)?;
    let capacity = if linker.classes.target_release() >= 21 {
        512
    } else {
        CAPACITY
    };
    store(
        class,
        BYTE_BUFFER,
        [W::I32Const(capacity), W::Call(allocate)],
        code,
    );
    Ok(vec![])
}

pub(super) fn encoding<R: Read + Seek>(
    class: u32,
    name: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let charset = call(
        class,
        ENCODER,
        "charset",
        "()Ljava/nio/charset/Charset;",
        linker,
    )?;
    let get_name = call(class, CHARSET, "name", "()Ljava/lang/String;", linker)?;
    let equals = linker.string_equals();
    code.extend(get(class, ENCODER_OBJECT, 0));
    code.extend([W::Call(charset), W::Call(get_name), W::LocalSet(name)]);
    for (canonical, historical) in [
        ("UTF-8", "UTF8"),
        ("UTF-16BE", "UnicodeBigUnmarked"),
        ("UTF-16LE", "UnicodeLittleUnmarked"),
        ("US-ASCII", "ASCII"),
        ("ISO-8859-1", "ISO8859_1"),
        ("windows-1252", "Cp1252"),
    ] {
        code.extend([
            W::LocalGet(name),
            W::Call(concat::word(canonical, linker)),
            W::Call(equals),
            W::If(BlockType::Empty),
            W::Call(concat::word(historical, linker)),
            W::Return,
            W::End,
        ]);
    }
    code.extend([W::LocalGet(name), W::Return]);
    Ok(())
}

pub(super) fn write<R: Read + Seek>(
    class: u32,
    first: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let [input, pair, small, result, count, capacity, written] =
        std::array::from_fn(|i| first + i as u32);
    let wrap = static_call(class, CHARS, "wrap", WRAP, linker)?;
    let remaining = call(class, BUFFER, "hasRemaining", "()Z", linker)?;
    let next = call(class, CHARS, "get", "()C", linker)?;
    let chars = linker.classes.load("[C")?;
    code.extend([
        W::LocalGet(3),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(wrap),
        W::LocalSet(input),
    ]);

    // Only the first new character can complete a high surrogate held from the preceding write.
    code.extend(get(class, LEFTOVER, 0));
    code.extend([
        W::If(BlockType::Empty),
        W::I32Const(2),
        W::ArrayNewDefault(chars),
        W::LocalSet(pair),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(input),
        W::Call(remaining),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(pair),
        cast(chars),
        W::I32Const(0),
    ]);
    code.extend(get(class, LEFTOVER, 0));
    code.extend([
        W::ArraySet(chars),
        W::LocalGet(pair),
        cast(chars),
        W::I32Const(1),
        W::LocalGet(input),
        W::Call(next),
        W::ArraySet(chars),
        W::LocalGet(pair),
        W::I32Const(0),
        W::I32Const(2),
        W::Call(wrap),
        W::LocalSet(small),
    ]);
    drive(class, Some((small, false)), result, written, linker, code)?;
    code.extend([
        W::LocalGet(small),
        W::Call(remaining),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    store(class, LEFTOVER, [W::I32Const(0)], code);
    code.extend([W::Br(2), W::End]);
    store(class, LEFTOVER, [W::LocalGet(small), W::Call(next)], code);
    code.extend([W::Br(0), W::End, W::End, W::End]);

    if linker.classes.target_release() >= 21 {
        code.extend(get(class, FIXED_BUFFER, 0));
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        grow(class, input, count, capacity, written, linker, code)?;
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(input),
        W::Call(remaining),
        W::If(BlockType::Empty),
    ]);
    drive(class, Some((input, false)), result, written, linker, code)?;
    code.extend([
        W::LocalGet(input),
        W::Call(remaining),
        W::If(BlockType::Empty),
    ]);
    store(class, LEFTOVER, [W::LocalGet(input), W::Call(next)], code);
    code.extend([W::End, W::End, W::Return]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

pub(super) fn drain<R: Read + Seek>(
    class: u32,
    close: bool,
    first: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let [input, result, written, count] = std::array::from_fn(|i| first + i as u32);
    if close {
        let chars = linker.classes.load("[C")?;
        let wrap = static_call(class, CHARS, "wrap", WRAP, linker)?;
        code.extend(get(class, LEFTOVER, 0));
        code.extend([
            W::LocalTee(count),
            W::I32Eqz,
            W::If(BlockType::Result(PAYLOAD)),
            W::I32Const(0),
            W::ArrayNewDefault(chars),
            W::Else,
            W::LocalGet(count),
            W::ArrayNewFixed {
                array_type_index: chars,
                array_size: 1,
            },
            W::End,
            W::I32Const(0),
            W::LocalGet(count),
            W::I32Const(0),
            W::I32Ne,
            W::Call(wrap),
            W::LocalSet(input),
        ]);
        drive(class, Some((input, true)), result, written, linker, code)?;
        store(class, LEFTOVER, [W::I32Const(0)], code);
        drive(class, None, result, written, linker, code)?;
    }
    write_bytes(class, written, linker, code)?;
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}

fn grow<R: Read + Seek>(
    class: u32,
    input: u32,
    count: u32,
    capacity: u32,
    written: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let current = call(class, BUFFER, "capacity", "()I", linker)?;
    let remaining = call(class, BUFFER, "remaining", "()I", linker)?;
    let maximum = call(class, ENCODER, "maxBytesPerChar", "()F", linker)?;
    let round = static_call(class, MATH, "round", "(F)I", linker)?;
    let min = static_call(class, MATH, "min", "(II)I", linker)?;
    let allocate = static_call(class, BYTES, "allocate", ALLOCATE, linker)?;
    code.extend(get(class, BYTE_BUFFER, 0));
    code.extend([
        W::Call(current),
        W::LocalTee(capacity),
        W::I32Const(CAPACITY),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(input),
        W::Call(remaining),
    ]);
    code.extend(get(class, ENCODER_OBJECT, 0));
    code.extend([
        W::Call(maximum),
        W::Call(round),
        W::I32Mul,
        W::I32Const(CAPACITY),
        W::Call(min),
        W::LocalTee(count),
        W::LocalGet(capacity),
        W::I32GtS,
        W::If(BlockType::Empty),
    ]);
    write_bytes(class, written, linker, code)?;
    store(
        class,
        BYTE_BUFFER,
        [W::LocalGet(count), W::Call(allocate)],
        code,
    );
    code.extend([W::End, W::End]);
    Ok(())
}

fn drive<R: Read + Seek>(
    class: u32,
    input: Option<(u32, bool)>,
    result: u32,
    written: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let operation = match input {
        Some(_) => call(class, ENCODER, "encode", ENCODE, linker)?,
        None => call(class, ENCODER, "flush", FLUSH, linker)?,
    };
    let underflow = call(class, RESULT, "isUnderflow", "()Z", linker)?;
    let overflow = call(class, RESULT, "isOverflow", "()Z", linker)?;
    let error = call(class, RESULT, "throwException", "()V", linker)?;
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    code.extend(get(class, ENCODER_OBJECT, 0));
    if let Some((input, _)) = input {
        code.push(W::LocalGet(input));
    }
    code.extend(get(class, BYTE_BUFFER, 0));
    if let Some((_, end)) = input {
        code.push(W::I32Const(i32::from(end)));
    }
    code.extend([
        W::Call(operation),
        W::LocalTee(result),
        W::Call(underflow),
        W::BrIf(1),
        W::LocalGet(result),
        W::Call(overflow),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(result),
        W::Call(error),
        W::Unreachable,
        W::End,
    ]);
    write_bytes(class, written, linker, code)?;
    code.extend([W::Br(0), W::End, W::End]);
    Ok(())
}

fn write_bytes<R: Read + Seek>(
    class: u32,
    written: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let position = call(class, BUFFER, "position", "()I", linker)?;
    let flip = call(class, BUFFER, "flip", "()Ljava/nio/Buffer;", linker)?;
    let clear = call(class, BUFFER, "clear", "()Ljava/nio/Buffer;", linker)?;
    let array = call(class, BYTES, "array", "()[B", linker)?;
    let write = call(class, Builtin::OutputStream, "write", "([BII)V", linker)?;
    code.extend(get(class, BYTE_BUFFER, 0));
    code.extend([
        W::Call(position),
        W::LocalTee(written),
        W::If(BlockType::Empty),
    ]);
    code.extend(get(class, BYTE_BUFFER, 0));
    code.extend([W::Call(flip), W::Drop]);
    code.extend(get(class, OUT, 0));
    code.extend(get(class, BYTE_BUFFER, 0));
    code.extend([
        W::Call(array),
        W::I32Const(0),
        W::LocalGet(written),
        W::Call(write),
    ]);
    code.extend(get(class, BYTE_BUFFER, 0));
    code.extend([W::Call(clear), W::Drop, W::End]);
    Ok(())
}

fn store(
    class: u32,
    field: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(value);
    code.push(set(class, field));
}

// Up through Java 21, Channels.newWriter uses a fixed byte buffer.
pub(in crate::wasm::bytecode) fn channel_writer_buffer<R: Read + Seek>(
    class: u32,
    writer: u32,
    capacity: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let allocate = static_call(class, BYTES, "allocate", ALLOCATE, linker)?;
    code.extend([
        W::LocalGet(writer),
        cast(class),
        W::I32Const(1),
        W::StructSet {
            struct_type_index: class,
            field_index: FIXED_BUFFER,
        },
        W::LocalGet(writer),
        cast(class),
        W::LocalGet(capacity),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(CAPACITY),
        W::Else,
        // Allow at least one encoded Unicode scalar to make progress.
        W::LocalGet(capacity),
        W::I32Const(4),
        W::LocalGet(capacity),
        W::I32Const(4),
        W::I32GeU,
        W::Select,
        W::End,
        W::Call(allocate),
        W::StructSet {
            struct_type_index: class,
            field_index: BYTE_BUFFER,
        },
    ]);
    Ok(())
}
