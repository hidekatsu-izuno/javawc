//! Named output fields, buffered in wire order until writeFields.

use super::super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    exceptions::io,
    resource::serialization::{self, named},
};

const PUT: Builtin = Builtin::Serialization(serialization::Class::PutValues);
const NOT_ACTIVE: Builtin = Builtin::IoException(io::Class::NotActive);
const BYTE_ARRAY: &str = "[B";
const OBJECT_ARRAY: &str = "[Ljava/lang/Object;";

pub(in crate::wasm::bytecode) fn create<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (buffer, descriptor, fields, size, index, tag, length, references) =
        (1, 2, 3, 4, 5, 6, 7, 8);
    let byte_array = linker.classes.load(BYTE_ARRAY)?;
    let object_array = linker.classes.load(OBJECT_ARRAY)?;
    let members = linker.classes.load(serialization::FIELD_ARRAY)?;
    let storage = linker
        .classes
        .reference_array()
        .expect("field array storage");
    let put_class = linker.builtin_instance(PUT);
    field(stream, ACTIVE_PUT, 0, code);
    code.extend([
        W::LocalTee(buffer),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([W::LocalGet(buffer), W::Return, W::End]);
    graph::callback::take_active(stream, 1, linker, code);
    field(stream, ACTIVE_MIRROR, 0, code);
    code.extend([
        W::I32Const(1),
        W::Call(linker.serialization_lookup()),
        W::LocalTee(descriptor),
        W::Call(virtual_call(
            serialization::DESCRIPTOR,
            "getFields",
            "()[Ljava/io/ObjectStreamField;",
            linker,
        )?),
        W::LocalTee(fields),
        cast(members),
        W::ArrayLen,
        W::LocalSet(size),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(size),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(fields),
        cast(storage),
        W::LocalGet(index),
        W::ArrayGet(storage),
        W::Call(virtual_call(
            serialization::MEMBER,
            "getTypeCode",
            "()C",
            linker,
        )?),
        W::LocalSet(tag),
    ]);
    named::matches_kind(Some(b'L'), tag, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(references),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(references),
        W::Else,
    ]);
    for primitive in Primitive::VALUES {
        let kind = primitive.descriptor().as_bytes()[0];
        code.extend([
            W::LocalGet(tag),
            W::I32Const(i32::from(kind)),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(length),
            W::I32Const(named::width(kind) as i32),
            W::I32Add,
            W::LocalSet(length),
            W::End,
        ]);
    }
    code.extend([
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        W::LocalGet(descriptor),
        W::LocalGet(length),
        W::ArrayNewDefault(byte_array),
        W::LocalGet(references),
        W::ArrayNewDefault(object_array),
        W::StructNew(put_class),
        W::LocalSet(buffer),
    ]);
    put(stream, ACTIVE_PUT, 0, [W::LocalGet(buffer)], code);
    code.push(W::LocalGet(buffer));
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

pub(in crate::wasm::bytecode) fn put_value<R: Read + Seek>(
    class: u32,
    kind: u8,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (member, actual, offset, packed) = (3, 4, 5, 6);
    field(class, named::PUT_DESCRIPTOR, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            serialization::DESCRIPTOR,
            "getField",
            named::FIND_FIELD,
            linker,
        )?),
        W::LocalTee(member),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    named::no_field(Some(kind), 1, member, linker, code);
    code.extend([
        W::End,
        W::LocalGet(member),
        W::Call(virtual_call(
            serialization::MEMBER,
            "getTypeCode",
            "()C",
            linker,
        )?),
        W::LocalSet(actual),
    ]);
    named::matches_kind(Some(kind), actual, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    named::no_field(Some(kind), 1, member, linker, code);
    code.extend([
        W::End,
        W::LocalGet(member),
        W::Call(virtual_call(
            serialization::MEMBER,
            "getOffset",
            "()I",
            linker,
        )?),
        W::LocalSet(offset),
    ]);
    if kind == b'L' {
        let array = linker.classes.load(OBJECT_ARRAY)?;
        field(class, named::PUT_REFERENCES, 0, code);
        code.extend([
            cast(array),
            W::LocalGet(offset),
            W::LocalGet(2),
            W::ArraySet(array),
        ]);
        return Ok(vec![PAYLOAD, ValType::I32, ValType::I32]);
    }
    code.push(W::LocalGet(2));
    match kind {
        b'J' => {}
        b'D' | b'F' => {
            let (primitive, name, descriptor) = if kind == b'F' {
                (Primitive::Float, "floatToIntBits", "(F)I")
            } else {
                (Primitive::Double, "doubleToLongBits", "(D)J")
            };
            code.push(W::Call(linker.call(
                class,
                &MethodRef {
                    class: primitive.wrapper().into(),
                    name: name.into(),
                    descriptor: descriptor.into(),
                },
                false,
            )?));
            if kind == b'F' {
                code.push(W::I64ExtendI32U);
            }
        }
        _ => code.push(W::I64ExtendI32U),
    }
    code.push(W::LocalSet(packed));
    let array = linker.classes.load(BYTE_ARRAY)?;
    let width = named::width(kind);
    for index in 0..width {
        field(class, named::PUT_PRIMITIVES, 0, code);
        code.extend([
            cast(array),
            W::LocalGet(offset),
            W::I32Const(index as i32),
            W::I32Add,
            W::LocalGet(packed),
            W::I64Const(i64::from((width - index - 1) * 8)),
            W::I64ShrU,
            W::I32WrapI64,
            W::ArraySet(array),
        ]);
    }
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32, ValType::I64])
}

pub(in crate::wasm::bytecode) fn write<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (buffer, frame, index, references, len) = (1, 2, 3, 4, 5);
    field(stream, ACTIVE_PUT, 0, code);
    code.extend([W::LocalTee(buffer), W::RefIsNull, W::If(BlockType::Empty)]);
    fail(NOT_ACTIVE, "no current PutField object", linker, code);
    code.push(W::End);
    let block = linker.classes.load_builtin(BLOCK);
    field(stream, FRAME, 0, code);
    code.push(W::LocalSet(frame));
    drain(stream, frame, linker, code)?;
    super::super::put(block, block::MODE, frame, [W::I32Const(0)], code);
    let layout = Data {
        buffer,
        stream: 0,
        index,
        references,
        len,
    };
    write_bytes(layout, Some(frame), linker, code)?;
    write_objects(layout, false, linker, code)?;
    super::super::put(block, block::MODE, frame, [W::I32Const(1)], code);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ])
}

pub(in crate::wasm::bytecode) fn deprecated_write<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, named::PUT_STREAM, 0, code);
    code.extend([W::LocalGet(1), W::RefEq, W::I32Eqz, W::If(BlockType::Empty)]);
    fail(
        Builtin::IllegalArgumentException,
        "wrong stream",
        linker,
        code,
    );
    code.push(W::End);
    let layout = Data {
        buffer: 0,
        stream: 1,
        index: 2,
        references: 3,
        len: 4,
    };
    write_bytes(layout, None, linker, code)?;
    write_objects(layout, true, linker, code)?;
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ])
}

#[derive(Clone, Copy)]
struct Data {
    buffer: u32,
    stream: u32,
    index: u32,
    references: u32,
    len: u32,
}

fn write_bytes<R: Read + Seek>(
    layout: Data,
    frame: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let put_class = linker.builtin_instance(PUT);
    let byte_array = linker.classes.load(BYTE_ARRAY)?;
    code.push(W::LocalGet(frame.unwrap_or(layout.stream)));
    field(put_class, named::PUT_PRIMITIVES, layout.buffer, code);
    code.push(W::I32Const(0));
    field(put_class, named::PUT_PRIMITIVES, layout.buffer, code);
    let write = if frame.is_some() {
        let stream = linker.classes.load_builtin(STREAM);
        block_call(stream, "write", RANGE, linker)?
    } else {
        virtual_call(OBJECT_OUTPUT, "write", RANGE, linker)?
    };
    code.extend([cast(byte_array), W::ArrayLen, W::Call(write)]);
    Ok(())
}

fn write_objects<R: Read + Seek>(
    layout: Data,
    deprecated: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let Data {
        buffer,
        stream,
        index,
        references,
        len,
    } = layout;
    let put_class = linker.builtin_instance(PUT);
    let object_array = linker.classes.load(OBJECT_ARRAY)?;
    let descriptor = linker.builtin_instance(serialization::DESCRIPTOR);
    let array = linker.classes.load(serialization::FIELD_ARRAY)?;
    let array_storage = linker
        .classes
        .reference_array()
        .expect("stream field array storage");
    let (metadata, unshared) = (len + 1, len + 2);
    field(put_class, named::PUT_DESCRIPTOR, buffer, code);
    code.push(W::LocalSet(metadata));
    field(descriptor, serialization::MEMBERS, metadata, code);
    code.push(W::LocalSet(metadata));
    field(put_class, named::PUT_REFERENCES, buffer, code);
    code.extend([
        W::LocalTee(references),
        cast(object_array),
        W::ArrayLen,
        W::LocalSet(len),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(len),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(metadata),
        cast(array_storage),
        W::LocalGet(metadata),
        cast(array),
        W::ArrayLen,
        W::LocalGet(len),
        W::I32Sub,
        W::LocalGet(index),
        W::I32Add,
        W::ArrayGet(array_storage),
        W::Call(virtual_call(
            serialization::MEMBER,
            "isUnshared",
            "()Z",
            linker,
        )?),
        W::LocalSet(unshared),
    ]);
    if deprecated {
        code.extend([W::LocalGet(unshared), W::If(BlockType::Empty)]);
        fail(
            Builtin::IOException,
            "cannot write unshared object",
            linker,
            code,
        );
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(stream),
        W::LocalGet(references),
        cast(object_array),
        W::LocalGet(index),
        W::ArrayGet(object_array),
    ]);
    if deprecated {
        code.push(W::Call(virtual_call(
            OBJECT_OUTPUT,
            "writeObject",
            OBJECT,
            linker,
        )?));
    } else {
        code.extend([
            W::LocalGet(unshared),
            W::Call(linker.object_output_graph(graph::Helper::Value)),
        ]);
    }
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}
