//! Java output stream methods used by Servlet responses and application wrappers.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::archive_runtime::{self as abi, Import},
};

use super::{Class, asynchronous, emit};
use crate::wasm::bytecode::{
    Body,
    arrays::ARRAY_HEAP,
    boxing::Primitive,
    concat::{self, Argument},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::Linker,
    nio, writers,
};

const BYTE: &str = "(I)V";
const ARRAY: &str = "([B)V";
const RANGE: &str = "([BII)V";
const LISTENER: &str = "(Ljakarta/servlet/WriteListener;)V";
const BYTE_BUFFER: &str = "(Ljava/nio/ByteBuffer;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Noop,
    NullFactory,
    NullWrite(bool),
    NullClose,
    Ready,
    Listener,
    Array,
    Range,
    Byte,
    Bytes,
    Buffer(bool),
    Flush(bool),
    Print(Option<Argument>, bool),
}

use Class::{Output, OutputImpl, WriteListener};

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Output, "<init>", "()V") => Self::Noop,
        (Output | OutputImpl, "isReady", "()Z") => if class == Output { Self::Abstract } else { Self::Ready },
        (Output | OutputImpl, "setWriteListener", LISTENER) => if class == Output { Self::Abstract } else { Self::Listener },
        (WriteListener, "onWritePossible", "()V") => Self::Abstract,
        (WriteListener, "onError", "(Ljava/lang/Throwable;)V") => Self::Abstract,
        (OutputImpl, "write", BYTE) => Self::Byte,
        (OutputImpl, "write", RANGE) => Self::Bytes,
        (Output | OutputImpl, "write", BYTE_BUFFER) => Self::Buffer(class == OutputImpl),
        (OutputImpl, "flush" | "close", "()V") => Self::Flush(name == "close"),
        (Output, "println", "()V") => Self::Print(None, true),
        (Output, "print" | "println", "(Ljava/lang/String;)V") => Self::Print(Some(Argument::String), name == "println"),
        (Output, "print" | "println", "(C)V" | "(Z)V" | "(I)V" | "(J)V" | "(F)V" | "(D)V") =>
            Self::Print(Some(Argument::Primitive(Primitive::of(descriptor.as_bytes()[1]).unwrap())), name == "println"),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub fn standard(owner: Builtin, name: &str, descriptor: &str) -> Option<Self> {
        if owner == Builtin::NullOutputStream {
            return Some(match (name, descriptor) {
                ("write", BYTE | RANGE) => Self::NullWrite(descriptor == RANGE),
                ("close", "()V") => Self::NullClose,
                _ => return None,
            });
        }
        Some(match (name, descriptor) {
            ("nullOutputStream", "()Ljava/io/OutputStream;") => Self::NullFactory,
            ("write", BYTE) => Self::Abstract,
            ("write", ARRAY) => Self::Array,
            ("write", RANGE) => Self::Range,
            ("flush" | "close", "()V") => Self::Noop,
            _ => return None,
        })
    }

    pub fn standard_signatures(
        owner: Builtin,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        [
            ("nullOutputStream", "()Ljava/io/OutputStream;"),
            ("write", BYTE),
            ("write", ARRAY),
            ("write", RANGE),
            ("flush", "()V"),
            ("close", "()V"),
        ]
        .into_iter()
        .filter(move |&(name, descriptor)| Self::standard(owner, name, descriptor).is_some())
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::Noop => {}
            Self::NullFactory => {
                let sink = linker.builtin_instance(Builtin::NullOutputStream);
                code.push(W::StructNewDefault(sink));
            }
            Self::NullWrite(range) => {
                // Validate before checking the closed flag, including empty writes.
                if range {
                    let array = linker.classes.load("[B")?;
                    let check = static_call(
                        class,
                        Builtin::Objects,
                        "checkFromIndexSize",
                        "(III)I",
                        linker,
                    )?;
                    code.extend([W::LocalGet(2), W::LocalGet(3)]);
                    standard_array_length(array, linker, &mut code);
                    code.extend([W::Call(check), W::Drop]);
                }
                code.extend(emit::get(class, 0, 0));
                code.push(W::If(BlockType::Empty));
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IOException),
                    W::Call(concat::word("Stream closed", linker)),
                    &mut code,
                );
                code.push(W::End);
            }
            Self::NullClose => {
                code.extend([
                    W::LocalGet(0),
                    emit::cast(class),
                    W::I32Const(1),
                    emit::set(class, 0),
                ]);
            }
            Self::Ready => {
                code.extend(asynchronous::request_state(
                    class,
                    0,
                    abi::ASYNC_WRITE_READY,
                    linker,
                ));
                code.push(W::I32WrapI64);
            }
            Self::Listener => {
                asynchronous::stream_listener(class, abi::ASYNC_WRITE_LISTENER, linker, &mut code);
            }
            Self::Array => {
                let array = linker.classes.load("[B")?;
                code.extend([W::LocalGet(0), W::LocalGet(1), W::I32Const(0)]);
                standard_array_length(array, linker, &mut code);
                code.push(W::Call(call("write", RANGE, linker)?));
            }
            Self::Range | Self::Bytes => {
                let array = linker.classes.load("[B")?;
                array_length(array, linker, &mut code);
                check_range(linker, &mut code);
                locals.push(ValType::I32);
                if matches!(self, Self::Bytes) {
                    code.extend(emit::get(class, 0, 0));
                    code.extend([
                        W::LocalGet(1),
                        emit::cast(array),
                        W::LocalGet(2),
                        W::LocalGet(3),
                    ]);
                    host_write(4, linker, &mut code);
                } else {
                    let write = call("write", BYTE, linker)?;
                    code.extend([
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::I32Add,
                        W::LocalSet(4),
                        W::Block(BlockType::Empty),
                        W::Loop(BlockType::Empty),
                        W::LocalGet(2),
                        W::LocalGet(4),
                        W::I32GeU,
                        W::BrIf(1),
                        W::LocalGet(0),
                        W::LocalGet(1),
                        emit::cast(array),
                        W::LocalGet(2),
                        W::ArrayGetS(array),
                        W::Call(write),
                        W::LocalGet(2),
                        W::I32Const(1),
                        W::I32Add,
                        W::LocalSet(2),
                        W::Br(0),
                        W::End,
                        W::End,
                    ]);
                }
            }
            Self::Byte => {
                code.extend(emit::get(class, 0, 0));
                code.extend([W::RefNull(ARRAY_HEAP), W::LocalGet(1), W::I32Const(0)]);
                host_write(2, linker, &mut code);
                locals.push(ValType::I32);
            }
            Self::Buffer(native) => {
                locals = write_buffer(class, native, linker, &mut code)?;
            }
            Self::Flush(close) => {
                code.extend(emit::get(class, 0, 0));
                code.extend([
                    W::RefNull(ARRAY_HEAP),
                    W::I32Const(if close { -2 } else { -1 }),
                    W::Call(linker.import(Import::ServletWrite)),
                ]);
                check_host_write(1, linker, &mut code);
                locals.push(ValType::I32);
            }
            Self::Print(argument, line) => {
                if matches!(argument, Some(Argument::String)) && !line {
                    locals = print_string(linker, &mut code)?;
                } else {
                    locals = print_value(class, argument, line, linker, &mut code)?;
                }
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn write_buffer<R: Read + Seek>(
    class: u32,
    native: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SOURCE: u32 = 1;
    const LENGTH: u32 = 2;
    const COPY: u32 = 3;
    let layout = nio::Layout::load(linker)?;
    nio::nonnull(SOURCE, linker, code);
    if !native {
        code.extend([
            W::LocalGet(0),
            W::Call(emit::virtual_method(
                class, Output, "isReady", "()Z", linker,
            )?),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalStateException),
        ));
        code.push(W::End);
    }
    if native {
        let buffer = linker
            .classes
            .load_builtin(Builtin::Nio(nio::Class::ByteBuffer));
        code.extend(emit::get(class, 0, 0));
        layout.positioned_contents(SOURCE, code);
        layout.remaining(SOURCE, code);
        code.extend([W::LocalGet(SOURCE), emit::cast(buffer)]);
        layout.get(SOURCE, nio::LIMIT, code);
        code.push(W::Call(linker.import(Import::ServletWriteBuffer)));
        check_host_write(LENGTH, linker, code);
        Ok(vec![ValType::I32])
    } else {
        layout.remaining(SOURCE, code);
        code.extend([
            W::LocalTee(LENGTH),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
        code.extend([
            W::LocalGet(LENGTH),
            W::ArrayNewDefault(layout.array),
            W::LocalTee(COPY),
            emit::cast(layout.array),
            W::I32Const(0),
        ]);
        layout.positioned_contents(SOURCE, code);
        code.extend([W::LocalGet(LENGTH), layout.copy()]);
        code.extend([
            W::LocalGet(0),
            W::LocalGet(COPY),
            W::Call(call("write", ARRAY, linker)?),
        ]);
        layout.set(SOURCE, nio::POSITION, code, |code| {
            layout.get(SOURCE, nio::LIMIT, code)
        });
        Ok(vec![ValType::I32, PAYLOAD])
    }
}

fn print_string<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TEXT: u32 = 2;
    const LENGTH: u32 = 3;
    const BUFFER: u32 = 4;
    const INDEX: u32 = 5;
    const UNIT: u32 = 6;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let bytes = linker.classes.load("[B")?;
    concat::argument_chars(Argument::String, 1, string, chars, linker, code)?;
    code.extend([
        W::LocalTee(TEXT),
        emit::cast(chars),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::ArrayNewDefault(bytes),
        W::LocalSet(BUFFER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(TEXT),
        emit::cast(chars),
        W::LocalGet(INDEX),
        W::ArrayGetU(chars),
        W::LocalTee(UNIT),
        W::I32Const(255),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::CharConversionException),
    ));
    code.extend([
        W::End,
        W::LocalGet(BUFFER),
        emit::cast(bytes),
        W::LocalGet(INDEX),
        W::LocalGet(UNIT),
        W::ArraySet(bytes),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        W::LocalGet(BUFFER),
        W::Call(call("write", ARRAY, linker)?),
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}

fn print_value<R: Read + Seek>(
    class: u32,
    argument: Option<Argument>,
    line: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let print = emit::virtual_method(
        class,
        Class::Output,
        "print",
        "(Ljava/lang/String;)V",
        linker,
    )?;
    let Some(argument) = argument else {
        let text = linker.string_literal(&[13, 10]).1;
        code.extend([W::LocalGet(0), W::Call(text), W::Call(print)]);
        return Ok(Vec::new());
    };
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.push(W::LocalGet(0));
    concat::argument_chars(argument, 1, string, chars, linker, code)?;
    if line {
        const TEXT: u32 = 2;
        const LENGTH: u32 = 3;
        const RESULT: u32 = 4;
        code.extend([
            W::LocalTee(TEXT),
            emit::cast(chars),
            W::ArrayLen,
            W::LocalTee(LENGTH),
            W::I32Const(2),
            W::I32Add,
            W::ArrayNewDefault(chars),
            W::LocalTee(RESULT),
            emit::cast(chars),
            W::I32Const(0),
            W::LocalGet(TEXT),
            emit::cast(chars),
            W::I32Const(0),
            W::LocalGet(LENGTH),
            W::ArrayCopy {
                array_type_index_dst: chars,
                array_type_index_src: chars,
            },
            W::LocalGet(RESULT),
            emit::cast(chars),
            W::LocalGet(LENGTH),
            W::I32Const(13),
            W::ArraySet(chars),
            W::LocalGet(RESULT),
            emit::cast(chars),
            W::LocalGet(LENGTH),
            W::I32Const(1),
            W::I32Add,
            W::I32Const(10),
            W::ArraySet(chars),
            W::LocalGet(RESULT),
        ]);
    }
    code.extend([W::StructNew(string), W::Call(print)]);
    Ok(if line {
        vec![PAYLOAD, ValType::I32, PAYLOAD]
    } else {
        Vec::new()
    })
}

fn standard_array_length<R: Read + Seek>(
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    writers::check_nonnull(1, "Cannot read the array length", "b", linker, code);
    code.extend([W::LocalGet(1), emit::cast(array), W::ArrayLen]);
}

fn array_length<R: Read + Seek>(array: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(1));
    exceptions::check_nonnull(code, 1, linker.exception(Builtin::NullPointerException));
    code.extend([emit::cast(array), W::ArrayLen]);
}

fn check_range<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalSet(4),
        W::LocalGet(2),
        W::LocalGet(4),
        W::I32GtU,
        W::LocalGet(3),
        W::LocalGet(4),
        W::LocalGet(2),
        W::I32Sub,
        W::I32GtU,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IndexOutOfBoundsException),
    ));
    code.push(W::End);
}

fn host_write<R: Read + Seek>(status: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::Call(linker.import(Import::ServletWriteBytes)));
    check_host_write(status, linker, code);
}

pub(super) fn check_host_write<R: Read + Seek>(
    status: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalTee(status),
        W::I32Const(abi::SERVLET_OUTPUT_NOT_READY),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalStateException),
    ));
    code.extend([
        W::End,
        W::LocalGet(status),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IOException),
    ));
    code.push(W::End);
}

pub(super) fn call<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let method = MethodRef {
        class: Builtin::OutputStream.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(0, &method, false)?.0)
}
