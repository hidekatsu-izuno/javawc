//! Character streams backed by Java writers, output streams, or a Servlet response.

mod buffered;
mod encoder;
mod print;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{ABSTRACT, FINAL, INTERFACE, MethodRef, PROTECTED, PUBLIC},
    wasm::archive_runtime::Import,
};

use super::{
    Body,
    boxing::Primitive,
    concat::{self, Argument},
    documents::{self, streams::CharsetArg},
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    standard,
};

const EXTERN: ValType = ValType::Ref(RefType::EXTERNREF);
const EXTERN_HEAP: HeapType = RefType::EXTERNREF.heap_type;
const ARRAYS: HeapType = RefType::ARRAYREF.heap_type;
const OUT: u32 = 0;
const STD_WRITER: &str = "(Ljava/io/Writer;)V";
const AUTO_WRITER: &str = "(Ljava/io/Writer;Z)V";
const STD_STREAM: &str = "(Ljava/io/OutputStream;)V";
const AUTO_STREAM: &str = "(Ljava/io/OutputStream;Z)V";
const ENCODING: &str = "(Ljava/io/OutputStream;Ljava/lang/String;)V";
const CHARSET: &str = "(Ljava/io/OutputStream;Ljava/nio/charset/Charset;)V";
const AUTO_CHARSET: &str = "(Ljava/io/OutputStream;ZLjava/nio/charset/Charset;)V";
const CHAR: &str = "(I)V";
const CHARS: &str = "([C)V";
const CHAR_RANGE: &str = "([CII)V";
const TEXT: &str = "(Ljava/lang/String;)V";
const TEXT_RANGE: &str = "(Ljava/lang/String;II)V";

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Appendable,
    Writer,
    BufferedWriter,
    OutputStreamWriter,
    PrintWriter,
    ServletWriter,
}

impl Class {
    pub const ALL: [Self; 6] = [
        Self::Appendable,
        Self::Writer,
        Self::BufferedWriter,
        Self::OutputStreamWriter,
        Self::PrintWriter,
        Self::ServletWriter,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Appendable => "java/lang/Appendable",
            Self::Writer => "java/io/Writer",
            Self::BufferedWriter => "java/io/BufferedWriter",
            Self::OutputStreamWriter => "java/io/OutputStreamWriter",
            Self::PrintWriter => "java/io/PrintWriter",
            Self::ServletWriter => "javawc/internal/ResponseWriter",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::Appendable | Self::Writer => Builtin::Object,
            _ => Builtin::Writer(Self::Writer),
        }
    }

    pub fn interfaces(self) -> &'static [Builtin] {
        match self {
            Self::Writer => &[
                Builtin::Writer(Self::Appendable),
                Builtin::Closeable,
                Builtin::Flushable,
            ],
            _ => &[],
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Appendable => PUBLIC | ABSTRACT | INTERFACE,
            Self::Writer => PUBLIC | ABSTRACT,
            Self::ServletWriter => FINAL,
            _ => PUBLIC,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::BufferedWriter => &[PAYLOAD, PAYLOAD, ValType::I32],
            Self::OutputStreamWriter => &[PAYLOAD, EXTERN],
            Self::PrintWriter => &[PAYLOAD, PAYLOAD, ValType::I32, ValType::I32],
            Self::ServletWriter => &[ValType::I64],
            _ => &[],
        }
    }
}

use Class::*;

#[derive(Clone, Copy)]
enum Input {
    Unit,
    Chars,
    CharRange,
    Text,
    TextRange,
}

impl Input {
    fn descriptor(self) -> &'static str {
        match self {
            Self::Unit => CHAR,
            Self::Chars => CHARS,
            Self::CharRange => CHAR_RANGE,
            Self::Text => TEXT,
            Self::TextRange => TEXT_RANGE,
        }
    }

    fn params(self) -> u32 {
        if matches!(self, Self::CharRange | Self::TextRange) {
            4
        } else {
            2
        }
    }
}

#[derive(Clone, Copy)]
enum Change {
    Flush,
    Close,
}

impl Change {
    fn method(self) -> &'static str {
        match self {
            Self::Flush => "flush",
            Self::Close => "close",
        }
    }
}

#[derive(Clone, Copy)]
enum Op {
    Abstract,
    WriterInit(bool),
    BufferInit(bool),
    StreamInit(CharsetArg),
    PrintInit {
        charset: Option<CharsetArg>,
        auto: bool,
    },
    Write(Input),
    Change(Change),
    Print {
        argument: Option<Argument>,
        array: bool,
        line: bool,
    },
    Append {
        unit: bool,
        range: bool,
    },
    NewLine,
    BufferLine,
    Encoding,
    CheckError,
    SetError(i32),
}

#[derive(Clone, Copy)]
pub(super) struct Method {
    owner: Class,
    op: Op,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Op;
        (Writer, "<init>", "()V") => Op::WriterInit(false),
        (Writer, "<init>", "(Ljava/lang/Object;)V") => Op::WriterInit(true),
        (BufferedWriter, "<init>", STD_WRITER) => Op::BufferInit(false),
        (BufferedWriter, "<init>", "(Ljava/io/Writer;I)V") => Op::BufferInit(true),
        (OutputStreamWriter, "<init>", STD_STREAM) => Op::StreamInit(CharsetArg::Default),
        (OutputStreamWriter, "<init>", ENCODING) => Op::StreamInit(CharsetArg::Name),
        (OutputStreamWriter, "<init>", CHARSET) => Op::StreamInit(CharsetArg::Object),
        (PrintWriter, "<init>", STD_WRITER | AUTO_WRITER) => Op::PrintInit { charset: None, auto: descriptor == AUTO_WRITER },
        (PrintWriter, "<init>", STD_STREAM | AUTO_STREAM) => Op::PrintInit { charset: Some(CharsetArg::Default), auto: descriptor == AUTO_STREAM },
        (PrintWriter, "<init>", AUTO_CHARSET) => Op::PrintInit { charset: Some(CharsetArg::Object), auto: true },
        (Writer | PrintWriter | OutputStreamWriter, "write", CHAR) => Op::Write(Input::Unit),
        (Writer | PrintWriter, "write", CHARS) => Op::Write(Input::Chars),
        (Writer | PrintWriter, "write", TEXT) => Op::Write(Input::Text),
        (Writer | PrintWriter | OutputStreamWriter | BufferedWriter, "write", TEXT_RANGE) => Op::Write(Input::TextRange),
        (Writer, "write", CHAR_RANGE) => Op::Abstract,
        (PrintWriter | BufferedWriter | OutputStreamWriter | ServletWriter, "write", CHAR_RANGE) => Op::Write(Input::CharRange),
        (Writer, "flush" | "close", "()V") => Op::Abstract,
        (PrintWriter | BufferedWriter | OutputStreamWriter | ServletWriter, "flush" | "close", "()V") => Op::Change(if name == "flush" { Change::Flush } else { Change::Close }),
        (OutputStreamWriter, "getEncoding", "()Ljava/lang/String;") => Op::Encoding,
        (BufferedWriter, "newLine", "()V") => Op::BufferLine,
        (PrintWriter, "println", "()V") => Op::NewLine,
        (PrintWriter, "print" | "println", TEXT) => Op::Print { argument: Some(Argument::String), array: false, line: name == "println" },
        (PrintWriter, "print" | "println", "(Ljava/lang/Object;)V") => Op::Print { argument: Some(Argument::Object), array: false, line: name == "println" },
        (PrintWriter, "print" | "println", CHARS) => Op::Print { argument: None, array: true, line: name == "println" },
        (PrintWriter, "print" | "println", CHAR | "(Z)V" | "(C)V" | "(J)V" | "(F)V" | "(D)V") => Op::Print { argument: Some(Argument::Primitive(Primitive::of(descriptor.as_bytes()[1]).unwrap())), array: false, line: name == "println" },
        (PrintWriter, "checkError", "()Z") => Op::CheckError,
        (PrintWriter, "setError" | "clearError", "()V") => Op::SetError(i32::from(name == "setError")),
        (Appendable, "append", "(C)Ljava/lang/Appendable;" | "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;" | "(Ljava/lang/CharSequence;II)Ljava/lang/Appendable;") => Op::Abstract,
        (Writer | PrintWriter, "append", "(C)Ljava/io/Writer;" | "(C)Ljava/lang/Appendable;" | "(C)Ljava/io/PrintWriter;") => Op::Append { unit: true, range: false },
        (Writer | PrintWriter, "append", "(Ljava/lang/CharSequence;)Ljava/io/Writer;" | "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;" | "(Ljava/lang/CharSequence;)Ljava/io/PrintWriter;") => Op::Append { unit: false, range: false },
        (Writer | PrintWriter, "append", "(Ljava/lang/CharSequence;II)Ljava/io/Writer;" | "(Ljava/lang/CharSequence;II)Ljava/lang/Appendable;" | "(Ljava/lang/CharSequence;II)Ljava/io/PrintWriter;") => Op::Append { unit: false, range: true },
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        if descriptor.ends_with("Ljava/io/PrintWriter;") && class != PrintWriter {
            return None;
        }
        Self::operation(class, name, descriptor).map(|op| Self { owner: class, op })
    }

    pub fn since(self) -> u16 {
        if matches!(
            self.op,
            Op::PrintInit {
                charset: Some(CharsetArg::Object),
                ..
            }
        ) {
            10
        } else {
            8
        }
    }

    pub fn access(self) -> u16 {
        match self.op {
            Op::Abstract => PUBLIC | ABSTRACT,
            Op::WriterInit(_) | Op::SetError(_) => PROTECTED,
            _ => PUBLIC,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        _: &str,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self.op {
            Op::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Op::WriterInit(lock) => {
                if lock {
                    documents::nonnull(1, linker, &mut code);
                }
                Vec::new()
            }
            Op::BufferInit(capacity) => buffered::init(class, capacity, linker, &mut code)?,
            Op::StreamInit(charset) => encoder::init(class, charset, linker, &mut code)?,
            Op::PrintInit { charset, auto } => {
                print::init(class, charset, auto, linker, &mut code)?
            }
            Op::Write(input) => match (self.owner, input) {
                (PrintWriter, _) => print::write(class, input, linker, &mut code)?,
                (OutputStreamWriter, Input::CharRange) => encoder::write(class, linker, &mut code)?,
                (BufferedWriter, Input::CharRange) => buffered::write(class, linker, &mut code)?,
                (ServletWriter, Input::CharRange) => servlet_write(class, linker, &mut code)?,
                _ => forward(class, input, linker, &mut code)?,
            },
            Op::Change(change) => match self.owner {
                PrintWriter => print::change(class, change, linker, &mut code)?,
                OutputStreamWriter => encoder::change(class, change, linker, &mut code)?,
                BufferedWriter => buffered::change(class, change, linker, &mut code)?,
                ServletWriter => {
                    code.extend(get(class, 0, 0));
                    code.extend([
                        W::RefNull(ARRAYS),
                        W::I32Const(if matches!(change, Change::Flush) {
                            -1
                        } else {
                            -2
                        }),
                        W::Call(linker.import(Import::ServletWrite)),
                    ]);
                    java_io_result(linker, &mut code);
                    Vec::new()
                }
                _ => unreachable!("writer control method"),
            },
            Op::Print {
                argument,
                array,
                line,
            } => print::print(class, argument, array, line, linker, &mut code)?,
            Op::Append { unit, range } => append(class, unit, range, linker, &mut code)?,
            Op::NewLine => print::newline(class, linker, &mut code)?,
            Op::BufferLine => {
                write_line(class, linker, &mut code)?;
                Vec::new()
            }
            Op::Encoding => encoder::encoding(class, linker, &mut code)?,
            Op::CheckError => print::error(class, linker, &mut code)?,
            Op::SetError(error) => {
                print::set_error(class, error, &mut code);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn buffered_output<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let writer = linker.builtin_instance(Builtin::Writer(OutputStreamWriter));
    code.push(W::StructNew(writer));
    buffered::wrap(linker, code)
}

pub(super) fn buffered_file<R: Read + Seek>(
    charset: Option<u32>,
    options: u32,
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    encoder::file(charset, stream, options, options + 1, linker, code)?;
    buffered::wrap(linker, code)?;
    Ok(vec![EXTERN])
}

pub(super) fn response<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let frontend = linker.builtin_instance(Builtin::Writer(PrintWriter));
    let writer = linker.builtin_instance(Builtin::Writer(ServletWriter));
    code.extend([
        W::StructNew(writer),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::I32Const(0),
        W::StructNew(frontend),
    ]);
}

pub(super) fn call<R: Read + Seek>(
    from: u32,
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let method = MethodRef {
        class: owner.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(from, &method, owner.is_interface())?.0)
}

fn writer<R: Read + Seek>(
    from: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    call(from, Builtin::Writer(Writer), name, descriptor, linker)
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn get(class: u32, field_index: u32, local: u32) -> [W<'static>; 3] {
    [
        W::LocalGet(local),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]
}

fn set(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}

fn open<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend(get(class, OUT, 0));
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IOException),
        W::RefNull(NULL_REF),
        W::Call(concat::word("Stream closed", linker)),
        true,
    ));
    code.extend([W::Throw(exceptions::TAG), W::End]);
}

fn java_io_result<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IOException),
    ));
    code.push(W::End);
}

fn close_target<R: Read + Seek>(
    class: u32,
    target: Builtin,
    flush: Vec<W<'static>>,
    mut locals: Vec<ValType>,
    release: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let peer = 1 + locals.len() as u32;
    let (first, second) = (peer + 1, peer + 2);
    locals.extend([PAYLOAD; 3]);
    code.extend(get(class, OUT, 0));
    code.extend([
        W::LocalTee(peer),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);

    let close = [
        W::LocalGet(peer),
        W::Call(call(class, target, "close", "()V", linker)?),
    ];
    for (operation, result) in [(flush.as_slice(), first), (close.as_slice(), second)] {
        catch_operation(operation, result, code);
    }
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::RefNull(NULL_REF),
        set(class, OUT),
    ]);
    code.extend(release);

    code.extend([
        W::LocalGet(first),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(second),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let suppress = call(
        class,
        Builtin::Throwable,
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        linker,
    )?;
    code.extend([
        W::LocalGet(first),
        W::LocalGet(second),
        W::Call(suppress),
        W::End,
    ]);
    code.extend([W::LocalGet(first), W::Throw(exceptions::TAG), W::End]);
    code.extend([
        W::LocalGet(second),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([W::LocalGet(second), W::Throw(exceptions::TAG), W::End]);
    Ok(locals)
}

fn catch_operation(operation: &[W<'static>], result: u32, code: &mut Vec<W<'static>>) {
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend_from_slice(operation);
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.extend([W::LocalSet(result), W::End]);
}

pub(super) fn check_range<R: Read + Seek>(
    array: u32,
    offset: u32,
    len: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(array),
        cast(chars),
        W::ArrayLen,
        W::LocalGet(offset),
        W::I32LtU,
    ]);
    code.extend([
        W::LocalGet(array),
        cast(chars),
        W::ArrayLen,
        W::LocalGet(offset),
        W::I32Sub,
        W::LocalGet(len),
        W::I32LtU,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IndexOutOfBoundsException),
    ));
    code.push(W::End);
}

fn forward<R: Read + Seek>(
    class: u32,
    input: Input,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    let mut locals = Vec::new();
    code.push(W::LocalGet(0));
    match input {
        Input::Unit => code.extend([
            W::LocalGet(1),
            W::ArrayNewFixed {
                array_type_index: chars,
                array_size: 1,
            },
            W::I32Const(0),
            W::I32Const(1),
        ]),
        Input::Text => {
            documents::nonnull(1, linker, code);
            code.extend([W::LocalGet(1), W::I32Const(0)]);
            code.extend(standard::text(1, linker.runtime_string(), chars));
            code.extend([
                W::ArrayLen,
                W::Call(writer(class, "write", TEXT_RANGE, linker)?),
            ]);
            return Ok(locals);
        }
        Input::Chars => {
            documents::nonnull(1, linker, code);
            code.extend([
                W::LocalGet(1),
                W::I32Const(0),
                W::LocalGet(1),
                cast(chars),
                W::ArrayLen,
            ]);
        }
        Input::TextRange => {
            documents::nonnull(1, linker, code);
            code.extend(standard::text(1, linker.runtime_string(), chars));
            code.push(W::LocalSet(4));
            check_range(4, 2, 3, chars, linker, code);
            code.extend([W::LocalGet(4), W::LocalGet(2), W::LocalGet(3)]);
            locals.push(PAYLOAD);
        }
        Input::CharRange => unreachable!("direct character range method"),
    }
    code.push(W::Call(writer(class, "write", CHAR_RANGE, linker)?));
    Ok(locals)
}

fn write_line<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(0),
        W::Call(line(linker)),
        W::Call(writer(class, "write", TEXT, linker)?),
    ]);
    Ok(())
}

fn line<R: Read + Seek>(linker: &mut Linker<R>) -> u32 {
    concat::word(if cfg!(windows) { "\r\n" } else { "\n" }, linker)
}

fn append<R: Read + Seek>(
    class: u32,
    unit: bool,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if unit {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(writer(class, "write", CHAR, linker)?),
            W::LocalGet(0),
        ]);
        return Ok(Vec::new());
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("null", linker)),
        W::Else,
        W::LocalGet(1),
        W::End,
    ]);
    let char_sequence = Builtin::Language(super::language::Class::CharSequence);
    if range {
        code.extend([
            W::LocalGet(2),
            W::LocalGet(3),
            W::Call(call(
                class,
                char_sequence,
                "subSequence",
                "(II)Ljava/lang/CharSequence;",
                linker,
            )?),
        ]);
    }
    code.extend([
        W::Call(call(
            class,
            char_sequence,
            "toString",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::Call(writer(class, "write", TEXT, linker)?),
        W::LocalGet(0),
    ]);
    Ok(Vec::new())
}

fn servlet_write<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    documents::nonnull(1, linker, code);
    check_range(1, 2, 3, chars, linker, code);
    code.extend(get(class, 0, 0));
    code.extend([
        W::LocalGet(1),
        cast(chars),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(linker.import(Import::ServletWriteChars)),
    ]);
    java_io_result(linker, code);
    Ok(Vec::new())
}
