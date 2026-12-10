//! JSON-P generators retain a Java Writer and stream native JSON tokens to it.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{Import, document as doc, json_generator as abi},
        bytecode::{
            concat,
            exceptions::{self, Builtin, PAYLOAD, TAG},
            link::Linker,
            standard, writers,
        },
    },
};

use super::{
    Class::{self, Generator, GeneratorImpl},
    builders::{Input, chars, null_array},
    cast, field, instance,
    json_numbers::{BIG_DECIMAL, BIG_INTEGER},
    nonnull, virtual_call,
};

const WRITER: Builtin = Builtin::Writer(writers::Class::Writer);
const CREATE_WRITER: &str = "(Ljava/io/Writer;)Ljakarta/json/stream/JsonGenerator;";
const CREATE_STREAM: &str = "(Ljava/io/OutputStream;)Ljakarta/json/stream/JsonGenerator;";
const FLUENT: &str = "()Ljakarta/json/stream/JsonGenerator;";
const NAMED: &str = "(Ljava/lang/String;)Ljakarta/json/stream/JsonGenerator;";
const VOID: &str = "()V";
const STATE: u32 = 0;
const SINK: u32 = 1;

#[derive(Clone, Copy)]
pub(super) enum Output {
    Writer,
    Utf8,
    Charset,
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Create(bool),
    Token(i32, bool),
    Value(Input, bool),
    Flush,
    Drain,
    Close(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Json, "createGenerator", CREATE_WRITER) => Self::Create(false),
        (Class::Json, "createGenerator", CREATE_STREAM) => Self::Create(true),
        (Generator | GeneratorImpl, "writeStartObject", FLUENT) => Self::Token(abi::START_OBJECT, false),
        (Generator | GeneratorImpl, "writeStartObject", NAMED) => Self::Token(abi::START_OBJECT, true),
        (Generator | GeneratorImpl, "writeStartArray", FLUENT) => Self::Token(abi::START_ARRAY, false),
        (Generator | GeneratorImpl, "writeStartArray", NAMED) => Self::Token(abi::START_ARRAY, true),
        (Generator | GeneratorImpl, "writeKey", NAMED) => Self::Token(abi::KEY, true),
        (Generator | GeneratorImpl, "writeEnd", FLUENT) => Self::Token(abi::END, false),
        (Generator | GeneratorImpl, "writeNull", FLUENT) => Self::Value(Input::Null, false),
        (Generator | GeneratorImpl, "writeNull", NAMED) => Self::Value(Input::Null, true),
        (Generator | GeneratorImpl, "write", "(Ljakarta/json/JsonValue;)Ljakarta/json/stream/JsonGenerator;") => Self::Value(Input::Json, false),
        (Generator | GeneratorImpl, "write", "(Ljava/lang/String;Ljakarta/json/JsonValue;)Ljakarta/json/stream/JsonGenerator;") => Self::Value(Input::Json, true),
        (Generator | GeneratorImpl, "write", NAMED) => Self::Value(Input::String, false),
        (Generator | GeneratorImpl, "write", "(Ljava/lang/String;Ljava/lang/String;)Ljakarta/json/stream/JsonGenerator;") => Self::Value(Input::String, true),
        (Generator | GeneratorImpl, "write", "(Ljava/math/BigDecimal;)Ljakarta/json/stream/JsonGenerator;") => Self::Value(Input::ArbitraryPrecision(BIG_DECIMAL), false),
        (Generator | GeneratorImpl, "write", "(Ljava/lang/String;Ljava/math/BigDecimal;)Ljakarta/json/stream/JsonGenerator;") => Self::Value(Input::ArbitraryPrecision(BIG_DECIMAL), true),
        (Generator | GeneratorImpl, "write", "(Ljava/math/BigInteger;)Ljakarta/json/stream/JsonGenerator;") => Self::Value(Input::ArbitraryPrecision(BIG_INTEGER), false),
        (Generator | GeneratorImpl, "write", "(Ljava/lang/String;Ljava/math/BigInteger;)Ljakarta/json/stream/JsonGenerator;") => Self::Value(Input::ArbitraryPrecision(BIG_INTEGER), true),
        (Generator | GeneratorImpl, "write", "(I)Ljakarta/json/stream/JsonGenerator;") => Self::Value(Input::Int, false),
        (Generator | GeneratorImpl, "write", "(Ljava/lang/String;I)Ljakarta/json/stream/JsonGenerator;") => Self::Value(Input::Int, true),
        (Generator | GeneratorImpl, "write", "(J)Ljakarta/json/stream/JsonGenerator;") => Self::Value(Input::Long, false),
        (Generator | GeneratorImpl, "write", "(Ljava/lang/String;J)Ljakarta/json/stream/JsonGenerator;") => Self::Value(Input::Long, true),
        (Generator | GeneratorImpl, "write", "(D)Ljakarta/json/stream/JsonGenerator;") => Self::Value(Input::Double, false),
        (Generator | GeneratorImpl, "write", "(Ljava/lang/String;D)Ljakarta/json/stream/JsonGenerator;") => Self::Value(Input::Double, true),
        (Generator | GeneratorImpl, "write", "(Z)Ljakarta/json/stream/JsonGenerator;") => Self::Value(Input::Boolean, false),
        (Generator | GeneratorImpl, "write", "(Ljava/lang/String;Z)Ljakarta/json/stream/JsonGenerator;") => Self::Value(Input::Boolean, true),
        (Generator | GeneratorImpl, "flush", VOID) => Self::Flush,
        (Generator | GeneratorImpl, "close", VOID) => Self::Close(false),
        (GeneratorImpl, "drainBuffer", VOID) => Self::Drain,
        (GeneratorImpl, "closeWriterSink", VOID) => Self::Close(true),
    }

    pub(super) fn is_static(self) -> bool {
        matches!(self, Self::Create(_))
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let parameters = match self {
            Self::Create(stream) => {
                let output = if stream { Output::Utf8 } else { Output::Writer };
                return create(class, output, 0, false, linker, code);
            }
            Self::Value(input, named) => {
                1 + u32::from(named) + u32::from(!matches!(input, Input::Null))
            }
            Self::Token(_, named) => 1 + u32::from(named),
            Self::Flush | Self::Drain | Self::Close(_) => 1,
        };
        let consumes = parameters;
        let current = parameters + 1;
        let cause = parameters + 2;
        match self {
            Self::Token(operation, named) => {
                step(class, operation, named, Input::Null, consumes, linker, code)?;
            }
            Self::Value(input, named) => {
                step(class, abi::VALUE, named, input, consumes, linker, code)?;
            }
            Self::Close(writer) => {
                step(
                    class,
                    if writer {
                        abi::CHECK_WRITER_CLOSE
                    } else {
                        abi::CHECK_CLOSE
                    },
                    false,
                    Input::Null,
                    consumes,
                    linker,
                    code,
                )?;
            }
            _ => {}
        }
        let flush = matches!(self, Self::Flush | Self::Drain | Self::Close(_));
        drain(class, flush, [consumes, current, cause], linker, code)?;
        match self {
            Self::Close(_) => {
                call_sink(class, SinkCall::Close, cause, linker, code)?;
                step(
                    class,
                    abi::DID_CLOSE,
                    false,
                    Input::Null,
                    consumes,
                    linker,
                    code,
                )?;
            }
            Self::Flush => call_sink(class, SinkCall::Flush, cause, linker, code)?,
            Self::Drain => {}
            _ => code.push(W::LocalGet(0)),
        }
        Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
    }
}

pub(super) fn create<R: Read + Seek>(
    class: u32,
    output: Output,
    input: u32,
    factory: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(input, linker, code);
    let writer = if matches!(output, Output::Writer) {
        input
    } else {
        let writer = input
            + if matches!(output, Output::Charset) {
                2
            } else {
                1
            };
        let builtin = Builtin::Writer(writers::Class::OutputStreamWriter);
        let sink = linker.builtin_instance(builtin);
        let method = MethodRef {
            class: builtin.name().into(),
            name: "<init>".into(),
            descriptor: "(Ljava/io/OutputStream;Ljava/nio/charset/Charset;)V".into(),
        };
        let init = linker
            .construct(class, &method, sink, sink)?
            .expect("OutputStreamWriter constructor");
        code.extend([
            W::StructNewDefault(sink),
            W::LocalTee(writer),
            W::LocalGet(input),
        ]);
        if matches!(output, Output::Charset) {
            nonnull(input + 1, linker, code);
            code.push(W::LocalGet(input + 1));
        } else {
            let utf8 = linker.object_constant(Builtin::Document(Class::StandardCharsets), "UTF_8");
            code.extend([
                W::Call(linker.initialize(utf8.owner)),
                W::GlobalGet(utf8.index),
            ]);
        }
        code.push(W::Call(init));
        writer
    };
    if factory {
        field(class, 0, 0, code);
        code.extend([
            W::If(BlockType::Result(super::EXTERN)),
            W::Call(linker.import(Import::JsonGeneratorPretty)),
            W::Else,
            W::Call(linker.import(Import::JsonGeneratorNew)),
            W::End,
        ]);
    } else {
        code.push(W::Call(linker.import(Import::JsonGeneratorNew)));
    }
    code.extend([
        W::LocalGet(writer),
        W::StructNew(instance(GeneratorImpl, linker)),
    ]);
    Ok(if writer == input {
        Vec::new()
    } else {
        vec![PAYLOAD]
    })
}

fn load_state(class: u32, code: &mut Vec<W<'static>>) {
    field(class, STATE, 0, code);
    code.push(W::RefAsNonNull);
}

fn step<R: Read + Seek>(
    class: u32,
    operation: i32,
    named: bool,
    input: Input,
    status: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let value = if named { 2 } else { 1 };
    if named {
        nonnull(1, linker, code);
    }
    input.validate(value, linker, code);
    load_state(class, code);
    code.push(W::I32Const(operation));
    if named {
        chars(1, linker, code)?;
    } else {
        code.push(null_array());
    }
    if matches!(input, Input::Json) {
        let node = linker
            .classes
            .load_builtin(Builtin::Document(Class::JsonNode));
        code.extend([
            W::I32Const(doc::JSON_REFERENCE),
            W::I64Const(0),
            W::LocalGet(value),
        ]);
        linker.type_test(node, code);
        code.push(W::If(BlockType::Result(ValType::Ref(RefType::ARRAYREF))));
        code.extend([
            null_array(),
            W::Else,
            W::LocalGet(value),
            W::Call(linker.object_to_string()?),
        ]);
        // The fallback JsonValue contract exposes its serialized text through toString().
        code.extend(standard::backing(
            linker.runtime_string(),
            linker.classes.load("[C")?,
        ));
        code.push(W::End);
        code.push(W::LocalGet(value));
        linker.type_test(node, code);
        code.push(W::If(BlockType::Result(super::EXTERN)));
        input.reference(value, linker, code)?;
        code.extend([W::Else, W::RefNull(RefType::EXTERNREF.heap_type), W::End]);
    } else {
        input.lower(value, linker, code)?;
        input.reference(value, linker, code)?;
    }
    code.push(W::Call(linker.import(Import::JsonGeneratorStep)));
    if operation == abi::DID_CLOSE {
        code.push(W::Drop);
        return Ok(());
    }
    code.push(W::LocalTee(status));
    if matches!(operation, abi::CHECK_CLOSE | abi::CHECK_WRITER_CLOSE) {
        code.extend([
            W::I32Const(abi::CLOSED),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
        code.push(W::LocalGet(status));
    }
    code.extend([
        W::I32Const(abi::BAD_NUMBER),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NumberFormatException),
        W::Call(concat::word(
            "double value cannot be Infinite or NaN",
            linker,
        )),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(status),
        W::I32Const(abi::OK),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    let message = if operation == abi::CHECK_CLOSE {
        "Generating incomplete JSON"
    } else {
        "Illegal method during JSON generation"
    };
    exceptions::throw_new_with_message(
        linker.exception(Builtin::Document(Class::JsonGenerationError)),
        W::Call(concat::word(message, linker)),
        code,
    );
    code.push(W::End);
    Ok(())
}

enum SinkCall {
    Write(u32, u32),
    Flush,
    Close,
}

fn call_sink<R: Read + Seek>(
    class: u32,
    call: SinkCall,
    cause: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (name, descriptor, message) = match call {
        SinkCall::Write(_, _) => (
            "write",
            "([CII)V",
            "I/O error while writing in JsonGenerator",
        ),
        SinkCall::Flush => ("flush", VOID, "I/O error while flushing generated JSON"),
        SinkCall::Close => ("close", VOID, "I/O error while closing JsonGenerator"),
    };
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    field(class, SINK, 0, code);
    if let SinkCall::Write(array, count) = call {
        code.extend([W::LocalGet(array), W::I32Const(0), W::LocalGet(count)]);
    }
    code.extend([
        W::Call(virtual_call(WRITER, name, descriptor, linker)?),
        W::Br(2),
    ]);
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
    Ok(())
}

fn drain<R: Read + Seek>(
    class: u32,
    flush: bool,
    [consumed, current, cause]: [u32; 3],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[C")?;
    code.extend([
        W::I32Const(0),
        W::LocalSet(consumed),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    load_state(class, code);
    code.extend([
        W::LocalGet(consumed),
        W::I32Const(i32::from(flush)),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 0,
        },
        W::Call(linker.import(Import::JsonGeneratorDrain)),
        W::LocalTee(current),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(current),
        cast(array),
        W::ArrayLen,
        W::LocalSet(consumed),
    ]);
    call_sink(
        class,
        SinkCall::Write(current, consumed),
        cause,
        linker,
        code,
    )?;
    code.extend([W::Br(0), W::End, W::End]);
    Ok(())
}
