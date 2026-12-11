//! Lazily renders method types constructed from runtime class mirrors.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{Body, Signature, Value, reflection::CLASS_ID};

use super::{
    BUILTIN, Builtin, DESCRIPTOR, DISPLAY, Linker, PARAMETERS, PAYLOAD, Primitive, RETURN, concat,
    load,
};

const CACHED: u32 = 1;
const BUILDER: u32 = 2;
const PARAMETERS_ARRAY: u32 = 3;
const COUNT: u32 = 4;
const INDEX: u32 = 5;
const TYPE: u32 = 6;
const CLASS_KEY: u32 = 7;
const COMPONENT: u32 = 8;

pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
    descriptor: bool,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(BUILTIN);
    let string = linker.runtime_string();
    let builder = linker.builtin_instance(Builtin::StringBuilder);
    let parameters = linker.classes.load("[Ljava/lang/Class;")?;
    let field = if descriptor { DESCRIPTOR } else { DISPLAY };
    let ctor = method("java/lang/StringBuilder", "<init>", "()V");
    let ctor = linker
        .construct(class, &ctor, builder, builder)?
        .context("StringBuilder constructor")?;
    let append = virtual_method(
        class,
        "java/lang/StringBuilder",
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        linker,
    )?;
    let finish = virtual_method(
        class,
        "java/lang/StringBuilder",
        "toString",
        "()Ljava/lang/String;",
        linker,
    )?;
    let mut code = Vec::new();
    load(class, field, &mut code);
    code.extend([
        W::LocalTee(CACHED),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CACHED),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::Call(linker.initialize(builder)),
        W::StructNewDefault(builder),
        W::LocalTee(BUILDER),
        W::Call(ctor),
        W::LocalGet(BUILDER),
        W::Call(concat::word("(", linker)),
        W::Call(append),
        W::Drop,
    ]);
    load(class, PARAMETERS, &mut code);
    code.extend([
        W::LocalTee(PARAMETERS_ARRAY),
        W::RefCastNonNull(HeapType::Concrete(parameters)),
        W::ArrayLen,
        W::LocalSet(COUNT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(BUILDER),
        W::Call(concat::word(")", linker)),
        W::Call(append),
        W::Drop,
    ]);
    load(class, RETURN, &mut code);
    code.push(W::Else);
    if !descriptor {
        code.extend([
            W::LocalGet(INDEX),
            W::If(BlockType::Empty),
            W::LocalGet(BUILDER),
            W::Call(concat::word(",", linker)),
            W::Call(append),
            W::Drop,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(PARAMETERS_ARRAY),
        W::RefCastNonNull(HeapType::Concrete(parameters)),
        W::LocalGet(INDEX),
        W::ArrayGet(parameters),
        W::End,
        W::LocalSet(TYPE),
        W::LocalGet(BUILDER),
    ]);
    if descriptor {
        class_descriptor(class, TYPE, CLASS_KEY, COMPONENT, linker, &mut code)?;
    } else {
        let name = virtual_method(
            class,
            "java/lang/Class",
            "getSimpleName",
            "()Ljava/lang/String;",
            linker,
        )?;
        code.extend([W::LocalGet(TYPE), W::Call(name)]);
    }
    code.extend([
        W::Call(append),
        W::Drop,
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::LocalGet(BUILDER),
        W::Call(finish),
        W::LocalTee(CACHED),
        W::StructSet {
            struct_type_index: class,
            field_index: field,
        },
        W::LocalGet(CACHED),
        W::End,
    ]);
    let signature = Signature {
        params: vec![Value::Ref(class)],
        result: Some(Value::Ref(string)),
    };
    let mut locals = vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ];
    if descriptor {
        locals.extend([ValType::I32, PAYLOAD]);
    }
    Ok((signature, Body::new(locals, code)))
}

pub(in crate::wasm::bytecode) fn class_descriptor<R: Read + Seek>(
    class: u32,
    type_local: u32,
    class_key: u32,
    component: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let mirror = linker.classes.load_builtin(Builtin::Class);
    code.extend([
        W::Block(BlockType::Result(PAYLOAD)),
        W::LocalGet(type_local),
        W::RefCastNonNull(HeapType::Concrete(mirror)),
        W::StructGet {
            struct_type_index: mirror,
            field_index: CLASS_ID,
        },
        W::LocalSet(class_key),
    ]);
    for primitive in Primitive::VALUES.into_iter().chain([Primitive::Void]) {
        code.extend([
            W::LocalGet(class_key),
            W::I32Const(primitive.mirror_id()),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(concat::word(primitive.descriptor(), linker)),
            W::Br(1),
            W::End,
        ]);
    }
    let name = virtual_method(
        class,
        "java/lang/Class",
        "getName",
        "()Ljava/lang/String;",
        linker,
    )?;
    let is_array = virtual_method(class, "java/lang/Class", "isArray", "()Z", linker)?;
    let replace = virtual_method(
        class,
        "java/lang/String",
        "replace",
        "(CC)Ljava/lang/String;",
        linker,
    )?;
    code.extend([W::LocalGet(type_local), W::Call(name)]);
    if linker.classes.target_release() >= 17 {
        let slash = virtual_method(class, "java/lang/String", "indexOf", "(I)I", linker)?;
        let prefix = virtual_method(
            class,
            "java/lang/String",
            "substring",
            "(II)Ljava/lang/String;",
            linker,
        )?;
        let suffix = virtual_method(
            class,
            "java/lang/String",
            "substring",
            "(I)Ljava/lang/String;",
            linker,
        )?;
        // Only a hidden component contributes a slash to the binary name.
        // Its descriptor uses a dot between the class name and the suffix.
        code.extend([
            W::LocalTee(component),
            W::I32Const(i32::from(b'/')),
            W::Call(slash),
            W::LocalTee(class_key),
            W::I32Const(0),
            W::I32GeS,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(component),
            W::I32Const(0),
            W::LocalGet(class_key),
            W::Call(prefix),
            W::I32Const(i32::from(b'.')),
            W::I32Const(i32::from(b'/')),
            W::Call(replace),
            W::Call(concat::word(".", linker)),
            W::LocalGet(component),
            W::LocalGet(class_key),
            W::I32Const(1),
            W::I32Add,
            W::Call(suffix),
            W::Call(linker.concatenate_strings(3)),
            W::Else,
            W::LocalGet(component),
            W::I32Const(i32::from(b'.')),
            W::I32Const(i32::from(b'/')),
            W::Call(replace),
            W::End,
        ]);
    } else {
        code.extend([
            W::I32Const(i32::from(b'.')),
            W::I32Const(i32::from(b'/')),
            W::Call(replace),
        ]);
    }
    code.extend([
        W::LocalSet(component),
        W::LocalGet(type_local),
        W::Call(is_array),
        W::If(BlockType::Empty),
        W::LocalGet(component),
        W::Br(1),
        W::End,
        W::Call(concat::word("L", linker)),
        W::LocalGet(component),
        W::Call(concat::word(";", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::End,
    ]);
    Ok(())
}

fn method(class: &str, name: &str, descriptor: &str) -> MethodRef {
    MethodRef {
        class: class.into(),
        name: name.into(),
        descriptor: descriptor.into(),
    }
}

fn virtual_method<R: Read + Seek>(
    caller: u32,
    class: &str,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    Ok(linker
        .virtual_call(caller, &method(class, name, descriptor), false)?
        .0)
}
