//! Lower the JSON-P factories and builder operations to the archive runtime.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::wasm::archive_runtime::{Import, document as doc};

use super::{
    Class, EXTERN, GET_ARRAY, GET_OBJECT, cast, field, instance, nonnull, throw, virtual_call,
};
use crate::wasm::bytecode::{exceptions::Builtin, link::Linker, standard};

const OBJECT_BUILDER: &str = "()Ljakarta/json/JsonObjectBuilder;";
const ARRAY_BUILDER: &str = "()Ljakarta/json/JsonArrayBuilder;";

#[derive(Clone, Copy)]
pub(super) enum Shape {
    Object,
    Array,
}

impl Shape {
    fn kind(self) -> i32 {
        match self {
            Self::Object => doc::OBJECT,
            Self::Array => doc::ARRAY,
        }
    }

    fn interface(self) -> Class {
        match self {
            Self::Object => Class::ObjectBuilder,
            Self::Array => Class::ArrayBuilder,
        }
    }

    fn implementation(self) -> Class {
        match self {
            Self::Object => Class::ObjectBuilderImpl,
            Self::Array => Class::ArrayBuilderImpl,
        }
    }

    fn result(self) -> Class {
        match self {
            Self::Object => Class::ObjectImpl,
            Self::Array => Class::ArrayImpl,
        }
    }

    fn build_descriptor(self) -> &'static str {
        match self {
            Self::Object => GET_OBJECT,
            Self::Array => GET_ARRAY,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Input {
    Json,
    Builder(Shape),
    String,
    Int,
    Long,
    Double,
    Boolean,
    Null,
}

impl Input {
    fn kind(self, release: u16) -> i32 {
        match self {
            Self::Json | Self::Builder(_) => doc::JSON_REFERENCE,
            Self::String => doc::JSON_STRING,
            Self::Int | Self::Long => doc::JSON_INTEGER,
            Self::Double if release <= 17 => doc::JSON_LEGACY_DOUBLE,
            Self::Double => doc::JSON_DOUBLE,
            Self::Boolean => doc::JSON_BOOLEAN,
            Self::Null => doc::JSON_NULL,
        }
    }

    fn validate<R: Read + Seek>(
        self,
        local: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        if matches!(self, Self::Json | Self::Builder(_) | Self::String) {
            nonnull(local, linker, code);
        }
    }

    fn lower<R: Read + Seek>(
        self,
        local: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        code.push(W::I32Const(self.kind(linker.classes.target_release())));
        match self {
            Self::Int | Self::Boolean => code.extend([W::LocalGet(local), W::I64ExtendI32S]),
            Self::Long => code.push(W::LocalGet(local)),
            Self::Double => code.extend([W::LocalGet(local), W::I64ReinterpretF64]),
            _ => code.push(W::I64Const(0)),
        }
        if matches!(self, Self::String) {
            chars(local, linker, code)?;
        } else {
            code.push(null_array());
        }
        Ok(())
    }

    fn reference<R: Read + Seek>(
        self,
        local: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        match self {
            Self::Json => code.push(W::LocalGet(local)),
            Self::Builder(shape) => {
                let build = virtual_call(
                    Builtin::Document(shape.interface()),
                    "build",
                    shape.build_descriptor(),
                    linker,
                )?;
                code.extend([W::LocalGet(local), W::Call(build)]);
            }
            _ => {
                code.push(W::RefNull(RefType::EXTERNREF.heap_type));
                return Ok(());
            }
        }
        native_handle(linker, code);
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(super) enum Op {
    New(Shape, bool),
    Build(Shape),
    Edit(Shape, i32, Input),
    Value(Input),
}

impl Op {
    runtime_methods! {
        class, name, descriptor => Op;
        (Class::Json, "createObjectBuilder", OBJECT_BUILDER) => Self::New(Shape::Object, false),
        (Class::Json, "createArrayBuilder", ARRAY_BUILDER) => Self::New(Shape::Array, false),
        (Class::Json, "createObjectBuilder", "(Ljakarta/json/JsonObject;)Ljakarta/json/JsonObjectBuilder;") => Self::New(Shape::Object, true),
        (Class::Json, "createArrayBuilder", "(Ljakarta/json/JsonArray;)Ljakarta/json/JsonArrayBuilder;") => Self::New(Shape::Array, true),
        (Class::ObjectBuilder | Class::ObjectBuilderImpl, "build", GET_OBJECT) => Self::Build(Shape::Object),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "build", GET_ARRAY) => Self::Build(Shape::Array),
        (Class::ObjectBuilder | Class::ObjectBuilderImpl, "add", "(Ljava/lang/String;Ljakarta/json/JsonValue;)Ljakarta/json/JsonObjectBuilder;") => Self::Edit(Shape::Object, doc::JSON_ADD, Input::Json),
        (Class::ObjectBuilder | Class::ObjectBuilderImpl, "add", "(Ljava/lang/String;Ljakarta/json/JsonObjectBuilder;)Ljakarta/json/JsonObjectBuilder;") => Self::Edit(Shape::Object, doc::JSON_ADD, Input::Builder(Shape::Object)),
        (Class::ObjectBuilder | Class::ObjectBuilderImpl, "add", "(Ljava/lang/String;Ljakarta/json/JsonArrayBuilder;)Ljakarta/json/JsonObjectBuilder;") => Self::Edit(Shape::Object, doc::JSON_ADD, Input::Builder(Shape::Array)),
        (Class::ObjectBuilder | Class::ObjectBuilderImpl, "add", "(Ljava/lang/String;Ljava/lang/String;)Ljakarta/json/JsonObjectBuilder;") => Self::Edit(Shape::Object, doc::JSON_ADD, Input::String),
        (Class::ObjectBuilder | Class::ObjectBuilderImpl, "add", "(Ljava/lang/String;I)Ljakarta/json/JsonObjectBuilder;") => Self::Edit(Shape::Object, doc::JSON_ADD, Input::Int),
        (Class::ObjectBuilder | Class::ObjectBuilderImpl, "add", "(Ljava/lang/String;J)Ljakarta/json/JsonObjectBuilder;") => Self::Edit(Shape::Object, doc::JSON_ADD, Input::Long),
        (Class::ObjectBuilder | Class::ObjectBuilderImpl, "add", "(Ljava/lang/String;D)Ljakarta/json/JsonObjectBuilder;") => Self::Edit(Shape::Object, doc::JSON_ADD, Input::Double),
        (Class::ObjectBuilder | Class::ObjectBuilderImpl, "add", "(Ljava/lang/String;Z)Ljakarta/json/JsonObjectBuilder;") => Self::Edit(Shape::Object, doc::JSON_ADD, Input::Boolean),
        (Class::ObjectBuilder | Class::ObjectBuilderImpl, "addNull", "(Ljava/lang/String;)Ljakarta/json/JsonObjectBuilder;") => Self::Edit(Shape::Object, doc::JSON_ADD, Input::Null),
        (Class::ObjectBuilder | Class::ObjectBuilderImpl, "remove", "(Ljava/lang/String;)Ljakarta/json/JsonObjectBuilder;") => Self::Edit(Shape::Object, doc::JSON_REMOVE, Input::Null),
        (Class::ObjectBuilder | Class::ObjectBuilderImpl, "addAll", "(Ljakarta/json/JsonObjectBuilder;)Ljakarta/json/JsonObjectBuilder;") => Self::Edit(Shape::Object, doc::JSON_MERGE, Input::Builder(Shape::Object)),

        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add", "(Ljakarta/json/JsonValue;)Ljakarta/json/JsonArrayBuilder;") => Self::Edit(Shape::Array, doc::JSON_ADD, Input::Json),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add", "(Ljakarta/json/JsonObjectBuilder;)Ljakarta/json/JsonArrayBuilder;") => Self::Edit(Shape::Array, doc::JSON_ADD, Input::Builder(Shape::Object)),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add", "(Ljakarta/json/JsonArrayBuilder;)Ljakarta/json/JsonArrayBuilder;") => Self::Edit(Shape::Array, doc::JSON_ADD, Input::Builder(Shape::Array)),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add", "(Ljava/lang/String;)Ljakarta/json/JsonArrayBuilder;") => Self::Edit(Shape::Array, doc::JSON_ADD, Input::String),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add", "(I)Ljakarta/json/JsonArrayBuilder;") => Self::Edit(Shape::Array, doc::JSON_ADD, Input::Int),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add", "(J)Ljakarta/json/JsonArrayBuilder;") => Self::Edit(Shape::Array, doc::JSON_ADD, Input::Long),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add", "(D)Ljakarta/json/JsonArrayBuilder;") => Self::Edit(Shape::Array, doc::JSON_ADD, Input::Double),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add", "(Z)Ljakarta/json/JsonArrayBuilder;") => Self::Edit(Shape::Array, doc::JSON_ADD, Input::Boolean),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "addNull", ARRAY_BUILDER) => Self::Edit(Shape::Array, doc::JSON_ADD, Input::Null),

        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(ILjakarta/json/JsonValue;)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::Json),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(ILjakarta/json/JsonObjectBuilder;)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::Builder(Shape::Object)),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(ILjakarta/json/JsonArrayBuilder;)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::Builder(Shape::Array)),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(ILjava/lang/String;)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::String),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(II)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::Int),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(IJ)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::Long),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(ID)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::Double),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(IZ)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::Boolean),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "addNull" | "setNull", "(I)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::Null),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "remove", "(I)Ljakarta/json/JsonArrayBuilder;") => Self::Edit(Shape::Array, doc::JSON_REMOVE, Input::Null),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "addAll", "(Ljakarta/json/JsonArrayBuilder;)Ljakarta/json/JsonArrayBuilder;") => Self::Edit(Shape::Array, doc::JSON_MERGE, Input::Builder(Shape::Array)),

        (Class::Json, "createValue", "(Ljava/lang/String;)Ljakarta/json/JsonString;") => Self::Value(Input::String),
        (Class::Json, "createValue", "(I)Ljakarta/json/JsonNumber;") => Self::Value(Input::Int),
        (Class::Json, "createValue", "(J)Ljakarta/json/JsonNumber;") => Self::Value(Input::Long),
        (Class::Json, "createValue", "(D)Ljakarta/json/JsonNumber;") => Self::Value(Input::Double),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn is_static(self) -> bool {
        matches!(self, Self::New(_, _) | Self::Value(_))
    }

    pub(super) fn has_default(self) -> bool {
        matches!(
            self,
            Self::Edit(
                _,
                doc::JSON_INSERT | doc::JSON_SET | doc::JSON_REMOVE | doc::JSON_MERGE,
                _
            )
        )
    }

    pub(super) fn emit_default<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        if let Self::Edit(Shape::Array, op @ (doc::JSON_INSERT | doc::JSON_SET), Input::Null) = self
        {
            let name = if op == doc::JSON_INSERT { "add" } else { "set" };
            let method = virtual_call(
                Builtin::Document(Class::ArrayBuilder),
                name,
                "(ILjakarta/json/JsonValue;)Ljakarta/json/JsonArrayBuilder;",
                linker,
            )?;
            let null = linker.object_constant(Builtin::Document(Class::Value), "NULL");
            code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(linker.initialize(null.owner)),
                W::GlobalGet(null.index),
                W::Call(method),
            ]);
        } else {
            throw(Builtin::UnsupportedOperationException, linker, code);
        }
        Ok(())
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::New(shape, copy) => {
                code.push(W::I32Const(shape.kind()));
                if copy {
                    Input::Json.validate(0, linker, code);
                    Input::Json.reference(0, linker, code)?;
                } else {
                    code.push(W::RefNull(RefType::EXTERNREF.heap_type));
                }
                code.extend([
                    W::Call(linker.import(Import::JsonBuilderNew)),
                    W::StructNew(instance(shape.implementation(), linker)),
                ]);
                Ok(Vec::new())
            }
            Self::Build(shape) => {
                field(class, 0, 0, code);
                code.extend([
                    W::RefAsNonNull,
                    W::Call(linker.import(Import::JsonBuilderBuild)),
                    W::StructNew(instance(shape.result(), linker)),
                ]);
                Ok(Vec::new())
            }
            Self::Edit(shape, op, input) => edit(class, shape, op, input, linker, code),
            Self::Value(input) => {
                input.validate(0, linker, code);
                input.lower(0, linker, code)?;
                code.extend([
                    W::Call(linker.import(Import::JsonValueNew)),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::NumberFormatException, linker, code);
                let class = if matches!(input, Input::String) {
                    Class::StringImpl
                } else {
                    Class::NumberImpl
                };
                code.extend([
                    W::End,
                    W::LocalGet(1),
                    W::StructNew(instance(class, linker)),
                ]);
                Ok(vec![EXTERN])
            }
        }
    }
}

fn indexed(name: &str, input: Input) -> Op {
    let op = if name.starts_with("set") {
        doc::JSON_SET
    } else {
        doc::JSON_INSERT
    };
    Op::Edit(Shape::Array, op, input)
}

fn edit<R: Read + Seek>(
    class: u32,
    shape: Shape,
    op: i32,
    input: Input,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let keyed = matches!(shape, Shape::Object) && op != doc::JSON_MERGE;
    let indexed = matches!(shape, Shape::Array)
        && matches!(op, doc::JSON_INSERT | doc::JSON_SET | doc::JSON_REMOVE);
    let value = if keyed || indexed { 2 } else { 1 };
    let status = value + u32::from(!matches!(input, Input::Null));
    if keyed {
        nonnull(1, linker, code);
    }
    input.validate(value, linker, code);
    if op == doc::JSON_MERGE {
        // Building the source consumes its contents, including when it is this builder.
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        input.reference(value, linker, code)?;
        code.extend([W::Drop, W::LocalGet(0), W::Return, W::End]);
    }
    field(class, 0, 0, code);
    code.extend([W::RefAsNonNull, W::I32Const(op)]);
    if keyed {
        chars(1, linker, code)?;
    } else {
        code.push(null_array());
    }
    code.push(if indexed {
        W::LocalGet(1)
    } else {
        W::I32Const(0)
    });
    input.lower(value, linker, code)?;
    input.reference(value, linker, code)?;
    code.extend([
        W::Call(linker.import(Import::JsonBuilderUpdate)),
        W::LocalTee(status),
        W::I32Const(doc::JSON_BAD_NUMBER),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::NumberFormatException, linker, code);
    code.extend([W::End, W::LocalGet(status), W::If(BlockType::Empty)]);
    throw(Builtin::IndexOutOfBoundsException, linker, code);
    code.extend([W::End, W::LocalGet(0)]);
    Ok(vec![ValType::I32])
}

fn chars<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(standard::text(
        local,
        linker.runtime_string(),
        linker.classes.load("[C")?,
    ));
    Ok(())
}

fn null_array() -> W<'static> {
    W::RefNull(HeapType::Abstract {
        shared: false,
        ty: AbstractHeapType::Array,
    })
}

fn native_handle<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let node = linker
        .classes
        .load_builtin(Builtin::Document(Class::JsonNode));
    code.extend([
        cast(node),
        W::StructGet {
            struct_type_index: node,
            field_index: 0,
        },
    ]);
}
