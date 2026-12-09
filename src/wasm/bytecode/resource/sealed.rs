//! Loader-sensitive permitted subclasses for runtime-defined classes.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::archive_runtime::Import;

use super::super::{
    Body, Signature, Value,
    documents::field,
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    reflection::CLASS_ID,
};
use super::lookup::{DEFINING_LOADER, SUPERCLASS, load_named};

const NAME: u32 = 2;
const ID: u32 = 1;
const COUNT: u32 = 2;
const INDEX: u32 = 3;
const USED: u32 = 4;
const MATCHED: u32 = 5;
const INTERFACE_INDEX: u32 = 6;
const LOADER: u32 = 7;
const CHARS: u32 = 8;
const TEXT: u32 = 9;
const CHILD: u32 = 10;
const RESULTS: u32 = 11;
const SHORTENED: u32 = 12;

pub(in crate::wasm::bytecode) fn defined_permitted_subclasses<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let mirror = linker.builtin_instance(Builtin::Class);
    let class_array = linker.classes.load("[Ljava/lang/Class;")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let permits = linker.import(Import::DefinedClassPermits);
    let mut code = Vec::new();
    field(mirror, CLASS_ID, 0, &mut code);
    code.push(W::LocalSet(ID));
    field(mirror, DEFINING_LOADER, 0, &mut code);
    code.extend([
        W::LocalSet(LOADER),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::LocalSet(CHARS),
        W::LocalGet(ID),
        W::I32Const(-1),
        W::LocalGet(CHARS),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::Call(permits),
        W::Drop,
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(COUNT),
        W::ArrayNewDefault(class_array),
        W::LocalSet(RESULTS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ID),
        W::LocalGet(INDEX),
        W::LocalGet(CHARS),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::Call(permits),
        W::LocalSet(TEXT),
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::LocalGet(TEXT),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(TEXT),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::LocalSet(TEXT),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(&mut code);
    load_named(TEXT, LOADER, CHILD, linker, &mut code)?;
    code.push(W::Br(2));
    exceptions::close_catch(&mut code);
    code.extend([W::Drop, W::RefNull(NULL_REF), W::LocalSet(CHILD), W::End]);
    code.extend([W::LocalGet(CHILD), W::RefIsNull, W::BrIf(0)]);
    field(mirror, DEFINING_LOADER, CHILD, &mut code);
    code.extend([W::LocalGet(LOADER), W::RefEq, W::I32Eqz, W::BrIf(0)]);

    direct_subtype(mirror, chars, string, linker, &mut code);
    code.extend([
        W::LocalGet(MATCHED),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(RESULTS),
        W::RefCastNonNull(HeapType::Concrete(class_array)),
        W::LocalGet(USED),
        W::LocalGet(CHILD),
        W::ArraySet(class_array),
        W::LocalGet(USED),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(USED),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(USED),
        W::LocalGet(COUNT),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(RESULTS),
        W::Return,
        W::End,
        W::LocalGet(USED),
        W::ArrayNewDefault(class_array),
        W::LocalTee(SHORTENED),
        W::RefCastNonNull(HeapType::Concrete(class_array)),
        W::I32Const(0),
        W::LocalGet(RESULTS),
        W::RefCastNonNull(HeapType::Concrete(class_array)),
        W::I32Const(0),
        W::LocalGet(USED),
        W::ArrayCopy {
            array_type_index_dst: class_array,
            array_type_index_src: class_array,
        },
        W::LocalGet(SHORTENED),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(mirror)],
            result: Some(Value::Ref(class_array)),
        },
        Body::new([ValType::I32; 6].into_iter().chain([PAYLOAD; 6]), code),
    ))
}

fn direct_subtype<R: Read + Seek>(
    mirror: u32,
    chars: u32,
    string: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(mirror, SUPERCLASS, CHILD, code);
    code.extend([
        W::LocalGet(0),
        W::RefEq,
        W::LocalTee(MATCHED),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(INTERFACE_INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    field(mirror, CLASS_ID, CHILD, code);
    code.extend([
        W::LocalGet(INTERFACE_INDEX),
        W::LocalGet(CHARS),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::Call(linker.import(Import::DefinedClassInterface)),
        W::LocalTee(TEXT),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(TEXT),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
    ]);
    field(mirror, NAME, 0, code);
    code.extend([
        W::Call(linker.string_equals()),
        W::LocalTee(MATCHED),
        W::BrIf(1),
        W::LocalGet(INTERFACE_INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INTERFACE_INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
}

pub(in crate::wasm::bytecode) fn subtype_check<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Vec<W<'static>>, u32)> {
    let mirror = linker.builtin_instance(Builtin::Class);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let mut code = Vec::new();
    field(mirror, CLASS_ID, 0, &mut code);
    code.extend([
        W::LocalTee(2),
        W::I32Const(crate::wasm::dynamic_class::CLASS_ID_BASE),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::LocalGet(2),
    ]);
    field(string, 0, 1, &mut code);
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::Call(linker.import(Import::DefinedClassAllowsSubtype)),
        W::Return,
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(mirror), Value::Ref(string)],
            result: Some(Value::Int),
        },
        code,
        linker.string_equals(),
    ))
}

pub(in crate::wasm::bytecode) fn subtype_table(
    mut code: Vec<W<'static>>,
    names: &std::collections::BTreeMap<u32, Vec<u32>>,
    equals: u32,
) -> Body {
    for (&owner, names) in names {
        code.extend([
            W::LocalGet(2),
            W::I32Const(owner as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        for &name in names {
            code.extend([
                W::LocalGet(1),
                W::Call(name),
                W::Call(equals),
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::Return,
                W::End,
            ]);
        }
        code.extend([W::I32Const(0), W::Return, W::End]);
    }
    code.extend([W::I32Const(0), W::End]);
    Body::new([ValType::I32], code)
}
