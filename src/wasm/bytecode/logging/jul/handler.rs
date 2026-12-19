//! Abstract handlers, filtering and the default console sink.

mod destinations;
mod extended;
pub(super) const FILE_FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    ValType::I64,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
];
pub(super) const SOCKET_FIELDS: &[ValType] = &[PAYLOAD];
use super::*;
use super::{
    error_manager::{ERROR, OWNER as ERROR_MANAGER},
    formatter::{GET_FORMATTER, SET_FORMATTER},
    record::{RECORD, static_call},
};
use crate::java::classfile::{PROTECTED, SYNCHRONIZED};
use crate::wasm::bytecode::{
    concat,
    documents::{nonnull, virtual_call},
    exceptions::{self, PAYLOAD, TAG},
};
use wasm_encoder::BlockType;

const HANDLER: Builtin = Builtin::Logging(Class::Handler);
const CONSOLE: Builtin = Builtin::Logging(Class::ConsoleHandler);
const FILTER_TYPE: Builtin = Builtin::Logging(Class::Filter);
const LEVEL_FIELD: u32 = 0;
const FILTER_FIELD: u32 = 1;
const FORMATTER_FIELD: u32 = 2;
const ERROR_FIELD: u32 = 3;
const ENCODING_FIELD: u32 = 4;
const OUTPUT: u32 = 5;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD; 5];
pub(super) const STREAM_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, ValType::I32];
pub(super) const MEMORY_FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Extra(extended::Method),
    Destination(destinations::Method),
    Abstract,
    Init,
    ConsoleInit,
    Get(u32),
    Set(u32),
    Report,
    Encoding,
    Loggable,
    Publish,
    Flush,
}

use Class::*;

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Handler, "<init>", "()V") => Self::Init,
        (Handler, "getLevel", LEVEL) => Self::Get(LEVEL_FIELD),
        (Handler, "setLevel", PUT_LEVEL) => Self::Set(LEVEL_FIELD),
        (Handler, "getFilter", FILTER) => Self::Get(FILTER_FIELD),
        (Handler, "setFilter", PUT_FILTER) => Self::Set(FILTER_FIELD),
        (Handler, "getFormatter", GET_FORMATTER) => Self::Get(FORMATTER_FIELD),
        (Handler, "setFormatter", SET_FORMATTER) => Self::Set(FORMATTER_FIELD),
        (Handler, "getErrorManager", "()Ljava/util/logging/ErrorManager;") => Self::Get(ERROR_FIELD),
        (Handler, "setErrorManager", "(Ljava/util/logging/ErrorManager;)V") => Self::Set(ERROR_FIELD),
        (Handler, "reportError", ERROR) => Self::Report,
        (Handler, "getEncoding", STRING) => Self::Get(ENCODING_FIELD),
        (Handler, "setEncoding", "(Ljava/lang/String;)V") => Self::Encoding,
        (Handler, "isLoggable", GET_RECORD) => Self::Loggable,
        (Handler, "publish", PUT_RECORD) => Self::Abstract,
        (Handler, "flush", "()V") => Self::Abstract,
        (Handler, "close", "()V") => Self::Abstract,
        (Filter, "isLoggable", GET_RECORD) => Self::Abstract,
        (StreamHandler, "flush", "()V") => Self::Flush,
        (ConsoleHandler, "<init>", "()V") => Self::ConsoleInit,
        (ConsoleHandler, "publish", PUT_RECORD) => Self::Publish,
        (ConsoleHandler, "close", "()V") => Self::Flush,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| {
                destinations::Method::operation(class, name, descriptor).map(Self::Destination)
            })
            .or_else(|| extended::Method::operation(class, name, descriptor).map(Self::Extra))
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(destinations::Method::operation_signatures(class))
            .chain(extended::Method::operation_signatures(class))
    }

    pub(super) fn since(self) -> u16 {
        if matches!(
            self,
            Self::Destination(destinations::Method::File(destinations::LONG_LIMIT))
        ) {
            9
        } else {
            8
        }
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Extra(method) => method.flags(),
            Self::Destination(method) => method.flags(),
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Init | Self::Report => PROTECTED,
            Self::Set(_) | Self::Flush | Self::Encoding => PUBLIC | SYNCHRONIZED,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Extra(method) => return method.emit(class, linker, code),
            Self::Destination(method) => return method.emit(class, linker, code),
            Self::Abstract => code.push(W::Unreachable),
            Self::Init => {
                let slot = linker.object_constant(Builtin::LoggingLevel, "ALL");
                put(
                    class,
                    0,
                    LEVEL_FIELD,
                    [
                        W::Call(linker.initialize(slot.owner)),
                        W::GlobalGet(slot.index),
                    ],
                    code,
                );
                put(
                    class,
                    0,
                    ERROR_FIELD,
                    [W::StructNewDefault(linker.builtin_instance(ERROR_MANAGER))],
                    code,
                );
            }
            Self::ConsoleInit => {
                let mut values = Vec::new();
                level_constant("INFO", linker, &mut values);
                put(class, 0, LEVEL_FIELD, values, code);
                put(
                    class,
                    0,
                    ERROR_FIELD,
                    [W::StructNewDefault(linker.builtin_instance(ERROR_MANAGER))],
                    code,
                );
                let (initialize, stream) = linker.standard_error();
                put(
                    class,
                    0,
                    OUTPUT,
                    [W::Call(initialize), W::GlobalGet(stream)],
                    code,
                );
            }
            Self::Get(index) => field(class, index, 0, code),
            Self::Set(index) => {
                if matches!(index, LEVEL_FIELD | FORMATTER_FIELD | ERROR_FIELD) {
                    nonnull(1, linker, code);
                }
                put(class, 0, index, [W::LocalGet(1)], code);
            }
            Self::Loggable => return loggable(class, linker, code),
            Self::Report => return report_error(class, linker, code),
            Self::Encoding => return encoding(class, linker, code),
            Self::Publish => return publish(class, false, linker, code),
            Self::Flush => return extended::flush(class, linker, code),
        }
        Ok(vec![])
    }
}

pub(super) fn default_console<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let class = linker.builtin_instance(CONSOLE);
    let (initialize, stream) = linker.standard_error();
    stream_handler(
        class,
        "INFO",
        [W::Call(initialize), W::GlobalGet(stream)],
        linker,
        code,
    );
}

pub(in crate::wasm::bytecode) fn stream_handler<R: Read + Seek>(
    class: u32,
    level: &str,
    output: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    level_constant(level, linker, code);
    code.extend([
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::StructNewDefault(linker.builtin_instance(ERROR_MANAGER)),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
    ]);
    code.extend(output);
    code.extend([
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::I32Const(0),
        W::StructNew(class),
    ]);
}

fn encoding<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let charset = Builtin::Document(crate::wasm::bytecode::documents::Class::Charset);
    let unsupported =
        Builtin::Document(crate::wasm::bytecode::documents::Class::UnsupportedEncoding);
    let supported = static_call(
        class,
        charset,
        "isSupported",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(1),
        W::Call(supported),
        W::If(BlockType::Empty),
        W::Br(3),
        W::End,
    ]);
    exceptions::throw_new_with_message(linker.exception(unsupported), W::LocalGet(1), code);
    exceptions::close_catch(code);
    let invalid = linker
        .classes
        .load_builtin(Builtin::IllegalCharsetNameException);
    code.extend([
        W::LocalTee(2),
        W::RefTestNonNull(HeapType::Concrete(invalid)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Throw(TAG),
        W::End,
    ]);
    exceptions::throw_new_with_message(linker.exception(unsupported), W::LocalGet(1), code);
    code.extend([W::End, W::End]);
    put(class, 0, ENCODING_FIELD, [W::LocalGet(1)], code);
    Ok(vec![PAYLOAD])
}

fn report_error<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let report = virtual_call(ERROR_MANAGER, "error", ERROR, linker)?;
    exceptions::open_catch(code);
    field(class, ERROR_FIELD, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(report),
        W::Return,
    ]);
    exceptions::close_catch(code);
    let exception = linker.classes.load_builtin(Builtin::Exception);
    code.extend([
        W::LocalTee(4),
        W::RefTestNonNull(HeapType::Concrete(exception)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::Throw(TAG),
        W::End,
    ]);
    let (initialize, output) = linker.standard_error();
    let print = virtual_call(
        Builtin::PrintStream,
        "println",
        "(Ljava/lang/String;)V",
        linker,
    )?;
    let trace = virtual_call(Builtin::Throwable, "printStackTrace", "()V", linker)?;
    code.extend([
        W::Call(initialize),
        W::GlobalGet(output),
        W::Call(concat::word("Handler.reportError caught:", linker)),
        W::Call(print),
        W::LocalGet(4),
        W::Call(trace),
    ]);
    Ok(vec![PAYLOAD])
}

fn loggable<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    field(class, LEVEL_FIELD, 0, code);
    code.push(W::LocalSet(2));
    level_number(2, linker, code);
    code.extend([
        W::LocalTee(3),
        W::I32Const(i32::MAX),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(RECORD, "getLevel", LEVEL, linker)?),
        W::LocalSet(2),
    ]);
    level_number(2, linker, code);
    code.extend([
        W::LocalGet(3),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    field(class, FILTER_FIELD, 0, code);
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(virtual_call(FILTER_TYPE, "isLoggable", GET_RECORD, linker)?),
        W::End,
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

pub(in crate::wasm::bytecode) fn publish<R: Read + Seek>(
    class: u32,
    include_source: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(HANDLER, "isLoggable", GET_RECORD, linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    if include_source {
        let (date, init) = collections::constructor(class, Builtin::Date, "(J)V", linker)?;
        field(class, OUTPUT, 0, code);
        code.extend([
            W::StructNewDefault(date),
            W::LocalTee(2),
            W::LocalGet(1),
            W::Call(virtual_call(RECORD, "getMillis", "()J", linker)?),
            W::Call(init),
            W::LocalGet(2),
            W::Call(virtual_call(Builtin::Date, "toString", STRING, linker)?),
        ]);
        for getter in ["getSourceClassName", "getSourceMethodName"] {
            code.extend([
                W::Call(concat::word(" ", linker)),
                W::LocalGet(1),
                W::Call(virtual_call(RECORD, getter, STRING, linker)?),
                W::Call(static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(Ljava/lang/Object;)Ljava/lang/String;",
                    linker,
                )?),
            ]);
        }
        code.extend([
            W::Call(linker.concatenate_strings(5)),
            W::Call(virtual_call(
                Builtin::PrintStream,
                "println",
                "(Ljava/lang/String;)V",
                linker,
            )?),
        ]);
    }
    field(class, OUTPUT, 0, code);
    code.extend([
        W::LocalTee(2),
        W::LocalGet(1),
        W::Call(virtual_call(RECORD, "getLevel", LEVEL, linker)?),
        W::Call(virtual_call(
            Builtin::LoggingLevel,
            "getLocalizedName",
            STRING,
            linker,
        )?),
        W::Call(concat::word(": ", linker)),
        W::LocalGet(1),
        W::Call(virtual_call(RECORD, "getMessage", STRING, linker)?),
        W::Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            linker,
        )?),
        W::Call(linker.concatenate_strings(3)),
        W::Call(virtual_call(
            Builtin::PrintStream,
            "println",
            "(Ljava/lang/String;)V",
            linker,
        )?),
        W::LocalGet(1),
        W::Call(virtual_call(
            RECORD,
            "getThrown",
            "()Ljava/lang/Throwable;",
            linker,
        )?),
        W::LocalTee(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Throwable,
            "printStackTrace",
            "(Ljava/io/PrintStream;)V",
            linker,
        )?),
        W::End,
        W::LocalGet(2),
        W::Call(virtual_call(Builtin::PrintStream, "flush", "()V", linker)?),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}
