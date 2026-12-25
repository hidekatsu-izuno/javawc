//! Character streams backed by Java writers, output streams, or a Servlet response.

mod buffered;
pub(super) mod char_array;
mod encoder;
pub(super) mod file_writer;
mod null_writer;
mod print;
mod supplied_encoder;
pub(super) use supplied_encoder::channel_writer_buffer;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{
        ABSTRACT, BRIDGE, FINAL, INTERFACE, MethodRef, PROTECTED, PUBLIC, SYNTHETIC, VARARGS,
    },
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
pub(super) const LOCK: u32 = 0;
const WRITE_BUFFER: u32 = LOCK + 1;
pub(super) const OUT: u32 = WRITE_BUFFER + 1;
const APPEND_SEQUENCE: &str = "(Ljava/lang/CharSequence;)Ljava/io/Writer;";
const PRINT_APPEND_SEQUENCE: &str = "(Ljava/lang/CharSequence;)Ljava/io/PrintWriter;";
const STD_WRITER: &str = "(Ljava/io/Writer;)V";
const AUTO_WRITER: &str = "(Ljava/io/Writer;Z)V";
const STD_STREAM: &str = "(Ljava/io/OutputStream;)V";
const AUTO_STREAM: &str = "(Ljava/io/OutputStream;Z)V";
const ENCODING: &str = "(Ljava/io/OutputStream;Ljava/lang/String;)V";
const CHARSET: &str = "(Ljava/io/OutputStream;Ljava/nio/charset/Charset;)V";
const CHARSET_ENCODER: &str = "(Ljava/io/OutputStream;Ljava/nio/charset/CharsetEncoder;)V";
const AUTO_CHARSET: &str = "(Ljava/io/OutputStream;ZLjava/nio/charset/Charset;)V";
const CHAR: &str = "(I)V";
const CHARS: &str = "([C)V";
const CHAR_RANGE: &str = "([CII)V";
const TEXT: &str = "(Ljava/lang/String;)V";
const PRINT_FILE: &str = "(Ljava/io/File;)V";
const FILE_ENCODING: &str = "(Ljava/io/File;Ljava/lang/String;)V";
const PATH_ENCODING: &str = "(Ljava/lang/String;Ljava/lang/String;)V";
const FILE_CHARSET: &str = "(Ljava/io/File;Ljava/nio/charset/Charset;)V";
const PATH_CHARSET: &str = "(Ljava/lang/String;Ljava/nio/charset/Charset;)V";
const TEXT_RANGE: &str = "(Ljava/lang/String;II)V";
const FORMAT: &str = "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/io/PrintWriter;";
const LOCAL_FORMAT: &str =
    "(Ljava/util/Locale;Ljava/lang/String;[Ljava/lang/Object;)Ljava/io/PrintWriter;";
const PIPE_READER: &str = "(Ljava/io/PipedReader;)V";
use documents::pipe::writer as pipe;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Console,
    Appendable,
    Writer,
    FilterWriter,
    BufferedWriter,
    CharArrayWriter,
    OutputStreamWriter,
    FileWriter,
    PrintWriter,
    PipedWriter,
    ServletWriter,
    NullWriter,
}

impl Class {
    pub const ALL: [Self; 12] = [
        Self::Console,
        Self::Appendable,
        Self::Writer,
        Self::FilterWriter,
        Self::BufferedWriter,
        Self::CharArrayWriter,
        Self::OutputStreamWriter,
        Self::FileWriter,
        Self::PrintWriter,
        Self::PipedWriter,
        Self::ServletWriter,
        Self::NullWriter,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Console => "java/io/Console",
            Self::Appendable => "java/lang/Appendable",
            Self::Writer => "java/io/Writer",
            Self::FilterWriter => "java/io/FilterWriter",
            Self::NullWriter => "java/io/Writer$1",
            Self::BufferedWriter => "java/io/BufferedWriter",
            Self::CharArrayWriter => "java/io/CharArrayWriter",
            Self::OutputStreamWriter => "java/io/OutputStreamWriter",
            Self::FileWriter => "java/io/FileWriter",
            Self::PrintWriter => "java/io/PrintWriter",
            Self::PipedWriter => "java/io/PipedWriter",
            Self::ServletWriter => "unjw/internal/ResponseWriter",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::Console | Self::Appendable | Self::Writer => Builtin::Object,
            Self::FileWriter => Builtin::Writer(Self::OutputStreamWriter),
            _ => Builtin::Writer(Self::Writer),
        }
    }

    pub fn interfaces(self) -> &'static [Builtin] {
        match self {
            Self::Console => &[Builtin::Flushable],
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
            Self::Writer | Self::FilterWriter => PUBLIC | ABSTRACT,
            Self::ServletWriter => FINAL,
            Self::NullWriter => 0,
            _ => PUBLIC,
        }
    }

    pub fn fields(self, release: u16) -> &'static [ValType] {
        match self {
            Self::Writer => &[PAYLOAD, PAYLOAD],
            Self::FilterWriter => &[PAYLOAD],
            Self::BufferedWriter => &[PAYLOAD, PAYLOAD, ValType::I32],
            Self::CharArrayWriter => char_array::FIELDS,
            Self::OutputStreamWriter if release == 21 => supplied_encoder::FIELDS,
            Self::OutputStreamWriter => {
                &supplied_encoder::FIELDS[..supplied_encoder::FIELDS.len() - 1]
            }
            Self::PrintWriter => &[PAYLOAD, PAYLOAD, ValType::I32, ValType::I32, PAYLOAD],
            Self::PipedWriter => pipe::FIELDS,
            Self::ServletWriter => &[ValType::I64],
            Self::NullWriter => &[ValType::I32],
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
    ConsoleBase(u16, bool),
    IsTerminal,
    Abstract,
    WriterInit(bool),
    FilterInit,
    BufferInit(bool),
    CharArray(char_array::Method),
    Null(null_writer::Method),
    StreamInit(CharsetArg),
    StreamInitEncoder,
    FileWriter(file_writer::Method),
    Pipe(pipe::Method),
    PrintFile(bool, CharsetArg),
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
    Format {
        locale: bool,
        alias: bool,
    },
    Append {
        unit: bool,
        range: bool,
    },
    AppendBridge(&'static str),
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
        (Console, "writer", "()Ljava/io/PrintWriter;") => Op::ConsoleBase(8, false),
        (Console, "reader", "()Ljava/io/Reader;") => Op::ConsoleBase(8, false),
        (Console, "flush", "()V") => Op::ConsoleBase(8, false),
        (Console, "charset", "()Ljava/nio/charset/Charset;") => Op::ConsoleBase(17, false),
        (Console, "isTerminal", "()Z") => Op::IsTerminal,
        (Console, "format" | "printf", "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/io/Console;") => Op::ConsoleBase(8, true),
        (Console, "format" | "printf", "(Ljava/util/Locale;Ljava/lang/String;[Ljava/lang/Object;)Ljava/io/Console;") => Op::ConsoleBase(23, true),
        (Console, "readLine", "()Ljava/lang/String;") => Op::ConsoleBase(8, false),
        (Console, "readLine", "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;") => Op::ConsoleBase(8, true),
        (Console, "readLine", "(Ljava/util/Locale;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;") => Op::ConsoleBase(23, true),
        (Console, "readPassword", "()[C") => Op::ConsoleBase(8, false),
        (Console, "readPassword", "(Ljava/lang/String;[Ljava/lang/Object;)[C") => Op::ConsoleBase(8, true),
        (Console, "readPassword", "(Ljava/util/Locale;Ljava/lang/String;[Ljava/lang/Object;)[C") => Op::ConsoleBase(23, true),
        (FilterWriter, "<init>", STD_WRITER) => Op::FilterInit,
        (Writer, "<init>", "()V") => Op::WriterInit(false),
        (Writer, "<init>", "(Ljava/lang/Object;)V") => Op::WriterInit(true),
        (BufferedWriter, "<init>", STD_WRITER) => Op::BufferInit(false),
        (BufferedWriter, "<init>", "(Ljava/io/Writer;I)V") => Op::BufferInit(true),
        (OutputStreamWriter, "<init>", STD_STREAM) => Op::StreamInit(CharsetArg::Default),
        (OutputStreamWriter, "<init>", ENCODING) => Op::StreamInit(CharsetArg::Name),
        (OutputStreamWriter, "<init>", CHARSET) => Op::StreamInit(CharsetArg::Object),
        (OutputStreamWriter, "<init>", CHARSET_ENCODER) => Op::StreamInitEncoder,
        (PipedWriter, "<init>", "()V" | PIPE_READER) => Op::Pipe(pipe::Method::Init(descriptor == PIPE_READER)),
        (PipedWriter, "connect", PIPE_READER) => Op::Pipe(pipe::Method::Connect),
        (PipedWriter, "write", CHAR | CHAR_RANGE) => Op::Pipe(pipe::Method::Write(descriptor == CHAR_RANGE)),
        (PipedWriter, "flush", "()V") => Op::Pipe(pipe::Method::Flush),
        (PipedWriter, "close", "()V") => Op::Pipe(pipe::Method::Close),
        (PrintWriter, "<init>", TEXT | PRINT_FILE) => Op::PrintFile(descriptor == PRINT_FILE,CharsetArg::Default),
        (PrintWriter, "<init>", PATH_ENCODING | FILE_ENCODING) => Op::PrintFile(descriptor == FILE_ENCODING,CharsetArg::Name),
        (PrintWriter, "<init>", PATH_CHARSET | FILE_CHARSET) => Op::PrintFile(descriptor == FILE_CHARSET,CharsetArg::Object),
        (PrintWriter, "<init>", STD_WRITER | AUTO_WRITER) => Op::PrintInit { charset: None, auto: descriptor == AUTO_WRITER },
        (PrintWriter, "<init>", STD_STREAM | AUTO_STREAM) => Op::PrintInit { charset: Some(CharsetArg::Default), auto: descriptor == AUTO_STREAM },
        (PrintWriter, "<init>", AUTO_CHARSET) => Op::PrintInit { charset: Some(CharsetArg::Object), auto: true },
        (Writer | FilterWriter | PrintWriter | OutputStreamWriter | BufferedWriter, "write", CHAR) => Op::Write(Input::Unit),
        (Writer | PrintWriter, "write", CHARS) => Op::Write(Input::Chars),
        (Writer | PrintWriter | ServletWriter, "write", TEXT) => Op::Write(Input::Text),
        (Writer | FilterWriter | PrintWriter | OutputStreamWriter | BufferedWriter | ServletWriter, "write", TEXT_RANGE) => Op::Write(Input::TextRange),
        (Writer, "write", CHAR_RANGE) => Op::Abstract,
        (FilterWriter | PrintWriter | BufferedWriter | OutputStreamWriter | ServletWriter, "write", CHAR_RANGE) => Op::Write(Input::CharRange),
        (Writer, "flush" | "close", "()V") => Op::Abstract,
        (FilterWriter | PrintWriter | BufferedWriter | OutputStreamWriter | ServletWriter, "flush" | "close", "()V") => Op::Change(if name == "flush" { Change::Flush } else { Change::Close }),
        (OutputStreamWriter, "getEncoding", "()Ljava/lang/String;") => Op::Encoding,
        (BufferedWriter, "newLine", "()V") => Op::BufferLine,
        (PrintWriter, "println", "()V") => Op::NewLine,
        (PrintWriter, "print" | "println", TEXT) => Op::Print { argument: Some(Argument::String), array: false, line: name == "println" },
        (PrintWriter, "print" | "println", "(Ljava/lang/Object;)V") => Op::Print { argument: Some(Argument::Object), array: false, line: name == "println" },
        (PrintWriter, "print" | "println", CHARS) => Op::Print { argument: None, array: true, line: name == "println" },
        (PrintWriter, "print" | "println", CHAR | "(Z)V" | "(C)V" | "(J)V" | "(F)V" | "(D)V") => Op::Print { argument: Some(Argument::Primitive(Primitive::of(descriptor.as_bytes()[1]).unwrap())), array: false, line: name == "println" },
        (PrintWriter, "format" | "printf", FORMAT | LOCAL_FORMAT) => Op::Format { locale: descriptor == LOCAL_FORMAT, alias: name == "printf" },
        (PrintWriter, "checkError", "()Z") => Op::CheckError,
        (PrintWriter, "setError" | "clearError", "()V") => Op::SetError(i32::from(name == "setError")),
        (Appendable, "append", "(C)Ljava/lang/Appendable;" | "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;" | "(Ljava/lang/CharSequence;II)Ljava/lang/Appendable;") => Op::Abstract,
        (Writer, "append", "(C)Ljava/io/Writer;") => Op::Append { unit: true, range: false },
        (Writer | OutputStreamWriter, "append", APPEND_SEQUENCE) => Op::Append { unit: false, range: false },
        (Writer | OutputStreamWriter, "append", "(Ljava/lang/CharSequence;II)Ljava/io/Writer;") => Op::Append { unit: false, range: true },
        (Writer, "append", "(C)Ljava/lang/Appendable;") => Op::AppendBridge("(C)Ljava/io/Writer;"),
        (Writer | OutputStreamWriter, "append", "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;") => Op::AppendBridge(APPEND_SEQUENCE),
        (Writer | OutputStreamWriter, "append", "(Ljava/lang/CharSequence;II)Ljava/lang/Appendable;") => Op::AppendBridge("(Ljava/lang/CharSequence;II)Ljava/io/Writer;"),
        (PrintWriter, "append", "(C)Ljava/io/PrintWriter;") => Op::Append { unit: true, range: false },
        (PrintWriter, "append", PRINT_APPEND_SEQUENCE) => Op::Append { unit: false, range: false },
        (PrintWriter, "append", "(Ljava/lang/CharSequence;II)Ljava/io/PrintWriter;") => Op::Append { unit: false, range: true },
        (PrintWriter, "append", "(C)Ljava/io/Writer;" | "(C)Ljava/lang/Appendable;") => Op::AppendBridge("(C)Ljava/io/PrintWriter;"),
        (PrintWriter, "append", APPEND_SEQUENCE | "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;") => Op::AppendBridge(PRINT_APPEND_SEQUENCE),
        (PrintWriter, "append", "(Ljava/lang/CharSequence;II)Ljava/io/Writer;" | "(Ljava/lang/CharSequence;II)Ljava/lang/Appendable;") => Op::AppendBridge("(Ljava/lang/CharSequence;II)Ljava/io/PrintWriter;"),
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| file_writer::Method::operation(class, name, descriptor).map(Op::FileWriter))
            .or_else(|| char_array::Method::operation(class, name, descriptor).map(Op::CharArray))
            .or_else(|| null_writer::Method::operation(class, name, descriptor).map(Op::Null))
            .map(|op| Self { owner: class, op })
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(file_writer::Method::operation_signatures(class))
            .chain(char_array::Method::operation_signatures(class))
            .chain(null_writer::Method::operation_signatures(class))
    }

    pub fn since(self) -> u16 {
        if self.owner == OutputStreamWriter
            && matches!(self.op, Op::Append { .. } | Op::AppendBridge(_))
        {
            return 9;
        }
        if let Op::ConsoleBase(since, _) = self.op {
            return since;
        }
        if matches!(self.op, Op::IsTerminal) {
            return 22;
        }
        if matches!(self.op, Op::Null(_)) {
            return 11;
        }
        if let Op::FileWriter(method) = self.op {
            return method.since();
        }
        if matches!(
            self.op,
            Op::PrintFile(_, CharsetArg::Object)
                | Op::PrintInit {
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
            Op::WriterInit(_) | Op::FilterInit | Op::SetError(_) => PROTECTED,
            Op::ConsoleBase(_, true) | Op::Format { .. } => PUBLIC | VARARGS,
            Op::AppendBridge(_) => PUBLIC | BRIDGE | SYNTHETIC,
            Op::CharArray(method) => method.flags(),
            Op::Null(method) => method.flags(),
            Op::Pipe(method) => method.access(),
            _ => PUBLIC,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        descriptor: &str,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let body = code.len();
        let locals = match self.op {
            Op::IsTerminal => {
                code.push(W::I32Const(0));
                Vec::new()
            }
            // The JDK Console base class has no I/O provider. A headless
            // deployment exposes no ProxyingConsole instance.
            Op::ConsoleBase(_, _) => {
                let message = concat::word(
                    "Console class itself does not provide implementation",
                    linker,
                );
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::UnsupportedOperationException),
                    W::Call(message),
                    &mut code,
                );
                Vec::new()
            }
            Op::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Op::WriterInit(lock) => {
                if lock {
                    documents::nonnull(1, linker, &mut code);
                }
                init_lock(class, u32::from(lock), &mut code);
                Vec::new()
            }
            Op::FilterInit => {
                if linker.classes.target_release() == 21 {
                    check_nonnull(
                        1,
                        r#"Cannot invoke "Object.getClass()""#,
                        "writer",
                        linker,
                        &mut code,
                    );
                } else {
                    documents::nonnull(1, linker, &mut code);
                }
                init_lock(class, 1, &mut code);
                code.extend([W::LocalGet(0), cast(class), W::LocalGet(1), set(class, OUT)]);
                Vec::new()
            }
            Op::BufferInit(capacity) => buffered::init(class, capacity, linker, &mut code)?,
            Op::CharArray(method) => method.emit(class, linker, &mut code)?,
            Op::Null(method) => method.emit(class, linker, &mut code)?,
            Op::StreamInit(charset) => encoder::init(class, charset, linker, &mut code)?,
            Op::StreamInitEncoder => supplied_encoder::init(class, linker, &mut code)?,
            Op::FileWriter(method) => method.emit(class, linker, &mut code)?,
            Op::Pipe(method) => method.emit(class, linker, &mut code)?,
            Op::PrintFile(file, charset) => print::file(class, file, charset, linker, &mut code)?,
            Op::PrintInit { charset, auto } => {
                print::init(class, charset, auto, linker, &mut code)?
            }
            Op::Write(input) => match (self.owner, input) {
                (FilterWriter, _) => {
                    code.extend(get(class, OUT, 0));
                    code.extend((1..input.params()).map(W::LocalGet));
                    code.push(W::Call(writer(class, "write", input.descriptor(), linker)?));
                    Vec::new()
                }
                (PrintWriter, _) => print::write(class, input, linker, &mut code)?,
                (OutputStreamWriter, Input::CharRange) => encoder::write(class, linker, &mut code)?,
                (BufferedWriter, Input::Unit) => buffered::unit(class, linker, &mut code)?,
                (BufferedWriter, Input::TextRange | Input::CharRange) => {
                    buffered::write(class, matches!(input, Input::TextRange), linker, &mut code)?
                }
                (ServletWriter, Input::CharRange) => servlet_write(class, linker, &mut code)?,
                (ServletWriter, Input::Text | Input::TextRange) => {
                    servlet_write_text(class, matches!(input, Input::TextRange), linker, &mut code)?
                }
                _ => forward(class, self.owner, input, linker, &mut code)?,
            },
            Op::Change(change) => match self.owner {
                FilterWriter => {
                    code.extend(get(class, OUT, 0));
                    code.push(W::Call(writer(class, change.method(), "()V", linker)?));
                    Vec::new()
                }
                PrintWriter => print::change(class, change, linker, &mut code)?,
                OutputStreamWriter => encoder::change(class, change, linker, &mut code)?,
                BufferedWriter => buffered::change(class, change, linker, &mut code)?,
                ServletWriter => {
                    code.extend(get(class, OUT, 0));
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
            Op::Print { line: true, .. } => print::println(class, descriptor, linker, &mut code)?,
            Op::Print {
                argument, array, ..
            } => print::print(class, argument, array, linker, &mut code)?,
            Op::Format { locale, alias } => print::format(class, locale, alias, linker, &mut code)?,
            Op::AppendBridge(target) => {
                let params = if target.contains(";II)") { 4 } else { 2 };
                code.extend((0..params).map(W::LocalGet));
                code.push(W::Call(call(
                    class,
                    Builtin::Writer(self.owner),
                    "append",
                    target,
                    linker,
                )?));
                Vec::new()
            }
            Op::Append { unit, range } => {
                append(class, self.owner, unit, range, linker, &mut code)?
            }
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
        let params = match (self.owner, self.op) {
            (BufferedWriter | OutputStreamWriter, Op::Write(input))
            | (
                PrintWriter,
                Op::Write(input @ (Input::Unit | Input::TextRange | Input::CharRange)),
            )
            | (Writer, Op::Write(input @ (Input::Unit | Input::TextRange))) => Some(input.params()),
            (BufferedWriter | PrintWriter | OutputStreamWriter, Op::Change(_))
            | (PrintWriter, Op::NewLine) => Some(1),
            _ => None,
        };
        let locals = if let Some(params) = params {
            let lock = if self.owner == OutputStreamWriter {
                if linker.classes.target_release() == 21 {
                    get(class, supplied_encoder::MONITOR, 0).to_vec()
                } else {
                    vec![W::LocalGet(0)]
                }
            } else {
                get(class, LOCK, 0).to_vec()
            };
            documents::synchronize(body, params, None, locals, lock, linker, &mut code)
        } else {
            locals
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

#[derive(Clone, Copy)]
pub(super) enum OutputTarget {
    Stream,
    Path,
    File,
}

// PrintWriter and Formatter take the destination in parameter 1 and
// the optional charset in parameter 2. Leave a BufferedWriter on the stack.
pub(super) fn buffered_output<R: Read + Seek>(
    class: u32,
    target: OutputTarget,
    charset: CharsetArg,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use file_writer::{FILE_OUTPUT, constructor};
    let scratch = local + 1;
    if matches!(target, OutputTarget::Stream) {
        documents::nonnull(1, linker, code);
    }
    // Resolve names before opening a potentially existing file for truncation.
    let cs = match charset {
        CharsetArg::Default => None,
        CharsetArg::Object | CharsetArg::Name => {
            let named = matches!(charset, CharsetArg::Name);
            code.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
            exceptions::throw_new_with_message(
                linker.exception(Builtin::NullPointerException),
                W::Call(concat::word(
                    if named { "charsetName" } else { "charset" },
                    linker,
                )),
                code,
            );
            code.push(W::End);
            if named {
                documents::streams::lookup_charset(2, scratch, linker, code)?;
                code.extend([W::LocalGet(scratch), W::LocalSet(2)]);
            }
            Some(2)
        }
    };
    let stream = match target {
        OutputTarget::Stream => 1,
        OutputTarget::File | OutputTarget::Path => {
            let file = matches!(target, OutputTarget::File);
            let stream = local;
            let output = linker.builtin_instance(FILE_OUTPUT);
            let open = linker
                .construct(
                    class,
                    &constructor(FILE_OUTPUT, if file { PRINT_FILE } else { TEXT }),
                    output,
                    output,
                )?
                .expect("FileOutputStream constructor");
            code.extend([
                W::StructNewDefault(output),
                W::LocalTee(stream),
                W::LocalGet(1),
                W::Call(open),
            ]);
            stream
        }
    };
    encoder::wrap(class, stream, cs, scratch, linker, code)?;
    buffered::wrap(scratch, linker, code)
}

pub(super) fn buffered_file<R: Read + Seek>(
    charset: Option<u32>,
    options: u32,
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    encoder::file(charset, stream, options, options + 1, linker, code)?;
    buffered::wrap(options + 3, linker, code)?;
    Ok(vec![EXTERN, PAYLOAD, PAYLOAD])
}

pub(super) fn response<R: Read + Seek>(
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let frontend = linker.builtin_instance(Builtin::Writer(PrintWriter));
    let writer = linker.builtin_instance(Builtin::Writer(ServletWriter));
    code.extend([
        W::StructNew(writer),
        W::LocalTee(scratch),
        W::RefNull(NULL_REF),
        W::LocalGet(scratch),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::I32Const(0),
        W::RefNull(NULL_REF),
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

pub(super) fn init_lock(class: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(local),
        set(class, LOCK),
    ]);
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

pub(super) fn check_nonnull<R: Read + Seek>(
    local: u32,
    action: &str,
    parameter: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let release = linker.classes.target_release();
    if release < 17 {
        documents::nonnull(local, linker, code);
        return;
    }
    let parameter = if release < 21 {
        "<parameter1>"
    } else {
        parameter
    };
    let message = concat::word(&format!("{action} because \"{parameter}\" is null"), linker);
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(message),
        code,
    );
    code.push(W::End);
}

/// Writer.write(int) and Writer.write(String, int, int) dispatch to a
/// user-overridable char[] overload. Only pass a writer-owned array to it.
fn write_buffer<R: Read + Seek>(
    class: u32,
    input: Input,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const SIZE: i32 = 1024;
    let buffer = input.params();
    let text = matches!(input, Input::TextRange);
    if text {
        code.extend([
            W::LocalGet(3),
            W::I32Const(SIZE),
            W::I32GtS,
            W::If(BlockType::Empty),
            W::LocalGet(3),
            W::ArrayNewDefault(chars),
            W::LocalSet(buffer),
            W::Else,
        ]);
    }
    code.extend(get(class, WRITE_BUFFER, 0));
    code.extend([
        W::LocalTee(buffer),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        W::I32Const(SIZE),
        W::ArrayNewDefault(chars),
        W::LocalTee(buffer),
        set(class, WRITE_BUFFER),
        W::End,
    ]);
    if text {
        code.push(W::End);
        check_nonnull(
            1,
            r#"Cannot invoke "String.getChars(int, int, char[], int)""#,
            "str",
            linker,
            code,
        );
        code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(2),
            W::LocalGet(3),
            W::I32Add,
            W::LocalGet(buffer),
            W::I32Const(0),
            W::Call(call(
                class,
                Builtin::String,
                "getChars",
                "(II[CI)V",
                linker,
            )?),
        ]);
    } else {
        code.extend([
            W::LocalGet(buffer),
            cast(chars),
            W::I32Const(0),
            W::LocalGet(1),
            W::ArraySet(chars),
        ]);
    }
    code.extend([
        W::LocalGet(buffer),
        W::I32Const(0),
        if text { W::LocalGet(3) } else { W::I32Const(1) },
    ]);
    Ok(())
}

// OutputStreamWriter's int, String and CharSequence overloads write through
// the encoder without invoking a subclass's char[] override.
fn char_range_target<R: Read + Seek>(
    class: u32,
    owner: Class,
    linker: &mut Linker<R>,
) -> Result<u32> {
    if owner != OutputStreamWriter {
        return writer(class, "write", CHAR_RANGE, linker);
    }
    Ok(linker
        .special_call(
            class,
            &MethodRef {
                class: owner.name().into(),
                name: "write".into(),
                descriptor: CHAR_RANGE.into(),
            },
            false,
        )?
        .0)
}

fn forward<R: Read + Seek>(
    class: u32,
    owner: Class,
    input: Input,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    let mut locals = Vec::new();
    code.push(W::LocalGet(0));
    match input {
        Input::Unit | Input::TextRange => {
            write_buffer(class, input, chars, linker, code)?;
            locals.push(PAYLOAD);
        }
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
            check_nonnull(1, "Cannot read the array length", "cbuf", linker, code);
            code.extend([
                W::LocalGet(1),
                W::I32Const(0),
                W::LocalGet(1),
                cast(chars),
                W::ArrayLen,
            ]);
        }
        Input::CharRange => unreachable!("direct character range method"),
    }
    code.push(W::Call(char_range_target(class, owner, linker)?));
    Ok(locals)
}

fn write_line<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(0),
        W::Call(super::instant::static_call(
            class,
            Builtin::System,
            "lineSeparator",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::Call(writer(class, "write", TEXT, linker)?),
    ]);
    Ok(())
}

fn append<R: Read + Seek>(
    class: u32,
    owner: Class,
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
        // Java 8 converted the subsequence directly. Later releases delegate
        // to the single-argument overload and propagate its return value.
        if linker.classes.target_release() > 8 {
            let descriptor = if owner == PrintWriter {
                PRINT_APPEND_SEQUENCE
            } else {
                APPEND_SEQUENCE
            };
            code.push(W::Call(call(
                class,
                Builtin::Writer(owner),
                "append",
                descriptor,
                linker,
            )?));
            return Ok(Vec::new());
        }
    }
    code.extend([W::Call(call(
        class,
        char_sequence,
        "toString",
        "()Ljava/lang/String;",
        linker,
    )?)]);
    if owner == OutputStreamWriter {
        let write = char_range_target(class, owner, linker)?;
        let chars = linker.classes.load("[C")?;
        code.extend([
            W::Call(call(class, Builtin::String, "toCharArray", "()[C", linker)?),
            W::LocalTee(1),
            W::I32Const(0),
            W::LocalGet(1),
            cast(chars),
            W::ArrayLen,
            W::Call(write),
        ]);
    } else {
        code.push(W::Call(writer(class, "write", TEXT, linker)?));
    }
    code.push(W::LocalGet(0));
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
    code.extend(get(class, OUT, 0));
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

fn servlet_write_text<R: Read + Seek>(
    class: u32,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    let buf = if range { 4 } else { 2 };
    if range {
        check_nonnull(
            1,
            r#"Cannot invoke "String.getChars(int, int, char[], int)""#,
            "str",
            linker,
            code,
        );
    } else {
        documents::nonnull(1, linker, code);
    }
    code.extend(standard::text(1, linker.runtime_string(), chars));
    code.push(W::LocalSet(buf));
    if range {
        code.extend([
            W::LocalGet(buf),
            cast(chars),
            W::ArrayLen,
            W::LocalGet(2),
            W::I32LtU,
            W::LocalGet(buf),
            cast(chars),
            W::ArrayLen,
            W::LocalGet(2),
            W::I32Sub,
            W::LocalGet(3),
            W::I32LtU,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::StringIndexOutOfBoundsException),
        ));
        code.push(W::End);
    }
    code.extend(get(class, OUT, 0));
    code.extend([W::LocalGet(buf), cast(chars)]);
    if range {
        code.extend([W::LocalGet(2), W::LocalGet(3)]);
    } else {
        code.extend([
            W::I32Const(0),
            W::LocalGet(buf),
            cast(chars),
            W::ArrayLen,
        ]);
    }
    code.push(W::Call(linker.import(Import::ServletWriteChars)));
    java_io_result(linker, code);
    Ok(vec![PAYLOAD])
}
