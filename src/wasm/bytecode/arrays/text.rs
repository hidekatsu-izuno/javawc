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
    render(primitive, false, linker, code)
}

pub(in crate::wasm::bytecode) fn deep_text<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<super::Body> {
    let mut code = vec![];
    let locals = render(None, true, linker, &mut code)?;
    code.push(W::End);
    Ok(super::Body::new(locals, code))
}

fn render<R: Read + Seek>(
    primitive: Option<Primitive>,
    deep: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let builder_local = 1 + u32::from(deep);
    let length = builder_local + 1;
    let index = length + 1;
    let element = index + 1;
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
        W::LocalTee(length),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word("[]", linker)),
        W::Return,
        W::End,
    ]);
    if deep {
        // Each path node stores the active array and its parent. Siblings may share arrays.
        code.extend([
            W::LocalGet(1),
            W::LocalSet(element),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(element),
            W::RefIsNull,
            W::BrIf(1),
            W::LocalGet(element),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::I32Const(0),
            W::ArrayGet(array),
            W::LocalGet(0),
            W::RefEq,
            W::If(BlockType::Empty),
            W::Call(word("[...]", linker)),
            W::Return,
            W::End,
            W::LocalGet(element),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::I32Const(1),
            W::ArrayGet(array),
            W::LocalSet(element),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(0),
            W::LocalGet(1),
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 2,
            },
            W::LocalSet(1),
        ]);
    }
    code.extend([
        W::StructNewDefault(builder),
        W::LocalTee(builder_local),
        W::Call(constructor),
        W::LocalGet(builder_local),
        W::Call(word("[", linker)),
        W::Call(append_text),
        W::Drop,
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::If(BlockType::Empty),
        W::LocalGet(builder_local),
        W::Call(word(", ", linker)),
        W::Call(append_text),
        W::Drop,
        W::End,
        W::LocalGet(builder_local),
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::LocalGet(index),
        component.get(array),
    ]);
    if deep {
        code.extend([W::LocalSet(element), W::Block(BlockType::Result(PAYLOAD))]);
        for kind in Primitive::VALUES {
            let desc = format!("[{}", kind.descriptor());
            let heap = linker.classes.load(&desc)?;
            let format = super::content::arrays_call(
                "toString",
                &format!("({desc})Ljava/lang/String;"),
                linker,
            )?;
            code.extend([
                W::LocalGet(element),
                W::RefTestNonNull(HeapType::Concrete(heap)),
                W::If(BlockType::Empty),
                W::LocalGet(element),
                W::Call(format),
                W::Br(1),
                W::End,
            ]);
        }
        code.extend([
            W::LocalGet(element),
            W::RefTestNonNull(HeapType::Concrete(array)),
            W::If(BlockType::Empty),
            W::LocalGet(element),
            W::LocalGet(1),
            W::Call(linker.deep_array_text()),
            W::Br(1),
            W::End,
            W::LocalGet(element),
            W::End,
        ]);
    }
    code.extend([
        W::Call(append_element),
        W::Drop,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(index),
        W::LocalGet(length),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::LocalGet(builder_local),
        W::Call(word("]", linker)),
        W::Call(append_text),
        W::Call(finish),
    ]);
    let mut locals = vec![PAYLOAD, ValType::I32, ValType::I32];
    if deep {
        locals.push(PAYLOAD);
    }
    Ok(locals)
}
