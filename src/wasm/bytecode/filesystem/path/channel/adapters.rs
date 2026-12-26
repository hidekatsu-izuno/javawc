//! Blocking stream adapters for ordinary and asynchronous Java byte channels.

mod async_stream;
mod stream;
mod text;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Encoding {
    Name,
    Charset,
    Coder,
}

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{MethodRef, PUBLIC, STATIC, SYNCHRONIZED},
    wasm::bytecode::{
        Body,
        documents::{field, nonnull, virtual_call},
        exceptions::{Builtin, PAYLOAD},
        link::Linker,
        nio, writers,
    },
};

use super::{BYTES, Class, Kind, SEEKABLE, builtin, io_name, output};

const WRAP: &str = "([BII)Ljava/nio/ByteBuffer;";
const INPUT: &str = "(Ljava/nio/channels/ReadableByteChannel;)Ljava/io/InputStream;";
const OUTPUT: &str = "(Ljava/nio/channels/WritableByteChannel;)Ljava/io/OutputStream;";
const DELEGATE: u32 = 0;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create(Kind),
    Channel(bool),
    Text(bool, Encoding),
    Transfer(bool),
    CloseStream(bool),
    Byte(bool),
    Range(Kind),
    Close(Kind),
    Available,
    Skip,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(Kind::Adapters), "newReader", "(Ljava/nio/channels/ReadableByteChannel;Ljava/lang/String;)Ljava/io/Reader;") => Self::Text(true, Encoding::Name),
        (Class::Channel(Kind::Adapters), "newReader", "(Ljava/nio/channels/ReadableByteChannel;Ljava/nio/charset/Charset;)Ljava/io/Reader;") => Self::Text(true, Encoding::Charset),
        (Class::Channel(Kind::Adapters), "newReader", "(Ljava/nio/channels/ReadableByteChannel;Ljava/nio/charset/CharsetDecoder;I)Ljava/io/Reader;") => Self::Text(true, Encoding::Coder),
        (Class::Channel(Kind::Adapters), "newWriter", "(Ljava/nio/channels/WritableByteChannel;Ljava/lang/String;)Ljava/io/Writer;") => Self::Text(false, Encoding::Name),
        (Class::Channel(Kind::Adapters), "newWriter", "(Ljava/nio/channels/WritableByteChannel;Ljava/nio/charset/Charset;)Ljava/io/Writer;") => Self::Text(false, Encoding::Charset),
        (Class::Channel(Kind::Adapters), "newWriter", "(Ljava/nio/channels/WritableByteChannel;Ljava/nio/charset/CharsetEncoder;I)Ljava/io/Writer;") => Self::Text(false, Encoding::Coder),
        (Class::Channel(Kind::Adapters), "newChannel", "(Ljava/io/InputStream;)Ljava/nio/channels/ReadableByteChannel;") => Self::Channel(true),
        (Class::Channel(Kind::Adapters), "newChannel", "(Ljava/io/OutputStream;)Ljava/nio/channels/WritableByteChannel;") => Self::Channel(false),
        (Class::Channel(Kind::StreamReader), "read", BYTES) => Self::Transfer(true),
        (Class::Channel(Kind::StreamWriter), "write", BYTES) => Self::Transfer(false),
        (Class::Channel(Kind::StreamReader), "implCloseChannel", "()V") => Self::CloseStream(true),
        (Class::Channel(Kind::StreamWriter), "implCloseChannel", "()V") => Self::CloseStream(false),
        (Class::Channel(Kind::Adapters), "newInputStream", "(Ljava/nio/channels/AsynchronousByteChannel;)Ljava/io/InputStream;") => Self::Create(Kind::AsyncInputAdapter),
        (Class::Channel(Kind::Adapters), "newOutputStream", "(Ljava/nio/channels/AsynchronousByteChannel;)Ljava/io/OutputStream;") => Self::Create(Kind::AsyncOutputAdapter),
        (Class::Channel(Kind::AsyncInputAdapter), "read", "([BII)I") => Self::Range(Kind::AsyncInputAdapter),
        (Class::Channel(Kind::AsyncOutputAdapter), "write", "([BII)V") => Self::Range(Kind::AsyncOutputAdapter),
        (Class::Channel(Kind::AsyncInputAdapter), "close", "()V") => Self::Close(Kind::AsyncInputAdapter),
        (Class::Channel(Kind::AsyncOutputAdapter), "close", "()V") => Self::Close(Kind::AsyncOutputAdapter),
        (Class::Channel(Kind::Adapters), "newInputStream", INPUT) => Self::Create(Kind::InputAdapter),
        (Class::Channel(Kind::Adapters), "newOutputStream", OUTPUT) => Self::Create(Kind::OutputAdapter),
        (Class::Channel(Kind::InputAdapter | Kind::AsyncInputAdapter), "read", "()I") => Self::Byte(true),
        (Class::Channel(Kind::InputAdapter), "read", "([BII)I") => Self::Range(Kind::InputAdapter),
        (Class::Channel(Kind::InputAdapter), "close", "()V") => Self::Close(Kind::InputAdapter),
        (Class::Channel(Kind::InputAdapter), "available", "()I") => Self::Available,
        (Class::Channel(Kind::InputAdapter), "skip", "(J)J") => Self::Skip,
        (Class::Channel(Kind::OutputAdapter | Kind::AsyncOutputAdapter), "write", "(I)V") => Self::Byte(false),
        (Class::Channel(Kind::OutputAdapter), "write", "([BII)V") => Self::Range(Kind::OutputAdapter),
        (Class::Channel(Kind::OutputAdapter), "close", "()V") => Self::Close(Kind::OutputAdapter),
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::CloseStream(_)) {
            return crate::java::classfile::PROTECTED;
        }
        PUBLIC
            | match self {
                Self::Create(_) | Self::Channel(_) | Self::Text(..) => STATIC,
                Self::Byte(_) | Self::Range(_) | Self::Skip | Self::Transfer(_) => SYNCHRONIZED,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self {
            Self::Text(input, encoding) => {
                locals = text::create(input, encoding, linker, &mut code)?
            }
            Self::Channel(input) => stream::create(input, linker, &mut code)?,
            Self::Transfer(input) => locals = stream::transfer(input, linker, &mut code)?,
            Self::CloseStream(input) => stream::close(input, linker, &mut code)?,
            Self::Create(kind) => {
                require(0, "ch", linker, &mut code);
                let class = linker.builtin_instance(builtin(kind));
                code.extend([W::LocalGet(0), W::StructNew(class)]);
            }
            Self::Byte(input) => {
                let array = linker.classes.load("[B")?;
                let method = if input { "([BII)I" } else { "([BII)V" };
                let stream = if input {
                    Builtin::InputStream
                } else {
                    Builtin::OutputStream
                };
                let io = virtual_call(stream, io_name(input), method, linker)?;
                let bytes = if input { 1 } else { 2 };
                code.extend([
                    W::I32Const(1),
                    W::ArrayNewDefault(array),
                    W::LocalSet(bytes),
                ]);
                if !input {
                    code.extend([
                        W::LocalGet(bytes),
                        super::cast(array),
                        W::I32Const(0),
                        W::LocalGet(1),
                        W::ArraySet(array),
                    ]);
                }
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(bytes),
                    W::I32Const(0),
                    W::I32Const(1),
                    W::Call(io),
                ]);
                if input {
                    code.extend([
                        W::I32Const(1),
                        W::I32Eq,
                        W::If(BlockType::Result(ValType::I32)),
                        W::LocalGet(bytes),
                        super::cast(array),
                        W::I32Const(0),
                        W::ArrayGetU(array),
                        W::Else,
                        W::I32Const(-1),
                        W::End,
                    ]);
                }
                locals.push(PAYLOAD);
            }
            Self::Range(stream_kind) => {
                let input = matches!(stream_kind, Kind::InputAdapter | Kind::AsyncInputAdapter);
                let array = linker.classes.load("[B")?;
                nonnull(1, linker, &mut code);
                writers::check_range(1, 2, 3, array, linker, &mut code);
                code.extend([W::LocalGet(3), W::I32Eqz, W::If(BlockType::Empty)]);
                if input {
                    code.push(W::I32Const(0));
                }
                code.extend([W::Return, W::End]);
                let wrap = linker.call(
                    0,
                    &MethodRef {
                        class: "java/nio/ByteBuffer".into(),
                        name: "wrap".into(),
                        descriptor: WRAP.into(),
                    },
                    false,
                )?;
                if matches!(
                    stream_kind,
                    Kind::AsyncInputAdapter | Kind::AsyncOutputAdapter
                ) {
                    locals = async_stream::transfer(stream_kind, input, wrap, linker, &mut code)?;
                    code.push(W::End);
                    return Ok(Body::new(locals, code));
                }
                let kind = if input {
                    Kind::Readable
                } else {
                    Kind::Writable
                };
                let io = virtual_call(builtin(kind), io_name(input), BYTES, linker)?;
                let stream = linker.classes.load_builtin(adapter(input));
                if input {
                    field(stream, DELEGATE, 0, &mut code);
                    code.extend([
                        W::LocalGet(1),
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::Call(wrap),
                        W::Call(io),
                    ]);
                } else {
                    const BUFFER: u32 = 4;
                    let layout = nio::Layout::load(linker)?;
                    code.extend([
                        W::LocalGet(1),
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::Call(wrap),
                        W::LocalSet(BUFFER),
                        W::Block(BlockType::Empty),
                        W::Loop(BlockType::Empty),
                    ]);
                    layout.remaining(BUFFER, &mut code);
                    code.extend([W::I32Eqz, W::BrIf(1)]);
                    field(stream, DELEGATE, 0, &mut code);
                    code.extend([
                        W::LocalGet(BUFFER),
                        W::Call(io),
                        W::I32Const(0),
                        W::I32LeS,
                        W::If(BlockType::Empty),
                    ]);
                    output::throw_message(
                        Builtin::RuntimeException,
                        "no bytes written",
                        linker,
                        &mut code,
                    );
                    code.extend([W::End, W::Br(0), W::End, W::End]);
                    locals.push(PAYLOAD);
                }
            }
            Self::Close(kind) => {
                let stream = linker.classes.load_builtin(builtin(kind));
                field(stream, DELEGATE, 0, &mut code);
                code.push(W::Call(virtual_call(
                    builtin(Kind::Channel),
                    "close",
                    "()V",
                    linker,
                )?));
            }
            Self::Available => {
                let seekable = builtin(Kind::Seekable);
                let stream = linker.classes.load_builtin(adapter(true));
                let channel = linker.classes.load_builtin(seekable);
                field(stream, DELEGATE, 0, &mut code);
                code.push(W::LocalTee(1));
                linker.type_test(channel, &mut code);
                code.push(W::I32Eqz);
                code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(seekable, "size", "()J", linker)?),
                    W::LocalGet(1),
                    W::Call(virtual_call(seekable, "position", "()J", linker)?),
                    W::I64Sub,
                    W::LocalTee(2),
                    W::I64Const(0),
                    W::I64LeS,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::LocalGet(2),
                    W::I64Const(i64::from(i32::MAX)),
                    W::I64GtS,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(i32::MAX),
                    W::Else,
                    W::LocalGet(2),
                    W::I32WrapI64,
                    W::End,
                ]);
                locals.extend([PAYLOAD, ValType::I64]);
            }
            Self::Skip => locals = skip(linker, &mut code)?,
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn require<R: Read + Seek>(
    local: u32,
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let message = if linker.classes.target_release() == 8 {
        format!("\"{name}\" is null!")
    } else {
        name.to_owned()
    };
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    output::throw_message(Builtin::NullPointerException, &message, linker, code);
    code.push(W::End);
}

fn adapter(input: bool) -> Builtin {
    builtin(if input {
        Kind::InputAdapter
    } else {
        Kind::OutputAdapter
    })
}

fn skip<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CHANNEL: u32 = 2;
    const BEFORE: u32 = 3;
    const AFTER: u32 = 4;
    const SIZE: u32 = 5;
    let stream = linker.classes.load_builtin(adapter(true));
    let fallback = linker
        .special_call(
            stream,
            &MethodRef {
                class: Builtin::InputStream.name().into(),
                name: "skip".into(),
                descriptor: "(J)J".into(),
            },
            false,
        )?
        .0;
    if linker.classes.target_release() == 8 {
        code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(fallback)]);
        return Ok(Vec::new());
    }
    let seekable = builtin(Kind::Seekable);
    let channel = linker.classes.load_builtin(seekable);
    let position = virtual_call(seekable, "position", "()J", linker)?;
    let seek = virtual_call(seekable, "position", SEEKABLE, linker)?;
    let size = virtual_call(seekable, "size", "()J", linker)?;
    field(stream, DELEGATE, 0, code);
    code.push(W::LocalTee(CHANNEL));
    linker.type_test(channel, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(fallback),
        W::Return,
        W::End,
        W::LocalGet(CHANNEL),
        W::Call(position),
        W::LocalTee(BEFORE),
        W::LocalGet(1),
        W::I64Add,
        W::LocalSet(AFTER),
        W::LocalGet(1),
        W::I64Const(0),
        W::I64GtS,
        W::If(BlockType::Empty),
        W::LocalGet(CHANNEL),
        W::Call(size),
        W::LocalTee(SIZE),
        W::LocalGet(BEFORE),
        W::I64LeS,
        W::If(BlockType::Empty),
        W::I64Const(0),
        W::Return,
        W::End,
        W::LocalGet(AFTER),
        W::I64Const(0),
        W::I64LtS,
        W::LocalGet(AFTER),
        W::LocalGet(SIZE),
        W::I64GtS,
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(SIZE),
        W::LocalSet(AFTER),
        W::End,
        W::Else,
        W::LocalGet(AFTER),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
        W::I64Const(0),
        W::LocalSet(AFTER),
        W::End,
        W::End,
        W::LocalGet(CHANNEL),
        W::LocalGet(AFTER),
        W::Call(seek),
        W::Drop,
        W::LocalGet(AFTER),
        W::LocalGet(BEFORE),
        W::I64Sub,
    ]);
    Ok(vec![PAYLOAD, ValType::I64, ValType::I64, ValType::I64])
}
