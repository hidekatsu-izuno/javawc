//! The incoming field view returned by ObjectInputStream.readFields.

use super::*;
use crate::wasm::bytecode::{boxing::Primitive, resource::serialization::named};

const OBJECTS: &str = "[Ljava/lang/Object;";
const BYTES: &str = "[B";
const LONGS: &str = "[J";

pub(in crate::wasm::bytecode) fn get<R: Read + Seek>(
    class: u32,
    kind: Option<u8>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let wire = linker.builtin_instance(WIRE_CLASS);
    let strings = linker.classes.load(OBJECTS)?;
    let bytes = linker.classes.load(BYTES)?;
    let longs = linker.classes.load(LONGS)?;
    let incoming = if kind.is_some() { 3 } else { 2 };
    let (names, kinds, length, index, actual, scratch) = (
        incoming + 1,
        incoming + 2,
        incoming + 3,
        incoming + 4,
        incoming + 5,
        incoming + 6,
    );
    field(class, fields::SLOT_DESCRIPTOR, 0, code);
    code.push(W::LocalSet(incoming));
    field(wire, fields::NAMES, incoming, code);
    code.extend([
        W::LocalTee(names),
        cast(strings),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
    field(wire, fields::KINDS, incoming, code);
    code.push(W::LocalSet(kinds));
    fields::loop_over(index, length, code);
    fields::array_get(names, strings, index, code);
    code.extend([W::LocalGet(1), W::Call(linker.string_equals())]);
    code.extend([
        W::LocalGet(kinds),
        cast(bytes),
        W::LocalGet(index),
        W::ArrayGetU(bytes),
        W::LocalSet(actual),
    ]);
    named::matches_kind(kind, actual, code);
    code.extend([W::I32And, W::If(BlockType::Empty)]);
    match kind {
        None => code.push(W::I32Const(0)),
        Some(b'L') => {
            field(class, fields::SLOT_REFERENCES, 0, code);
            code.extend([cast(strings), W::LocalGet(index), W::ArrayGet(strings)]);
        }
        Some(kind) => {
            field(class, fields::SLOT_PRIMITIVES, 0, code);
            code.extend([cast(longs), W::LocalGet(index), W::ArrayGet(longs)]);
            match kind {
                b'J' => {}
                b'D' => code.push(W::F64ReinterpretI64),
                b'F' => code.extend([W::I32WrapI64, W::F32ReinterpretI32]),
                b'B' => code.extend([W::I32WrapI64, W::I32Extend8S]),
                b'S' => code.extend([W::I32WrapI64, W::I32Extend16S]),
                b'Z' => code.extend([W::I64Eqz, W::I32Eqz]),
                _ => code.push(W::I32WrapI64),
            }
        }
    }
    code.extend([W::Return, W::End]);
    fields::next(index, code);

    field(wire, wire_values::MIRROR, incoming, code);
    code.extend([
        W::I32Const(1),
        W::Call(linker.serialization_lookup()),
        W::LocalGet(1),
        W::Call(virtual_call(
            serialization::DESCRIPTOR,
            "getField",
            named::FIND_FIELD,
            linker,
        )?),
        W::LocalTee(scratch),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(scratch),
        W::Call(virtual_call(
            serialization::MEMBER,
            "getTypeCode",
            "()C",
            linker,
        )?),
        W::LocalSet(actual),
    ]);
    named::matches_kind(kind, actual, code);
    code.extend([
        W::If(BlockType::Empty),
        if kind.is_some() {
            W::LocalGet(2)
        } else {
            W::I32Const(1)
        },
        W::Return,
        W::End,
        W::End,
    ]);
    named::no_field(kind, 1, scratch, linker, code);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

pub(in crate::wasm::bytecode) fn descriptor<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, fields::SLOT_DESCRIPTOR, 0, code);
    code.push(W::Call(linker.object_graph(Helper::DescriptorObject)));
    Ok(vec![])
}

pub(super) fn descriptor_object<R: Read + Seek>(
    wire: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let mut code = vec![W::LocalGet(0), W::LocalSet(1)];
    let (descriptor, locals) = build_descriptor(wire, linker, &mut code)?;
    code.push(W::End);
    Ok((
        Signature {
            params: vec![Value::Ref(wire)],
            result: Some(Value::Ref(descriptor)),
        },
        Body::new(locals, code),
    ))
}

fn build_descriptor<R: Read + Seek>(
    wire: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<(u32, Vec<ValType>)> {
    let descriptor = linker.builtin_instance(serialization::DESCRIPTOR);
    let member = linker.builtin_instance(serialization::MEMBER);
    let objects = linker.classes.load(OBJECTS)?;
    let bytes = linker.classes.load(BYTES)?;
    let array = linker.classes.load(serialization::FIELD_ARRAY)?;
    let storage = linker
        .classes
        .reference_array()
        .expect("field array storage");
    let (incoming, names, kinds, signatures, length, members, index, kind) =
        (1, 2, 3, 4, 5, 6, 7, 8);
    let (mirror, signature, primitive_offset, reference_offset, offset, result) =
        (9, 10, 11, 12, 13, 14);
    field(wire, METADATA, incoming, code);
    code.extend([
        W::LocalTee(result),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(result),
        W::Return,
        W::End,
    ]);
    field(wire, fields::NAMES, incoming, code);
    code.extend([
        W::LocalTee(names),
        cast(objects),
        W::ArrayLen,
        W::LocalTee(length),
        W::ArrayNewDefault(array),
        W::LocalSet(members),
    ]);
    field(wire, fields::KINDS, incoming, code);
    code.push(W::LocalSet(kinds));
    field(wire, SIGNATURES, incoming, code);
    code.push(W::LocalSet(signatures));
    fields::loop_over(index, length, code);
    code.extend([
        W::LocalGet(kinds),
        cast(bytes),
        W::LocalGet(index),
        W::ArrayGetU(bytes),
        W::LocalSet(kind),
    ]);
    fields::is_reference(kind, code);
    code.push(W::If(BlockType::Empty));
    let object = linker.classes.load_builtin(Builtin::Object);
    code.extend([W::Call(linker.class_mirror(object).1), W::LocalSet(mirror)]);
    fields::array_get(signatures, objects, index, code);
    code.extend([
        W::LocalSet(signature),
        W::LocalGet(reference_offset),
        W::LocalTee(offset),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(reference_offset),
        W::Else,
    ]);
    for primitive in Primitive::VALUES {
        let tag = primitive.descriptor().as_bytes()[0];
        code.extend([
            W::LocalGet(kind),
            W::I32Const(i32::from(tag)),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(linker.primitive_mirror(primitive).1),
            W::LocalSet(mirror),
            W::Call(concat::word(primitive.descriptor(), linker)),
            W::LocalSet(signature),
            W::End,
        ]);
    }
    code.extend([W::LocalGet(primitive_offset), W::LocalTee(offset)]);
    fields::width(kind, code);
    code.extend([
        W::I32Add,
        W::LocalSet(primitive_offset),
        W::End,
        W::LocalGet(members),
        cast(storage),
        W::LocalGet(index),
    ]);
    fields::array_get(names, objects, index, code);
    code.extend([
        W::LocalGet(mirror),
        W::LocalGet(signature),
        W::LocalGet(offset),
    ]);
    fields::unshared(
        wire,
        incoming,
        [names, objects, index],
        result,
        linker,
        code,
    )?;
    code.extend([W::StructNew(member), W::ArraySet(storage)]);
    fields::next(index, code);
    field(wire, wire_values::MIRROR, incoming, code);
    field(wire, STREAM_NAME, incoming, code);
    field(wire, UID, incoming, code);
    code.extend([W::LocalGet(members), W::I32Const(0), null()]);
    field(wire, wire_values::FLAGS, incoming, code);
    code.extend([W::StructNew(descriptor), W::LocalSet(result)]);
    put(wire, METADATA, incoming, [W::LocalGet(result)], code);
    code.push(W::LocalGet(result));
    Ok((
        descriptor,
        vec![
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            ValType::I32,
            PAYLOAD,
        ],
    ))
}
