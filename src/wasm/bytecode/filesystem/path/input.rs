//! File input and buffered character readers over the path's provider.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, MethodRef, PUBLIC, STATIC, VARARGS},
    wasm::bytecode::{
        Body, concat,
        documents::{self, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
    },
};

use super::{Class, cast, channel};

const OPTIONS: &str = "[Ljava/nio/file/OpenOption;";
const INPUT: &str = "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/io/InputStream;";
pub(super) const BUFFERED: &str = "(Ljava/nio/file/Path;)Ljava/io/BufferedReader;";
pub(super) const BUFFERED_CHARSET: &str =
    "(Ljava/nio/file/Path;Ljava/nio/charset/Charset;)Ljava/io/BufferedReader;";
const CHANNEL_ARRAY: &str =
    "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/nio/channels/SeekableByteChannel;";
pub(super) const CHANNEL_SET: &str = "(Ljava/nio/file/Path;Ljava/util/Set;[Ljava/nio/file/attribute/FileAttribute;)Ljava/nio/channels/SeekableByteChannel;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Input,
    ProviderInput,
    Buffered(bool),
    Channel(bool),
    AbstractChannel,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Files, "newInputStream", INPUT) => Self::Input,
        (Class::Provider, "newInputStream", INPUT) => Self::ProviderInput,
        (Class::Files, "newBufferedReader", BUFFERED | BUFFERED_CHARSET) => Self::Buffered(descriptor == BUFFERED_CHARSET),
        (Class::Files, "newByteChannel", CHANNEL_ARRAY | CHANNEL_SET) => Self::Channel(descriptor == CHANNEL_SET),
        (Class::Provider, "newByteChannel", CHANNEL_SET) => Self::AbstractChannel,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Input | Self::Channel(_) => STATIC | VARARGS,
                Self::ProviderInput => VARARGS,
                Self::Buffered(_) => STATIC,
                Self::AbstractChannel => ABSTRACT | VARARGS,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Input => {
                channel::provider_for(0, linker, &mut code)?;
                let open = virtual_call(
                    Builtin::NioPath(Class::Provider),
                    "newInputStream",
                    INPUT,
                    linker,
                )?;
                code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(open)]);
                Vec::new()
            }
            Self::ProviderInput => provider_input(linker, &mut code)?,
            Self::Buffered(charset) => buffered(charset, linker, &mut code)?,
            Self::Channel(true) => {
                channel::provider_open("newByteChannel", CHANNEL_SET, linker, &mut code)?;
                Vec::new()
            }
            Self::Channel(false) => {
                channel::open_varargs(true, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::AbstractChannel => {
                code.push(W::Unreachable);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn provider_input<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INDEX: u32 = 3;
    const OPTION: u32 = 4;
    let array = linker.classes.load(OPTIONS)?;
    let options = Builtin::NioPath(Class::StandardOpenOption);
    let open = call(
        Builtin::NioPath(Class::Files),
        "newByteChannel",
        CHANNEL_ARRAY,
        linker,
    )?;
    let wrap = call(
        Builtin::NioPath(Class::Channel(channel::Kind::Adapters)),
        "newInputStream",
        "(Ljava/nio/channels/ReadableByteChannel;)Ljava/io/InputStream;",
        linker,
    )?;
    let array_parameter = match linker.classes.target_release() {
        17 => Some("<parameter2>"),
        21.. => Some("<local3>"),
        _ => None,
    };
    if let Some(parameter) = array_parameter {
        code.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
        let text = concat::word(
            &format!("Cannot read the array length because \"{parameter}\" is null"),
            linker,
        );
        exceptions::throw_new_with_message(
            linker.exception(Builtin::NullPointerException),
            W::Call(text),
            code,
        );
        code.push(W::End);
    } else {
        nonnull(2, linker, code);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(2),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(2),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(OPTION),
    ]);
    for (name, message) in [
        ("APPEND", "'APPEND' not allowed"),
        ("WRITE", "'WRITE' not allowed"),
    ] {
        let constant = linker.object_constant(options, name);
        code.extend([
            W::Call(linker.initialize(constant.owner)),
            W::GlobalGet(constant.index),
            W::LocalGet(OPTION),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        let text = concat::word(message, linker);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::UnsupportedOperationException),
            W::Call(text),
            code,
        );
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(open),
        W::LocalSet(OPTION),
    ]);
    channel::mark_stream_channel(OPTION, linker, code);
    code.extend([W::LocalGet(OPTION), W::Call(wrap)]);
    Ok(vec![ValType::I32, PAYLOAD])
}

fn buffered<R: Read + Seek>(
    charset: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let decoder = 1 + u32::from(charset);
    let reader = decoder + 1;
    let result = reader + 1;
    let charset_type = Builtin::Document(documents::Class::Charset);
    let new_decoder = virtual_call(
        charset_type,
        "newDecoder",
        "()Ljava/nio/charset/CharsetDecoder;",
        linker,
    )?;
    load_charset(charset, linker, code);
    code.extend([W::Call(new_decoder), W::LocalSet(decoder)]);
    let (input_reader, init_reader) = construct(
        Builtin::Document(documents::Class::InputStreamReader),
        "(Ljava/io/InputStream;Ljava/nio/charset/CharsetDecoder;)V",
        linker,
    )?;
    let (buffered_reader, init_buffered) = construct(
        Builtin::Document(documents::Class::BufferedReader),
        "(Ljava/io/Reader;)V",
        linker,
    )?;
    let options = linker.classes.load(OPTIONS)?;
    let stream = call(
        Builtin::NioPath(Class::Files),
        "newInputStream",
        INPUT,
        linker,
    )?;
    code.extend([
        W::StructNewDefault(input_reader),
        W::LocalTee(reader),
        W::LocalGet(0),
        W::I32Const(0),
        W::ArrayNewDefault(options),
        W::Call(stream),
        W::LocalGet(decoder),
        W::Call(init_reader),
        W::StructNewDefault(buffered_reader),
        W::LocalTee(result),
        W::LocalGet(reader),
        W::Call(init_buffered),
        W::LocalGet(result),
    ]);
    Ok(vec![PAYLOAD; 3])
}

pub(super) fn load_charset<R: Read + Seek>(
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if explicit {
        code.push(W::LocalGet(1));
    } else {
        let known = Builtin::Document(documents::Class::StandardCharsets);
        let utf8 = linker.object_constant(known, "UTF_8");
        code.extend([
            W::Call(linker.initialize(utf8.owner)),
            W::GlobalGet(utf8.index),
        ]);
    }
}

pub(super) fn call<R: Read + Seek>(
    class: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(0, &reference(class, name, descriptor), false)
}

pub(super) fn construct<R: Read + Seek>(
    class: Builtin,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<(u32, u32)> {
    let instance = linker.builtin_instance(class);
    let init = linker
        .construct(
            instance,
            &reference(class, "<init>", descriptor),
            instance,
            instance,
        )?
        .expect("buffered stream constructor");
    Ok((instance, init))
}

fn reference(class: Builtin, name: &str, descriptor: &str) -> MethodRef {
    MethodRef {
        class: class.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    }
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    match (owner, name, descriptor) {
        (
            "java/nio/file/Files" | "java/nio/file/spi/FileSystemProvider",
            "newInputStream",
            INPUT,
        )
        | ("java/nio/file/Files", "newBufferedReader", BUFFERED | BUFFERED_CHARSET)
        | ("java/nio/file/Files", "newByteChannel", CHANNEL_ARRAY | CHANNEL_SET)
        | ("java/nio/file/spi/FileSystemProvider", "newByteChannel", CHANNEL_SET) => {
            Some(&["java/io/IOException"])
        }
        _ => None,
    }
}
