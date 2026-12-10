//! JSON-P patch objects, operation builders, and the public operation enum.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{Import, json_patch as abi},
        bytecode::{
            concat, enums,
            exceptions::{self, Builtin, PAYLOAD},
            link::Linker,
        },
    },
};

use super::{
    Class, EXTERN, GET_ARRAY, STRING, cast, field, instance, json_numbers,
    json_pointer::ensure_node, json_provider::static_call, json_references, nonnull, throw,
    virtual_call, wrap_with_carrier,
};

pub(in crate::wasm::bytecode) const OPERATIONS: &[&str] =
    &["ADD", "REMOVE", "REPLACE", "MOVE", "COPY", "TEST"];
const NAMES: &[&str] = &["add", "remove", "replace", "move", "copy", "test"];
const CREATE: &str = "(Ljakarta/json/JsonArray;)Ljakarta/json/JsonPatch;";
const DIFF: &str =
    "(Ljakarta/json/JsonStructure;Ljakarta/json/JsonStructure;)Ljakarta/json/JsonPatch;";
const PATCH: &str = "()Ljakarta/json/JsonPatch;";
const BUILDER: &str = "()Ljakarta/json/JsonPatchBuilder;";
const COPY_BUILDER: &str = "(Ljakarta/json/JsonArray;)Ljakarta/json/JsonPatchBuilder;";
const APPLY: &str = "(Ljakarta/json/JsonStructure;)Ljakarta/json/JsonStructure;";
const PATH_ONLY: &str = "(Ljava/lang/String;)Ljakarta/json/JsonPatchBuilder;";
const VALUE: &str = "(Ljava/lang/String;Ljakarta/json/JsonValue;)Ljakarta/json/JsonPatchBuilder;";
const TEXT: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljakarta/json/JsonPatchBuilder;";
const INTEGER: &str = "(Ljava/lang/String;I)Ljakarta/json/JsonPatchBuilder;";
const BOOLEAN: &str = "(Ljava/lang/String;Z)Ljakarta/json/JsonPatchBuilder;";
const VALUES: &str = "()[Ljakarta/json/JsonPatch$Operation;";
const BY_NAME: &str = "(Ljava/lang/String;)Ljakarta/json/JsonPatch$Operation;";
const OPERATION: Builtin = Builtin::Document(Class::PatchOperation);
const OBJECT_BUILDER: Builtin = Builtin::Document(Class::ObjectBuilder);
const ARRAY_BUILDER: Builtin = Builtin::Document(Class::ArrayBuilder);
const ERROR: Builtin = Builtin::Document(Class::JsonError);
pub(super) const TEST_CALLBACK: &str = "testRetainedPatchValue";
pub(super) const TEST_DESCRIPTOR: &str =
    "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/String;)Z";

#[derive(Clone, Copy)]
pub(super) enum Argument {
    Absent,
    From,
    Json,
    String,
    Int,
    Bool,
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Create,
    Diff,
    Builder(bool),
    Entry(&'static str, Argument),
    Build,
    Apply,
    Array,
    Text,
    OperationName,
    FromOperationName,
    Values,
    ValueOf,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Json, "createPatch", CREATE) => Self::Create,
        (Class::Json, "createDiff", DIFF) => Self::Diff,
        (Class::Json, "createPatchBuilder", BUILDER | COPY_BUILDER) => Self::Builder(descriptor == COPY_BUILDER),
        (Class::Patch | Class::PatchImpl, "apply", APPLY) => Self::Apply,
        (Class::Patch | Class::PatchImpl, "toJsonArray", GET_ARRAY) => Self::Array,
        (Class::PatchImpl, "toString", STRING) => Self::Text,
        (Class::PatchBuilder | Class::PatchBuilderImpl, "build", PATCH) => Self::Build,
        (Class::PatchBuilder | Class::PatchBuilderImpl, "remove", PATH_ONLY) => Self::Entry("remove", Argument::Absent),
        (Class::PatchBuilder | Class::PatchBuilderImpl, "move" | "copy", TEXT) => Self::Entry(if name == "move" { "move" } else { "copy" }, Argument::From),
        (Class::PatchBuilder | Class::PatchBuilderImpl, "add" | "replace" | "test", VALUE | TEXT | INTEGER | BOOLEAN) => entry(name, descriptor),
        (Class::PatchOperation, "values", VALUES) => Self::Values,
        (Class::PatchOperation, "valueOf", BY_NAME) => Self::ValueOf,
        (Class::PatchOperation, "fromOperationName", BY_NAME) => Self::FromOperationName,
        (Class::PatchOperation, "operationName", STRING) => Self::OperationName,
    }

    pub(super) fn is_static(self) -> bool {
        matches!(
            self,
            Self::Create
                | Self::Diff
                | Self::Builder(_)
                | Self::FromOperationName
                | Self::Values
                | Self::ValueOf
        )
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
                W::StructNew(instance(Class::PatchImpl, linker)),
            ]),
            Self::Diff => return differences(linker, code),
            Self::Builder(copy) => {
                if copy {
                    code.push(W::LocalGet(0));
                }
                let descriptor = if copy {
                    "(Ljakarta/json/JsonArray;)Ljakarta/json/JsonArrayBuilder;"
                } else {
                    "()Ljakarta/json/JsonArrayBuilder;"
                };
                code.extend([
                    W::Call(factory(class, "createArrayBuilder", descriptor, linker)?),
                    W::StructNew(instance(Class::PatchBuilderImpl, linker)),
                ]);
            }
            Self::Entry(operation, argument) => append(class, operation, argument, linker, code)?,
            Self::Build => {
                field(class, 0, 0, code);
                code.extend([
                    W::Call(virtual_call(ARRAY_BUILDER, "build", GET_ARRAY, linker)?),
                    W::StructNew(instance(Class::PatchImpl, linker)),
                ]);
            }
            Self::Apply => return apply(class, linker, code),
            Self::Array => field(class, 0, 0, code),
            Self::Text => {
                field(class, 0, 0, code);
                code.push(W::Call(linker.object_to_string()?));
            }
            Self::Values => enums::values(OPERATION, linker, code)?,
            Self::ValueOf => enums::value_of(OPERATION, linker, code),
            Self::FromOperationName => {
                let equals = virtual_call(
                    Builtin::String,
                    "equalsIgnoreCase",
                    "(Ljava/lang/String;)Z",
                    linker,
                )?;
                for (name, constant) in NAMES.iter().zip(OPERATIONS) {
                    let constant = linker.object_constant(OPERATION, constant);
                    code.extend([
                        W::Call(concat::word(name, linker)),
                        W::LocalGet(0),
                        W::Call(equals),
                        W::If(BlockType::Empty),
                        W::Call(linker.initialize(constant.owner)),
                        W::GlobalGet(constant.index),
                        W::Return,
                        W::End,
                    ]);
                }
                throw(ERROR, linker, code);
            }
            Self::OperationName => {
                field(class, 1, 0, code);
                code.push(W::LocalSet(1));
                for (index, name) in NAMES.iter().enumerate() {
                    code.extend([
                        W::LocalGet(1),
                        W::I32Const(index as i32),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::Call(concat::word(name, linker)),
                        W::Return,
                        W::End,
                    ]);
                }
                code.push(W::Unreachable);
                return Ok(vec![ValType::I32]);
            }
        }
        Ok(Vec::new())
    }
}

fn entry(name: &str, descriptor: &str) -> Method {
    let operation = match name {
        "add" => "add",
        "replace" => "replace",
        _ => "test",
    };
    let argument = match descriptor {
        VALUE => Argument::Json,
        TEXT => Argument::String,
        INTEGER => Argument::Int,
        _ => Argument::Bool,
    };
    Method::Entry(operation, argument)
}

fn append<R: Read + Seek>(
    class: u32,
    operation: &str,
    argument: Argument,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let object = factory(
        class,
        "createObjectBuilder",
        "()Ljakarta/json/JsonObjectBuilder;",
        linker,
    )?;
    let string = "(Ljava/lang/String;Ljava/lang/String;)Ljakarta/json/JsonObjectBuilder;";
    let text = virtual_call(OBJECT_BUILDER, "add", string, linker)?;
    field(class, 0, 0, code);
    code.extend([
        W::Call(object),
        W::Call(concat::word("op", linker)),
        W::Call(concat::word(operation, linker)),
        W::Call(text),
        W::Call(concat::word("path", linker)),
        W::LocalGet(1),
        W::Call(text),
    ]);
    if !matches!(argument, Argument::Absent) {
        let (key, descriptor) = match argument {
            Argument::From => ("from", string),
            Argument::String => ("value", string),
            Argument::Json => (
                "value",
                "(Ljava/lang/String;Ljakarta/json/JsonValue;)Ljakarta/json/JsonObjectBuilder;",
            ),
            Argument::Int => (
                "value",
                "(Ljava/lang/String;I)Ljakarta/json/JsonObjectBuilder;",
            ),
            Argument::Bool => (
                "value",
                "(Ljava/lang/String;Z)Ljakarta/json/JsonObjectBuilder;",
            ),
            Argument::Absent => unreachable!(),
        };
        code.extend([
            W::Call(concat::word(key, linker)),
            W::LocalGet(2),
            W::Call(virtual_call(OBJECT_BUILDER, "add", descriptor, linker)?),
        ]);
    }
    code.extend([
        W::Call(virtual_call(
            ARRAY_BUILDER,
            "add",
            "(Ljakarta/json/JsonObjectBuilder;)Ljakarta/json/JsonArrayBuilder;",
            linker,
        )?),
        W::Drop,
        W::LocalGet(0),
    ]);
    Ok(())
}

fn differences<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OPERATIONS: u32 = 2;
    const REFERENCES: u32 = 3;
    nonnull(0, linker, code);
    nonnull(1, linker, code);
    ensure_node(0, linker, code);
    ensure_node(1, linker, code);
    json_references::carrier(0, linker, code);
    code.push(W::RefIsNull);
    json_references::carrier(1, linker, code);
    code.extend([W::RefIsNull, W::I32And, W::If(BlockType::Empty)]);
    json_references::raw(0, linker, code);
    code.push(W::RefAsNonNull);
    json_references::raw(1, linker, code);
    code.extend([
        W::RefAsNonNull,
        W::Call(linker.import(Import::JsonPatchDiff)),
        W::LocalSet(OPERATIONS),
        W::Else,
    ]);
    let node = instance(Class::JsonNode, linker);
    code.extend([W::LocalGet(0), cast(node), W::LocalGet(1), cast(node)]);
    for template in [
        Class::ObjectImpl,
        Class::ArrayImpl,
        Class::RetainedCell,
        Class::NumberImpl,
    ] {
        code.push(W::StructNewDefault(instance(template, linker)));
    }
    let backend = instance(Class::JsonBackend, linker);
    code.extend([
        W::ArrayNewFixed {
            array_type_index: json_references::array_type(linker)?,
            array_size: 4,
        },
        W::RefFunc(static_call(
            backend,
            Builtin::Document(Class::JsonBackend),
            json_numbers::EQUAL_RETAINED,
            json_numbers::EQUAL_DESCRIPTOR,
            linker,
        )?),
        W::Call(linker.import(Import::JsonPatchDiffRetained)),
        W::LocalSet(REFERENCES),
        W::LocalSet(OPERATIONS),
        W::End,
        W::LocalGet(OPERATIONS),
        W::LocalGet(REFERENCES),
        W::StructNew(instance(Class::ArrayImpl, linker)),
        W::StructNew(instance(Class::PatchImpl, linker)),
    ]);
    Ok(vec![EXTERN, PAYLOAD])
}

fn apply<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ARRAY: u32 = 2;
    const KIND: u32 = 3;
    const RESULT: u32 = 4;
    const SOURCE_CELLS: u32 = 5;
    const PATCH_CELLS: u32 = 6;
    const ALIAS: u32 = 7;
    const CARRIER: u32 = 8;
    field(class, 0, 0, code);
    code.push(W::LocalSet(ARRAY));
    nonnull(ARRAY, linker, code);
    let count = virtual_call(Builtin::Document(Class::Array), "size", "()I", linker)?;
    code.extend([
        W::LocalGet(ARRAY),
        W::Call(count),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
    ]);
    nonnull(1, linker, code);
    ensure_node(1, linker, code);
    ensure_node(ARRAY, linker, code);
    json_references::carrier(1, linker, code);
    code.push(W::LocalTee(SOURCE_CELLS));
    code.push(W::RefIsNull);
    json_references::carrier(ARRAY, linker, code);
    code.extend([
        W::LocalTee(PATCH_CELLS),
        W::RefIsNull,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    json_references::raw(1, linker, code);
    code.push(W::RefAsNonNull);
    json_references::raw(ARRAY, linker, code);
    code.extend([
        W::RefAsNonNull,
        W::Call(linker.import(Import::JsonPatchApply)),
        W::LocalSet(RESULT),
        W::LocalSet(KIND),
        W::Else,
    ]);
    json_references::raw(1, linker, code);
    code.extend([
        W::RefAsNonNull,
        W::LocalGet(1),
        W::LocalGet(SOURCE_CELLS),
        W::RefCastNullable(RefType::ARRAYREF.heap_type),
    ]);
    json_references::raw(ARRAY, linker, code);
    code.extend([
        W::RefAsNonNull,
        W::LocalGet(PATCH_CELLS),
        W::RefCastNullable(RefType::ARRAYREF.heap_type),
    ]);
    for template in [
        Class::ObjectImpl,
        Class::ArrayImpl,
        Class::RetainedCell,
        Class::NumberImpl,
    ] {
        code.push(W::StructNewDefault(instance(template, linker)));
    }
    code.push(W::StructNewDefault(linker.runtime_string()));
    code.push(W::ArrayNewFixed {
        array_type_index: linker.classes.load("[C")?,
        array_size: 0,
    });
    let backend = instance(Class::JsonBackend, linker);
    code.extend([
        W::ArrayNewFixed {
            array_type_index: json_references::array_type(linker)?,
            array_size: 6,
        },
        W::RefFunc(static_call(
            backend,
            Builtin::Document(Class::JsonBackend),
            TEST_CALLBACK,
            TEST_DESCRIPTOR,
            linker,
        )?),
        W::Call(linker.import(Import::JsonPatchRetainedApply)),
        W::LocalSet(CARRIER),
        W::LocalSet(ALIAS),
        W::LocalSet(RESULT),
        W::LocalSet(KIND),
        W::End,
    ]);
    for (status, exception) in [
        (abi::INVALID, ERROR),
        (abi::WRONG_MEMBER_TYPE, Builtin::ClassCastException),
    ] {
        code.extend([
            W::LocalGet(KIND),
            W::I32Const(status),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        throw(exception, linker, code);
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(KIND),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::LocalGet(ALIAS),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ALIAS),
        W::Return,
        W::End,
    ]);
    wrap_with_carrier(KIND, RESULT, Some(CARRIER), linker, code);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        EXTERN,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

pub(super) fn test_callback<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MESSAGE: u32 = 3;
    code.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
    json_numbers::equal_retained(linker, code)?;
    code.extend([
        W::Return,
        W::End,
        W::Call(concat::word(
            "The JSON Patch operation 'test' failed for path '",
            linker,
        )),
        W::LocalGet(2),
        W::Call(concat::word("' and value '", linker)),
        W::LocalGet(0),
        W::Call(linker.object_to_string()?),
        W::Call(concat::word("'", linker)),
        W::Call(linker.concatenate_strings(5)),
        W::LocalSet(MESSAGE),
    ]);
    exceptions::throw_new_with_message(linker.exception(ERROR), W::LocalGet(MESSAGE), code);
    Ok(vec![PAYLOAD])
}

fn factory<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        class,
        &MethodRef {
            class: Class::Json.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}
