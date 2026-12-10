//! Configured builders and Java collection conversion for JSON-P.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    arrays::Component,
    boxing::Primitive,
    collections,
    exceptions::{Builtin, PAYLOAD},
    http,
    link::Linker,
};

use super::{
    Class::{self, ArrayBuilder, BuilderFactoryImpl, Json, JsonBuilderFactory, ObjectBuilder},
    builders::{self, Shape},
    cast, field, json_document,
    json_numbers::{BIG_DECIMAL, BIG_INTEGER},
    json_provider::{BACKEND as JSON, static_call},
    nonnull, throw, virtual_call,
};

const COLLECTION: Builtin = Builtin::Collections(collections::Class::Collection);
const MAP: Builtin = Builtin::Collections(collections::Class::Map);
const ITERATOR: Builtin = Builtin::Collections(collections::Class::Iterator);
const OPTIONAL: Builtin = Builtin::Http(http::Class::Optional);
const FACTORY: &str = "(Ljava/util/Map;)Ljakarta/json/JsonBuilderFactory;";
const OBJECT_NEW: &str = "()Ljakarta/json/JsonObjectBuilder;";
const OBJECT_COPY: &str = "(Ljakarta/json/JsonObject;)Ljakarta/json/JsonObjectBuilder;";
const MAP_COPY: &str = "(Ljava/util/Map;)Ljakarta/json/JsonObjectBuilder;";
const ARRAY_NEW: &str = "()Ljakarta/json/JsonArrayBuilder;";
const ARRAY_COPY: &str = "(Ljakarta/json/JsonArray;)Ljakarta/json/JsonArrayBuilder;";
const COLLECTION_COPY: &str = "(Ljava/util/Collection;)Ljakarta/json/JsonArrayBuilder;";
const CONFIG: &str = "()Ljava/util/Map;";
const NEXT: &str = "()Ljava/lang/Object;";
const ITERATE: &str = "()Ljava/util/Iterator;";
const CONVERT: &str = "(Ljava/lang/Object;)Ljakarta/json/JsonValue;";
const JSON_NUMBER: &str = "(Ljava/lang/Number;)Ljakarta/json/JsonNumber;";

#[derive(Clone, Copy)]
pub(super) enum Method {
    Factory,
    Config,
    New(Shape, bool),
    CopyJava(Shape, bool),
    Convert,
    Unsupported,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Json, "createBuilderFactory", FACTORY) => Self::Factory,
        (JsonBuilderFactory | BuilderFactoryImpl, "getConfigInUse", CONFIG) => Self::Config,
        (JsonBuilderFactory | BuilderFactoryImpl, "createObjectBuilder", OBJECT_NEW) => Self::New(Shape::Object, false),
        (JsonBuilderFactory | BuilderFactoryImpl, "createArrayBuilder", ARRAY_NEW) => Self::New(Shape::Array, false),
        (BuilderFactoryImpl, "createObjectBuilder", OBJECT_COPY) => Self::New(Shape::Object, true),
        (BuilderFactoryImpl, "createArrayBuilder", ARRAY_COPY) => Self::New(Shape::Array, true),
        (JsonBuilderFactory, "createObjectBuilder", OBJECT_COPY | MAP_COPY) => Self::Unsupported,
        (JsonBuilderFactory, "createArrayBuilder", ARRAY_COPY | COLLECTION_COPY) => Self::Unsupported,
        (Json | BuilderFactoryImpl, "createObjectBuilder", MAP_COPY) => Self::CopyJava(Shape::Object, class != Json),
        (Json | BuilderFactoryImpl, "createArrayBuilder", COLLECTION_COPY) => Self::CopyJava(Shape::Array, class != Json),
        (BuilderFactoryImpl, "convertValue", CONVERT) => Self::Convert,
    }

    pub(super) fn is_static(self) -> bool {
        matches!(
            self,
            Self::Factory | Self::CopyJava(_, false) | Self::Convert
        )
    }

    pub(super) fn is_default(self) -> bool {
        matches!(self, Self::Unsupported)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Factory => {
                return json_document::key_factory(class, BuilderFactoryImpl, linker, code);
            }
            Self::Config => field(class, 1, 0, code),
            Self::New(shape, copy) => {
                builders::create(class, shape, copy.then_some(1), true, linker, code)?
            }
            Self::CopyJava(shape, configured) => {
                return copy_java(class, shape, configured, linker, code);
            }
            Self::Convert => {
                convert(class, linker, code)?;
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
            Self::Unsupported => throw(Builtin::UnsupportedOperationException, linker, code),
        }
        Ok(Vec::new())
    }
}

fn copy_java<R: Read + Seek>(
    class: u32,
    shape: Shape,
    configured: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let source = u32::from(configured);
    let builder = source + 1;
    let cursor = source + 2;
    let element = source + 3;
    let value = source + 4;
    let object = matches!(shape, Shape::Object);
    let next = virtual_call(ITERATOR, "next", NEXT, linker)?;
    let entry = Builtin::Collections(collections::Class::MapEntry);
    let convert = static_call(
        class,
        Builtin::Document(BuilderFactoryImpl),
        "convertValue",
        CONVERT,
        linker,
    )?;
    nonnull(source, linker, code);
    builders::create(class, shape, None, configured, linker, code)?;
    code.extend([W::LocalSet(builder), W::LocalGet(source)]);
    let iterable = if object {
        code.push(W::Call(virtual_call(
            MAP,
            "entrySet",
            "()Ljava/util/Set;",
            linker,
        )?));
        Builtin::Collections(collections::Class::Set)
    } else {
        COLLECTION
    };
    code.extend([
        W::Call(virtual_call(iterable, "iterator", ITERATE, linker)?),
        W::LocalSet(cursor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::Call(virtual_call(ITERATOR, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(cursor),
        W::Call(next),
        W::LocalTee(element),
    ]);
    if object {
        code.push(W::Call(virtual_call(entry, "getValue", NEXT, linker)?));
    }
    code.push(W::LocalTee(value));
    let optional = linker.classes.load_builtin(OPTIONAL);
    linker.type_test(optional, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(value),
        W::Call(virtual_call(OPTIONAL, "isPresent", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(value),
        W::Call(virtual_call(OPTIONAL, "get", NEXT, linker)?),
        W::LocalSet(value),
        W::End,
        W::LocalGet(builder),
    ]);
    let add = if object {
        code.extend([
            W::LocalGet(element),
            W::Call(virtual_call(entry, "getKey", NEXT, linker)?),
        ]);
        let string = linker.classes.load_builtin(Builtin::String);
        linker.checked_cast(string, element, code);
        virtual_call(
            Builtin::Document(ObjectBuilder),
            "add",
            "(Ljava/lang/String;Ljakarta/json/JsonValue;)Ljakarta/json/JsonObjectBuilder;",
            linker,
        )?
    } else {
        virtual_call(
            Builtin::Document(ArrayBuilder),
            "add",
            "(Ljakarta/json/JsonValue;)Ljakarta/json/JsonArrayBuilder;",
            linker,
        )?
    };
    code.extend([
        W::LocalGet(value),
        W::Call(convert),
        W::Call(add),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(builder),
    ]);
    Ok(vec![PAYLOAD; 4])
}

fn convert<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
    json_constant("NULL", linker, code);
    code.extend([W::Return, W::End]);
    check(Builtin::Document(Class::Value), linker, code);
    code.extend([W::LocalGet(0), W::Return, W::End]);
    for (kind, result) in [
        (ObjectBuilder, super::GET_OBJECT),
        (ArrayBuilder, super::GET_ARRAY),
    ] {
        let owner = Builtin::Document(kind);
        check(owner, linker, code);
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(owner, "build", result, linker)?),
            W::Return,
            W::End,
        ]);
    }
    let boolean = Builtin::Wrapper(Primitive::Boolean);
    check(boolean, linker, code);
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(boolean, "booleanValue", "()Z", linker)?),
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    json_constant("TRUE", linker, code);
    code.push(W::Else);
    json_constant("FALSE", linker, code);
    code.extend([W::End, W::Return, W::End]);

    for kind in [
        Builtin::String,
        BIG_DECIMAL,
        BIG_INTEGER,
        Builtin::Wrapper(Primitive::Int),
        Builtin::Wrapper(Primitive::Long),
        Builtin::Wrapper(Primitive::Double),
    ] {
        let descriptor = if kind == Builtin::String {
            "(Ljava/lang/String;)Ljakarta/json/JsonString;"
        } else {
            JSON_NUMBER
        };
        check(kind, linker, code);
        code.extend([
            W::LocalGet(0),
            W::Call(static_call(class, JSON, "createValue", descriptor, linker)?),
            W::Return,
            W::End,
        ]);
    }

    for (input, builder, create, descriptor, result) in [
        (
            MAP,
            ObjectBuilder,
            "createObjectBuilder",
            MAP_COPY,
            super::GET_OBJECT,
        ),
        (
            COLLECTION,
            ArrayBuilder,
            "createArrayBuilder",
            COLLECTION_COPY,
            super::GET_ARRAY,
        ),
    ] {
        check(input, linker, code);
        code.extend([
            W::LocalGet(0),
            W::Call(static_call(class, JSON, create, descriptor, linker)?),
            W::Call(virtual_call(
                Builtin::Document(builder),
                "build",
                result,
                linker,
            )?),
            W::Return,
            W::End,
        ]);
    }
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    code.push(W::LocalGet(0));
    linker.type_test(objects, code);
    code.push(W::If(BlockType::Empty));
    let arrays = Builtin::Streams(super::super::streams::Class::Arrays);
    code.extend([
        W::LocalGet(0),
        W::Call(static_call(
            class,
            arrays,
            "asList",
            "([Ljava/lang/Object;)Ljava/util/List;",
            linker,
        )?),
        W::Call(static_call(
            class,
            JSON,
            "createArrayBuilder",
            COLLECTION_COPY,
            linker,
        )?),
        W::Call(virtual_call(
            Builtin::Document(ArrayBuilder),
            "build",
            super::GET_ARRAY,
            linker,
        )?),
        W::Return,
        W::End,
    ]);
    let array_builder = Builtin::Document(ArrayBuilder);
    let builder = static_call(class, JSON, "createArrayBuilder", ARRAY_NEW, linker)?;
    let build = virtual_call(array_builder, "build", super::GET_ARRAY, linker)?;
    for (array, descriptor) in [
        ("[Z", "(Z)Ljakarta/json/JsonArrayBuilder;"),
        ("[B", "(I)Ljakarta/json/JsonArrayBuilder;"),
        ("[S", "(I)Ljakarta/json/JsonArrayBuilder;"),
        ("[C", "(I)Ljakarta/json/JsonArrayBuilder;"),
        ("[I", "(I)Ljakarta/json/JsonArrayBuilder;"),
        ("[J", "(J)Ljakarta/json/JsonArrayBuilder;"),
        ("[F", "(D)Ljakarta/json/JsonArrayBuilder;"),
        ("[D", "(D)Ljakarta/json/JsonArrayBuilder;"),
    ] {
        let heap = linker.classes.load(array)?;
        let component = Component::Primitive(array.as_bytes()[1]);
        let add = virtual_call(array_builder, "add", descriptor, linker)?;
        code.push(W::LocalGet(0));
        linker.type_test(heap, code);
        code.extend([
            W::If(BlockType::Empty),
            W::Call(builder),
            W::LocalSet(1),
            W::I32Const(0),
            W::LocalSet(2),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(2),
            W::LocalGet(0),
            cast(heap),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(1),
            W::LocalGet(0),
            cast(heap),
            W::LocalGet(2),
            component.get(heap),
        ]);
        if array == "[F" {
            code.push(W::F64PromoteF32);
        }
        code.extend([
            W::Call(add),
            W::Drop,
            W::LocalGet(2),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(2),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(1),
            W::Call(build),
            W::Return,
            W::End,
        ]);
    }
    throw(Builtin::IllegalArgumentException, linker, code);
    Ok(())
}

fn check<R: Read + Seek>(builtin: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let ty = linker.classes.load_builtin(builtin);
    code.push(W::LocalGet(0));
    linker.type_test(ty, code);
    code.push(W::If(BlockType::Empty));
}

fn json_constant<R: Read + Seek>(name: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let value = linker.object_constant(Builtin::Document(Class::Value), name);
    code.extend([
        W::Call(linker.initialize(value.owner)),
        W::GlobalGet(value.index),
    ]);
}
