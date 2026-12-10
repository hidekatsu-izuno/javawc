//! Socket streams use the owning channel's blocking TCP transfers.

use super::{close_method, internal, stream_owner};
use crate::{
    java::classfile::{MethodRef, PUBLIC},
    wasm::bytecode::{
        Body,
        documents::{cast, nonnull, virtual_call},
        exceptions::{Builtin, PAYLOAD},
        filesystem::path::{
            Class,
            channel::{Kind as ChannelKind, socket::Kind},
        },
        link::Linker,
        nio, writers,
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const READ: &str = "([BII)I";
const WRITE: &str = "([BII)V";
const BLOCKING_READ: &str = "([BIIJ)I";
const WRAP: &str = "([BII)Ljava/nio/ByteBuffer;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Byte(bool),
    Slice(bool),
    Available,
    Close(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(ChannelKind::Socket(Kind::AdaptorInput)), "read", "()I") => Self::Byte(true),
        (Class::Channel(ChannelKind::Socket(Kind::AdaptorInput)), "read", READ) => Self::Slice(true),
        (Class::Channel(ChannelKind::Socket(Kind::AdaptorInput)), "available", "()I") => Self::Available,
        (Class::Channel(ChannelKind::Socket(Kind::AdaptorOutput)), "write", "(I)V") => Self::Byte(false),
        (Class::Channel(ChannelKind::Socket(Kind::AdaptorOutput)), "write", WRITE) => Self::Slice(false),
        (Class::Channel(ChannelKind::Socket(Kind::AdaptorInput | Kind::AdaptorOutput)), "close", "()V") => Self::Close(matches!(class, Class::Channel(ChannelKind::Socket(Kind::AdaptorInput)))),
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let class = |input| {
            super::builtin(if input {
                Kind::AdaptorInput
            } else {
                Kind::AdaptorOutput
            })
        };
        let locals = match self {
            Self::Available => {
                let stream = linker.classes.load_builtin(class(true));
                stream_owner(stream, false, linker, &mut code);
                code.push(W::Call(internal(false, "available", "()I", linker)?));
                vec![]
            }
            Self::Close(input) => {
                let stream = linker.classes.load_builtin(class(input));
                stream_owner(stream, false, linker, &mut code);
                code.push(W::Call(close_method(linker)?));
                vec![]
            }
            Self::Byte(input) => byte(input, linker, &mut code)?,
            Self::Slice(input) => {
                let stream = linker.classes.load_builtin(class(input));
                stream_owner(stream, false, linker, &mut code);
                code.extend([W::LocalGet(1), W::LocalGet(2), W::LocalGet(3)]);
                if input {
                    stream_owner(stream, true, linker, &mut code);
                    code.extend([
                        W::I64ExtendI32S,
                        W::I64Const(1_000_000),
                        W::I64Mul,
                        W::Call(internal(false, "blockingRead", BLOCKING_READ, linker)?),
                    ]);
                } else {
                    code.push(W::Call(internal(
                        false,
                        "blockingWriteFully",
                        WRITE,
                        linker,
                    )?));
                }
                vec![]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn byte<R: Read + Seek>(
    input: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let data = if input { 1 } else { 2 };
    let array = linker.classes.load("[B")?;
    code.extend([W::I32Const(1), W::ArrayNewDefault(array), W::LocalSet(data)]);
    if !input {
        code.extend([
            W::LocalGet(data),
            cast(array),
            W::I32Const(0),
            W::LocalGet(1),
            W::ArraySet(array),
        ]);
    }
    let stream = if input {
        Builtin::InputStream
    } else {
        Builtin::OutputStream
    };
    code.extend([
        W::LocalGet(0),
        W::LocalGet(data),
        W::I32Const(0),
        W::I32Const(1),
        W::Call(virtual_call(
            stream,
            if input { "read" } else { "write" },
            if input { READ } else { WRITE },
            linker,
        )?),
    ]);
    if input {
        code.extend([
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(-1),
            W::Else,
            W::LocalGet(data),
            cast(array),
            W::I32Const(0),
            W::ArrayGetU(array),
            W::End,
        ]);
    }
    Ok(vec![PAYLOAD])
}

pub(in crate::wasm::bytecode::filesystem::path::channel::socket) fn blocking_io<R: Read + Seek>(
    class: u32,
    read: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    super::require_blocking(class, linker, code);
    let socket = &mut *linker;
    super::super::check_connected(class, socket, code);
    let byte_array = socket.classes.load("[B")?;
    nonnull(1, socket, code);
    writers::check_range(1, 2, 3, byte_array, socket, code);
    code.extend([W::LocalGet(3), W::I32Eqz, W::If(BlockType::Empty)]);
    if read {
        code.push(W::I32Const(0));
    }
    code.extend([W::Return, W::End]);
    let buffer = if read { 5 } else { 4 };
    let length = buffer + 1;
    let result = buffer + 2;
    let deadline = buffer + 3;
    let layout = nio::Layout::load(socket)?;
    let wrap = MethodRef {
        class: "java/nio/ByteBuffer".into(),
        name: "wrap".into(),
        descriptor: WRAP.into(),
    };
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(socket.call(class, &wrap, false)?),
        W::LocalSet(buffer),
    ]);
    if read {
        super::deadline(4, deadline, socket, code);
    } else {
        code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    }
    layout.remaining(buffer, code);
    if read {
        code.push(W::LocalSet(length));
    } else {
        code.extend([W::LocalTee(length), W::I32Eqz, W::BrIf(1)]);
    }
    super::super::transfer_buffer(
        class,
        read,
        buffer,
        length,
        result,
        None,
        read.then_some((deadline, false)),
        layout,
        socket,
        code,
    )?;
    if read {
        code.push(W::LocalGet(result));
        Ok(vec![PAYLOAD, ValType::I32, ValType::I32, ValType::I64])
    } else {
        code.extend([W::Br(0), W::End, W::End]);
        Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
    }
}
