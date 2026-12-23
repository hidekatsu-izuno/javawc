//! Incremental decoding when a Charset is implemented by the application.
use super::*;
use crate::wasm::{
    archive_runtime::text_decoder::NEED_BYTES,
    bytecode::{
        documents::virtual_call as call,
        instant::static_call,
        nio::{Class as Nio, charset_decoder},
    },
};
use W::{Call, LocalGet as Get, LocalSet as Set, LocalTee as Tee};

const BYTE: Builtin = Builtin::Nio(Nio::ByteBuffer);
const CHAR: Builtin = Builtin::Nio(Nio::CharBuffer);
const BUF: Builtin = Builtin::Nio(Nio::Buffer);
const RESULT: Builtin = Builtin::Nio(Nio::CoderResult);
const DEC: Builtin = Builtin::Nio(Nio::Decoder(charset_decoder::Class::Decoder));
const FLUSHING: i32 = 32;
const FINISHED: i32 = 64;

pub(super) fn subscribe<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let charset = linker.builtin_instance(Builtin::Document(documents::Class::Charset));
    let chars = linker.classes.load("[C")?;
    let bytes = linker.classes.load("[B")?;
    code.extend(get(class, 0, CHUNK));
    code.extend([Tee(2), W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    if documents::streams::custom_charset(
        documents::streams::CharsetArg::Object,
        2,
        2,
        linker,
        code,
    )?
    .is_some()
    {
        // A custom decoder can have the same canonical name as a built-in.
        code.extend([Get(0), cast(class), Get(2)]);
        charset_decoder::replacing_decoder(linker, code)?;
        code.push(put(class, CHUNK));
        code.extend([
            Get(0),
            cast(class),
            W::I32Const(64),
            Call(static_call(
                class,
                BYTE,
                "allocate",
                "(I)Ljava/nio/ByteBuffer;",
                linker,
            )?),
            put(class, LEFTOVER),
            Get(0),
            cast(class),
            W::I32Const(1024),
            Call(static_call(
                class,
                CHAR,
                "allocate",
                "(I)Ljava/nio/CharBuffer;",
                linker,
            )?),
            Call(call(BUF, "flip", "()Ljava/nio/Buffer;", linker)?),
            put(class, OUTPUT),
            W::End,
        ]);
    }
    code.push(W::End);
    code.extend(get(class, 0, OUTPUT));
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        Get(0),
        cast(class),
        Get(2),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::Ref(RefType {
            nullable: true,
            heap_type: HeapType::Concrete(chars),
        }))),
        W::RefNull(HeapType::Concrete(chars)),
        W::Else,
    ]);
    code.extend(get(charset, 2, 0));
    code.extend([
        cast(linker.runtime_string()),
        W::StructGet {
            struct_type_index: linker.runtime_string(),
            field_index: 0,
        },
        cast(chars),
        W::End,
        Call(linker.import(Import::TextDecoderNew)),
        put(class, DECODER),
        Get(0),
        cast(class),
        W::I32Const(CHUNK_SIZE),
        W::ArrayNewDefault(bytes),
        put(class, CHUNK),
        W::End,
    ]);
    Ok(())
}

const SOURCE: u32 = 1;
const PENDING: u32 = 2;
const OUT: u32 = 3;
const DECODER_REF: u32 = 4;
const STATUS: u32 = 5;
const WINDOW: u32 = 6;
const END: u32 = 7;

// OUT is in read mode between calls. PENDING stays in write mode until
// a split character needs another byte or the final decode is requested.
pub(super) fn read<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let remaining = call(BUF, "hasRemaining", "()Z", linker)?;
    let position = call(BUF, "position", "()I", linker)?;
    let flip = call(BUF, "flip", "()Ljava/nio/Buffer;", linker)?;
    let clear = call(BUF, "clear", "()Ljava/nio/Buffer;", linker)?;
    let underflow = call(RESULT, "isUnderflow", "()Z", linker)?;
    for (slot, local) in [(LEFTOVER, PENDING), (OUTPUT, OUT), (CHUNK, DECODER_REF)] {
        code.extend(get(class, 0, slot));
        code.push(Set(local));
    }
    code.extend([
        W::Loop(BlockType::Empty),
        Get(OUT),
        Call(remaining),
        W::If(BlockType::Empty),
        Get(OUT),
        Call(call(CHAR, "get", "()C", linker)?),
        W::Return,
        W::End,
    ]);
    flags(class, 0, FINISHED, code);
    code.extend([W::If(BlockType::Empty), W::I32Const(-1), W::Return, W::End]);
    flags(class, 0, FLUSHING, code);
    code.extend([
        W::If(BlockType::Empty),
        Get(DECODER_REF),
        Get(OUT),
        Call(clear),
        Call(call(
            DEC,
            "flush",
            "(Ljava/nio/CharBuffer;)Ljava/nio/charset/CoderResult;",
            linker,
        )?),
        Tee(STATUS),
        Call(underflow),
        W::If(BlockType::Empty),
        Get(DECODER_REF),
        Call(call(
            DEC,
            "reset",
            "()Ljava/nio/charset/CharsetDecoder;",
            linker,
        )?),
        W::Drop,
    ]);
    mark(class, 0, FINISHED, FLUSHING, code);
    code.extend([W::End, W::Else]);
    code.extend(get(class, 0, INPUT));
    code.extend([
        Call(queue(linker, "peekFirst", "()Ljava/lang/Object;")?),
        Tee(SOURCE),
        W::RefIsNull,
        Tee(END),
        W::If(BlockType::Empty),
    ]);
    flags(class, 0, INPUT_ENDED, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(NEED_BYTES),
        W::Return,
        W::End,
    ]);
    // With no incomplete character the JDK delivers the trailing line
    // before flushing. A decoder can emit another line during flush.
    flags(class, 0, PENDING_CR, code);
    code.extend(get(class, 0, PARTIAL));
    code.extend([W::RefIsNull, W::I32Eqz, W::I32Or]);
    code.extend(get(class, 0, MATCHED));
    code.extend([
        W::I32Or,
        W::If(BlockType::Empty),
        Get(PENDING),
        Call(position),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::Return,
        W::End,
        W::End,
        Get(PENDING),
        Call(flip),
        Set(WINDOW),
        W::Else,
        Get(SOURCE),
        Call(remaining),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(get(class, 0, INPUT));
    code.extend([
        Call(queue(linker, "pollFirst", "()Ljava/lang/Object;")?),
        W::Drop,
        W::Br(3),
        W::End,
        Get(PENDING),
        Call(position),
        W::If(BlockType::Empty),
        // Feed only enough bytes to finish a partial character. The decoder
        // otherwise works directly on the original (possibly direct) buffer.
        Get(PENDING),
        Get(SOURCE),
        Call(call(BYTE, "get", "()B", linker)?),
        Call(call(BYTE, "put", "(B)Ljava/nio/ByteBuffer;", linker)?),
        Call(flip),
        Set(WINDOW),
        W::Else,
        Get(SOURCE),
        Set(WINDOW),
        W::End,
        W::End,
        Get(DECODER_REF),
        Get(WINDOW),
        Get(OUT),
        Call(clear),
        Get(END),
        Call(call(
            DEC,
            "decode",
            "(Ljava/nio/ByteBuffer;Ljava/nio/CharBuffer;Z)Ljava/nio/charset/CoderResult;",
            linker,
        )?),
        Set(STATUS),
        Get(WINDOW),
        Get(PENDING),
        W::RefEq,
        W::If(BlockType::Empty),
        Get(PENDING),
        Call(call(BYTE, "compact", "()Ljava/nio/ByteBuffer;", linker)?),
        W::Drop,
        W::Else,
        Get(STATUS),
        Call(underflow),
        Get(SOURCE),
        Call(remaining),
        W::I32And,
        W::If(BlockType::Empty),
        Get(PENDING),
        Get(SOURCE),
        Call(call(
            BYTE,
            "put",
            "(Ljava/nio/ByteBuffer;)Ljava/nio/ByteBuffer;",
            linker,
        )?),
        W::Drop,
        W::End,
        W::End,
        Get(END),
        Get(STATUS),
        Call(underflow),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    mark(class, 0, FLUSHING, 0, code);
    code.extend([
        W::End,
        W::End,
        Get(STATUS),
        Call(call(RESULT, "isError", "()Z", linker)?),
        W::If(BlockType::Empty),
        Get(STATUS),
        Call(call(RESULT, "throwException", "()V", linker)?),
        W::End,
        Get(OUT),
        Call(flip),
        W::Drop,
        W::Br(0),
        W::End,
        W::Unreachable,
    ]);
    let mut locals = vec![PAYLOAD; 6];
    locals.push(ValType::I32);
    Ok(locals)
}
