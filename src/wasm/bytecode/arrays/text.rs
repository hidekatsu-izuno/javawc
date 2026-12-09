use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;

use super::Component;
use crate::wasm::bytecode::{
    boxing::Primitive,
    classes::OBJECT,
    concat::word,
    documents::virtual_call,
    exceptions::{Builtin, PAYLOAD},
    link::Linker,
    streams,
};

pub(in crate::wasm::bytecode) fn to_string<R: Read + Seek>(
    primitive: Option<Primitive>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BUILDER: u32 = 1;
    const LENGTH: u32 = 2;
    const INDEX: u32 = 3;
    let (array, component, argument) = if let Some(primitive) = primitive {
        let descriptor = primitive.descriptor();
        let array = linker.classes.load(&format!("[{descriptor}"))?;
        let argument = if matches!(primitive, Primitive::Byte | Primitive::Short) {
            "I"
        } else {
            descriptor
        };
        (
            array,
            Component::Primitive(descriptor.as_bytes()[0]),
            argument,
        )
    } else {
        linker.classes.load("[Ljava/lang/Object;")?;
        (
            linker.classes.reference_array().unwrap(),
            Component::Reference(OBJECT),
            "Ljava/lang/Object;",
        )
    };
    let caller = linker
        .classes
        .load_builtin(Builtin::Streams(streams::Class::Arrays));
    let builder = linker.builtin_instance(Builtin::StringBuilder);
    let constructor = linker
        .construct(
            caller,
            &MethodRef {
                class: Builtin::StringBuilder.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            builder,
            builder,
        )?
        .context("StringBuilder constructor")?;
    let append_text = virtual_call(
        Builtin::StringBuilder,
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        linker,
    )?;
    let append_element = virtual_call(
        Builtin::StringBuilder,
        "append",
        &format!("({argument})Ljava/lang/StringBuilder;"),
        linker,
    )?;
    let finish = virtual_call(
        Builtin::StringBuilder,
        "toString",
        "()Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(word("null", linker)),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word("[]", linker)),
        W::Return,
        W::End,
        W::StructNewDefault(builder),
        W::LocalTee(BUILDER),
        W::Call(constructor),
        W::LocalGet(BUILDER),
        W::Call(word("[", linker)),
        W::Call(append_text),
        W::Drop,
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::If(BlockType::Empty),
        W::LocalGet(BUILDER),
        W::Call(word(", ", linker)),
        W::Call(append_text),
        W::Drop,
        W::End,
        W::LocalGet(BUILDER),
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::LocalGet(INDEX),
        component.get(array),
        W::Call(append_element),
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(INDEX),
        W::LocalGet(LENGTH),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::LocalGet(BUILDER),
        W::Call(word("]", linker)),
        W::Call(append_text),
        W::Call(finish),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}
