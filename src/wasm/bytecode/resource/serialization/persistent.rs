//! Normalize a class's initialized serialPersistentFields declaration.

use super::*;
use crate::java::classfile::{Field, MethodRef};
use crate::wasm::bytecode::{arrays::Helper as ArrayHelper, collections, streams};

pub(in crate::wasm::bytecode) const INVALID: u32 = 5;

pub(in crate::wasm::bytecode) fn declaration(
    file: &crate::java::classfile::ClassFile,
) -> Option<&Field> {
    if file.record_components().is_some() {
        return None;
    }
    file.fields.iter().find(|field| {
        field.name == "serialPersistentFields"
            && field.descriptor == FIELD_ARRAY
            && field.access & (PRIVATE | STATIC | FINAL) == PRIVATE | STATIC | FINAL
    })
}

pub(in crate::wasm::bytecode) fn normalize<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let descriptor = linker.builtin_instance(DESCRIPTOR);
    let member = linker.builtin_instance(MEMBER);
    let array = linker.classes.load(FIELD_ARRAY)?;
    let storage = linker
        .classes
        .reference_array()
        .expect("stream field array storage");
    let set_type = Builtin::Collections(collections::Class::HashSet);
    let set_class = linker.builtin_instance(set_type);
    let create_set = linker
        .construct(
            set_class,
            &MethodRef {
                class: set_type.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            set_class,
            set_class,
        )?
        .expect("HashSet constructor");
    let arrays = Builtin::Streams(streams::Class::Arrays);
    let sort = linker.call(
        member,
        &MethodRef {
            class: arrays.name().into(),
            name: "sort".into(),
            descriptor: "([Ljava/lang/Object;)V".into(),
        },
        false,
    )?;
    let clone = linker.array_helper(ArrayHelper::Clone);
    let get_signature = field_signature(member, linker)?;
    let (fields, size, seen, index, entry, name) = (2, 3, 4, 5, 6, 7);
    let (kind, primitive_offset, ref_offset, offset, message) = (8, 9, 10, 11, 12);
    let mut code = vec![
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(clone),
        W::LocalTee(fields),
        W::Call(sort),
        W::LocalGet(fields),
        cast(array),
        W::ArrayLen,
        W::LocalSet(size),
        W::StructNewDefault(set_class),
        W::LocalTee(seen),
        W::Call(create_set),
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
        W::LocalSet(entry),
        W::LocalGet(seen),
    ];
    field(member, field_metadata::NAME, entry, &mut code);
    code.extend([
        W::LocalTee(name),
        W::Call(virtual_call(
            set_type,
            "add",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(concat::word("multiple serializable fields named ", linker)),
        W::LocalGet(name),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(message),
    ]);
    put(descriptor, INVALID, [W::LocalGet(message)], &mut code);
    put(
        descriptor,
        MEMBERS,
        [W::I32Const(0), W::ArrayNewDefault(array)],
        &mut code,
    );
    put(descriptor, FLAGS, [W::I32Const(0)], &mut code);
    code.extend([
        W::Return,
        W::End,
        W::LocalGet(entry),
        W::Call(virtual_call(MEMBER, "getTypeCode", "()C", linker)?),
        W::LocalSet(kind),
    ]);
    named::matches_kind(Some(b'L'), kind, &mut code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(ref_offset),
        W::LocalTee(offset),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(ref_offset),
        W::Else,
        W::LocalGet(primitive_offset),
        W::LocalSet(offset),
    ]);
    for primitive in Primitive::VALUES {
        let tag = primitive.descriptor().as_bytes()[0];
        code.extend([
            W::LocalGet(kind),
            W::I32Const(i32::from(tag)),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(primitive_offset),
            W::I32Const(named::width(tag) as i32),
            W::I32Add,
            W::LocalSet(primitive_offset),
            W::End,
        ]);
    }
    code.extend([
        W::End,
        W::LocalGet(fields),
        cast(storage),
        W::LocalGet(index),
        W::LocalGet(name),
    ]);
    field(member, field_metadata::TYPE, entry, &mut code);
    code.extend([
        W::LocalGet(entry),
        W::Call(get_signature),
        W::LocalGet(offset),
    ]);
    field(member, field_metadata::UNSHARED, entry, &mut code);
    code.extend([
        W::StructNew(member),
        W::ArraySet(storage),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    put(descriptor, MEMBERS, [W::LocalGet(fields)], &mut code);
    put(descriptor, FLAGS, [W::I32Const(0)], &mut code);
    code.push(W::End);
    Ok((
        Signature {
            params: vec![Value::Ref(descriptor), Value::Ref(array)],
            result: None,
        },
        Body::new(
            [
                PAYLOAD,
                ValType::I32,
                PAYLOAD,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
            ],
            code,
        ),
    ))
}

pub(in crate::wasm::bytecode) fn field_signature<R: Read + Seek>(
    member: u32,
    linker: &mut Linker<R>,
) -> Result<u32> {
    field_metadata::signature(member, linker)
}

pub(in crate::wasm::bytecode) fn check<R: Read + Seek>(
    class: u32,
    descriptor: u32,
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, INVALID, descriptor, code);
    code.extend([
        W::LocalTee(message),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_with_field(
        linker.exception(Builtin::IoException(exceptions::io::Class::InvalidClass)),
        null(),
        W::LocalGet(message),
        |c| field(class, NAME, descriptor, c),
        code,
    );
    code.push(W::End);
}

fn put(
    descriptor: u32,
    field: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(0), cast(descriptor)]);
    code.extend(value);
    code.push(W::StructSet {
        struct_type_index: descriptor,
        field_index: field,
    });
}
