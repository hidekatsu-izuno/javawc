//! One-shot JSON readers and writers over the streaming implementations.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{Import, json_parser as abi},
        bytecode::{
            collections, concat, enums,
            exceptions::{self, Builtin, PAYLOAD, TAG},
            link::Linker,
        },
    },
};

use super::{
    Class::{self, *},
    JSON_KEY_STRATEGY, field, instance, json_factory,
    json_generator::{self, Output},
    json_parser, nonnull, set_flag, throw, virtual_call,
};

const MAP: Builtin = Builtin::Collections(collections::Class::Map);
const PARSER: Builtin = Builtin::Document(JsonParser);
const GENERATOR: Builtin = Builtin::Document(Class::Generator);
const KEY_STRATEGY: Builtin = Builtin::Document(JsonKeyStrategy);
const CONFIG: &str = "()Ljava/util/Map;";
const VOID: &str = "()V";
const GET_STRUCTURE: &str = "()Ljakarta/json/JsonStructure;";
const GET_VALUE: &str = "()Ljakarta/json/JsonValue;";
const GET_OBJECT: &str = "()Ljakarta/json/JsonObject;";
const GET_ARRAY: &str = "()Ljakarta/json/JsonArray;";
const READER_READER: &str = "(Ljava/io/Reader;)Ljakarta/json/JsonReader;";
const READER_INPUT: &str = "(Ljava/io/InputStream;)Ljakarta/json/JsonReader;";
const READER_CHARSET: &str =
    "(Ljava/io/InputStream;Ljava/nio/charset/Charset;)Ljakarta/json/JsonReader;";
const WRITER_WRITER: &str = "(Ljava/io/Writer;)Ljakarta/json/JsonWriter;";
const WRITER_OUTPUT: &str = "(Ljava/io/OutputStream;)Ljakarta/json/JsonWriter;";
const WRITER_CHARSET: &str =
    "(Ljava/io/OutputStream;Ljava/nio/charset/Charset;)Ljakarta/json/JsonWriter;";
const WRITE_VALUE: &str = "(Ljakarta/json/JsonValue;)V";
const BYTE_RANGE: &str = "([BII)V";
const EVENT: &str = "()Ljakarta/json/stream/JsonParser$Event;";

#[derive(Clone, Copy)]
pub(super) enum Input {
    Characters,
    Bytes,
    Charset,
}

#[derive(Clone, Copy)]
pub(super) enum Value {
    Structure,
    Object,
    Array,
    Any,
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    ReaderFactory,
    WriterFactory,
    Config,
    OpenReader(Input, bool),
    OpenWriter(Output, bool),
    Read(Value),
    Write(bool),
    CloseReader,
    CloseWriter,
    Unsupported,
    Values,
    ValueOf,
    SinkWrite,
    SinkFlush,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Json, "createReaderFactory", "(Ljava/util/Map;)Ljakarta/json/JsonReaderFactory;") => Self::ReaderFactory,
        (Json, "createWriterFactory", "(Ljava/util/Map;)Ljakarta/json/JsonWriterFactory;") => Self::WriterFactory,
        (ReaderFactory | ReaderFactoryImpl | WriterFactory | WriterFactoryImpl, "getConfigInUse", CONFIG) => Self::Config,
        (Json | ReaderFactory | ReaderFactoryImpl, "createReader", READER_READER) => Self::OpenReader(Input::Characters, class != Json),
        (Json | ReaderFactory | ReaderFactoryImpl, "createReader", READER_INPUT) => Self::OpenReader(Input::Bytes, class != Json),
        (ReaderFactory | ReaderFactoryImpl, "createReader", READER_CHARSET) => Self::OpenReader(Input::Charset, true),
        (Json | WriterFactory | WriterFactoryImpl, "createWriter", WRITER_WRITER) => Self::OpenWriter(Output::Writer, class != Json),
        (Json | WriterFactory | WriterFactoryImpl, "createWriter", WRITER_OUTPUT) => Self::OpenWriter(Output::Utf8, class != Json),
        (WriterFactory | WriterFactoryImpl, "createWriter", WRITER_CHARSET) => Self::OpenWriter(Output::Charset, true),
        (Reader | ReaderImpl, "read", GET_STRUCTURE) => Self::Read(Value::Structure),
        (Reader | ReaderImpl, "readObject", GET_OBJECT) => Self::Read(Value::Object),
        (Reader | ReaderImpl, "readArray", GET_ARRAY) => Self::Read(Value::Array),
        (ReaderImpl, "readValue", GET_VALUE) => Self::Read(Value::Any),
        (Reader | ReaderImpl, "close", VOID) => Self::CloseReader,
        (Writer | WriterImpl, "writeArray", "(Ljakarta/json/JsonArray;)V") => Self::Write(false),
        (Writer | WriterImpl, "writeObject", "(Ljakarta/json/JsonObject;)V") => Self::Write(false),
        (Writer | WriterImpl, "write", "(Ljakarta/json/JsonStructure;)V") => Self::Write(false),
        (WriterImpl, "write", WRITE_VALUE) => Self::Write(true),
        (Writer | WriterImpl, "close", VOID) => Self::CloseWriter,
        (Reader, "readValue", GET_VALUE) => Self::Unsupported,
        (Writer, "write", WRITE_VALUE) => Self::Unsupported,
        (JsonKeyStrategy, "values", "()[Ljakarta/json/JsonConfig$KeyStrategy;") => Self::Values,
        (JsonKeyStrategy, "valueOf", "(Ljava/lang/String;)Ljakarta/json/JsonConfig$KeyStrategy;") => Self::ValueOf,
        (JsonWriterOutput, "write", BYTE_RANGE) => Self::SinkWrite,
        (JsonWriterOutput, "flush", VOID) => Self::SinkFlush,
    }

    pub(super) fn is_static(self) -> bool {
        matches!(
            self,
            Self::ReaderFactory
                | Self::WriterFactory
                | Self::OpenReader(_, false)
                | Self::OpenWriter(_, false)
                | Self::Values
                | Self::ValueOf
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
            Self::ReaderFactory => return key_factory(class, ReaderFactoryImpl, linker, code),
            Self::WriterFactory => {
                return json_factory::factory(class, WriterFactoryImpl, true, linker, code);
            }
            Self::Config => field(class, 1, 0, code),
            Self::OpenReader(input, factory) => {
                return open_reader(class, input, factory, linker, code);
            }
            Self::OpenWriter(output, factory) => {
                return open_writer(class, output, factory, linker, code);
            }
            Self::Read(value) => return read(class, value, linker, code),
            Self::Write(generic) => write(class, generic, linker, code)?,
            Self::CloseReader => {
                set_flag(class, 1, code);
                field(class, 0, 0, code);
                code.push(W::Call(virtual_call(PARSER, "close", VOID, linker)?));
            }
            Self::CloseWriter => {
                set_flag(class, 1, code);
                field(class, 0, 0, code);
                code.push(W::Call(generator_helper(class, "closeWriterSink", linker)?));
            }
            Self::Unsupported => throw(Builtin::UnsupportedOperationException, linker, code),
            Self::Values => enums::values(KEY_STRATEGY, linker, code)?,
            Self::ValueOf => enums::value_of(KEY_STRATEGY, linker, code),
            Self::SinkWrite => {
                field(class, 0, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(virtual_call(
                        Builtin::OutputStream,
                        "write",
                        BYTE_RANGE,
                        linker,
                    )?),
                ]);
            }
            Self::SinkFlush => {}
        }
        Ok(Vec::new())
    }
}

pub(super) fn key_factory<R: Read + Seek>(
    class: u32,
    target: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const VALUE: u32 = 1;
    const KEY: u32 = 2;
    let key = concat::word(JSON_KEY_STRATEGY, linker);
    let get = virtual_call(MAP, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", linker)?;
    let contains = virtual_call(MAP, "containsKey", "(Ljava/lang/Object;)Z", linker)?;
    let empty = json_factory::static_call(class, "emptyMap", CONFIG, linker)?;
    let singleton = json_factory::static_call(
        class,
        "singletonMap",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;",
        linker,
    )?;
    let immutable = json_factory::static_call(
        class,
        "unmodifiableMap",
        "(Ljava/util/Map;)Ljava/util/Map;",
        linker,
    )?;
    let first = linker.object_constant(KEY_STRATEGY, "FIRST");
    let none = linker.object_constant(KEY_STRATEGY, "NONE");
    // Keep the configured value, including null, while selecting only standard enum values.
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(0),
        W::Call(key),
        W::LocalTee(KEY),
        W::Call(contains),
    ]);
    if linker.classes.servlet_namespace_remapped() {
        code.extend([
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
            W::LocalGet(0),
            W::Call(concat::word("javax.json.JsonConfig.keyStrategy", linker)),
            W::LocalTee(KEY),
            W::Call(contains),
            W::End,
        ]);
    }
    code.extend([
        W::End,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(KEY),
        W::Call(get),
        W::LocalSet(VALUE),
        W::Call(linker.initialize(first.owner)),
        W::LocalGet(VALUE),
        W::GlobalGet(first.index),
        W::RefEq,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(abi::KEY_FIRST),
        W::Else,
        W::LocalGet(VALUE),
        W::GlobalGet(none.index),
        W::RefEq,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(abi::KEY_NONE),
        W::Else,
        W::I32Const(abi::KEY_LAST),
        W::End,
        W::End,
        W::LocalGet(KEY),
        W::LocalGet(VALUE),
        W::Call(singleton),
        W::Call(immutable),
        W::StructNew(instance(target, linker)),
        W::Return,
        W::End,
        W::I32Const(abi::KEY_LAST),
        W::Call(empty),
        W::Call(immutable),
        W::StructNew(instance(target, linker)),
    ]);
    Ok(vec![PAYLOAD; 2])
}

fn open_reader<R: Read + Seek>(
    class: u32,
    input: Input,
    factory: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let source = u32::from(factory);
    let scratch = source + 1 + u32::from(matches!(input, Input::Charset));
    match input {
        Input::Charset => {
            json_parser::open_charset(class, source, source + 1, scratch, linker, code)?
        }
        _ => json_parser::open(matches!(input, Input::Characters), source, linker, code)?,
    }
    if factory {
        let parser = linker
            .classes
            .load_builtin(Builtin::Document(JsonParserImpl));
        code.push(W::LocalTee(scratch));
        field(parser, 0, scratch, code);
        code.push(W::RefAsNonNull);
        field(class, 0, 0, code);
        code.push(W::Call(linker.import(Import::JsonParserKeyStrategy)));
    }
    code.extend([W::I32Const(0), W::StructNew(instance(ReaderImpl, linker))]);
    Ok(if factory { vec![PAYLOAD] } else { Vec::new() })
}

fn open_writer<R: Read + Seek>(
    class: u32,
    output: Output,
    factory: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let source = u32::from(factory);
    let bytes = !matches!(output, Output::Writer);
    if bytes {
        nonnull(source, linker, code);
        code.extend([
            W::LocalGet(source),
            W::I32Const(0),
            W::StructNew(instance(JsonWriterOutput, linker)),
            W::LocalSet(source),
        ]);
    }
    let locals = json_generator::create(class, output, source, factory, linker, code)?;
    code.extend([
        W::I32Const(0),
        W::I32Const(i32::from(bytes)),
        W::StructNew(instance(WriterImpl, linker)),
    ]);
    Ok(locals)
}

fn read<R: Read + Seek>(
    class: u32,
    value: Value,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PARSER_LOCAL: u32 = 1;
    const CAUSE: u32 = 2;
    const DETAIL: u32 = 3;
    begin(class, linker, code);
    field(class, 0, 0, code);
    code.extend([
        W::LocalTee(PARSER_LOCAL),
        W::Call(virtual_call(PARSER, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::Document(JsonError), linker, code);
    code.push(W::End);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(PARSER_LOCAL),
        W::Call(virtual_call(PARSER, "next", EVENT, linker)?),
    ]);
    if matches!(value, Value::Structure) {
        let event = Builtin::Document(JsonParserEvent);
        let array = linker.object_constant(event, "START_ARRAY");
        let object = linker.object_constant(event, "START_OBJECT");
        code.extend([
            W::LocalTee(DETAIL),
            W::GlobalGet(array.index),
            W::RefEq,
            W::LocalGet(DETAIL),
            W::GlobalGet(object.index),
            W::RefEq,
            W::I32Or,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::Document(JsonError), linker, code);
        code.push(W::End);
    } else {
        code.push(W::Drop);
    }
    let (method, descriptor) = match value {
        Value::Object => ("getObject", GET_OBJECT),
        Value::Array => ("getArray", GET_ARRAY),
        Value::Structure | Value::Any => ("getValue", GET_VALUE),
    };
    code.extend([
        W::LocalGet(PARSER_LOCAL),
        W::Call(virtual_call(PARSER, method, descriptor, linker)?),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalTee(CAUSE));
    let state = linker.classes.load_builtin(Builtin::IllegalStateException);
    linker.type_test(state, code);
    code.push(W::If(BlockType::Empty));
    code.extend([
        W::LocalGet(CAUSE),
        W::Call(virtual_call(
            Builtin::Throwable,
            "getMessage",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(DETAIL),
    ]);
    let parser = linker
        .classes
        .load_builtin(Builtin::Document(JsonParserImpl));
    json_parser::parsing_error(
        parser,
        PARSER_LOCAL,
        abi::LAST_LOCATION,
        [W::LocalGet(CAUSE)],
        DETAIL,
        linker,
        code,
    );
    code.extend([W::End, W::LocalGet(CAUSE), W::Throw(TAG)]);
    Ok(vec![PAYLOAD; 3])
}

fn write<R: Read + Seek>(
    class: u32,
    generic: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if generic {
        nonnull(1, linker, code);
    }
    begin(class, linker, code);
    field(class, 0, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            GENERATOR,
            "write",
            "(Ljakarta/json/JsonValue;)Ljakarta/json/stream/JsonGenerator;",
            linker,
        )?),
        W::Drop,
    ]);
    // A JSON writer publishes the value immediately without flushing the caller's sink.
    field(class, 2, 0, code);
    code.push(W::If(BlockType::Empty));
    field(class, 0, 0, code);
    code.extend([
        W::Call(virtual_call(GENERATOR, "flush", VOID, linker)?),
        W::Else,
    ]);
    field(class, 0, 0, code);
    code.extend([
        W::Call(generator_helper(class, "drainBuffer", linker)?),
        W::End,
    ]);
    Ok(())
}

fn begin<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    field(class, 1, 0, code);
    code.push(W::If(BlockType::Empty));
    throw(Builtin::IllegalStateException, linker, code);
    code.push(W::End);
    set_flag(class, 1, code);
}

fn generator_helper<R: Read + Seek>(class: u32, name: &str, linker: &mut Linker<R>) -> Result<u32> {
    let method = MethodRef {
        class: GeneratorImpl.name().into(),
        name: name.into(),
        descriptor: VOID.into(),
    };
    Ok(linker.virtual_call(class, &method, false)?.0)
}
