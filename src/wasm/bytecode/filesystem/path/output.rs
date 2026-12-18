//! File output operations and their Java stream wrappers.

mod text;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{MethodRef, PUBLIC, STATIC, VARARGS},
    wasm::{
        archive_runtime::{Import, filesystem::output as abi},
        bytecode::{
            Body, collections, concat,
            documents::{field, nonnull, throw, virtual_call},
            exceptions::{self, Builtin, PAYLOAD, TAG, io},
            link::{Linker, NULL_REF},
            writers,
        },
    },
};

use super::{Class, Layout, cast, channel, contents::Cleanup, input, system::EXTERN};

const OPTIONS: &str = "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/io/OutputStream;";
const WRITE_BYTES: &str = "(Ljava/nio/file/Path;[B[Ljava/nio/file/OpenOption;)Ljava/nio/file/Path;";
const WRITE_TEXT: &str =
    "(Ljava/nio/file/Path;Ljava/lang/CharSequence;[Ljava/nio/file/OpenOption;)Ljava/nio/file/Path;";
const WRITE_TEXT_CHARSET: &str = "(Ljava/nio/file/Path;Ljava/lang/CharSequence;Ljava/nio/charset/Charset;[Ljava/nio/file/OpenOption;)Ljava/nio/file/Path;";
const WRITE_LINES: &str =
    "(Ljava/nio/file/Path;Ljava/lang/Iterable;[Ljava/nio/file/OpenOption;)Ljava/nio/file/Path;";
const WRITE_LINES_CHARSET: &str = "(Ljava/nio/file/Path;Ljava/lang/Iterable;Ljava/nio/charset/Charset;[Ljava/nio/file/OpenOption;)Ljava/nio/file/Path;";
const BUFFER: &str = "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/io/BufferedWriter;";
const BUFFER_CHARSET: &str = "(Ljava/nio/file/Path;Ljava/nio/charset/Charset;[Ljava/nio/file/OpenOption;)Ljava/io/BufferedWriter;";
const WRITE_RANGE: &str = "([BII)V";
const BUFFER_SIZE: i32 = 8192;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Stream,
    Bytes,
    Text(bool),
    Lines(bool),
    Buffer(bool),
    Open,
    ProviderStream,
    Write(WriteInput),
    Close,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum WriteInput {
    Byte,
    Range,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Files, "newOutputStream", OPTIONS) => Self::Stream,
        (Class::Files, "write", WRITE_BYTES) => Self::Bytes,
        (Class::Files, "write", WRITE_LINES | WRITE_LINES_CHARSET) => Self::Lines(descriptor == WRITE_LINES_CHARSET),
        (Class::Files, "writeString", WRITE_TEXT | WRITE_TEXT_CHARSET) => Self::Text(descriptor == WRITE_TEXT_CHARSET),
        (Class::Files, "newBufferedWriter", BUFFER) => Self::Buffer(false),
        (Class::Files, "newBufferedWriter", BUFFER_CHARSET) => Self::Buffer(true),
        (Class::Provider, "newOutputStream", OPTIONS) => Self::ProviderStream,
        (Class::WasiProvider, "newOutputStream", OPTIONS) => Self::Open,
        (Class::WasiOutput, "write", "(I)V") => Self::Write(WriteInput::Byte),
        (Class::WasiOutput, "write", "([BII)V") => Self::Write(WriteInput::Range),
        (Class::WasiOutput, "close", "()V") => Self::Close,
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Stream | Self::Bytes | Self::Lines(_) | Self::Text(_) | Self::Buffer(_) => {
                    STATIC | VARARGS
                }
                Self::Open | Self::ProviderStream => VARARGS,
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
                channel::provider_for(0, linker, &mut code)?;
                let stream = virtual_call(
                    Builtin::NioPath(Class::Provider),
                    "newOutputStream",
                    OPTIONS,
                    linker,
                )?;
                code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(stream)]);
                Vec::new()
            }
            Self::Bytes => {
                nonnull(1, linker, &mut code);
                code.extend([
                    W::LocalGet(1),
                    cast(linker.classes.load("[B")?),
                    W::ArrayLen,
                    W::LocalSet(4),
                ]);
                write_range(1, 2, 3, linker, &mut code)?
            }
            Self::Text(charset) => text::write(charset, linker, &mut code)?,
            Self::Lines(charset) => text::lines(charset, linker, &mut code)?,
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
            Self::Open if linker.classes.target_release() == 8 => {
                provider_stream(linker, &mut code)?
            }
            Self::Open => open(1, 2, 3, OpenKind::Stream, linker, &mut code)?,
            Self::ProviderStream => provider_stream(linker, &mut code)?,
            Self::Write(input) => {
                write(input, linker, &mut code)?;
                vec![ValType::I32]
            }
            Self::Close => {
                let stream = linker
                    .classes
                    .load_builtin(Builtin::NioPath(Class::WasiOutput));
                field(stream, 0, 0, &mut code);
                code.extend([
                    W::RefAsNonNull,
                    W::Call(linker.import(Import::NioOutputClose)),
                ]);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

// The SPI default opens a channel through the receiver. Preserve provider-specific
// options, including those unknown to the WASI filesystem.
fn provider_stream<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SET: u32 = 3;
    const INDEX: u32 = 4;
    const COUNT: u32 = 5;
    const OPTION: u32 = 6;
    let standard = Builtin::NioPath(Class::StandardOpenOption);
    let write = linker.object_constant(standard, "WRITE");
    let create = linker.object_constant(standard, "CREATE");
    let truncate = linker.object_constant(standard, "TRUNCATE_EXISTING");
    let read = linker.object_constant(standard, "READ");
    let mutable = Builtin::Collections(collections::Class::HashSet);
    let (class, init) = input::construct(mutable, "()V", linker)?;
    let add = virtual_call(mutable, "add", "(Ljava/lang/Object;)Z", linker)?;
    nonnull(2, linker, code);
    let array = linker.classes.load("[Ljava/nio/file/OpenOption;")?;
    code.extend([
        W::Call(linker.initialize(write.owner)),
        W::LocalGet(2),
        cast(array),
        W::ArrayLen,
        W::LocalTee(COUNT),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    if linker.classes.target_release() >= 9 {
        let factory =
            linker.call(
                0,
                &MethodRef {
                    class: "java/util/Set".into(),
                    name: "of".into(),
                    descriptor:
                        "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Set;"
                            .into(),
                },
                true,
            )?;
        code.extend([
            W::GlobalGet(create.index),
            W::GlobalGet(truncate.index),
            W::GlobalGet(write.index),
            W::Call(factory),
            W::LocalSet(SET),
        ]);
    } else {
        code.extend([W::StructNewDefault(class), W::LocalTee(SET), W::Call(init)]);
        for option in [create.index, truncate.index, write.index] {
            code.extend([
                W::LocalGet(SET),
                W::GlobalGet(option),
                W::Call(add),
                W::Drop,
            ]);
        }
    }
    code.extend([
        W::Else,
        W::StructNewDefault(class),
        W::LocalTee(SET),
        W::Call(init),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalTee(OPTION),
        W::GlobalGet(read.index),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    throw_message(
        Builtin::IllegalArgumentException,
        "READ not allowed",
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(SET),
        W::LocalGet(OPTION),
        W::Call(add),
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(INDEX),
        W::LocalGet(COUNT),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::LocalGet(SET),
        W::GlobalGet(write.index),
        W::Call(add),
        W::Drop,
        W::End,
    ]);
    let open = virtual_call(
        Builtin::NioPath(Class::Provider),
        "newByteChannel",
        input::CHANNEL_SET,
        linker,
    )?;
    let wrap = input::call(
        Builtin::NioPath(Class::Channel(channel::Kind::Adapters)),
        "newOutputStream",
        "(Ljava/nio/channels/WritableByteChannel;)Ljava/io/OutputStream;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(SET),
        W::I32Const(0),
        W::ArrayNewDefault(
            linker
                .classes
                .load("[Ljava/nio/file/attribute/FileAttribute;")?,
        ),
        W::Call(open),
        W::LocalSet(OPTION),
    ]);
    channel::mark_stream_channel(OPTION, linker, code);
    code.extend([W::LocalGet(OPTION), W::Call(wrap)]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD])
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    if owner == Class::Provider.name() && name == "newOutputStream" && descriptor == OPTIONS {
        return Some(&["java/io/IOException"]);
    }
    if owner != Class::Files.name() {
        return None;
    }
    Method::operation(Class::Files, name, descriptor).map(|_| &["java/io/IOException"][..])
}

pub(super) fn signature(owner: &str, name: &str, descriptor: &str) -> Option<&'static str> {
    match (owner, name, descriptor) {
        ("java/nio/file/Files", "write", WRITE_LINES) => Some(
            "(Ljava/nio/file/Path;Ljava/lang/Iterable<+Ljava/lang/CharSequence;>;[Ljava/nio/file/OpenOption;)Ljava/nio/file/Path;",
        ),
        ("java/nio/file/Files", "write", WRITE_LINES_CHARSET) => Some(
            "(Ljava/nio/file/Path;Ljava/lang/Iterable<+Ljava/lang/CharSequence;>;Ljava/nio/charset/Charset;[Ljava/nio/file/OpenOption;)Ljava/nio/file/Path;",
        ),
        _ => None,
    }
}

// The caller initializes two consecutive locals (offset, exclusive end).
// Stream the selected byte window in bounded chunks. The backing array
// may be larger than the encoded payload, even when its offset is zero.
fn write_range<R: Read + Seek>(
    bytes: u32,
    options: u32,
    offset: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let [end, stream, primary, suppressed, count] = std::array::from_fn(|i| offset + 1 + i as u32);
    let open = input::call(
        Builtin::NioPath(Class::Files),
        "newOutputStream",
        OPTIONS,
        linker,
    )?;
    let write = virtual_call(Builtin::OutputStream, "write", WRITE_RANGE, linker)?;
    let cleanup = Cleanup::new(stream, primary, suppressed, Builtin::OutputStream, linker)?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(options),
        W::Call(open),
        W::LocalSet(stream),
    ]);
    Cleanup::begin(code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(offset),
        W::LocalGet(end),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(end),
        W::LocalGet(offset),
        W::I32Sub,
        W::LocalTee(count),
        W::I32Const(BUFFER_SIZE),
        W::LocalGet(count),
        W::I32Const(BUFFER_SIZE),
        W::I32LtU,
        W::Select,
        W::LocalSet(count),
        W::LocalGet(stream),
        W::LocalGet(bytes),
        W::LocalGet(offset),
        W::LocalGet(count),
        W::Call(write),
        W::LocalGet(offset),
        W::LocalGet(count),
        W::I32Add,
        W::LocalSet(offset),
        W::Br(0),
        W::End,
        W::End,
    ]);
    cleanup.end(code);
    code.push(W::LocalGet(0));
    Ok(vec![
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

// Consume a UTF-16 filename and open flags, reporting java.io's FileNotFoundException.
pub(super) fn open_legacy_name<R: Read + Seek>(
    filename: u32,
    handle: u32,
    status: u32,
    reason: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let string = linker.runtime_string();
    code.extend([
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
}

pub(super) fn open_native_channel<R: Read + Seek>(
    path: u32,
    options: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    open(path, options, scratch, OpenKind::FileChannel, linker, code)
}

pub(super) fn open_async_file<R: Read + Seek>(
    path: u32,
    options: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    open(
        path,
        options,
        scratch,
        OpenKind::AsyncFileChannel,
        linker,
        code,
    )
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum OpenKind {
    Stream,
    FileChannel,
    AsyncFileChannel,
}

impl OpenKind {
    fn native(self) -> bool {
        matches!(self, Self::FileChannel | Self::AsyncFileChannel)
    }
}

fn open<R: Read + Seek>(
    path: u32,
    options: u32,
    scratch: u32,
    kind: OpenKind,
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
    read_options(options, index, flags, option, count, kind, linker, code)?;
    if kind == OpenKind::AsyncFileChannel {
        code.extend([
            W::LocalGet(flags),
            W::I32Const(abi::APPEND),
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        throw_message(
            Builtin::UnsupportedOperationException,
            "APPEND not allowed",
            linker,
            code,
        );
        code.push(W::End);
    }
    if kind != OpenKind::Stream {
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

    if kind.native() {
        code.extend([
            W::LocalGet(flags),
            W::I32Const(abi::WRITE | abi::APPEND),
            W::I32And,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(flags),
            W::I32Const(abi::READ),
            W::I32Or,
            W::LocalSet(flags),
            W::End,
        ]);
    }
    layout.path_units(path, code);
    code.push(W::LocalGet(flags));
    let marker = match kind {
        OpenKind::Stream => 0,
        OpenKind::FileChannel | OpenKind::AsyncFileChannel => abi::NATIVE_CHANNEL,
    };
    if marker != 0 {
        code.extend([W::I32Const(marker), W::I32Or]);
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

    let stream = if kind.native() {
        code.extend([W::I32Const(0), W::LocalGet(flags)]);
        Class::Channel(channel::Kind::WasiFile)
    } else {
        Class::WasiOutput
    };
    let stream = linker.builtin_instance(Builtin::NioPath(stream));
    code.extend([W::LocalGet(handle), W::RefAsNonNull]);
    if kind.native() {
        code.push(W::RefNull(NULL_REF));
    }
    code.push(W::StructNew(stream));
    let mut locals = vec![
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        EXTERN,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ];
    if kind.native() {
        locals.push(PAYLOAD);
    }
    Ok(locals)
}

fn read_options<R: Read + Seek>(
    options: u32,
    index: u32,
    flags: u32,
    option: u32,
    count: u32,
    kind: OpenKind,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let standard = linker
        .classes
        .load_builtin(Builtin::NioPath(Class::StandardOpenOption));
    let link = linker
        .classes
        .load_builtin(Builtin::NioPath(Class::LinkOption));
    let enumeration = linker.classes.load_builtin(Builtin::Enum);
    nonnull(options, linker, code);
    if kind.native() {
        let iterator = index + 8;
        let set = Builtin::Collections(collections::Class::Set);
        let cursor = Builtin::Collections(collections::Class::Iterator);
        code.extend([
            W::LocalGet(options),
            W::Call(virtual_call(
                set,
                "iterator",
                "()Ljava/util/Iterator;",
                linker,
            )?),
            W::LocalSet(iterator),
        ]);
        nonnull(iterator, linker, code);
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(iterator),
            W::Call(virtual_call(cursor, "hasNext", "()Z", linker)?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(iterator),
            W::Call(virtual_call(
                cursor,
                "next",
                "()Ljava/lang/Object;",
                linker,
            )?),
            W::LocalSet(option),
        ]);
    } else {
        let array = linker.classes.load("[Ljava/nio/file/OpenOption;")?;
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
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(index),
        ]);
    }
    nonnull(option, linker, code);
    code.extend([
        W::LocalGet(flags),
        W::LocalGet(option),
        W::RefTestNonNull(HeapType::Concrete(standard)),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    if kind == OpenKind::Stream {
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
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn write<R: Read + Seek>(
    input: WriteInput,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let stream = linker
        .classes
        .load_builtin(Builtin::NioPath(Class::WasiOutput));
    match input {
        WriteInput::Range => {
            let bytes = linker.classes.load("[B")?;
            nonnull(1, linker, code);
            writers::check_range(1, 2, 3, bytes, linker, code);
            field(stream, 0, 0, code);
            code.extend([
                W::RefAsNonNull,
                W::LocalGet(1),
                cast(bytes),
                W::LocalGet(2),
                W::LocalGet(3),
            ]);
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
    throw(Builtin::IoException(io::Class::ClosedChannel), linker, code);
    code.extend([
        W::End,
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
    throw(Builtin::IOException, linker, code);
    Ok(())
}

pub(super) fn throw_message<R: Read + Seek>(
    kind: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let text = concat::word(message, linker);
    if kind == Builtin::Crypto(crate::wasm::bytecode::crypto::Class::SocketTimeout) {
        exceptions::throw_with_field(
            linker.exception(kind),
            W::RefNull(NULL_REF),
            W::Call(text),
            |c| c.push(W::I32Const(0)),
            code,
        );
    } else {
        exceptions::throw_new_with_message(linker.exception(kind), W::Call(text), code);
    }
}
