//! Dynamic stream descriptors and default writes for serialPersistentFields.

use super::*;
use crate::wasm::bytecode::resource::serialization::{named, persistent};

pub(super) fn descriptor<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let metadata = linker.builtin_instance(serialization::DESCRIPTOR);
    let member = linker.builtin_instance(serialization::MEMBER);
    let array = linker.classes.load(serialization::FIELD_ARRAY)?;
    let storage = linker
        .classes
        .reference_array()
        .expect("stream field array storage");
    let signature = persistent::field_signature(member, linker)?;
    let (fields, size, index, item, kind) = (3, 4, 5, 6, 7);
    field(metadata, serialization::MEMBERS, 1, code);
    code.extend([
        W::LocalTee(fields),
        cast(array),
        W::ArrayLen,
        W::LocalSet(size),
    ]);
    data(
        stream,
        0,
        "writeShort",
        INT,
        [W::LocalGet(size)],
        linker,
        code,
    )?;
    code.extend([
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
        W::LocalTee(item),
        W::Call(virtual_call(
            serialization::MEMBER,
            "getTypeCode",
            "()C",
            linker,
        )?),
        W::LocalSet(kind),
    ]);
    data(
        stream,
        0,
        "writeByte",
        INT,
        [W::LocalGet(kind)],
        linker,
        code,
    )?;
    let get_name = virtual_call(
        serialization::MEMBER,
        "getName",
        "()Ljava/lang/String;",
        linker,
    )?;
    data(
        stream,
        0,
        "writeUTF",
        TEXT,
        [W::LocalGet(item), W::Call(get_name)],
        linker,
        code,
    )?;
    named::matches_kind(Some(b'L'), kind, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(item),
        W::Call(signature),
        W::I32Const(0),
        W::Call(linker.object_output_graph(Helper::TypeString)),
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ])
}

pub(super) fn defaults<R: Read + Seek>(
    stream: u32,
    target: u32,
    file: &crate::java::classfile::ClassFile,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (metadata, matched, member) = (2, 3, 4);
    let descriptor = linker.builtin_instance(serialization::DESCRIPTOR);
    let array = linker.classes.load(serialization::FIELD_ARRAY)?;
    let factory = linker.serialization_factory(serialization::Target::Linked(target));
    code.extend([
        W::Call(linker.class_mirror(target).1),
        W::Call(factory),
        W::LocalSet(metadata),
    ]);
    let fields = serialization::ordered_fields(&file.fields, true);
    for field in &fields {
        bound(metadata, member, field, linker, code)?;
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(matched),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(matched),
            W::End,
        ]);
    }
    field(descriptor, serialization::MEMBERS, metadata, code);
    code.extend([
        cast(array),
        W::ArrayLen,
        W::LocalGet(matched),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    let name = concat::word(&linker.classes.binary_name(target), linker);
    exceptions::throw_with_field(
        linker.exception(Builtin::IoException(exceptions::io::Class::InvalidClass)),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::Call(concat::word(
            "unmatched serializable field(s) declared",
            linker,
        )),
        |c| c.push(W::Call(name)),
        code,
    );
    code.push(W::End);
    for field in fields {
        bound(metadata, member, field, linker, code)?;
        code.push(W::If(BlockType::Empty));
        let slot = linker.constant_field(
            target,
            &FieldRef {
                class: file.name.clone(),
                name: field.name.clone(),
                descriptor: field.descriptor.clone(),
            },
            false,
        )?;
        let value = [
            W::LocalGet(1),
            cast(target),
            W::StructGet {
                struct_type_index: target,
                field_index: slot.index,
            },
        ];
        let kind = field.descriptor.as_bytes()[0];
        if matches!(kind, b'L' | b'[') {
            code.push(W::LocalGet(0));
            code.extend(value);
            code.extend([
                W::LocalGet(member),
                W::Call(virtual_call(
                    serialization::MEMBER,
                    "isUnshared",
                    "()Z",
                    linker,
                )?),
                W::Call(linker.object_output_graph(Helper::Value)),
            ]);
        } else {
            primitive(stream, kind, value, linker, code)?;
        }
        code.push(W::End);
    }
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}

pub(in crate::wasm::bytecode) fn bound<R: Read + Seek>(
    metadata: u32,
    member: u32,
    field: &crate::java::classfile::Field,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(serialization::MEMBER);
    code.extend([
        W::LocalGet(metadata),
        W::Call(concat::word(&field.name, linker)),
        W::Call(virtual_call(
            serialization::DESCRIPTOR,
            "getField",
            named::FIND_FIELD,
            linker,
        )?),
        W::LocalTee(member),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(member),
        W::Call(persistent::field_signature(class, linker)?),
        W::Call(concat::word(&field.descriptor, linker)),
        W::Call(linker.string_equals()),
        W::End,
    ]);
    Ok(())
}
