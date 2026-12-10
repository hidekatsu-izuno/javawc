//! GZIP member framing over the shared InflaterInputStream implementation.

use wasm_encoder::{BlockType, HeapType};

use crate::{
    java::classfile::{MethodRef, PRIVATE, PUBLIC},
    wasm::bytecode::{
        concat::word,
        documents::{cast, field, nonnull, throw, virtual_call},
        exceptions::{self, PAYLOAD, TAG},
        instant::static_call,
        resource::filter::IN,
    },
};

use super::{
    Builtin, Class, Linker, Read, Result, Seek, ValType, W, checksum,
    inflating::{self, BUFFER, BUFFER_LEN, DEF, INFLATER, RANGE, inflater, raise},
    set,
};

const OWNER: Builtin = Builtin::ZipReader(Class::GzipInput);
const ZIP_ERROR: Builtin = Builtin::ZipReader(Class::Error);
pub(in crate::wasm::bytecode) const CRC: u32 = IN + 1 + inflating::FIELDS.len() as u32;
pub(in crate::wasm::bytecode) const EOS: u32 = CRC + 1;
const CURSOR: u32 = CRC + 2;
const SOURCE: Builtin = Builtin::InputStream;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Read,
    Close,
    Header,
    Byte,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, descriptor => Self;
        (Class::GzipInput, "<init>", "(Ljava/io/InputStream;)V" | "(Ljava/io/InputStream;I)V") =>
            Self::Init(descriptor == "(Ljava/io/InputStream;I)V"),
        (Class::GzipInput, "read", RANGE) => Self::Read,
        (Class::GzipInput, "close", "()V") => Self::Close,
        (Class::GzipInput, "readHeader", "()V") => Self::Header,
        (Class::GzipInput, "readUByte", "(Z)I") => Self::Byte,
    }

    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::Header | Self::Byte) {
            PRIVATE
        } else {
            PUBLIC
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let bytes = linker.classes.load("[B")?;
        match self {
            Self::Init(sized) => initialize(class, bytes, sized, linker, code),
            Self::Read => read_range(class, linker, code),
            Self::Header => header(class, linker, code),
            Self::Byte => read_byte(class, bytes, linker, code),
            Self::Close => {
                let close = special(class, inflating::OWNER, "close", "()V", linker)?;
                code.extend([W::LocalGet(0), W::Call(close)]);
                set(class, 0, EOS, [W::I32Const(1)], code);
                Ok(vec![])
            }
        }
    }
}

fn initialize<R: Read + Seek>(
    class: u32,
    bytes: u32,
    sized: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    let size = if sized {
        W::LocalGet(2)
    } else {
        W::I32Const(512)
    };
    if sized {
        code.extend([
            size.clone(),
            W::I32Const(0),
            W::I32LeS,
            W::If(BlockType::Empty),
        ]);
        raise(
            Builtin::IllegalArgumentException,
            "buffer size <= 0",
            linker,
            code,
        );
        code.push(W::End);
    }
    let scratch = if sized { 3 } else { 2 };
    inflating::allocate_inflater(class, scratch, true, linker, code)?;
    inflating::initialize_fields(class, bytes, scratch, size, true, linker, code);
    let crc = linker.builtin_instance(checksum::CRC);
    set(class, 0, CRC, [W::StructNewDefault(crc)], code);
    exceptions::open_catch(code);
    let read = special(class, OWNER, "readHeader", "()V", linker)?;
    code.extend([W::LocalGet(0), W::Call(read), W::Return]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(scratch));
    inflater(class, "end", "()V", linker, code)?;
    code.extend([W::LocalGet(scratch), W::Throw(TAG)]);
    Ok(vec![PAYLOAD])
}

fn read_byte<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OFFSET: u32 = 2;
    const VALUE: u32 = 3;
    field(class, CURSOR, 0, code);
    code.push(W::LocalTee(OFFSET));
    field(class, BUFFER_LEN, 0, code);
    code.extend([W::I32LtS, W::If(BlockType::Result(ValType::I32))]);
    set(
        class,
        0,
        CURSOR,
        [W::LocalGet(OFFSET), W::I32Const(1), W::I32Add],
        code,
    );
    field(class, BUFFER, 0, code);
    code.extend([
        cast(bytes),
        W::LocalGet(OFFSET),
        W::ArrayGetU(bytes),
        W::Else,
    ]);
    field(class, IN, 0, code);
    code.extend([
        W::Call(virtual_call(SOURCE, "read", "()I", linker)?),
        W::End,
        W::LocalTee(VALUE),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::EOFException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(VALUE),
        W::I32Const(255),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    field(class, IN, 0, code);
    let get_class = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
    let name = virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
    let number = Builtin::Wrapper(super::super::boxing::Primitive::Int);
    let display = static_call(class, number, "toString", "(I)Ljava/lang/String;", linker)?;
    code.extend([
        W::Call(get_class),
        W::Call(name),
        W::Call(word(
            ".read() returned value out of range -1..255: ",
            linker,
        )),
        W::LocalGet(VALUE),
        W::Call(display),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(4),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IOException),
        W::LocalGet(4),
        code,
    );
    code.extend([W::End, W::LocalGet(1), W::If(BlockType::Empty)]);
    field(class, CRC, 0, code);
    code.extend([
        W::LocalGet(VALUE),
        W::Call(virtual_call(checksum::CRC, "update", "(I)V", linker)?),
        W::End,
        W::LocalGet(VALUE),
    ]);
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD])
}

fn header<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FLAGS: u32 = 1;
    const LEFT: u32 = 2;
    let byte = special(class, OWNER, "readUByte", "(Z)I", linker)?;
    let reset = virtual_call(checksum::CRC, "reset", "()V", linker)?;
    field(class, CRC, 0, code);
    code.push(W::Call(reset));
    unsigned(2, true, byte, code);
    code.extend([W::I32Const(0x8b1f), W::I32Ne, W::If(BlockType::Empty)]);
    raise(ZIP_ERROR, "Not in GZIP format", linker, code);
    code.push(W::End);
    unsigned(1, true, byte, code);
    code.extend([W::I32Const(8), W::I32Ne, W::If(BlockType::Empty)]);
    raise(ZIP_ERROR, "Unsupported compression method", linker, code);
    code.push(W::End);
    unsigned(1, true, byte, code);
    code.extend([W::LocalSet(FLAGS), W::I32Const(6), W::LocalSet(LEFT)]);
    discard(byte, LEFT, code);
    code.extend([
        W::LocalGet(FLAGS),
        W::I32Const(4),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    unsigned(2, true, byte, code);
    code.push(W::LocalSet(LEFT));
    discard(byte, LEFT, code);
    code.push(W::End);
    for flag in [8, 16] {
        code.extend([
            W::LocalGet(FLAGS),
            W::I32Const(flag),
            W::I32And,
            W::If(BlockType::Empty),
            W::Loop(BlockType::Empty),
        ]);
        unsigned(1, true, byte, code);
        code.extend([W::BrIf(0), W::End, W::End]);
    }
    code.extend([
        W::LocalGet(FLAGS),
        W::I32Const(2),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    field(class, CRC, 0, code);
    code.extend([
        W::Call(virtual_call(checksum::CRC, "getValue", "()J", linker)?),
        W::I32WrapI64,
        W::I32Const(0xffff),
        W::I32And,
    ]);
    unsigned(2, false, byte, code);
    code.extend([W::I32Ne, W::If(BlockType::Empty)]);
    raise(ZIP_ERROR, "Corrupt GZIP header", linker, code);
    code.extend([W::End, W::End]);
    field(class, CRC, 0, code);
    code.push(W::Call(reset));
    Ok(vec![ValType::I32; 2])
}

fn read_range<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const COUNT: u32 = 4;
    const REMAINING: u32 = 5;
    const POSITION: u32 = 6;
    const ERROR: u32 = 7;
    inflating::require_open(class, linker, code);
    field(class, EOS, 0, code);
    code.extend([W::If(BlockType::Empty), W::I32Const(-1), W::Return, W::End]);
    let read = special(class, inflating::OWNER, "read", RANGE, linker)?;
    let byte = special(class, OWNER, "readUByte", "(Z)I", linker)?;
    let header = special(class, OWNER, "readHeader", "()V", linker)?;
    let update = virtual_call(checksum::CRC, "update", "([BII)V", linker)?;
    let value = virtual_call(checksum::CRC, "getValue", "()J", linker)?;
    let input = virtual_call(INFLATER, "setInput", "([BII)V", linker)?;
    code.extend([
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(read),
        W::LocalTee(COUNT),
        W::I32Const(-1),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    field(class, CRC, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(COUNT),
        W::Call(update),
        W::LocalGet(COUNT),
        W::Return,
        W::End,
    ]);

    // The inflater may already hold the trailer and the next member's header.
    field(class, BUFFER_LEN, 0, code);
    inflater(class, "getRemaining", "()I", linker, code)?;
    code.extend([W::LocalTee(REMAINING), W::I32Sub, W::LocalSet(POSITION)]);
    set(class, 0, CURSOR, [W::LocalGet(POSITION)], code);
    unsigned(4, false, byte, code);
    field(class, CRC, 0, code);
    code.extend([
        W::Call(value),
        W::I32WrapI64,
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    raise(ZIP_ERROR, "Corrupt GZIP trailer", linker, code);
    code.push(W::End);
    unsigned(4, false, byte, code);
    inflater(class, "getBytesWritten", "()J", linker, code)?;
    code.extend([W::I32WrapI64, W::I32Ne, W::If(BlockType::Empty)]);
    raise(ZIP_ERROR, "Corrupt GZIP trailer", linker, code);
    code.push(W::End);

    if linker.classes.target_release() <= 11 {
        let available = virtual_call(SOURCE, "available", "()I", linker)?;
        field(class, IN, 0, code);
        code.extend([
            W::Call(available),
            W::I32Const(0),
            W::I32LeS,
            W::LocalGet(REMAINING),
            W::I32Const(26),
            W::I32LeS,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        end_of_stream(class, code);
        code.push(W::End);
    }
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([W::LocalGet(0), W::Call(header), W::Br(2)]);
    exceptions::close_catch(code);
    let io = linker.classes.load_builtin(Builtin::IOException);
    code.extend([
        W::LocalTee(ERROR),
        W::RefTestNonNull(HeapType::Concrete(io)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ERROR),
        W::Throw(TAG),
        W::End,
    ]);
    end_of_stream(class, code);
    code.push(W::End);
    inflater(class, "reset", "()V", linker, code)?;
    field(class, BUFFER_LEN, 0, code);
    field(class, CURSOR, 0, code);
    code.extend([
        W::LocalTee(POSITION),
        W::I32Sub,
        W::LocalTee(REMAINING),
        W::If(BlockType::Empty),
    ]);
    field(class, DEF, 0, code);
    field(class, BUFFER, 0, code);
    code.extend([
        W::LocalGet(POSITION),
        W::LocalGet(REMAINING),
        W::Call(input),
        W::End,
        W::Br(0),
        W::End,
        W::Unreachable,
    ]);
    Ok(vec![ValType::I32, ValType::I32, ValType::I32, PAYLOAD])
}

fn end_of_stream(class: u32, code: &mut Vec<W<'static>>) {
    set(class, 0, EOS, [W::I32Const(1)], code);
    code.extend([W::I32Const(-1), W::Return]);
}

fn unsigned(width: u32, update_crc: bool, byte: u32, code: &mut Vec<W<'static>>) {
    for index in 0..width {
        code.extend([
            W::LocalGet(0),
            W::I32Const(i32::from(update_crc)),
            W::Call(byte),
        ]);
        if index > 0 {
            code.extend([W::I32Const((index * 8) as i32), W::I32Shl, W::I32Or]);
        }
    }
}

fn discard(byte: u32, count: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(count),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    unsigned(1, true, byte, code);
    code.extend([
        W::Drop,
        W::LocalGet(count),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(count),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

fn special<R: Read + Seek>(
    class: u32,
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let method = MethodRef {
        class: owner.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.special_call(class, &method, false)?.0)
}
