//! Caller-owned Java input and event access for incremental JSON-P parsers.

mod model;
pub(super) mod stream;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{Import, json_parser as abi},
        bytecode::{
            concat, enums,
            exceptions::{self, Builtin, PAYLOAD, TAG},
            link::{Linker, NULL_REF},
        },
    },
};

use super::{
    Class::{
        self, Json, JsonLocation, JsonLocationImpl, JsonModelParser, JsonParser, JsonParserEvent,
        JsonParserImpl, JsonParsingError,
    },
    cast, field, instance,
    json_numbers::BIG_DECIMAL,
    nonnull, throw, virtual_call,
};

const READ_CHARS: &str = "([CII)I";
const READ_BYTES: &str = "([BII)I";
const CHAR_PARSER: &str = "(Ljava/io/Reader;)Ljakarta/json/stream/JsonParser;";
const BYTE_PARSER: &str = "(Ljava/io/InputStream;)Ljakarta/json/stream/JsonParser;";
const EVENT: &str = "()Ljakarta/json/stream/JsonParser$Event;";
const LOCATION: &str = "()Ljakarta/json/stream/JsonLocation;";
const STRING: &str = "()Ljava/lang/String;";
const BOOLEAN: &str = "()Z";
const VOID: &str = "()V";
const DECIMAL: &str = "()Ljava/math/BigDecimal;";
const PARSING_LOCATION: u32 = exceptions::THROWABLE_FIELDS.len() as u32;

const STATE: u32 = 0;
const INPUT: u32 = 1;
const BUFFER: u32 = 2;
const CHARACTERS: u32 = 3;
const CLOSED: u32 = 4;
const CHUNK: i32 = 4096;

const EVENTS: &str = "()[Ljakarta/json/stream/JsonParser$Event;";
const EVENT_NAME: &str = "(Ljava/lang/String;)Ljakarta/json/stream/JsonParser$Event;";
pub(in crate::wasm::bytecode) const EVENT_NAMES: &[&str] = &[
    "START_ARRAY",
    "START_OBJECT",
    "KEY_NAME",
    "VALUE_STRING",
    "VALUE_NUMBER",
    "VALUE_TRUE",
    "VALUE_FALSE",
    "VALUE_NULL",
    "END_OBJECT",
    "END_ARRAY",
];

#[derive(Clone, Copy)]
pub(super) enum Method {
    Open(bool),
    Advance(i32),
    Current,
    Unsupported,
    Stream(stream::Method),
    Text(bool),
    Number(bool, bool),
    Value(i32),
    Location,
    Close,
    ModelNext,
    ModelGetter(model::Getter),
    ModelClose,
    EventValues,
    EventValueOf,
    Coordinate(u32),
    FormatLocation,
    ErrorInit(bool),
    ErrorLocation,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Json, "createParser", CHAR_PARSER) => Self::Open(true),
        (Json, "createParser", BYTE_PARSER) => Self::Open(false),
        (JsonParser | JsonParserImpl | JsonModelParser, "hasNext", BOOLEAN) => Self::Advance(abi::HAS_NEXT),
        (JsonParser | JsonParserImpl, "next", EVENT) => Self::Advance(abi::NEXT),
        (JsonModelParser, "next", EVENT) => Self::ModelNext,
        (JsonParserImpl, "currentEvent", EVENT) => Self::Current,
        (JsonParserImpl | JsonModelParser, "skipArray" | "skipObject", VOID) =>
            Self::Advance(if name == "skipArray" { abi::SKIP_ARRAY } else { abi::SKIP_OBJECT }),
        (JsonParser | JsonParserImpl, "getString", STRING) => Self::Text(false),
        (JsonParser | JsonParserImpl, "getBigDecimal", DECIMAL) => Self::Text(true),
        (JsonParser | JsonParserImpl, "isIntegralNumber", BOOLEAN) => Self::Number(true, true),
        (JsonParser | JsonParserImpl, "getInt", "()I") => Self::Number(false, true),
        (JsonParser | JsonParserImpl, "getLong", "()J") => Self::Number(false, false),
        (JsonModelParser, "getString", STRING) => Self::ModelGetter(model::Getter::String),
        (JsonModelParser, "getBigDecimal", DECIMAL) => Self::ModelGetter(model::Getter::Decimal),
        (JsonModelParser, "isIntegralNumber", BOOLEAN) => Self::ModelGetter(model::Getter::Integral),
        (JsonModelParser, "getInt", "()I") => Self::ModelGetter(model::Getter::Int),
        (JsonModelParser, "getLong", "()J") => Self::ModelGetter(model::Getter::Long),
        (JsonParser | JsonParserImpl | JsonModelParser, "getLocation", LOCATION) => Self::Location,
        (JsonParser | JsonParserImpl, "close", VOID) => Self::Close,
        (JsonModelParser, "close", VOID) => Self::ModelClose,
        (JsonParser, "currentEvent", EVENT) => Self::Unsupported,
        (JsonParser, "skipArray" | "skipObject", VOID) => Self::Unsupported,
        (JsonParser, "getArray", "()Ljakarta/json/JsonArray;") => Self::Unsupported,
        (JsonParser, "getObject", "()Ljakarta/json/JsonObject;") => Self::Unsupported,
        (JsonParser, "getValue", "()Ljakarta/json/JsonValue;") => Self::Unsupported,
        (JsonParserImpl, "getArray", "()Ljakarta/json/JsonArray;") => Self::Value(abi::START_ARRAY),
        (JsonParserImpl, "getObject", "()Ljakarta/json/JsonObject;") => Self::Value(abi::START_OBJECT),
        (JsonParserImpl, "getValue", "()Ljakarta/json/JsonValue;") => Self::Value(abi::ANY_VALUE),
        (JsonParser, "getArrayStream" | "getObjectStream" | "getValueStream", "()Ljava/util/stream/Stream;") => Self::Unsupported,
        (JsonParserEvent, "values", EVENTS) => Self::EventValues,
        (JsonParserEvent, "valueOf", EVENT_NAME) => Self::EventValueOf,
        (JsonLocation | JsonLocationImpl, "getLineNumber", "()J") => Self::Coordinate(0),
        (JsonLocation | JsonLocationImpl, "getColumnNumber", "()J") => Self::Coordinate(1),
        (JsonLocation | JsonLocationImpl, "getStreamOffset", "()J") => Self::Coordinate(2),
        (JsonLocationImpl, "toString", STRING) => Self::FormatLocation,
        (JsonParsingError, "getLocation", LOCATION) => Self::ErrorLocation,
        (JsonParsingError, "<init>", "(Ljava/lang/String;Ljakarta/json/stream/JsonLocation;)V") => Self::ErrorInit(false),
        (JsonParsingError, "<init>", "(Ljava/lang/String;Ljava/lang/Throwable;Ljakarta/json/stream/JsonLocation;)V") => Self::ErrorInit(true),
    }

    pub(super) fn is_static(self) -> bool {
        matches!(self, Self::Open(_) | Self::EventValues | Self::EventValueOf)
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| stream::Method::operation(class, name, descriptor).map(Self::Stream))
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class).chain(stream::Method::operation_signatures(class))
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
            Self::Open(characters) => open(characters, 0, linker, code)?,
            Self::Advance(operation) => return advance(class, operation, linker, code),
            Self::Value(requested) => return pull(class, requested, linker, code),
            Self::Current => {
                state(class, code);
                code.extend([
                    W::I32Const(abi::CURRENT),
                    W::Call(linker.import(Import::JsonParserStep)),
                    W::LocalSet(1),
                ]);
                event(1, linker, code);
                return Ok(vec![ValType::I32]);
            }
            Self::Unsupported => throw(Builtin::UnsupportedOperationException, linker, code),
            Self::Stream(method) => return method.emit(class, linker, code),
            Self::Text(decimal) => return text(class, decimal, linker, code),
            Self::Number(integral, narrow) => {
                return Ok(numeric(class, integral, narrow, linker, code));
            }
            Self::ModelNext => return model::next(class, linker, code),
            Self::ModelGetter(getter) => return getter.emit(class, linker, code),
            Self::Location => location(class, false, linker, code),
            Self::ModelClose => {}
            Self::Close => {
                field(class, CLOSED, 0, code);
                code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                let mut close = Vec::new();
                field(class, INPUT, 0, &mut close);
                close.push(W::Call(virtual_call(
                    Builtin::Closeable,
                    "close",
                    VOID,
                    linker,
                )?));
                catch_io(
                    close,
                    1,
                    "I/O error while closing JSON parser",
                    linker,
                    code,
                );
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: CLOSED,
                    },
                ]);
                state(class, code);
                code.extend([
                    W::I32Const(abi::CLOSE),
                    W::Call(linker.import(Import::JsonParserStep)),
                    W::Drop,
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::EventValues => enums::values(Builtin::Document(JsonParserEvent), linker, code)?,
            Self::EventValueOf => enums::value_of(Builtin::Document(JsonParserEvent), linker, code),
            Self::Coordinate(index) => field(class, index, 0, code),
            Self::FormatLocation => {
                let long = MethodRef {
                    class: "java/lang/String".into(),
                    name: "valueOf".into(),
                    descriptor: "(J)Ljava/lang/String;".into(),
                };
                let stringify = linker.call(class, &long, false)?;
                for (index, label) in ["(line no=", ", column no=", ", offset="]
                    .into_iter()
                    .enumerate()
                {
                    code.push(W::Call(concat::word(label, linker)));
                    field(class, index as u32, 0, code);
                    code.push(W::Call(stringify));
                }
                code.extend([
                    W::Call(concat::word(")", linker)),
                    W::Call(linker.concatenate_strings(7)),
                ]);
            }
            Self::ErrorLocation => field(class, PARSING_LOCATION, 0, code),
            Self::ErrorInit(cause) => {
                let parent = Builtin::Document(Class::JsonError);
                let target = linker.classes.load_builtin(parent);
                let method = MethodRef {
                    class: parent.name().into(),
                    name: "<init>".into(),
                    descriptor: if cause {
                        "(Ljava/lang/String;Ljava/lang/Throwable;)V"
                    } else {
                        "(Ljava/lang/String;)V"
                    }
                    .into(),
                };
                let ctor = linker
                    .construct(class, &method, target, class)?
                    .expect("JsonException constructor");
                code.extend((0..=1 + u32::from(cause)).map(W::LocalGet));
                code.extend([
                    W::Call(ctor),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(2 + u32::from(cause)),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: PARSING_LOCATION,
                    },
                ]);
            }
        }
        Ok(Vec::new())
    }
}

pub(super) fn open<R: Read + Seek>(
    characters: bool,
    source: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(source, linker, code);
    code.extend([
        W::I32Const(i32::from(characters)),
        W::Call(linker.import(Import::JsonParserOpen)),
        W::LocalGet(source),
        W::I32Const(CHUNK),
        W::ArrayNewDefault(linker.classes.load(if characters { "[C" } else { "[B" })?),
        W::I32Const(i32::from(characters)),
        W::I32Const(0),
        W::StructNew(instance(JsonParserImpl, linker)),
    ]);
    Ok(())
}

pub(super) fn open_charset<R: Read + Seek>(
    class: u32,
    source: u32,
    charset: u32,
    temporary: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(source, linker, code);
    nonnull(charset, linker, code);
    let reader = Builtin::Document(Class::InputStreamReader);
    let implementation = linker.builtin_instance(reader);
    let ctor = MethodRef {
        class: reader.name().into(),
        name: "<init>".into(),
        descriptor: "(Ljava/io/InputStream;Ljava/nio/charset/Charset;)V".into(),
    };
    let ctor = linker
        .construct(class, &ctor, implementation, implementation)?
        .expect("InputStreamReader constructor");
    code.extend([
        W::StructNewDefault(implementation),
        W::LocalTee(temporary),
        W::LocalGet(source),
        W::LocalGet(charset),
        W::Call(ctor),
    ]);
    open(true, temporary, linker, code)
}

fn state(class: u32, code: &mut Vec<W<'static>>) {
    state_at(class, 0, code);
}

fn state_at(class: u32, receiver: u32, code: &mut Vec<W<'static>>) {
    field(class, STATE, receiver, code);
    code.push(W::RefAsNonNull);
}

fn location<R: Read + Seek>(
    class: u32,
    failure: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    location_at(class, 0, i32::from(failure), linker, code);
}

fn location_at<R: Read + Seek>(
    class: u32,
    receiver: u32,
    selector: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    state_at(class, receiver, code);
    code.extend([
        W::I32Const(selector),
        W::Call(linker.import(Import::JsonParserLocation)),
        W::StructNew(instance(JsonLocationImpl, linker)),
    ]);
}

fn event<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let builtin = Builtin::Document(JsonParserEvent);
    let owner = linker.classes.load_builtin(builtin);
    code.push(W::Call(linker.initialize(owner)));
    for (index, name) in EVENT_NAMES.iter().enumerate() {
        let value = linker.object_constant(builtin, name);
        code.extend([
            W::LocalGet(local),
            W::I32Const(index as i32 + 1),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::GlobalGet(value.index),
            W::Return,
            W::End,
        ]);
    }
    code.push(W::RefNull(NULL_REF));
}

fn advance<R: Read + Seek>(
    class: u32,
    operation: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let step = [
        W::I32Const(operation),
        W::Call(linker.import(Import::JsonParserStep)),
    ];
    drive(class, [0, STATUS, 2, 3], step, linker, code)?;
    if operation == abi::NEXT {
        code.extend([W::LocalGet(STATUS), W::I32Eqz, W::If(BlockType::Empty)]);
        throw(Builtin::NoSuchElementException, linker, code);
        code.push(W::End);
        event(STATUS, linker, code);
    } else if operation == abi::HAS_NEXT {
        code.extend([W::LocalGet(STATUS), W::I32Const(abi::READY), W::I32Eq]);
    }
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD])
}

fn pull<R: Read + Seek>(
    class: u32,
    requested: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const KIND: u32 = 4;
    const HANDLE: u32 = 5;
    let step = [
        W::I32Const(requested),
        W::Call(linker.import(Import::JsonParserValue)),
        W::LocalSet(HANDLE),
        W::LocalSet(KIND),
    ];
    drive(class, [0, STATUS, 2, 3], step, linker, code)?;
    code.extend([
        W::LocalGet(STATUS),
        W::I32Const(abi::BAD_NUMBER),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::NumberFormatException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(STATUS),
        W::I32Const(abi::READY),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalStateException, linker, code);
    code.push(W::End);
    super::wrap(KIND, HANDLE, linker, code);
    Ok(vec![
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        super::EXTERN,
    ])
}

const STATUS: u32 = 1;

fn drive<R: Read + Seek>(
    class: u32,
    [receiver, status, count, cause]: [u32; 4],
    step: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let reader = virtual_call(
        Builtin::Document(Class::CharacterReader),
        "read",
        READ_CHARS,
        linker,
    )?;
    let stream = virtual_call(Builtin::InputStream, "read", READ_BYTES, linker)?;
    field(class, CLOSED, receiver, code);
    code.push(W::If(BlockType::Empty));
    throw(Builtin::IllegalStateException, linker, code);
    code.extend([
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    state_at(class, receiver, code);
    code.extend(step);
    code.extend([
        W::LocalTee(status),
        W::I32Const(abi::NEED_INPUT),
        W::I32Ne,
        W::BrIf(1),
    ]);

    let mut read = Vec::new();
    field(class, CHARACTERS, receiver, &mut read);
    read.push(W::If(BlockType::Result(ValType::I32)));
    read_stream(class, receiver, reader, &mut read);
    read.push(W::Else);
    read_stream(class, receiver, stream, &mut read);
    read.extend([W::End, W::LocalSet(count)]);
    catch_io(read, cause, "I/O error while reading JSON", linker, code);
    state_at(class, receiver, code);
    field(class, BUFFER, receiver, code);
    code.extend([
        W::RefCastNonNull(super::super::arrays::ARRAY_HEAP),
        W::LocalGet(count),
        W::Call(linker.import(Import::JsonParserFeed)),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(status),
        W::I32Const(abi::BAD_JSON),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    let chars = linker.classes.load("[C")?;
    state_at(class, receiver, code);
    code.extend([
        W::I32Const(abi::ERROR_TEXT),
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::Call(linker.import(Import::JsonParserText)),
        W::LocalTee(cause),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(concat::word("Invalid JSON token", linker)),
        W::LocalSet(cause),
    ]);
    parsing_error(
        class,
        receiver,
        1,
        [W::RefNull(NULL_REF)],
        cause,
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(cause),
        cast(chars),
        W::StructNew(linker.runtime_string()),
        W::LocalSet(cause),
    ]);
    let duplicate = exceptions::new_throwable(
        linker.exception(Builtin::IllegalStateException),
        W::RefNull(NULL_REF),
        W::LocalGet(cause),
        true,
    );
    parsing_error(class, receiver, 1, duplicate, cause, linker, code);
    code.push(W::End);
    Ok(())
}

pub(super) fn parsing_error<R: Read + Seek>(
    class: u32,
    receiver: u32,
    selector: i32,
    cause: impl IntoIterator<Item = W<'static>>,
    detail: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let error = linker.exception(Builtin::Document(JsonParsingError));
    let parts = exceptions::new_throwable(error, W::RefNull(NULL_REF), W::LocalGet(detail), true);
    code.extend(cause);
    code.extend(parts.into_iter().take(PARSING_LOCATION as usize).skip(1));
    location_at(class, receiver, selector, linker, code);
    code.extend([W::StructNew(error), W::Throw(TAG)]);
}

fn read_stream(class: u32, receiver: u32, method: u32, code: &mut Vec<W<'static>>) {
    field(class, INPUT, receiver, code);
    field(class, BUFFER, receiver, code);
    code.extend([W::I32Const(0), W::I32Const(CHUNK), W::Call(method)]);
}

fn catch_io<R: Read + Seek>(
    body: Vec<W<'static>>,
    cause: u32,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend(body);
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.push(W::LocalTee(cause));
    let io = linker.classes.load_builtin(Builtin::IOException);
    linker.type_test(io, code);
    code.push(W::If(BlockType::Empty));
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::Document(Class::JsonError)),
        W::LocalGet(cause),
        W::Call(concat::word(message, linker)),
        true,
    ));
    code.extend([
        W::Throw(TAG),
        W::End,
        W::LocalGet(cause),
        W::Throw(TAG),
        W::End,
    ]);
}

fn numeric<R: Read + Seek>(
    class: u32,
    integral: bool,
    narrow: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    state(class, code);
    code.extend([
        W::I32Const(i32::from(integral)),
        W::Call(linker.import(Import::JsonParserNumber)),
        W::LocalSet(1),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalStateException, linker, code);
    code.extend([W::End, W::LocalGet(1)]);
    if narrow {
        code.push(W::I32WrapI64);
    }
    vec![ValType::I64]
}

fn text<R: Read + Seek>(
    class: u32,
    decimal: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    state(class, code);
    code.extend([
        W::I32Const(i32::from(decimal)),
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::Call(linker.import(Import::JsonParserText)),
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalStateException, linker, code);
    code.push(W::End);
    if decimal {
        let decimal = linker.builtin_instance(BIG_DECIMAL);
        let constructor = MethodRef {
            class: BIG_DECIMAL.name().into(),
            name: "<init>".into(),
            descriptor: "([C)V".into(),
        };
        let constructor = linker
            .construct(class, &constructor, decimal, decimal)?
            .expect("BigDecimal(char[]) constructor");
        code.extend([
            W::StructNewDefault(decimal),
            W::LocalTee(2),
            W::LocalGet(1),
            W::Call(constructor),
            W::LocalGet(2),
        ]);
        Ok(vec![PAYLOAD; 2])
    } else {
        code.extend([
            W::LocalGet(1),
            cast(chars),
            W::StructNew(linker.runtime_string()),
        ]);
        Ok(vec![PAYLOAD])
    }
}
