//! Guest ownership of Java values referenced by native JSON builders.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::wasm::{
    archive_runtime::{Import, document as doc},
    bytecode::{
        exceptions::{Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
    },
};

use super::{Class, EXTERN, cast, field, instance, json_numbers};

pub(super) const CARRIER: u32 = 1;
pub(super) const MATERIALIZE: &str = "resolveRetainedValues";
pub(super) const MATERIALIZE_DESCRIPTOR: &str =
    "(Ljakarta/json/JsonValue;)Ljakarta/json/JsonValue;";
const MARKER: u32 = 0;
const ORIGINAL: u32 = 1;

pub(super) fn raw<R: Read + Seek>(value: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let node = instance(Class::JsonNode, linker);
    field(node, 0, value, code);
}

pub(super) fn carrier<R: Read + Seek>(
    value: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let object = instance(Class::ObjectImpl, linker);
    let array = instance(Class::ArrayImpl, linker);
    code.push(W::LocalGet(value));
    code.push(W::RefTestNonNull(HeapType::Concrete(object)));
    code.push(W::If(BlockType::Result(PAYLOAD)));
    field(object, CARRIER, value, code);
    code.push(W::Else);
    code.push(W::LocalGet(value));
    code.push(W::RefTestNonNull(HeapType::Concrete(array)));
    code.push(W::If(BlockType::Result(PAYLOAD)));
    field(array, CARRIER, value, code);
    code.extend([W::Else, W::RefNull(NULL_REF), W::End, W::End]);
}

pub(super) fn prepare_insert<R: Read + Seek>(
    value: u32,
    marker: u32,
    incoming: u32,
    flatten: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    carrier(value, linker, code);
    code.push(W::LocalSet(incoming));
    if flatten {
        raw(value, linker, code);
        code.push(W::LocalSet(marker));
        return Ok(());
    }

    let number = instance(Class::NumberImpl, linker);
    let object = instance(Class::ObjectImpl, linker);
    code.push(W::LocalGet(value));
    code.push(W::RefTestNonNull(HeapType::Concrete(number)));
    code.push(W::If(BlockType::Result(ValType::I32)));
    field(number, json_numbers::RETAIN_ORIGINAL, value, code);
    code.extend([W::I32Const(doc::NUMBER), W::I32Mul, W::Else]);
    code.extend([
        W::LocalGet(incoming),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
    ]);
    code.push(W::LocalGet(value));
    code.push(W::RefTestNonNull(HeapType::Concrete(object)));
    code.extend([
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(doc::OBJECT),
        W::Else,
        W::I32Const(doc::ARRAY),
        W::End,
        W::End,
        W::End,
    ]);
    // Only a custom Number or a nested value with carried references needs a marker.
    // A materialized custom Number still retains its original Java identity.
    code.extend([W::I64ExtendI32S, W::LocalSet(marker + 1)]);
    code.extend([W::LocalGet(marker + 1), W::I64Eqz, W::If(BlockType::Empty)]);
    raw(value, linker, code);
    code.extend([
        W::LocalSet(marker),
        W::Else,
        W::I32Const(doc::JSON_RETAINED),
        W::LocalGet(marker + 1),
        super::builders::null_array(),
        W::Call(linker.import(Import::JsonValueNew)),
        W::LocalTee(marker),
        W::LocalGet(value),
        W::RefNull(RefType::EXTERNREF.heap_type),
        W::StructNew(instance(Class::RetainedCell, linker)),
        W::ArrayNewFixed {
            array_type_index: array_type(linker)?,
            array_size: 1,
        },
        W::LocalSet(incoming),
        W::End,
    ]);
    Ok(())
}

pub(super) fn project<R: Read + Seek>(
    class: u32,
    incoming: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, CARRIER, 0, code);
    code.extend([W::RefIsNull, W::I32Eqz]);
    if let Some(incoming) = incoming {
        code.extend([W::LocalGet(incoming), W::RefIsNull, W::I32Eqz, W::I32Or]);
    }
    code.extend([W::If(BlockType::Empty), W::LocalGet(0), cast(class)]);
    field(class, 0, 0, code);
    code.push(W::RefAsNonNull);
    field(class, CARRIER, 0, code);
    code.push(W::RefCastNullable(RefType::ARRAYREF.heap_type));
    code.push(match incoming {
        Some(local) => W::LocalGet(local),
        None => super::builders::null_array(),
    });
    if incoming.is_some() {
        code.push(W::RefCastNullable(RefType::ARRAYREF.heap_type));
    }
    code.extend([
        W::Call(linker.import(Import::JsonRetainedProject)),
        W::StructSet {
            struct_type_index: class,
            field_index: CARRIER,
        },
        W::End,
    ]);
}

pub(super) fn find<R: Read + Seek>(
    class: u32,
    marker: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, CARRIER, 0, code);
    code.extend([W::RefIsNull, W::LocalGet(marker), W::RefIsNull, W::I32Or]);
    code.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(marker),
        W::RefAsNonNull,
    ]);
    field(class, CARRIER, 0, code);
    code.extend([
        W::RefCastNonNull(RefType::ARRAYREF.heap_type),
        W::Call(linker.import(Import::JsonRetainedGet)),
        W::End,
    ]);
}

pub(super) fn materialized_handle<R: Read + Seek>(
    value: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let backend = instance(Class::JsonBackend, linker);
    let method = super::json_provider::static_call(
        backend,
        Builtin::Document(Class::JsonBackend),
        MATERIALIZE,
        MATERIALIZE_DESCRIPTOR,
        linker,
    )?;
    let node = instance(Class::JsonNode, linker);
    code.extend([
        W::LocalGet(value),
        W::Call(method),
        cast(node),
        W::StructGet {
            struct_type_index: node,
            field_index: 0,
        },
    ]);
    Ok(())
}

pub(super) fn materialize<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const VALUE: u32 = 0;
    const CELLS: u32 = 1;
    const LENGTH: u32 = 2;
    const INDEX: u32 = 3;
    const RESOLVED: u32 = 4;
    const CELL: u32 = 5;
    const CHILD: u32 = 6;
    const HANDLE: u32 = 7;
    let array = array_type(linker)?;
    let cell = instance(Class::RetainedCell, linker);
    let object = instance(Class::ObjectImpl, linker);
    let list = instance(Class::ArrayImpl, linker);
    json_numbers::prepare_handle(VALUE, linker, code)?;
    carrier(VALUE, linker, code);
    code.extend([
        W::LocalTee(CELLS),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        W::Return,
        W::End,
        W::LocalGet(CELLS),
        cast(array),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::ArrayNewDefault(array),
        W::LocalSet(RESOLVED),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(CELLS),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(CELL),
    ]);
    field(cell, ORIGINAL, CELL, code);
    code.push(W::LocalSet(CHILD));
    code.extend([W::LocalGet(RESOLVED), cast(array), W::LocalGet(INDEX)]);
    field(cell, MARKER, CELL, code);
    code.push(W::RefNull(NULL_REF));
    materialized_handle(CHILD, linker, code)?;
    code.extend([
        W::StructNew(cell),
        W::ArraySet(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    raw(VALUE, linker, code);
    code.extend([
        W::RefAsNonNull,
        W::LocalGet(RESOLVED),
        cast(array),
        W::Call(linker.import(Import::JsonRetainedResolve)),
        W::LocalSet(HANDLE),
        W::LocalGet(VALUE),
    ]);
    code.push(W::RefTestNonNull(HeapType::Concrete(object)));
    code.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(HANDLE),
        W::RefNull(NULL_REF),
        W::StructNew(object),
        W::Else,
        W::LocalGet(HANDLE),
        W::RefNull(NULL_REF),
        W::StructNew(list),
        W::End,
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        EXTERN,
    ])
}

pub(super) fn array_type<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    linker.classes.load("[Ljava/lang/Object;")?;
    Ok(linker
        .classes
        .reference_array()
        .expect("JSON carrier array"))
}
