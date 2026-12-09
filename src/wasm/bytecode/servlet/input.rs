//! ByteBuffer reads for the runtime stream and for ServletInputStream wrappers.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{self as abi, Import},
        bytecode::{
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
    let layout = nio::Layout::load(linker)?;
    let native = linker.classes.builtin(class) == Some(Builtin::Servlet(Class::InputImpl));
    nio::nonnull(TARGET, linker, code);
    if !native {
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
    }
    layout.remaining(TARGET, code);
    code.extend([
        W::LocalTee(LENGTH),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    layout.require_writable(TARGET, linker, code);
    if native {
        code.extend(emit::get(class, 0, 0));
        layout.positioned_contents(TARGET, code);
        code.extend([
            W::LocalGet(LENGTH),
            W::I32Const(0),
            W::Call(linker.import(Import::ServletReadBody)),
            W::LocalTee(COUNT),
            W::I32Const(abi::SERVLET_BODY_ERROR),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IOException),
        ));
        code.push(W::End);
        super::asynchronous::require_ready(COUNT, linker, code);
    } else {
        let read = MethodRef {
            class: Builtin::InputStream.name().into(),
            name: "read".into(),
            descriptor: "([BII)I".into(),
        };
        let call = linker.virtual_call(class, &read, false)?.0;
        code.extend([
            W::LocalGet(0),
            W::LocalGet(LENGTH),
            W::ArrayNewDefault(layout.array),
            W::LocalTee(COPY),
            W::I32Const(0),
            W::LocalGet(LENGTH),
            W::Call(call),
            W::LocalTee(COUNT),
            W::I32Const(0),
            W::I32GtS,
            W::If(BlockType::Empty),
        ]);
        layout.positioned_contents(TARGET, code);
        code.extend([
            W::LocalGet(COPY),
            emit::cast(layout.array),
            W::I32Const(0),
            W::LocalGet(COUNT),
            layout.copy(),
            W::End,
        ]);
    }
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
    Ok(if native {
        vec![ValType::I32; 2]
    } else {
        vec![ValType::I32, ValType::I32, PAYLOAD]
    })
}
