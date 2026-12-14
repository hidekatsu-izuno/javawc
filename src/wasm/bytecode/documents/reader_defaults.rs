//! Shared Reader operations and StringReader's position and mark behavior.

use super::*;
use crate::wasm::bytecode::{concat::word, nio, writers};

const READER: Builtin = Builtin::Document(CharacterReader);
const BUFFER: Builtin = Builtin::Nio(nio::Class::CharBuffer);
const WRITER: Builtin = Builtin::Writer(writers::Class::Writer);
const READ: &str = "([CII)I";
const SIZE: i32 = 8192;
const TEXT: u32 = READER_FIELDS;
const POSITION: u32 = TEXT + 1;
const MARK: u32 = TEXT + 2;

#[derive(Clone, Copy)]
pub(super) enum Method {
    ReadBuffer,
    Skip,
    Transfer,
    MarkSupported(bool),
    UnsupportedMark(bool),
    StringSkip,
    StringMark,
    StringReset,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (CharacterReader, "read", "(Ljava/nio/CharBuffer;)I") => Self::ReadBuffer,
        (CharacterReader, "skip", "(J)J") => Self::Skip,
        (CharacterReader, "transferTo", "(Ljava/io/Writer;)J") => Self::Transfer,
        (CharacterReader | StringReader, "markSupported", "()Z") => Self::MarkSupported(class == StringReader),
        (CharacterReader, "mark", "(I)V") => Self::UnsupportedMark(true),
        (CharacterReader, "reset", "()V") => Self::UnsupportedMark(false),
        (StringReader, "skip", "(J)J") => Self::StringSkip,
        (StringReader, "mark", "(I)V") => Self::StringMark,
        (StringReader, "reset", "()V") => Self::StringReset,
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Transfer) {
            10
        } else {
            8
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::ReadBuffer => {
                let read = virtual_call(READER, "read", READ, linker)?;
                return read_buffer(read, linker, code);
            }
            Self::Transfer => return transfer(linker, code),
            Self::MarkSupported(supported) => {
                code.push(W::I32Const(i32::from(supported)));
                return Ok(Vec::new());
            }
            Self::UnsupportedMark(mark) => {
                raise(
                    Builtin::IOException,
                    if mark {
                        "mark() not supported"
                    } else {
                        "reset() not supported"
                    },
                    linker,
                    code,
                );
                return Ok(Vec::new());
            }
            Self::Skip => {
                code.extend([
                    W::LocalGet(1),
                    W::I64Const(0),
                    W::I64LtS,
                    W::If(BlockType::Empty),
                ]);
                raise(
                    Builtin::IllegalArgumentException,
                    "skip value is negative",
                    linker,
                    code,
                );
                code.push(W::End);
            }
            Self::StringMark => {
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                raise(
                    Builtin::IllegalArgumentException,
                    "Read-ahead limit < 0",
                    linker,
                    code,
                );
                code.push(W::End);
            }
            _ => {}
        }
        let body = code.len();
        if !matches!(self, Self::Skip) {
            field(class, TEXT, 0, code);
            code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
            raise(Builtin::IOException, "Stream closed", linker, code);
            code.push(W::End);
        }
        let (params, result, locals) = match self {
            Self::Skip => (2, Some(ValType::I64), skip(class, linker, code)?),
            Self::StringSkip => (2, Some(ValType::I64), string_skip(class, linker, code)?),
            Self::StringMark | Self::StringReset => {
                let mark = matches!(self, Self::StringMark);
                let (from, to) = if mark {
                    (POSITION, MARK)
                } else {
                    (MARK, POSITION)
                };
                code.extend([W::LocalGet(0), cast(class)]);
                field(class, from, 0, code);
                code.push(W::StructSet {
                    struct_type_index: class,
                    field_index: to,
                });
                (if mark { 2 } else { 1 }, None, Vec::new())
            }
            _ => unreachable!("Reader synchronized operation"),
        };
        Ok(input_reader::synchronize(
            body,
            params,
            result,
            locals,
            reader_lock(class),
            linker,
            code,
        ))
    }
}

pub(super) fn read_buffer<R: Read + Seek>(
    read: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CHARS: u32 = 2;
    const LENGTH: u32 = 3;
    const COUNT: u32 = 4;
    const POSITION: u32 = 5;
    let chars = linker.classes.load("[C")?;
    let remaining = virtual_call(BUFFER, "remaining", "()I", linker)?;
    nonnull(1, linker, code);
    if linker.classes.target_release() >= 17 {
        let read_only = virtual_call(BUFFER, "isReadOnly", "()Z", linker)?;
        let has_array = virtual_call(BUFFER, "hasArray", "()Z", linker)?;
        let array = virtual_call(BUFFER, "array", "()[C", linker)?;
        let offset = virtual_call(BUFFER, "arrayOffset", "()I", linker)?;
        let position = virtual_call(BUFFER, "position", "()I", linker)?;
        let advance = virtual_call(BUFFER, "position", "(I)Ljava/nio/CharBuffer;", linker)?;
        code.extend([W::LocalGet(1), W::Call(read_only), W::If(BlockType::Empty)]);
        throw(Builtin::ReadOnlyBufferException, linker, code);
        code.extend([
            W::End,
            W::LocalGet(1),
            W::Call(has_array),
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Call(position),
            W::LocalSet(POSITION),
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(array),
            W::LocalGet(1),
            W::Call(offset),
            W::LocalGet(POSITION),
            W::I32Add,
            W::LocalGet(1),
            W::Call(remaining),
            W::Call(read),
            W::LocalTee(COUNT),
            W::I32Const(0),
            W::I32GtS,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::LocalGet(POSITION),
            W::LocalGet(COUNT),
            W::I32Add,
            W::Call(advance),
            W::Drop,
            W::End,
            W::LocalGet(COUNT),
            W::Return,
            W::End,
        ]);
    }
    let put = virtual_call(BUFFER, "put", "([CII)Ljava/nio/CharBuffer;", linker)?;
    code.extend([
        W::LocalGet(1),
        W::Call(remaining),
        W::LocalSet(LENGTH),
        W::LocalGet(0),
        W::LocalGet(LENGTH),
        W::ArrayNewDefault(chars),
        W::LocalTee(CHARS),
        W::I32Const(0),
        W::LocalGet(LENGTH),
        W::Call(read),
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(CHARS),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::Call(put),
        W::Drop,
        W::End,
        W::LocalGet(COUNT),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32, ValType::I32])
}

fn skip<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CHARS: u32 = 2;
    const CAPACITY: u32 = 3;
    const LEFT: u32 = 4;
    const COUNT: u32 = 5;
    let chars = linker.classes.load("[C")?;
    let read = virtual_call(READER, "read", READ, linker)?;
    code.extend([
        W::I32Const(SIZE),
        W::LocalGet(1),
        W::I32WrapI64,
        W::LocalGet(1),
        W::I64Const(i64::from(SIZE)),
        W::I64GtU,
        W::Select,
        W::LocalSet(CAPACITY),
    ]);
    field(class, READER_SKIP_BUFFER, 0, code);
    code.extend([
        W::LocalTee(CHARS),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(CHARS),
        cast(chars),
        W::ArrayLen,
        W::LocalGet(CAPACITY),
        W::I32LtU,
        W::End,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(CAPACITY),
        W::ArrayNewDefault(chars),
        W::StructSet {
            struct_type_index: class,
            field_index: READER_SKIP_BUFFER,
        },
        W::End,
        W::LocalGet(1),
        W::LocalSet(LEFT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(LEFT),
        W::I64Const(0),
        W::I64LeS,
        W::BrIf(1),
        W::LocalGet(0),
    ]);
    field(class, READER_SKIP_BUFFER, 0, code);
    code.extend([
        W::I32Const(0),
        W::LocalGet(CAPACITY),
        W::LocalGet(LEFT),
        W::I32WrapI64,
        W::LocalGet(LEFT),
        W::LocalGet(CAPACITY),
        W::I64ExtendI32U,
        W::I64GtU,
        W::Select,
        W::Call(read),
        W::LocalTee(COUNT),
        W::I32Const(-1),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(LEFT),
        W::LocalGet(COUNT),
        W::I64ExtendI32S,
        W::I64Sub,
        W::LocalSet(LEFT),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
        W::LocalGet(LEFT),
        W::I64Sub,
    ]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I64, ValType::I32])
}

fn string_skip<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CURRENT: u32 = 2;
    const LENGTH: u32 = 3;
    const COUNT: u32 = 4;
    let chars = linker.classes.load("[C")?;
    field(class, TEXT, 0, code);
    code.extend([cast(chars), W::ArrayLen, W::LocalSet(LENGTH)]);
    field(class, POSITION, 0, code);
    code.extend([
        W::LocalTee(CURRENT),
        W::LocalGet(LENGTH),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::I64Const(0),
        W::Return,
        W::End,
        W::LocalGet(LENGTH),
        W::LocalGet(CURRENT),
        W::I32Sub,
        W::I64ExtendI32U,
        W::LocalTee(COUNT),
        W::LocalGet(1),
        W::LocalGet(COUNT),
        W::LocalGet(1),
        W::I64LtS,
        W::Select,
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::LocalGet(CURRENT),
        W::I32Sub,
        W::I64ExtendI32S,
        W::LocalSet(1),
        W::LocalGet(1),
        W::LocalGet(COUNT),
        W::LocalGet(1),
        W::I64GtS,
        W::Select,
        W::LocalSet(COUNT),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(CURRENT),
        W::LocalGet(COUNT),
        W::I32WrapI64,
        W::I32Add,
        W::StructSet {
            struct_type_index: class,
            field_index: POSITION,
        },
        W::LocalGet(COUNT),
    ]);
    Ok(vec![ValType::I32, ValType::I32, ValType::I64])
}

fn transfer<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CHARS: u32 = 2;
    const COUNT: u32 = 3;
    const TOTAL: u32 = 4;
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    raise(Builtin::NullPointerException, "out", linker, code);
    code.push(W::End);
    let chars = linker.classes.load("[C")?;
    let read = virtual_call(READER, "read", READ, linker)?;
    let write = virtual_call(WRITER, "write", "([CII)V", linker)?;
    code.extend([
        W::I32Const(SIZE),
        W::ArrayNewDefault(chars),
        W::LocalSet(CHARS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(CHARS),
        W::I32Const(0),
        W::I32Const(SIZE),
        W::Call(read),
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(CHARS),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::Call(write),
        W::LocalGet(TOTAL),
        W::LocalGet(COUNT),
        W::I64ExtendI32U,
        W::I64Add,
        W::LocalSet(TOTAL),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TOTAL),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I64])
}

fn raise<R: Read + Seek>(
    exception: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.exception(exception);
    exceptions::throw_new_with_message(class, W::Call(word(message, linker)), code);
}
