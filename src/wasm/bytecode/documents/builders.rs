//! Lower the JSON-P factories and builder operations to the archive runtime.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::wasm::archive_runtime::{Import, document as doc};

use super::{
    Class, EXTERN, GET_ARRAY, GET_OBJECT, cast, field, instance,
    json_numbers::{self, BIG_DECIMAL, BIG_INTEGER},
    json_references::{self, CARRIER},
    nonnull, throw, virtual_call,
};
use crate::wasm::bytecode::{
    exceptions::{Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    standard,
};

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
    ArbitraryPrecision(Builtin),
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
            Self::ArbitraryPrecision(_) => doc::JSON_ARBITRARY_PRECISION,
            Self::Boolean => doc::JSON_BOOLEAN,
            Self::Null => doc::JSON_NULL,
        }
    }

    pub(super) fn validate<R: Read + Seek>(
        self,
        local: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        if matches!(
            self,
            Self::Json | Self::Builder(_) | Self::String | Self::ArbitraryPrecision(_)
        ) {
            nonnull(local, linker, code);
        }
    }

    pub(super) fn lower<R: Read + Seek>(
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
        match self {
            Self::String => chars(local, linker, code)?,
            Self::ArbitraryPrecision(kind) => {
                let format = json_numbers::format(kind, linker)?;
                code.extend([W::LocalGet(local), W::Call(format), W::LocalSet(local)]);
                chars(local, linker, code)?;
            }
            _ => code.push(null_array()),
        }
        Ok(())
    }

    pub(super) fn reference<R: Read + Seek>(
        self,
        local: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        match self {
            Self::Json => return json_references::materialized_handle(local, linker, code),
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
        (Class::ObjectBuilder | Class::ObjectBuilderImpl, "add", "(Ljava/lang/String;Ljava/math/BigInteger;)Ljakarta/json/JsonObjectBuilder;") => Self::Edit(Shape::Object, doc::JSON_ADD, Input::ArbitraryPrecision(BIG_INTEGER)),
        (Class::ObjectBuilder | Class::ObjectBuilderImpl, "add", "(Ljava/lang/String;Ljava/math/BigDecimal;)Ljakarta/json/JsonObjectBuilder;") => Self::Edit(Shape::Object, doc::JSON_ADD, Input::ArbitraryPrecision(BIG_DECIMAL)),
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
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add", "(Ljava/math/BigInteger;)Ljakarta/json/JsonArrayBuilder;") => Self::Edit(Shape::Array, doc::JSON_ADD, Input::ArbitraryPrecision(BIG_INTEGER)),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add", "(Ljava/math/BigDecimal;)Ljakarta/json/JsonArrayBuilder;") => Self::Edit(Shape::Array, doc::JSON_ADD, Input::ArbitraryPrecision(BIG_DECIMAL)),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add", "(Z)Ljakarta/json/JsonArrayBuilder;") => Self::Edit(Shape::Array, doc::JSON_ADD, Input::Boolean),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "addNull", ARRAY_BUILDER) => Self::Edit(Shape::Array, doc::JSON_ADD, Input::Null),

        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(ILjakarta/json/JsonValue;)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::Json),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(ILjakarta/json/JsonObjectBuilder;)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::Builder(Shape::Object)),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(ILjakarta/json/JsonArrayBuilder;)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::Builder(Shape::Array)),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(ILjava/lang/String;)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::String),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(II)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::Int),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(IJ)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::Long),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(ID)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::Double),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(ILjava/math/BigInteger;)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::ArbitraryPrecision(BIG_INTEGER)),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(ILjava/math/BigDecimal;)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::ArbitraryPrecision(BIG_DECIMAL)),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "add" | "set", "(IZ)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::Boolean),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "addNull" | "setNull", "(I)Ljakarta/json/JsonArrayBuilder;") => indexed(name, Input::Null),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "remove", "(I)Ljakarta/json/JsonArrayBuilder;") => Self::Edit(Shape::Array, doc::JSON_REMOVE, Input::Null),
        (Class::ArrayBuilder | Class::ArrayBuilderImpl, "addAll", "(Ljakarta/json/JsonArrayBuilder;)Ljakarta/json/JsonArrayBuilder;") => Self::Edit(Shape::Array, doc::JSON_MERGE, Input::Builder(Shape::Array)),

        (Class::Json, "createValue", "(Ljava/lang/String;)Ljakarta/json/JsonString;") => Self::Value(Input::String),
        (Class::Json, "createValue", "(I)Ljakarta/json/JsonNumber;") => Self::Value(Input::Int),
        (Class::Json, "createValue", "(J)Ljakarta/json/JsonNumber;") => Self::Value(Input::Long),
        (Class::Json, "createValue", "(D)Ljakarta/json/JsonNumber;") => Self::Value(Input::Double),
        (Class::Json, "createValue", "(Ljava/math/BigInteger;)Ljakarta/json/JsonNumber;") => Self::Value(Input::ArbitraryPrecision(BIG_INTEGER)),
        (Class::Json, "createValue", "(Ljava/math/BigDecimal;)Ljakarta/json/JsonNumber;") => Self::Value(Input::ArbitraryPrecision(BIG_DECIMAL)),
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
                create(class, shape, copy.then_some(0), false, linker, code)?;
                Ok(Vec::new())
            }
            Self::Build(shape) => {
                field(class, 0, 0, code);
                code.extend([
                    W::RefAsNonNull,
                    W::Call(linker.import(Import::JsonBuilderBuild)),
                ]);
                field(class, CARRIER, 0, code);
                code.extend([
                    W::StructNew(instance(shape.result(), linker)),
                    W::LocalGet(0),
                    cast(class),
                    W::RefNull(NULL_REF),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: CARRIER,
                    },
                ]);
                Ok(Vec::new())
            }
            Self::Edit(shape, op, input) => edit(class, shape, op, input, linker, code),
            Self::Value(input) => {
                const HANDLE: u32 = 1;
                const DECIMAL: u32 = 2;
                input.validate(0, linker, code);
                if matches!(input, Input::ArbitraryPrecision(BIG_DECIMAL)) {
                    // Lowering the number replaces its argument with the formatted text.
                    code.extend([W::LocalGet(0), W::LocalSet(DECIMAL)]);
                }
                input.lower(0, linker, code)?;
                code.extend([
                    W::Call(linker.import(Import::JsonValueNew)),
                    W::LocalTee(HANDLE),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::NumberFormatException, linker, code);
                code.extend([W::End, W::LocalGet(HANDLE)]);
                if matches!(input, Input::String) {
                    code.push(W::StructNew(instance(Class::StringImpl, linker)));
                } else {
                    json_numbers::new_native(input, DECIMAL, class, linker, code)?;
                }
                let mut locals = vec![EXTERN];
                if matches!(input, Input::ArbitraryPrecision(BIG_DECIMAL)) {
                    locals.push(crate::wasm::bytecode::exceptions::PAYLOAD);
                }
                Ok(locals)
            }
        }
    }
}

pub(super) fn create<R: Read + Seek>(
    class: u32,
    shape: Shape,
    source: Option<u32>,
    configured: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::I32Const(shape.kind()));
    if configured && matches!(shape, Shape::Object) {
        field(class, 0, 0, code);
        code.extend([
            W::I32Const(doc::BUILDER_STRATEGY_SHIFT),
            W::I32Shl,
            W::I32Or,
        ]);
    }
    if let Some(source) = source {
        Input::Json.validate(source, linker, code);
        json_references::raw(source, linker, code);
    } else {
        code.push(W::RefNull(RefType::EXTERNREF.heap_type));
    }
    code.push(W::Call(linker.import(Import::JsonBuilderNew)));
    if let Some(source) = source {
        json_references::carrier(source, linker, code);
    } else {
        code.push(W::RefNull(NULL_REF));
    }
    code.push(W::StructNew(instance(shape.implementation(), linker)));
    Ok(())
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
    let message = keyed && op == doc::JSON_ADD;
    let payload = status + 1 + u32::from(message);
    let marker = payload + 1;
    let incoming = marker + 2;
    let reference = matches!(input, Input::Json | Input::Builder(_));
    if reference {
        code.push(W::LocalGet(value));
        if let Input::Builder(shape) = input {
            code.push(W::Call(virtual_call(
                Builtin::Document(shape.interface()),
                "build",
                shape.build_descriptor(),
                linker,
            )?));
        }
        code.push(W::LocalSet(payload));
        json_references::prepare_insert(
            payload,
            marker,
            incoming,
            op == doc::JSON_MERGE,
            linker,
            code,
        )?;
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
    code.push(if reference {
        W::LocalGet(marker)
    } else {
        W::RefNull(RefType::EXTERNREF.heap_type)
    });
    code.extend([
        W::Call(linker.import(Import::JsonBuilderUpdate)),
        W::LocalTee(status),
        W::I32Const(doc::JSON_BAD_NUMBER),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::NumberFormatException, linker, code);
    let mut locals = vec![ValType::I32];
    if message {
        let message = status + 1;
        use super::super::concat::word;
        code.extend([
            W::End,
            W::LocalGet(status),
            W::I32Const(doc::JSON_DUPLICATE_KEY),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(word("Duplicate key '", linker)),
            W::LocalGet(1),
            W::Call(word("' is not allowed", linker)),
            W::Call(linker.concatenate_strings(3)),
            W::LocalSet(message),
        ]);
        super::super::exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalStateException),
            W::LocalGet(message),
            code,
        );
        locals.push(super::super::exceptions::PAYLOAD);
    }
    code.extend([W::End, W::LocalGet(status), W::If(BlockType::Empty)]);
    throw(Builtin::IndexOutOfBoundsException, linker, code);
    code.push(W::End);
    json_references::project(class, reference.then_some(incoming), linker, code);
    code.push(W::LocalGet(0));
    if reference {
        locals.extend([PAYLOAD, EXTERN, ValType::I64, PAYLOAD]);
    }
    Ok(locals)
}

pub(super) fn chars<R: Read + Seek>(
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

pub(super) fn null_array() -> W<'static> {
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
