//! ByteBuffer reads for the runtime stream and for ServletInputStream wrappers.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{self as abi, Import},
        bytecode::{
            documents,
            exceptions::{self, Builtin, PAYLOAD},
            link::Linker,
            nio,
        },
    },
};

use super::{Class, emit};

pub(super) fn read_buffer<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TARGET: u32 = 1;
    const LENGTH: u32 = 2;
    const COUNT: u32 = 3;
    const COPY: u32 = 4;
    const POSITION: u32 = 5;
    let layout = nio::Layout::load(linker)?;
    let native = linker.classes.builtin(class) == Some(Builtin::Servlet(Class::InputImpl));
    nio::nonnull(TARGET, linker, code);
    if native {
        let read_only = documents::virtual_call(
            Builtin::Nio(nio::Class::ByteBuffer),
            "isReadOnly",
            "()Z",
            linker,
        )?;
        code.extend(emit::get(class, 0, 0));
        layout.positioned_contents(TARGET, code);
        layout.remaining(TARGET, code);
        code.extend([
            W::LocalGet(TARGET),
            W::Call(read_only),
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(abi::SERVLET_READ_ONLY_BUFFER),
            W::Else,
            W::I32Const(abi::SERVLET_READ_BUFFER),
            W::End,
            W::Call(linker.import(Import::ServletReadBody)),
            W::LocalSet(COUNT),
        ]);
        for (status, exception) in [
            (abi::SERVLET_BODY_ERROR, Builtin::IOException),
            (
                abi::SERVLET_BODY_READ_ONLY,
                Builtin::ReadOnlyBufferException,
            ),
        ] {
            code.extend([
                W::LocalGet(COUNT),
                W::I32Const(status),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            code.extend(exceptions::throw_new(linker.exception(exception)));
            code.push(W::End);
        }
        super::asynchronous::require_ready(COUNT, linker, code);
        code.extend([
            W::LocalGet(COUNT),
            W::I32Const(0),
            W::I32GtS,
            W::If(BlockType::Empty),
        ]);
        layout.set(TARGET, nio::LIMIT, code, |code| {
            layout.get(TARGET, nio::POSITION, code);
            code.extend([W::LocalGet(COUNT), W::I32Add]);
        });
        code.extend([W::End, W::LocalGet(COUNT)]);
        Ok(vec![ValType::I32; 2])
    } else {
        code.extend([
            W::LocalGet(0),
            W::Call(emit::virtual_method(
                class,
                Class::Input,
                "isReady",
                "()Z",
                linker,
            )?),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalStateException),
        ));
        code.push(W::End);
        layout.remaining(TARGET, code);
        code.extend([
            W::LocalTee(LENGTH),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
        let read = MethodRef {
            class: Builtin::InputStream.name().into(),
            name: "read".into(),
            descriptor: "([B)I".into(),
        };
        let call = linker.virtual_call(class, &read, false)?.0;
        let put = documents::virtual_call(
            Builtin::Nio(nio::Class::ByteBuffer),
            "put",
            "([BII)Ljava/nio/ByteBuffer;",
            linker,
        )?;
        code.extend([
            W::LocalGet(0),
            W::LocalGet(LENGTH),
            W::ArrayNewDefault(layout.array),
            W::LocalTee(COPY),
            W::Call(call),
            W::LocalTee(COUNT),
            W::I32Const(-1),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
        ]);
        layout.get(TARGET, nio::POSITION, code);
        code.extend([
            W::LocalSet(POSITION),
            W::LocalGet(TARGET),
            W::LocalGet(COPY),
            W::I32Const(0),
            W::LocalGet(COUNT),
            W::Call(put),
            W::Drop,
        ]);
        layout.set(TARGET, nio::POSITION, code, |code| {
            code.push(W::LocalGet(POSITION))
        });
        layout.set(TARGET, nio::LIMIT, code, |code| {
            code.extend([W::LocalGet(POSITION), W::LocalGet(COUNT), W::I32Add]);
        });
        code.push(W::LocalGet(COUNT));
        Ok(vec![ValType::I32, ValType::I32, PAYLOAD, ValType::I32])
    }
}

pub(super) fn read_line<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ARRAY: u32 = 1;
    const OFFSET: u32 = 2;
    const LENGTH: u32 = 3;
    const COUNT: u32 = 4;
    const BYTE: u32 = 5;
    if linker.classes.builtin(class) == Some(Builtin::Servlet(Class::InputImpl)) {
        code.extend(emit::get(class, 0, 0));
        code.extend([
            W::I32Const(abi::SERVLET_BODY_BLOCKING),
            W::Call(linker.import(Import::ServletBodyState)),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalStateException),
        ));
        code.push(W::End);
    }
    let array = linker.classes.load("[B")?;
    let read = linker
        .virtual_call(
            class,
            &MethodRef {
                class: Builtin::InputStream.name().into(),
                name: "read".into(),
                descriptor: "()I".into(),
            },
            false,
        )?
        .0;
    code.extend([
        W::LocalGet(LENGTH),
        W::I32Const(0),
        W::I32LeS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::Call(read),
        W::LocalTee(BYTE),
        W::I32Const(-1),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(ARRAY),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NullPointerException),
    ));
    code.extend([
        W::End,
        W::LocalGet(OFFSET),
        W::LocalGet(ARRAY),
        emit::cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ArrayIndexOutOfBoundsException),
    ));
    code.extend([
        W::End,
        W::LocalGet(ARRAY),
        emit::cast(array),
        W::LocalGet(OFFSET),
        W::LocalGet(BYTE),
        W::ArraySet(array),
        W::LocalGet(OFFSET),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(OFFSET),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(COUNT),
        W::LocalGet(LENGTH),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(BYTE),
        W::I32Const(10),
        W::I32Eq,
        W::BrIf(1),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(COUNT),
        W::I32Const(-1),
        W::LocalGet(COUNT),
        W::Select,
    ]);
    Ok(vec![ValType::I32; 2])
}
