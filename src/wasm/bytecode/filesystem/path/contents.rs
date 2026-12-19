//! Whole-file reads and lazy line streams with Java provider delegation and resource cleanup.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{PUBLIC, STATIC},
    wasm::bytecode::{
        Body, collections, concat,
        documents::{self, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::Linker,
        nio, streams,
    },
};

use super::{Class, cast, channel, input};

const BYTES: &str = "(Ljava/nio/file/Path;)[B";
const LINES: &str = "(Ljava/nio/file/Path;)Ljava/util/List;";
const LINES_CHARSET: &str = "(Ljava/nio/file/Path;Ljava/nio/charset/Charset;)Ljava/util/List;";
const STREAM: &str = "(Ljava/nio/file/Path;)Ljava/util/stream/Stream;";
const STREAM_CHARSET: &str =
    "(Ljava/nio/file/Path;Ljava/nio/charset/Charset;)Ljava/util/stream/Stream;";
const TEXT: &str = "(Ljava/nio/file/Path;)Ljava/lang/String;";
const TEXT_CHARSET: &str = "(Ljava/nio/file/Path;Ljava/nio/charset/Charset;)Ljava/lang/String;";
const ARRAY_CHANNEL: &str =
    "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/nio/channels/SeekableByteChannel;";
const STRING: &str = "()Ljava/lang/String;";
const READ_BUFFER: &str = "([BII)I";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Bytes,
    Mismatch,
    Lines(bool),
    Stream(bool),
    Text(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Files, "readAllBytes", BYTES) => Self::Bytes,
        (Class::Files, "mismatch", "(Ljava/nio/file/Path;Ljava/nio/file/Path;)J") => Self::Mismatch,
        (Class::Files, "lines", STREAM | STREAM_CHARSET) => Self::Stream(descriptor == STREAM_CHARSET),
        (Class::Files, "readAllLines", LINES | LINES_CHARSET) => Self::Lines(descriptor == LINES_CHARSET),
        (Class::Files, "readString", TEXT | TEXT_CHARSET) => Self::Text(descriptor == TEXT_CHARSET),
    }

    pub(super) const ACCESS: u16 = PUBLIC | STATIC;

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Text(_) => 11,
            Self::Mismatch => 12,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Bytes => bytes(linker, &mut code)?,
            Self::Mismatch => mismatch(linker, &mut code)?,
            Self::Lines(charset) => lines(charset, false, linker, &mut code)?,
            Self::Stream(charset) => lines(charset, true, linker, &mut code)?,
            Self::Text(charset) => text(charset, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

// Compare bounded chunks through the paths' providers. The two cleanup
// scopes also cover failure while opening the second input.
fn mismatch<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SIZE: i32 = 8192;
    const LEFT: u32 = 2;
    const RIGHT: u32 = 3;
    const FIRST: u32 = 4;
    const SECOND: u32 = 5;
    const FAILURE: u32 = 6;
    const SUPPRESSED: u32 = 7;
    const LEFT_SIZE: u32 = 8;
    const RIGHT_SIZE: u32 = 9;
    const DIFFERENCE: u32 = 10;
    const OFFSET: u32 = 11;
    let files = Builtin::NioPath(Class::Files);
    let same = input::call(
        files,
        "isSameFile",
        "(Ljava/nio/file/Path;Ljava/nio/file/Path;)Z",
        linker,
    )?;
    let open = input::call(
        files,
        "newInputStream",
        "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/io/InputStream;",
        linker,
    )?;
    let read = virtual_call(Builtin::InputStream, "readNBytes", READ_BUFFER, linker)?;
    let compare = input::call(
        Builtin::Streams(streams::Class::Arrays),
        "mismatch",
        "([BII[BII)I",
        linker,
    )?;
    let array = linker.classes.load("[B")?;
    let options = linker.classes.load("[Ljava/nio/file/OpenOption;")?;
    let outer = Cleanup::new(FIRST, FAILURE, SUPPRESSED, Builtin::InputStream, linker)?;
    let inner = Cleanup::new(SECOND, FAILURE, SUPPRESSED, Builtin::InputStream, linker)?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(same),
        W::If(BlockType::Empty),
        W::I64Const(-1),
        W::Return,
        W::End,
    ]);
    for buffer in [LEFT, RIGHT] {
        code.extend([
            W::I32Const(SIZE),
            W::ArrayNewDefault(array),
            W::LocalSet(buffer),
        ]);
    }
    for (path, stream) in [(0, FIRST), (1, SECOND)] {
        code.extend([
            W::LocalGet(path),
            W::I32Const(0),
            W::ArrayNewDefault(options),
            W::Call(open),
            W::LocalSet(stream),
        ]);
        Cleanup::begin(code);
    }
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    for (stream, buffer, length) in [(FIRST, LEFT, LEFT_SIZE), (SECOND, RIGHT, RIGHT_SIZE)] {
        code.extend([
            W::LocalGet(stream),
            W::LocalGet(buffer),
            W::I32Const(0),
            W::I32Const(SIZE),
            W::Call(read),
            W::LocalSet(length),
        ]);
    }
    code.extend([
        W::LocalGet(LEFT),
        W::I32Const(0),
        W::LocalGet(LEFT_SIZE),
        W::LocalGet(RIGHT),
        W::I32Const(0),
        W::LocalGet(RIGHT_SIZE),
        W::Call(compare),
        W::LocalTee(DIFFERENCE),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::LocalGet(OFFSET),
        W::LocalGet(DIFFERENCE),
        W::I64ExtendI32U,
        W::I64Add,
        W::LocalSet(OFFSET),
        W::Br(2),
        W::End,
        W::LocalGet(LEFT_SIZE),
        W::I32Const(SIZE),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::I64Const(-1),
        W::LocalSet(OFFSET),
        W::Br(2),
        W::End,
        W::LocalGet(OFFSET),
        W::I64Const(i64::from(SIZE)),
        W::I64Add,
        W::LocalSet(OFFSET),
        W::Br(0),
        W::End,
        W::End,
    ]);
    inner.end(code);
    outer.end(code);
    code.push(W::LocalGet(OFFSET));
    let mut locals = vec![PAYLOAD; 6];
    locals.extend([ValType::I32; 3]);
    locals.push(ValType::I64);
    Ok(locals)
}

fn bytes<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CHANNEL: u32 = 1;
    const STREAM: u32 = 2;
    const BUFFER: u32 = 3;
    const STREAM_ERROR: u32 = 4;
    const CHANNEL_ERROR: u32 = 5;
    const SUPPRESSED: u32 = 6;
    const FILE_SIZE: u32 = 7;
    const CAPACITY: u32 = 8;
    const POSITION: u32 = 9;
    const COUNT: u32 = 10;

    let files = Builtin::NioPath(Class::Files);
    let seekable = Builtin::NioPath(Class::Channel(channel::Kind::Seekable));
    let wrapper = Builtin::NioPath(Class::Channel(channel::Kind::Adapters));
    let open = input::call(files, "newByteChannel", ARRAY_CHANNEL, linker)?;
    let wrap = input::call(
        wrapper,
        "newInputStream",
        "(Ljava/nio/channels/ReadableByteChannel;)Ljava/io/InputStream;",
        linker,
    )?;
    let size = virtual_call(seekable, "size", "()J", linker)?;
    let array = linker.classes.load("[B")?;
    let options = linker.classes.load("[Ljava/nio/file/OpenOption;")?;
    let read = virtual_call(Builtin::InputStream, "read", READ_BUFFER, linker)?;
    let next = virtual_call(Builtin::InputStream, "read", "()I", linker)?;
    let array_util = Builtin::Streams(streams::Class::Arrays);
    let copy = input::call(array_util, "copyOf", "([BI)[B", linker)?;
    let stream_cleanup = Cleanup::new(
        STREAM,
        STREAM_ERROR,
        SUPPRESSED,
        Builtin::InputStream,
        linker,
    )?;
    let channel_cleanup = Cleanup::new(CHANNEL, CHANNEL_ERROR, SUPPRESSED, seekable, linker)?;
    code.extend([
        W::LocalGet(0),
        W::I32Const(0),
        W::ArrayNewDefault(options),
        W::Call(open),
        W::LocalSet(CHANNEL),
    ]);
    Cleanup::begin(code);
    code.extend([W::LocalGet(CHANNEL), W::Call(wrap), W::LocalSet(STREAM)]);
    Cleanup::begin(code);
    channel::mark_stream_channel(CHANNEL, linker, code);
    code.extend([
        W::LocalGet(CHANNEL),
        W::Call(size),
        W::LocalTee(FILE_SIZE),
        W::I64Const(i64::from(i32::MAX)),
        W::I64GtS,
    ]);
    too_large(linker, code);
    code.extend([
        W::LocalGet(FILE_SIZE),
        W::I32WrapI64,
        W::LocalTee(CAPACITY),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NegativeArraySizeException),
    ));
    code.extend([
        W::End,
        W::LocalGet(CAPACITY),
        W::ArrayNewDefault(array),
        W::LocalSet(BUFFER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(STREAM),
        W::LocalGet(BUFFER),
        W::LocalGet(POSITION),
        W::LocalGet(CAPACITY),
        W::LocalGet(POSITION),
        W::I32Sub,
        W::Call(read),
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::I32LeS,
        W::BrIf(1),
        W::LocalGet(POSITION),
        W::LocalGet(COUNT),
        W::I32Add,
        W::LocalSet(POSITION),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(COUNT),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
        W::LocalGet(STREAM),
        W::Call(next),
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
        W::LocalGet(CAPACITY),
        W::I32Const(i32::MAX),
        W::I32Eq,
    ]);
    too_large(linker, code);
    grow_capacity(CAPACITY, code);
    code.extend([
        W::LocalGet(BUFFER),
        W::LocalGet(CAPACITY),
        W::Call(copy),
        W::LocalTee(BUFFER),
        cast(array),
        W::LocalGet(POSITION),
        W::LocalGet(COUNT),
        W::ArraySet(array),
        W::LocalGet(POSITION),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(POSITION),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(POSITION),
        W::LocalGet(CAPACITY),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(BUFFER),
        W::LocalGet(POSITION),
        W::Call(copy),
        W::LocalSet(BUFFER),
        W::End,
    ]);
    stream_cleanup.end(code);
    channel_cleanup.end(code);
    code.push(W::LocalGet(BUFFER));
    let mut locals = vec![PAYLOAD; 6];
    locals.extend([ValType::I64, ValType::I32, ValType::I32, ValType::I32]);
    Ok(locals)
}

fn grow_capacity(capacity: u32, code: &mut Vec<W<'static>>) {
    const SOFT_MAX: i32 = i32::MAX - 8;
    code.extend([
        W::LocalGet(capacity),
        W::I32Const(SOFT_MAX / 2),
        W::I32LeS,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(capacity),
        W::I32Const(2),
        W::I32Mul,
        W::Else,
        W::I32Const(SOFT_MAX),
        W::LocalGet(capacity),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(capacity),
        W::I32Const(SOFT_MAX),
        W::I32LtS,
        W::Select,
        W::End,
        W::LocalTee(capacity),
        W::I32Const(8192),
        W::LocalGet(capacity),
        W::I32Const(8192),
        W::I32GeS,
        W::Select,
        W::LocalSet(capacity),
    ]);
}

fn too_large<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    let message = concat::word("Required array size too large", linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::OutOfMemoryError),
        W::Call(message),
        code,
    );
    code.push(W::End);
}

fn lines<R: Read + Seek>(
    charset: bool,
    lazy: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let reader = 1 + u32::from(charset);
    let result = reader + 1;
    let line = result + 1;
    let text = Builtin::Document(documents::Class::BufferedReader);
    let descriptor = if charset {
        input::BUFFERED_CHARSET
    } else {
        input::BUFFERED
    };
    let open = input::call(
        Builtin::NioPath(Class::Files),
        "newBufferedReader",
        descriptor,
        linker,
    )?;
    code.push(W::LocalGet(0));
    if charset {
        code.push(W::LocalGet(1));
    }
    code.extend([W::Call(open), W::LocalSet(reader)]);
    if lazy {
        let stream = virtual_call(text, "lines", "()Ljava/util/stream/Stream;", linker)?;
        return super::directory::owned_stream(
            reader,
            [W::LocalGet(reader), W::Call(stream)],
            linker,
            code,
        );
    }
    let read = virtual_call(text, "readLine", STRING, linker)?;
    let list = Builtin::Collections(collections::Class::ArrayList);
    let (list_class, init) = input::construct(list, "()V", linker)?;
    let add = virtual_call(list, "add", "(Ljava/lang/Object;)Z", linker)?;
    let cleanup = Cleanup::new(reader, line + 1, line + 2, text, linker)?;
    Cleanup::begin(code);
    code.extend([
        W::StructNewDefault(list_class),
        W::LocalTee(result),
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(reader),
        W::Call(read),
        W::LocalTee(line),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(result),
        W::LocalGet(line),
        W::Call(add),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
    ]);
    cleanup.end(code);
    code.push(W::LocalGet(result));
    Ok(vec![PAYLOAD; 5])
}

fn text<R: Read + Seek>(
    charset: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = 1 + u32::from(charset);
    let read = input::call(
        Builtin::NioPath(Class::Files),
        "readAllBytes",
        BYTES,
        linker,
    )?;
    let charset_type = Builtin::Document(documents::Class::Charset);
    let decoder = Builtin::Nio(nio::Class::Decoder(nio::charset_decoder::Class::Decoder));
    let new_decoder = virtual_call(
        charset_type,
        "newDecoder",
        "()Ljava/nio/charset/CharsetDecoder;",
        linker,
    )?;
    let wrap = input::call(
        Builtin::Nio(nio::Class::ByteBuffer),
        "wrap",
        "([B)Ljava/nio/ByteBuffer;",
        linker,
    )?;
    let decode = virtual_call(
        decoder,
        "decode",
        "(Ljava/nio/ByteBuffer;)Ljava/nio/CharBuffer;",
        linker,
    )?;
    let string = virtual_call(
        Builtin::Nio(nio::Class::CharBuffer),
        "toString",
        STRING,
        linker,
    )?;
    nonnull(0, linker, code);
    if charset {
        nonnull(1, linker, code);
    }
    code.extend([W::LocalGet(0), W::Call(read), W::LocalSet(bytes)]);
    input::load_charset(charset, linker, code);
    code.extend([
        W::Call(new_decoder),
        W::LocalGet(bytes),
        W::Call(wrap),
        W::Call(decode),
        W::Call(string),
    ]);
    Ok(vec![PAYLOAD])
}

pub(in crate::wasm::bytecode) struct Cleanup {
    resource: u32,
    error: u32,
    suppressed: u32,
    close: u32,
    suppress: u32,
}

impl Cleanup {
    pub(in crate::wasm::bytecode) fn new<R: Read + Seek>(
        resource: u32,
        error: u32,
        suppressed: u32,
        kind: Builtin,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        Ok(Self {
            resource,
            error,
            suppressed,
            close: virtual_call(kind, "close", "()V", linker)?,
            suppress: virtual_call(
                Builtin::Throwable,
                "addSuppressed",
                "(Ljava/lang/Throwable;)V",
                linker,
            )?,
        })
    }

    pub(in crate::wasm::bytecode) fn begin(code: &mut Vec<W<'static>>) {
        code.push(W::Block(BlockType::Empty));
        exceptions::open_catch(code);
    }

    pub(in crate::wasm::bytecode) fn end(&self, code: &mut Vec<W<'static>>) {
        code.push(W::Br(2));
        exceptions::close_catch(code);
        code.extend([W::LocalSet(self.error), W::Block(BlockType::Empty)]);
        exceptions::open_catch(code);
        self.close(code);
        code.push(W::Br(2));
        exceptions::close_catch(code);
        code.extend([
            W::LocalSet(self.suppressed),
            W::LocalGet(self.error),
            W::LocalGet(self.suppressed),
            W::Call(self.suppress),
            W::End,
            W::LocalGet(self.error),
            W::Throw(TAG),
            W::End,
        ]);
        self.close(code);
    }

    fn close(&self, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(self.resource),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(self.resource),
            W::Call(self.close),
            W::End,
        ]);
    }
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    if owner != Class::Files.name() {
        return None;
    }
    Method::operation(Class::Files, name, descriptor).map(|_| &["java/io/IOException"][..])
}

pub(super) fn signature(owner: &str, name: &str, descriptor: &str) -> Option<&'static str> {
    match (owner, name, descriptor) {
        ("java/nio/file/Files", "lines", STREAM) => {
            Some("(Ljava/nio/file/Path;)Ljava/util/stream/Stream<Ljava/lang/String;>;")
        }
        ("java/nio/file/Files", "lines", STREAM_CHARSET) => Some(
            "(Ljava/nio/file/Path;Ljava/nio/charset/Charset;)Ljava/util/stream/Stream<Ljava/lang/String;>;",
        ),
        ("java/nio/file/Files", "readAllLines", LINES) => {
            Some("(Ljava/nio/file/Path;)Ljava/util/List<Ljava/lang/String;>;")
        }
        ("java/nio/file/Files", "readAllLines", LINES_CHARSET) => Some(
            "(Ljava/nio/file/Path;Ljava/nio/charset/Charset;)Ljava/util/List<Ljava/lang/String;>;",
        ),
        _ => None,
    }
}
