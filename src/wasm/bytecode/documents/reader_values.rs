//! Empty readers and the end-of-stream Reader operations.

pub(super) mod sequence;

use super::*;
use crate::wasm::bytecode::{nio, streams::Class as Stream};

const READER: Builtin = Builtin::Document(CharacterReader);
const CLOSED: u32 = READER_FIELDS;
const READ: &str = "([CII)I";
const LINES: &str = "()Ljava/util/List;";
const CAPACITY: i32 = 8192;

pub(super) fn sequence_signatures(
    class: Class,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    sequence::Method::operation_signatures(class)
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Empty,
    ReadOne,
    ReadRange,
    ReadBuffer,
    Ready,
    Skip,
    Transfer,
    Close,
    ReadAll(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (CharacterReader, "nullReader", "()Ljava/io/Reader;") => Self::Empty,
        (CharacterReader, "readAllAsString", STRING) => Self::ReadAll(false),
        (CharacterReader, "readAllLines", LINES) => Self::ReadAll(true),
        (NullReader, "read", "()I") => Self::ReadOne,
        (NullReader, "read", READ) => Self::ReadRange,
        (NullReader, "read", "(Ljava/nio/CharBuffer;)I") => Self::ReadBuffer,
        (NullReader, "ready", "()Z") => Self::Ready,
        (NullReader, "skip", "(J)J") => Self::Skip,
        (NullReader, "transferTo", "(Ljava/io/Writer;)J") => Self::Transfer,
        (NullReader, "close", "()V") => Self::Close,
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::ReadAll(_)) {
            25
        } else {
            11
        }
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Empty) {
                STATIC
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Empty => {
                let reader = instance(NullReader, linker);
                code.extend([W::StructNewDefault(reader), W::LocalSet(0)]);
                set_reader_lock(reader, 0, code);
                code.push(W::LocalGet(0));
                return Ok(vec![PAYLOAD]);
            }
            Self::ReadAll(lines) => return read_all(lines, class, linker, code),
            Self::Close => {
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: CLOSED,
                    },
                ]);
                return Ok(Vec::new());
            }
            Self::ReadBuffer | Self::Transfer => nonnull(1, linker, code),
            Self::ReadRange => check_range(class, linker, code)?,
            _ => {}
        }
        ensure_open(class, linker, code);
        match self {
            Self::ReadOne => code.push(W::I32Const(-1)),
            Self::ReadRange => {
                code.extend([W::I32Const(-1), W::I32Const(0), W::LocalGet(3), W::Select])
            }
            Self::ReadBuffer => {
                let buffer = Builtin::Nio(nio::Class::CharBuffer);
                let remaining = virtual_call(buffer, "remaining", "()I", linker)?;
                code.extend([
                    W::I32Const(-1),
                    W::I32Const(0),
                    W::LocalGet(1),
                    W::Call(remaining),
                    W::Select,
                ]);
            }
            Self::Ready => code.push(W::I32Const(0)),
            Self::Skip | Self::Transfer => code.push(W::I64Const(0)),
            _ => unreachable!("open empty reader operation"),
        }
        Ok(Vec::new())
    }
}

fn ensure_open<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    field(class, CLOSED, 0, code);
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IOException),
        W::Call(crate::wasm::bytecode::concat::word("Stream closed", linker)),
        code,
    );
    code.push(W::End);
}

fn check_range<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    let bounds = linker.call(
        class,
        &reference(Builtin::Objects, "checkFromIndexSize", "(III)I"),
        false,
    )?;
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(1),
        cast(chars),
        W::ArrayLen,
        W::Call(bounds),
        W::Drop,
    ]);
    Ok(())
}

fn read_all<R: Read + Seek>(
    lines: bool,
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BUILDER: u32 = 1;
    const CHARS: u32 = 2;
    const COUNT: u32 = 3;
    let storage = linker.classes.load("[C")?;
    let (builder, initialize) = constructor(caller, Builtin::StringBuilder, "()V", linker)?;
    let read = virtual_call(READER, "read", READ, linker)?;
    let append = virtual_call(
        Builtin::StringBuilder,
        "append",
        "([CII)Ljava/lang/StringBuilder;",
        linker,
    )?;
    let finish = virtual_call(Builtin::StringBuilder, "toString", STRING, linker)?;
    code.extend([
        W::StructNewDefault(builder),
        W::LocalTee(BUILDER),
        W::Call(initialize),
        W::I32Const(CAPACITY),
        W::ArrayNewDefault(storage),
        W::LocalSet(CHARS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(CHARS),
        W::I32Const(0),
        W::I32Const(CAPACITY),
        W::Call(read),
        W::LocalTee(COUNT),
        W::I32Const(-1),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(BUILDER),
        W::LocalGet(CHARS),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::Call(append),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(BUILDER),
        W::Call(finish),
    ]);
    if lines {
        read_lines(caller, BUILDER, CHARS, linker, code)?;
    }
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

fn read_lines<R: Read + Seek>(
    caller: u32,
    text: u32,
    reader: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = Builtin::Document(StringReader);
    let buffered = Builtin::Document(BufferedReader);
    let (string, init_string) = constructor(caller, string, "(Ljava/lang/String;)V", linker)?;
    let (buffer, init_buffer) = constructor(caller, buffered, "(Ljava/io/Reader;)V", linker)?;
    let lines = virtual_call(buffered, "lines", "()Ljava/util/stream/Stream;", linker)?;
    let list = virtual_call(Builtin::Streams(Stream::Stream), "toList", LINES, linker)?;
    code.extend([
        W::LocalSet(text),
        W::StructNewDefault(string),
        W::LocalTee(reader),
        W::LocalGet(text),
        W::Call(init_string),
        W::StructNewDefault(buffer),
        W::LocalTee(text),
        W::LocalGet(reader),
        W::Call(init_buffer),
        W::LocalGet(text),
        W::Call(lines),
        W::Call(list),
    ]);
    Ok(())
}

fn constructor<R: Read + Seek>(
    caller: u32,
    builtin: Builtin,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<(u32, u32)> {
    let class = linker.builtin_instance(builtin);
    let init = linker
        .construct(
            caller,
            &reference(builtin, "<init>", descriptor),
            class,
            class,
        )?
        .expect("reader helper constructor");
    Ok((class, init))
}

fn reference(class: Builtin, name: &str, descriptor: &str) -> MethodRef {
    MethodRef {
        class: class.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    }
}
