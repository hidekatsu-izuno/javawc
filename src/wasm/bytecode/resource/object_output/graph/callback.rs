//! Per-class writeObject callback and the active default-field slot.

use super::super::*;
use crate::wasm::bytecode::{Signature, Value, classes::OBJECT, exceptions::io, link::NULL_REF};

const NOT_ACTIVE: Builtin = Builtin::IoException(io::Class::NotActive);
const END_BLOCK_DATA: i32 = 0x78;

pub(in crate::wasm::bytecode) struct Dispatch {
    stream: u32,
}

impl Dispatch {
    pub fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Self {
        Self {
            stream: linker.classes.load_builtin(STREAM),
        }
    }

    pub fn emit(self, targets: &[(u32, u32)]) -> (Signature, Body) {
        let mut code = Vec::new();
        for &(class, fields) in targets {
            code.extend([
                W::LocalGet(2),
                W::I32Const(class as i32 + 1),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(fields),
                W::Return,
                W::End,
            ]);
        }
        // The active id is supplied by the corresponding linked callback.
        code.extend([W::Unreachable, W::End]);
        (
            Signature {
                params: vec![Value::Ref(self.stream), Value::Ref(OBJECT), Value::Int],
                result: None,
            },
            Body::new([], code),
        )
    }
}

pub(super) fn invoke<R: Read + Seek>(
    stream: u32,
    target: u32,
    callback: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (frame, error) = (2, 7);
    let active_fields = [
        (ACTIVE_SLOT, 3),
        (ACTIVE_OBJECT, 4),
        (ACTIVE_MIRROR, 5),
        (ACTIVE_PUT, 6),
    ];
    let block = linker.classes.load_builtin(BLOCK);
    field(stream, FRAME, 0, code);
    code.push(W::LocalSet(frame));
    for (member, previous) in active_fields {
        field(stream, member, 0, code);
        code.push(W::LocalSet(previous));
    }
    put(
        stream,
        ACTIVE_SLOT,
        0,
        [W::I32Const(target as i32 + 1)],
        code,
    );
    put(stream, ACTIVE_OBJECT, 0, [W::LocalGet(1)], code);
    put(
        stream,
        ACTIVE_MIRROR,
        0,
        [W::Call(linker.class_mirror(target).1)],
        code,
    );
    put(stream, ACTIVE_PUT, 0, [W::RefNull(NULL_REF)], code);
    put(block, block::MODE, frame, [W::I32Const(1)], code);
    exceptions::open_catch(code);
    code.extend([W::LocalGet(1), W::LocalGet(0), W::Call(callback)]);
    drain(stream, frame, linker, code)?;
    put(block, block::MODE, frame, [W::I32Const(0)], code);
    data(
        stream,
        0,
        "writeByte",
        INT,
        [W::I32Const(END_BLOCK_DATA)],
        linker,
        code,
    )?;
    restore(stream, active_fields, code);
    code.push(W::Return);
    exceptions::close_catch(code);
    code.push(W::LocalSet(error));
    restore(stream, active_fields, code);
    code.extend([W::LocalGet(error), W::Throw(exceptions::TAG)]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn restore(stream: u32, active_fields: [(u32, u32); 4], code: &mut Vec<W<'static>>) {
    for (member, previous) in active_fields {
        put(stream, member, 0, [W::LocalGet(previous)], code);
    }
}

pub(in crate::wasm::bytecode) fn default_fields<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (slot, object, frame) = (1, 2, 3);
    let block = linker.classes.load_builtin(BLOCK);
    field(stream, ACTIVE_SLOT, 0, code);
    code.push(W::LocalSet(slot));
    take_active(stream, object, linker, code);
    field(stream, FRAME, 0, code);
    code.push(W::LocalSet(frame));
    drain(stream, frame, linker, code)?;
    put(block, block::MODE, frame, [W::I32Const(0)], code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(object),
        W::LocalGet(slot),
        W::Call(linker.object_output_graph(graph::Helper::DefaultFields)),
    ]);
    put(block, block::MODE, frame, [W::I32Const(1)], code);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}

pub(super) fn take_active<R: Read + Seek>(
    stream: u32,
    object: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(stream, ACTIVE_SLOT, 0, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    fail(NOT_ACTIVE, "not in call to writeObject", linker, code);
    code.push(W::End);
    field(stream, ACTIVE_OBJECT, 0, code);
    code.extend([W::LocalTee(object), W::RefIsNull, W::If(BlockType::Empty)]);
    fail(
        NOT_ACTIVE,
        "not in readObject invocation or fields already read",
        linker,
        code,
    );
    code.push(W::End);
    put(stream, ACTIVE_OBJECT, 0, [W::RefNull(NULL_REF)], code);
}

pub(super) fn write_external<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let (frame, previous, put_fields, error) = (2, 3, 4, 5);
    let block = linker.classes.load_builtin(BLOCK);
    let write = virtual_call(
        super::serialization::EXTERNALIZABLE,
        "writeExternal",
        "(Ljava/io/ObjectOutput;)V",
        linker,
    )?;
    let mut code = Vec::new();
    field(stream, FRAME, 0, &mut code);
    code.push(W::LocalSet(frame));
    // Nested external data must not consume an enclosing writeObject slot.
    field(stream, ACTIVE_SLOT, 0, &mut code);
    code.push(W::LocalSet(previous));
    field(stream, ACTIVE_PUT, 0, &mut code);
    code.push(W::LocalSet(put_fields));
    put(stream, ACTIVE_SLOT, 0, [W::I32Const(0)], &mut code);
    put(stream, ACTIVE_PUT, 0, [W::RefNull(NULL_REF)], &mut code);
    field(stream, LEGACY_PROTOCOL, 0, &mut code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    put(block, block::MODE, frame, [W::I32Const(1)], &mut code);
    code.push(W::End);
    let restore = |code: &mut Vec<W<'static>>| {
        put(stream, ACTIVE_SLOT, 0, [W::LocalGet(previous)], code);
        put(stream, ACTIVE_PUT, 0, [W::LocalGet(put_fields)], code);
    };
    exceptions::open_catch(&mut code);
    code.extend([W::LocalGet(1), W::LocalGet(0), W::Call(write)]);
    field(stream, LEGACY_PROTOCOL, 0, &mut code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    drain(stream, frame, linker, &mut code)?;
    put(block, block::MODE, frame, [W::I32Const(0)], &mut code);
    super::tag(stream, END_BLOCK_DATA, linker, &mut code)?;
    code.push(W::End);
    restore(&mut code);
    code.push(W::Return);
    exceptions::close_catch(&mut code);
    code.push(W::LocalSet(error));
    restore(&mut code);
    code.extend([W::LocalGet(error), W::Throw(exceptions::TAG), W::End]);
    Ok((
        super::field_signature(stream),
        Body::new([PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD], code),
    ))
}
