//! JSON-P merge patch objects retain their original JSON value.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

use crate::wasm::{
    archive_runtime::{Import, document as doc},
    bytecode::{
        exceptions::{Builtin, PAYLOAD},
        link::Linker,
    },
};

use super::{
    Class, EXTERN, GET_VALUE, STRING, TYPE, builders::null_array, field, instance, json_numbers,
    json_pointer::ensure_node, json_provider::static_call, json_references, nonnull, virtual_call,
};

const CREATE: &str = "(Ljakarta/json/JsonValue;)Ljakarta/json/JsonMergePatch;";
const DIFF: &str =
    "(Ljakarta/json/JsonValue;Ljakarta/json/JsonValue;)Ljakarta/json/JsonMergePatch;";
const APPLY: &str = "(Ljakarta/json/JsonValue;)Ljakarta/json/JsonValue;";

#[derive(Clone, Copy)]
pub(super) enum Method {
    Create,
    Diff,
    Apply,
    Value,
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Json, "createMergePatch", CREATE) => Self::Create,
        (Class::Json, "createMergeDiff", DIFF) => Self::Diff,
        (Class::MergePatch | Class::MergePatchImpl, "apply", APPLY) => Self::Apply,
        (Class::MergePatch | Class::MergePatchImpl, "toJsonValue", GET_VALUE) => Self::Value,
        (Class::MergePatchImpl, "toString", STRING) => Self::Text,
    }

    pub(super) fn is_static(self) -> bool {
        matches!(self, Self::Create | Self::Diff)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Create => code.extend([
                W::LocalGet(0),
                W::StructNew(instance(Class::MergePatchImpl, linker)),
            ]),
            Self::Diff => {
                const RESULT: u32 = 2;
                code.extend([W::LocalGet(1), W::LocalSet(RESULT)]);
                is_object(0, linker, code)?;
                code.push(W::If(BlockType::Empty));
                is_object(1, linker, code)?;
                code.push(W::If(BlockType::Empty));
                change(0, 1, true, linker, code)?;
                code.extend([
                    W::LocalSet(RESULT),
                    W::End,
                    W::End,
                    W::LocalGet(RESULT),
                    W::StructNew(instance(Class::MergePatchImpl, linker)),
                ]);
                return Ok(merge_locals());
            }
            Self::Apply => {
                const PATCH: u32 = 2;
                field(class, 0, 0, code);
                code.push(W::LocalSet(PATCH));
                is_object(PATCH, linker, code)?;
                code.push(W::If(BlockType::Result(PAYLOAD)));
                nonnull(1, linker, code);
                change(1, PATCH, false, linker, code)?;
                code.extend([W::Else, W::LocalGet(PATCH), W::End]);
                return Ok(merge_locals());
            }
            Self::Value => field(class, 0, 0, code),
            Self::Text => {
                field(class, 0, 0, code);
                code.push(W::Call(linker.object_to_string()?));
            }
        }
        Ok(Vec::new())
    }
}

fn is_object<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(local, linker, code);
    let kind = virtual_call(
        Builtin::Document(Class::Value),
        "getValueType",
        TYPE,
        linker,
    )?;
    let object = linker.object_constant(Builtin::Document(Class::ValueType), "OBJECT");
    code.extend([
        W::LocalGet(local),
        W::Call(kind),
        W::Call(linker.initialize(object.owner)),
        W::GlobalGet(object.index),
        W::RefEq,
    ]);
    Ok(())
}

fn change<R: Read + Seek>(
    left: u32,
    right: u32,
    diff: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const LEFT: u32 = 3;
    const LEFT_CELLS: u32 = 4;
    const RIGHT_CELLS: u32 = 5;
    const RESULT: u32 = 6;
    const CELLS: u32 = 7;
    if !diff {
        is_object(left, linker, code)?;
        code.push(W::If(BlockType::Empty));
    }
    ensure_node(left, linker, code);
    json_references::raw(left, linker, code);
    code.push(W::LocalSet(LEFT));
    json_references::carrier(left, linker, code);
    code.push(W::LocalSet(LEFT_CELLS));
    if !diff {
        code.extend([
            W::Else,
            W::I32Const(doc::JSON_EMPTY_OBJECT),
            W::I64Const(0),
            null_array(),
            W::Call(linker.import(Import::JsonValueNew)),
            W::LocalSet(LEFT),
            W::End,
        ]);
    }
    ensure_node(right, linker, code);
    json_references::carrier(right, linker, code);
    code.extend([
        W::LocalTee(RIGHT_CELLS),
        W::RefIsNull,
        W::LocalGet(LEFT_CELLS),
        W::RefIsNull,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(LEFT),
        W::RefAsNonNull,
    ]);
    json_references::raw(right, linker, code);
    code.extend([
        W::RefAsNonNull,
        W::I32Const(i32::from(diff)),
        W::Call(linker.import(Import::JsonMerge)),
        W::LocalSet(RESULT),
        W::Else,
        W::LocalGet(LEFT),
        W::RefAsNonNull,
        W::LocalGet(LEFT_CELLS),
        W::RefCastNullable(RefType::ARRAYREF.heap_type),
    ]);
    json_references::raw(right, linker, code);
    code.extend([
        W::RefAsNonNull,
        W::LocalGet(RIGHT_CELLS),
        W::RefCastNullable(RefType::ARRAYREF.heap_type),
        W::I32Const(i32::from(diff)),
    ]);
    for template in [Class::ObjectImpl, Class::ArrayImpl, Class::RetainedCell] {
        code.push(W::StructNewDefault(instance(template, linker)));
    }
    if diff {
        code.push(W::StructNewDefault(instance(Class::NumberImpl, linker)));
    }
    code.push(W::ArrayNewFixed {
        array_type_index: json_references::array_type(linker)?,
        array_size: 3 + u32::from(diff),
    });
    if diff {
        let backend = instance(Class::JsonBackend, linker);
        code.push(W::RefFunc(static_call(
            backend,
            Builtin::Document(Class::JsonBackend),
            json_numbers::EQUAL_RETAINED,
            json_numbers::EQUAL_DESCRIPTOR,
            linker,
        )?));
    } else {
        code.push(W::RefNull(RefType::FUNCREF.heap_type));
    }
    code.extend([
        W::Call(linker.import(Import::JsonMergeRetained)),
        W::LocalSet(CELLS),
        W::LocalSet(RESULT),
        W::End,
        W::LocalGet(RESULT),
        W::LocalGet(CELLS),
        W::StructNew(instance(Class::ObjectImpl, linker)),
    ]);
    Ok(())
}

fn merge_locals() -> Vec<ValType> {
    vec![PAYLOAD, EXTERN, PAYLOAD, PAYLOAD, EXTERN, PAYLOAD]
}
