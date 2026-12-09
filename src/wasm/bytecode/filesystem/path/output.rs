//! File output operations and their Java stream wrappers.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{MethodRef, PUBLIC, STATIC, VARARGS},
    wasm::{
        archive_runtime::{Import, filesystem::output as abi},
        bytecode::{
            Body, concat,
            documents::{field, nonnull, throw, virtual_call},
            exceptions::{self, Builtin, PAYLOAD, TAG, io},
            link::{Linker, NULL_REF},
            writers,
        },
    },
};

use super::{Class, Layout, cast, system::EXTERN};

const OPTIONS: &str = "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/io/OutputStream;";
const FILE_SYSTEM: &str = "()Ljava/nio/file/FileSystem;";
const PROVIDER: &str = "()Ljava/nio/file/spi/FileSystemProvider;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Stream,
    Buffer(bool),
    Open,
    Unsupported,
    Write(WriteInput),
    Close,
    FileInit { file: bool, append: bool },
    FileWrite(WriteInput),
    FileClose,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum WriteInput {
    Byte,
    Range,
    Whole,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Files, "newOutputStream", OPTIONS) => Self::Stream,
        (Class::Files, "newBufferedWriter", "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/io/BufferedWriter;") => Self::Buffer(false),
        (Class::Files, "newBufferedWriter", "(Ljava/nio/file/Path;Ljava/nio/charset/Charset;[Ljava/nio/file/OpenOption;)Ljava/io/BufferedWriter;") => Self::Buffer(true),
        (Class::Provider, "newOutputStream", OPTIONS) => Self::Unsupported,
        (Class::WasiProvider, "newOutputStream", OPTIONS) => Self::Open,
        (Class::WasiOutput, "write", "(I)V") => Self::Write(WriteInput::Byte),
        (Class::WasiOutput, "write", "([BII)V") => Self::Write(WriteInput::Range),
        (Class::WasiOutput, "close", "()V") => Self::Close,
        (Class::FileOutput, "<init>", "(Ljava/lang/String;)V") => Self::FileInit { file: false, append: false },
        (Class::FileOutput, "<init>", "(Ljava/lang/String;Z)V") => Self::FileInit { file: false, append: true },
        (Class::FileOutput, "<init>", "(Ljava/io/File;)V") => Self::FileInit { file: true, append: false },
        (Class::FileOutput, "<init>", "(Ljava/io/File;Z)V") => Self::FileInit { file: true, append: true },
        (Class::FileOutput, "write", "(I)V") => Self::FileWrite(WriteInput::Byte),
        (Class::FileOutput, "write", "([BII)V") => Self::FileWrite(WriteInput::Range),
        (Class::FileOutput, "write", "([B)V") => Self::FileWrite(WriteInput::Whole),
        (Class::FileOutput, "close", "()V") => Self::FileClose,
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Stream | Self::Buffer(_) => STATIC | VARARGS,
                Self::Open | Self::Unsupported => VARARGS,
                _ => 0,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Stream => {
                let fs = virtual_call(
                    Builtin::NioPath(Class::Path),
                    "getFileSystem",
                    FILE_SYSTEM,
                    linker,
                )?;
                let provider = virtual_call(
                    Builtin::NioPath(Class::FileSystem),
                    "provider",
                    PROVIDER,
                    linker,
                )?;
                let stream = virtual_call(
                    Builtin::NioPath(Class::Provider),
                    "newOutputStream",
                    OPTIONS,
                    linker,
                )?;
                nonnull(0, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::Call(fs),
                    W::Call(provider),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(stream),
                ]);
                Vec::new()
            }
            Self::Buffer(charset) => {
                let class = linker.classes.load_builtin(Builtin::NioPath(Class::Files));
                let stream = linker.call(
                    class,
                    &MethodRef {
                        class: Class::Files.name().into(),
                        name: "newOutputStream".into(),
                        descriptor: OPTIONS.into(),
                    },
                    false,
                )?;
                let charset = charset.then_some(1);
                writers::buffered_file(
                    charset,
                    if charset.is_some() { 2 } else { 1 },
                    stream,
                    linker,
                    &mut code,
                )?
            }
            Self::Open => open(1, 2, 3, false, linker, &mut code)?,
            Self::Unsupported => {
                throw(Builtin::UnsupportedOperationException, linker, &mut code);
                Vec::new()
            }
            Self::Write(input) | Self::FileWrite(input) => {
                write(input, matches!(self, Self::FileWrite(_)), linker, &mut code)?;
                vec![ValType::I32]
            }
            Self::Close | Self::FileClose => {
                let kind = if matches!(self, Self::FileClose) {
                    Class::FileOutput
                } else {
                    Class::WasiOutput
                };
                let stream = linker.classes.load_builtin(Builtin::NioPath(kind));
                field(stream, 0, 0, &mut code);
                code.extend([
                    W::RefAsNonNull,
                    W::Call(linker.import(Import::NioOutputClose)),
                ]);
                Vec::new()
            }
            Self::FileInit { file, append } => open_file(file, append, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn open_file<R: Read + Seek>(
    file: bool,
    append: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let filename = 2 + u32::from(append);
    let (handle, status, reason) = (filename + 1, filename + 2, filename + 3);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    nonnull(1, linker, code);
    code.push(W::LocalGet(1));
    if file {
        let path = virtual_call(Builtin::File, "getPath", "()Ljava/lang/String;", linker)?;
        code.push(W::Call(path));
    }
    code.push(W::LocalSet(filename));
    nonnull(filename, linker, code);
    code.extend(crate::wasm::bytecode::standard::text(
        filename, string, chars,
    ));
    if append {
        code.extend([
            W::I32Const(abi::APPEND),
            W::I32Const(abi::TRUNCATE),
            W::LocalGet(2),
            W::Select,
        ]);
    } else {
        code.push(W::I32Const(abi::TRUNCATE));
    }
    code.extend([
        W::I32Const(abi::CREATE | abi::FILE_OUTPUT_STREAM),
        W::I32Or,
        W::Call(linker.import(Import::NioOutputOpen)),
        W::LocalSet(reason),
        W::LocalSet(status),
        W::LocalSet(handle),
        W::LocalGet(status),
        W::If(BlockType::Empty),
        W::LocalGet(status),
        W::I32Const(abi::INVALID_PATH),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("Invalid file path", linker)),
        W::Else,
        W::LocalGet(filename),
        W::Call(concat::word(" (", linker)),
        W::LocalGet(reason),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("Input/output error", linker)),
        W::Else,
        W::LocalGet(reason),
        W::StructNew(string),
        W::End,
        W::Call(concat::word(")", linker)),
        W::Call(linker.concatenate_strings(4)),
        W::End,
        W::LocalSet(reason),
    ]);
    let error = linker.exception(Builtin::FileNotFoundException);
    code.extend(exceptions::new_throwable(
        error,
        W::RefNull(NULL_REF),
        W::LocalGet(reason),
        false,
    ));
    code.extend([W::Throw(TAG), W::End]);
    let stream = linker
        .classes
        .load_builtin(Builtin::NioPath(Class::FileOutput));
    code.extend([
        W::LocalGet(0),
        cast(stream),
        W::LocalGet(handle),
        W::StructSet {
            struct_type_index: stream,
            field_index: 0,
        },
    ]);
    Ok(vec![PAYLOAD, EXTERN, ValType::I32, PAYLOAD])
}

pub(in crate::wasm::bytecode) fn open_file_channel<R: Read + Seek>(
    path: u32,
    options: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    open(path, options, scratch, true, linker, code)
}

fn open<R: Read + Seek>(
    path: u32,
    options: u32,
    scratch: u32,
    channel: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let layout = Layout::new(linker)?;
    let [
        index,
        flags,
        option,
        count,
        handle,
        status,
        reason,
        exception,
    ] = std::array::from_fn(|offset| scratch + offset as u32);
    nonnull(path, linker, code);
    code.extend([
        W::LocalGet(path),
        W::RefTestNonNull(HeapType::Concrete(layout.path)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::NioPath(Class::ProviderMismatch), linker, code);
    code.push(W::End);
    read_options(options, index, flags, option, count, channel, linker, code)?;
    if channel {
        code.extend([
            W::LocalGet(flags),
            W::I32Const(abi::READ | abi::APPEND),
            W::I32And,
            W::I32Const(abi::READ | abi::APPEND),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        throw_message(
            Builtin::IllegalArgumentException,
            "READ + APPEND not allowed",
            linker,
            code,
        );
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(flags),
        W::I32Const(abi::APPEND | abi::TRUNCATE),
        W::I32And,
        W::I32Const(abi::APPEND | abi::TRUNCATE),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw_message(
        Builtin::IllegalArgumentException,
        "APPEND + TRUNCATE_EXISTING not allowed",
        linker,
        code,
    );
    code.push(W::End);

    layout.path_units(path, code);
    code.push(W::LocalGet(flags));
    if channel {
        code.extend([W::I32Const(abi::FILE_CHANNEL), W::I32Or]);
    }
    code.extend([
        W::Call(linker.import(Import::NioOutputOpen)),
        W::LocalSet(reason),
        W::LocalSet(status),
        W::LocalSet(handle),
    ]);
    for (condition, kind) in [
        (abi::MISSING, io::Class::NoSuchFile),
        (abi::EXISTS, io::Class::AlreadyExists),
        (abi::DENIED, io::Class::AccessDenied),
        (abi::FILESYSTEM, io::Class::FileSystem),
    ] {
        code.extend([
            W::LocalGet(status),
            W::I32Const(condition),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        let builtin = Builtin::IoException(kind);
        let class = linker.exception(builtin);
        let descriptor = if kind == io::Class::FileSystem {
            io::FILES_REASON
        } else {
            io::SINGLE_FILE
        };
        let init = linker
            .construct(
                class,
                &MethodRef {
                    class: builtin.name().into(),
                    name: "<init>".into(),
                    descriptor: descriptor.into(),
                },
                class,
                class,
            )?
            .expect("filesystem exception constructor");
        code.extend([W::StructNewDefault(class), W::LocalTee(exception)]);
        code.extend(super::field(layout.path, path, 0));
        if kind == io::Class::FileSystem {
            code.extend([
                W::RefNull(NULL_REF),
                W::LocalGet(reason),
                cast(layout.chars),
                W::StructNew(layout.string),
            ]);
        }
        code.extend([W::Call(init), W::LocalGet(exception), W::Throw(TAG), W::End]);
    }
    code.extend([
        W::LocalGet(status),
        W::I32Const(abi::IO),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::LocalGet(reason),
        cast(layout.chars),
        W::StructNew(layout.string),
        W::I32Const(1),
        W::RefNull(NULL_REF),
        W::StructNew(linker.exception(Builtin::IOException)),
        W::Throw(TAG),
        W::End,
    ]);

    let stream = linker.builtin_instance(Builtin::NioPath(Class::WasiOutput));
    code.extend([W::LocalGet(handle), W::RefAsNonNull, W::StructNew(stream)]);
    Ok(vec![
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        EXTERN,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn read_options<R: Read + Seek>(
    options: u32,
    index: u32,
    flags: u32,
    option: u32,
    count: u32,
    allow_read: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[Ljava/nio/file/OpenOption;")?;
    let standard = linker
        .classes
        .load_builtin(Builtin::NioPath(Class::StandardOpenOption));
    let link = linker
        .classes
        .load_builtin(Builtin::NioPath(Class::LinkOption));
    let enumeration = linker.classes.load_builtin(Builtin::Enum);
    nonnull(options, linker, code);
    code.extend([
        W::LocalGet(options),
        cast(array),
        W::ArrayLen,
        W::LocalSet(count),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(count),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(options),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalSet(option),
    ]);
    nonnull(option, linker, code);
    code.extend([
        W::LocalGet(flags),
        W::LocalGet(option),
        W::RefTestNonNull(HeapType::Concrete(standard)),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    if !allow_read {
        field(enumeration, 1, option, code);
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        throw_message(
            Builtin::IllegalArgumentException,
            "READ not allowed",
            linker,
            code,
        );
        code.push(W::End);
    }
    code.push(W::I32Const(1));
    field(enumeration, 1, option, code);
    code.extend([
        W::I32Shl,
        W::Else,
        W::LocalGet(option),
        W::RefTestNonNull(HeapType::Concrete(link)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::UnsupportedOperationException, linker, code);
    code.extend([
        W::End,
        W::I32Const(abi::NOFOLLOW),
        W::End,
        W::I32Or,
        W::LocalSet(flags),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn write<R: Read + Seek>(
    input: WriteInput,
    legacy: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let kind = if legacy {
        Class::FileOutput
    } else {
        Class::WasiOutput
    };
    let stream = linker.classes.load_builtin(Builtin::NioPath(kind));
    match input {
        WriteInput::Range | WriteInput::Whole => {
            let bytes = linker.classes.load("[B")?;
            nonnull(1, linker, code);
            if matches!(input, WriteInput::Range) {
                writers::check_range(1, 2, 3, bytes, linker, code);
            }
            field(stream, 0, 0, code);
            code.extend([W::RefAsNonNull, W::LocalGet(1), cast(bytes)]);
            if matches!(input, WriteInput::Range) {
                code.extend([W::LocalGet(2), W::LocalGet(3)]);
            } else {
                code.extend([W::I32Const(0), W::LocalGet(1), cast(bytes), W::ArrayLen]);
            }
        }
        WriteInput::Byte => {
            field(stream, 0, 0, code);
            code.extend([
                W::RefAsNonNull,
                W::RefNull(crate::wasm::bytecode::arrays::ARRAY_HEAP),
                W::LocalGet(1),
                W::I32Const(0),
            ]);
        }
    }
    let status = if matches!(input, WriteInput::Range) {
        4
    } else {
        2
    };
    code.extend([
        W::Call(linker.import(Import::NioOutputWrite)),
        W::LocalTee(status),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(status),
        W::I32Const(abi::CLOSED),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    if legacy {
        throw_message(Builtin::IOException, "Stream Closed", linker, code);
    } else {
        throw(Builtin::IoException(io::Class::ClosedChannel), linker, code);
    }
    code.push(W::End);
    if !legacy {
        code.extend([
            W::LocalGet(status),
            W::I32Const(abi::NON_WRITABLE),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        throw(
            Builtin::IoException(io::Class::NonWritableChannel),
            linker,
            code,
        );
        code.push(W::End);
    }
    throw(Builtin::IOException, linker, code);
    Ok(())
}

fn throw_message<R: Read + Seek>(
    kind: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let text = concat::word(message, linker);
    code.extend(exceptions::new_throwable(
        linker.exception(kind),
        W::RefNull(NULL_REF),
        W::Call(text),
        true,
    ));
    code.push(W::Throw(TAG));
}
