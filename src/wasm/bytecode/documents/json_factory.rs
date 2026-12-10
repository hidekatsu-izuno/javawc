//! Standard JSON-P factories reuse the incremental parser and generator.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::Import,
        bytecode::{
            boxing::Primitive,
            collections,
            concat::word,
            exceptions::{Builtin, PAYLOAD},
            link::{Linker, NULL_REF},
            standard,
        },
    },
};

use super::{
    Class::{
        self, GeneratorFactory, GeneratorFactoryImpl, Json, JsonModelParser, ParserFactory,
        ParserFactoryImpl,
    },
    EXTERN, GENERATOR_PRETTY_PRINTING,
    builders::null_array,
    field, instance,
    json_generator::{self, Output},
    json_parser, nonnull, virtual_call,
};

const MAP: Builtin = Builtin::Collections(collections::Class::Map);
const COLLECTIONS: Builtin = Builtin::Collections(collections::Class::Collections);
const LEGACY_PRETTY_PRINTING: &str = "javax.json.stream.JsonGenerator.prettyPrinting";
const PARSER_FACTORY: &str = "(Ljava/util/Map;)Ljakarta/json/stream/JsonParserFactory;";
const GENERATOR_FACTORY: &str = "(Ljava/util/Map;)Ljakarta/json/stream/JsonGeneratorFactory;";
const CONFIG: &str = "()Ljava/util/Map;";
const PARSER_READER: &str = "(Ljava/io/Reader;)Ljakarta/json/stream/JsonParser;";
const PARSER_INPUT: &str = "(Ljava/io/InputStream;)Ljakarta/json/stream/JsonParser;";
const PARSER_CHARSET: &str =
    "(Ljava/io/InputStream;Ljava/nio/charset/Charset;)Ljakarta/json/stream/JsonParser;";
const PARSER_OBJECT: &str = "(Ljakarta/json/JsonObject;)Ljakarta/json/stream/JsonParser;";
const PARSER_ARRAY: &str = "(Ljakarta/json/JsonArray;)Ljakarta/json/stream/JsonParser;";
const GENERATOR_WRITER: &str = "(Ljava/io/Writer;)Ljakarta/json/stream/JsonGenerator;";
const GENERATOR_OUTPUT: &str = "(Ljava/io/OutputStream;)Ljakarta/json/stream/JsonGenerator;";
const GENERATOR_CHARSET: &str =
    "(Ljava/io/OutputStream;Ljava/nio/charset/Charset;)Ljakarta/json/stream/JsonGenerator;";

#[derive(Clone, Copy)]
pub(super) enum Method {
    New(bool),
    Configuration(bool),
    Parser(bool),
    ParserCharset,
    ParserModel,
    Generator(Output),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Json, "createParserFactory", PARSER_FACTORY) => Self::New(false),
        (Json, "createGeneratorFactory", GENERATOR_FACTORY) => Self::New(true),
        (ParserFactory | ParserFactoryImpl, "getConfigInUse", CONFIG) => Self::Configuration(false),
        (GeneratorFactory | GeneratorFactoryImpl, "getConfigInUse", CONFIG) => Self::Configuration(true),
        (ParserFactory | ParserFactoryImpl, "createParser", PARSER_READER) => Self::Parser(true),
        (ParserFactory | ParserFactoryImpl, "createParser", PARSER_INPUT) => Self::Parser(false),
        (ParserFactory | ParserFactoryImpl, "createParser", PARSER_CHARSET) => Self::ParserCharset,
        (ParserFactory | ParserFactoryImpl, "createParser", PARSER_OBJECT | PARSER_ARRAY) => Self::ParserModel,
        (GeneratorFactory | GeneratorFactoryImpl, "createGenerator", GENERATOR_WRITER) => Self::Generator(Output::Writer),
        (GeneratorFactory | GeneratorFactoryImpl, "createGenerator", GENERATOR_OUTPUT) => Self::Generator(Output::Utf8),
        (GeneratorFactory | GeneratorFactoryImpl, "createGenerator", GENERATOR_CHARSET) => Self::Generator(Output::Charset),
    }

    pub(super) fn is_static(self) -> bool {
        matches!(self, Self::New(_))
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::New(generator) => {
                let target = if generator {
                    GeneratorFactoryImpl
                } else {
                    ParserFactoryImpl
                };
                return factory(class, target, generator, linker, code);
            }
            Self::Configuration(generator) => field(class, u32::from(generator), 0, code),
            Self::Parser(chars) => json_parser::open(chars, 1, linker, code)?,
            Self::Generator(output) => {
                return json_generator::create(class, output, 1, true, linker, code);
            }
            Self::ParserCharset => {
                json_parser::open_charset(class, 1, 2, 3, linker, code)?;
                return Ok(vec![PAYLOAD]);
            }
            Self::ParserModel => model(linker, code)?,
        }
        Ok(Vec::new())
    }
}

pub(super) fn factory<R: Read + Seek>(
    class: u32,
    target: Class,
    generator: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let empty = static_call(class, "emptyMap", CONFIG, linker)?;
    let immutable = static_call(
        class,
        "unmodifiableMap",
        "(Ljava/util/Map;)Ljava/util/Map;",
        linker,
    )?;
    if !generator {
        code.extend([
            W::Call(empty),
            W::Call(immutable),
            W::StructNew(instance(target, linker)),
        ]);
        return Ok(Vec::new());
    }
    const STYLE: u32 = 1;
    let property = word(GENERATOR_PRETTY_PRINTING, linker);
    let legacy = word(LEGACY_PRETTY_PRINTING, linker);
    let contains = virtual_call(MAP, "containsKey", "(Ljava/lang/Object;)Z", linker)?;
    let value = linker.object_constant(Builtin::Wrapper(Primitive::Boolean), "TRUE");
    let singleton = static_call(
        class,
        "singletonMap",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(0),
        W::Call(property),
        W::Call(contains),
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(0),
        W::Call(legacy),
        W::Call(contains),
        W::I32Const(2),
        W::I32Mul,
        W::End,
        W::End,
        W::LocalTee(STYLE),
        W::LocalGet(STYLE),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(STYLE),
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(property),
        W::Else,
        W::Call(legacy),
        W::End,
        W::Call(linker.initialize(value.owner)),
        W::GlobalGet(value.index),
        W::Call(singleton),
        W::Else,
        W::Call(empty),
        W::End,
        W::Call(immutable),
        W::StructNew(instance(target, linker)),
    ]);
    Ok(vec![ValType::I32])
}

pub(super) fn static_call<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        class,
        &MethodRef {
            class: COLLECTIONS.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}

fn model<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    nonnull(1, linker, code);
    let model = linker
        .classes
        .load_builtin(Builtin::Document(Class::JsonNode));
    code.push(W::LocalGet(1));
    linker.type_test(model, code);
    code.push(W::If(BlockType::Result(EXTERN)));
    super::json_references::raw(1, linker, code);
    code.extend([
        W::Else,
        W::RefNull(RefType::EXTERNREF.heap_type),
        W::End,
        W::LocalGet(1),
    ]);
    linker.type_test(model, code);
    code.extend([
        W::If(BlockType::Result(ValType::Ref(RefType::ARRAYREF))),
        null_array(),
        W::Else,
        W::LocalGet(1),
        W::Call(linker.object_to_string()?),
    ]);
    code.extend(standard::backing(
        linker.runtime_string(),
        linker.classes.load("[C")?,
    ));
    code.extend([W::End, W::Call(linker.import(Import::JsonParserModel))]);
    super::json_references::carrier(1, linker, code);
    code.extend([
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::I32Const(0),
        W::StructNew(instance(JsonModelParser, linker)),
    ]);
    Ok(())
}
