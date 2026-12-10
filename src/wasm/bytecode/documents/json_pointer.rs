//! JSON-P pointer objects and their immutable document operations.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::wasm::{
    archive_runtime::{Import, json_pointer as abi},
    bytecode::{
        concat,
        exceptions::{Builtin, PAYLOAD},
        link::Linker,
        standard,
    },
};

use super::{
    Class, EXTERN, STRING, builders::null_array, field, instance, json_references, nonnull, throw,
    virtual_call, wrap_with_carrier,
};

const NEW: &str = "(Ljava/lang/String;)Ljakarta/json/JsonPointer;";
const PATH_TEXT: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const GET: &str = "(Ljakarta/json/JsonStructure;)Ljakarta/json/JsonValue;";
const CONTAINS: &str = "(Ljakarta/json/JsonStructure;)Z";
const REMOVE: &str = "(Ljakarta/json/JsonStructure;)Ljakarta/json/JsonStructure;";
const CHANGE: &str =
    "(Ljakarta/json/JsonStructure;Ljakarta/json/JsonValue;)Ljakarta/json/JsonStructure;";
const PATH: u32 = 1;
const ERROR: Builtin = Builtin::Document(Class::JsonError);

#[derive(Clone, Copy)]
pub(super) enum Method {
    Create,
    Escape(bool),
    Apply(i32),
    Text,
    Equals,
    Hash,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Json, "createPointer", NEW) => Self::Create,
        (Class::Json, "encodePointer" | "decodePointer", PATH_TEXT) => Self::Escape(name == "encodePointer"),
        (Class::Pointer | Class::PointerImpl, "getValue", GET) => Self::Apply(abi::GET),
        (Class::Pointer | Class::PointerImpl, "containsValue", CONTAINS) => Self::Apply(abi::CONTAINS),
        (Class::Pointer | Class::PointerImpl, "remove", REMOVE) => Self::Apply(abi::REMOVE),
        (Class::Pointer | Class::PointerImpl, "add" | "replace", CHANGE) =>
            Self::Apply(if name == "add" { abi::ADD } else { abi::REPLACE }),
        (Class::Pointer | Class::PointerImpl, "toString", STRING) => Self::Text,
        (Class::PointerImpl, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Class::PointerImpl, "hashCode", "()I") => Self::Hash,
    }

    pub(super) fn is_static(self) -> bool {
        matches!(self, Self::Create | Self::Escape(_))
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Create => {
                nonnull(0, linker, code);
                code.extend(standard::text(
                    0,
                    linker.runtime_string(),
                    linker.classes.load("[C")?,
                ));
                code.extend([
                    W::Call(linker.import(Import::JsonPointerNew)),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                throw(ERROR, linker, code);
                code.extend([
                    W::End,
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::StructNew(instance(Class::PointerImpl, linker)),
                ]);
                return Ok(vec![EXTERN]);
            }
            Self::Escape(encode) => {
                nonnull(0, linker, code);
                let replace = virtual_call(
                    Builtin::String,
                    "replace",
                    "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Ljava/lang/String;",
                    linker,
                )?;
                code.push(W::LocalGet(0));
                let edits = if encode {
                    [("~", "~0"), ("/", "~1")]
                } else {
                    [("~1", "/"), ("~0", "~")]
                };
                for (from, to) in edits {
                    code.extend([
                        W::Call(concat::word(from, linker)),
                        W::Call(concat::word(to, linker)),
                        W::Call(replace),
                    ]);
                }
            }
            Self::Apply(operation) => return apply(class, operation, linker, code),
            Self::Text => field(class, PATH, 0, code),
            Self::Equals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                field(class, PATH, 0, code);
                field(class, PATH, 1, code);
                code.push(W::Call(linker.string_equals()));
            }
            Self::Hash => {
                field(class, PATH, 0, code);
                code.push(W::Call(virtual_call(
                    Builtin::String,
                    "hashCode",
                    "()I",
                    linker,
                )?));
            }
        }
        Ok(Vec::new())
    }
}

fn apply<R: Read + Seek>(
    class: u32,
    operation: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let includes_value = matches!(operation, abi::ADD | abi::REPLACE);
    let kind = 2 + u32::from(includes_value);
    let result = kind + 1;
    let alias = result + 1;
    let output = alias + 1;
    let target = output + 1;
    let value = target + 1;
    let incoming = value + 2;
    nonnull(1, linker, code);
    if includes_value {
        nonnull(2, linker, code);
    }
    ensure_node(1, linker, code);
    json_references::carrier(1, linker, code);
    code.push(W::LocalSet(target));
    if includes_value {
        ensure_node(2, linker, code);
        json_references::prepare_insert(2, value, incoming, false, linker, code)?;
    }
    field(class, 0, 0, code);
    code.push(W::RefAsNonNull);
    json_references::raw(1, linker, code);
    code.extend([
        W::RefAsNonNull,
        W::LocalGet(target),
        W::RefCastNullable(RefType::ARRAYREF.heap_type),
        W::I32Const(operation),
        W::LocalGet(value),
        W::LocalGet(incoming),
        W::RefCastNullable(RefType::ARRAYREF.heap_type),
    ]);
    if matches!(operation, abi::GET | abi::CONTAINS) {
        code.push(null_array());
    } else {
        code.extend([
            W::LocalGet(target),
            W::RefIsNull,
            W::LocalGet(incoming),
            W::RefIsNull,
            W::I32And,
            W::If(BlockType::Result(ValType::Ref(RefType::ARRAYREF))),
            null_array(),
            W::Else,
        ]);
        for template in [Class::ObjectImpl, Class::ArrayImpl, Class::RetainedCell] {
            code.push(W::StructNewDefault(instance(template, linker)));
        }
        code.extend([
            W::ArrayNewFixed {
                array_type_index: json_references::array_type(linker)?,
                array_size: 3,
            },
            W::End,
        ]);
    }
    code.extend([
        W::Call(linker.import(Import::JsonPointerRetainedApply)),
        W::LocalSet(output),
        W::LocalSet(alias),
        W::LocalSet(result),
        W::LocalTee(kind),
        W::I32Const(abi::ERROR),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw(ERROR, linker, code);
    code.push(W::End);
    if operation == abi::CONTAINS {
        code.push(W::LocalGet(kind));
    } else {
        let keep = match operation {
            abi::GET => Some((abi::TARGET, 1)),
            abi::ADD => Some((abi::REPLACEMENT, 2)),
            _ => None,
        };
        if let Some((status, local)) = keep {
            code.extend([
                W::LocalGet(kind),
                W::I32Const(status),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(local),
                W::Return,
                W::End,
            ]);
        }
        code.extend([
            W::LocalGet(alias),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(alias),
            W::Return,
            W::End,
        ]);
        wrap_with_carrier(kind, result, Some(output), linker, code);
    }
    Ok(vec![
        ValType::I32,
        EXTERN,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        EXTERN,
        ValType::I64,
        PAYLOAD,
    ])
}

pub(super) fn ensure_node<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let node = linker
        .classes
        .load_builtin(Builtin::Document(Class::JsonNode));
    code.extend([
        W::LocalGet(local),
        W::RefTestNonNull(HeapType::Concrete(node)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(ERROR, linker, code);
    code.push(W::End);
}
