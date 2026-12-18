//! FileInputStream over the same file capability used by its FileChannel.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{FINAL, MethodRef, PUBLIC},
    wasm::{
        archive_runtime::{
            Import,
            filesystem::{channel as abi, output as options, text},
        },
        bytecode::{
            Body,
            documents::{field, nonnull, virtual_call},
            exceptions::{Builtin, PAYLOAD},
            link::Linker,
            standard,
        },
    },
};

use super::{
    Class, cast, channel, descriptor,
    file_stream::{self, CHANNEL, DESCRIPTOR},
    output,
    system::EXTERN,
};

const FILE: Builtin = Builtin::NioPath(Class::FileInput);
const NATIVE: Builtin = Builtin::NioPath(Class::Channel(channel::Kind::WasiFile));
const FROM_DESCRIPTOR: &str = "(Ljava/io/FileDescriptor;)V";
const FROM_FILE: &str = "(Ljava/io/File;)V";
const FROM_NAME: &str = "(Ljava/lang/String;)V";
const REGULAR: u32 = file_stream::FIELDS.len() as u32;
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    FromDescriptor,
    Read,
    ReadArray(bool),
    ReadBulk(bool),
    Transfer,
    Available,
    Skip,
    Descriptor,
    Channel,
    Close,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::FileInput, "<init>", FROM_NAME | FROM_FILE) => Self::Init(descriptor == FROM_FILE),
        (Class::FileInput, "<init>", FROM_DESCRIPTOR) => Self::FromDescriptor,
        (Class::FileInput, "read", "()I") => Self::Read,
        (Class::FileInput, "read", "([B)I" | "([BII)I") => Self::ReadArray(descriptor == "([BII)I"),
        (Class::FileInput, "readAllBytes", "()[B") => Self::ReadBulk(false),
        (Class::FileInput, "readNBytes", "(I)[B") => Self::ReadBulk(true),
        (Class::FileInput, "transferTo", "(Ljava/io/OutputStream;)J") => Self::Transfer,
        (Class::FileInput, "available", "()I") => Self::Available,
        (Class::FileInput, "skip", "(J)J") => Self::Skip,
        (Class::FileInput, "getFD", "()Ljava/io/FileDescriptor;") => Self::Descriptor,
        (Class::FileInput, "getChannel", "()Ljava/nio/channels/FileChannel;") => Self::Channel,
        (Class::FileInput, "close", "()V") => Self::Close,
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Descriptor) {
                FINAL
            } else {
                0
            }
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::ReadBulk(false) => 9,
            Self::ReadBulk(true) => 11,
            Self::Transfer => 18,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let class = linker.classes.load_builtin(FILE);
        let locals = match self {
            Self::Init(file) => open(file, class, linker, &mut code)?,
            Self::FromDescriptor => {
                file_stream::from_descriptor(class, options::READ, linker, &mut code)?
            }
            Self::Read => {
                file_stream::read_single(class, 1, linker, &mut code)?;
                vec![ValType::I32]
            }
            Self::ReadArray(range) => {
                file_stream::array_transfer(class, true, range, linker, &mut code)?
            }
            Self::ReadBulk(bounded) => read_bulk(class, bounded, linker, &mut code)?,
            Self::Transfer => transfer(class, linker, &mut code)?,
            Self::Available | Self::Skip => {
                file_state(class, matches!(self, Self::Skip), linker, &mut code)?
            }
            Self::Descriptor => {
                field(class, DESCRIPTOR, 0, &mut code);
                Vec::new()
            }
            Self::Channel => file_stream::get_channel(class, linker, &mut code)?,
            Self::Close => file_stream::close(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    if owner != Class::FileInput.name() {
        return None;
    }
    match Method::operation(Class::FileInput, name, descriptor)? {
        Method::Init(_) => Some(&["java/io/FileNotFoundException"]),
        Method::FromDescriptor | Method::Channel => None,
        _ => Some(&["java/io/IOException"]),
    }
}

fn open<R: Read + Seek>(
    file: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const NAME: u32 = 2;
    const HANDLE: u32 = 3;
    const STATUS: u32 = 4;
    const REASON: u32 = 5;
    if linker.classes.target_release() >= 25 {
        code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
        output::throw_message(
            Builtin::NullPointerException,
            r#"Cannot invoke "java.io.File.isInvalid()" because "file" is null"#,
            linker,
            code,
        );
        code.push(W::End);
    } else {
        nonnull(1, linker, code);
    }
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    if file {
        let path = virtual_call(Builtin::File, "getPath", "()Ljava/lang/String;", linker)?;
        code.extend([W::LocalGet(1), W::Call(path)]);
    } else {
        code.extend(standard::text(1, string, chars));
        code.extend([
            W::RefNull(HeapType::Concrete(chars)),
            W::I32Const(text::NORMALIZE),
            W::Call(linker.import(Import::FilePathText)),
            cast(chars),
            W::StructNew(string),
        ]);
    }
    code.push(W::LocalSet(NAME));
    code.extend(standard::text(NAME, string, chars));
    code.push(W::I32Const(
        options::READ | options::NATIVE_CHANNEL | options::FILE_OUTPUT_STREAM,
    ));
    output::open_legacy_name(NAME, HANDLE, STATUS, REASON, linker, code);
    let channel = linker.builtin_instance(NATIVE);
    file_stream::set(
        class,
        CHANNEL,
        [
            W::I32Const(0),
            W::I32Const(options::READ),
            W::LocalGet(HANDLE),
            W::RefAsNonNull,
            W::LocalGet(0),
            W::StructNew(channel),
        ],
        code,
    );
    code.extend([W::LocalGet(0), cast(class)]);
    field(class, CHANNEL, 0, code);
    descriptor::make(linker, code);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: DESCRIPTOR,
    });
    file_stream::scratch_byte(class, linker, code)?;
    Ok(vec![PAYLOAD, EXTERN, ValType::I32, PAYLOAD])
}

fn parent<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    Ok(linker
        .special_call(
            class,
            &MethodRef {
                class: Builtin::InputStream.name().into(),
                name: name.into(),
                descriptor: descriptor.into(),
            },
            false,
        )?
        .0)
}

fn regular<R: Read + Seek>(
    class: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let cached = scratch;
    let result = scratch + 1;
    field(class, REGULAR, 0, code);
    code.extend([W::LocalTee(cached), W::I32Eqz, W::If(BlockType::Empty)]);
    file_stream::host_state(class, CHANNEL, abi::REGULAR, W::I64Const(0), linker, code);
    code.extend([
        W::LocalTee(result),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
    ]);
    file_stream::io_error("Bad file descriptor", linker, code);
    code.extend([
        W::End,
        W::LocalGet(result),
        W::I32WrapI64,
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(cached),
    ]);
    file_stream::set(class, REGULAR, [W::LocalGet(cached)], code);
    code.extend([W::End, W::LocalGet(cached), W::I32Const(2), W::I32Eq]);
}

fn read_bulk<R: Read + Seek>(
    class: u32,
    bounded: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let method = if bounded {
        parent(class, "readNBytes", "(I)[B", linker)?
    } else {
        parent(class, "readAllBytes", "()[B", linker)?
    };
    let modern = linker.classes.target_release() >= 25;
    if modern {
        if bounded {
            code.extend([
                W::LocalGet(1),
                W::I32Const(0),
                W::I32GtS,
                W::If(BlockType::Empty),
            ]);
        }
        regular(class, if bounded { 2 } else { 1 }, linker, code);
        code.push(W::Drop);
        if bounded {
            code.push(W::End);
        }
    }
    code.push(W::LocalGet(0));
    if bounded {
        code.push(W::LocalGet(1));
    }
    code.push(W::Call(method));
    Ok(if modern {
        vec![ValType::I32, ValType::I64]
    } else {
        Vec::new()
    })
}

fn file_state<R: Read + Seek>(
    class: u32,
    skip: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (operation, argument, first) = if skip {
        (abi::SKIP, W::LocalGet(1), 2)
    } else {
        (abi::AVAILABLE, W::I64Const(0), 1)
    };
    let mut locals = Vec::new();
    if skip && linker.classes.target_release() >= 25 {
        let inherited = parent(class, "skip", "(J)J", linker)?;
        regular(class, first, linker, code);
        code.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(inherited),
            W::Return,
            W::End,
        ]);
        locals.extend([ValType::I32, ValType::I64]);
    }
    let result = first + locals.len() as u32;
    file_stream::host_state(class, CHANNEL, operation, argument, linker, code);
    code.extend([
        W::LocalTee(result),
        W::I64Const(i64::from(abi::CLOSED)),
        W::I64Eq,
        W::If(BlockType::Empty),
    ]);
    file_stream::io_error("Stream Closed", linker, code);
    code.extend([
        W::End,
        W::LocalGet(result),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
    ]);
    file_stream::io_error(
        if skip {
            "Invalid argument"
        } else {
            "Input/output error"
        },
        linker,
        code,
    );
    code.push(W::End);
    if skip {
        code.push(W::LocalGet(1));
    } else {
        code.extend([W::LocalGet(result), W::I32WrapI64]);
    }
    locals.push(ValType::I64);
    Ok(locals)
}

fn transfer<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SOURCE: u32 = 4;
    const POS: u32 = 5;
    const COUNT: u32 = 6;
    const CHANNEL_GET: &str = "()Ljava/nio/channels/FileChannel;";
    let output = Builtin::NioPath(Class::FileOutput);
    let channel = Builtin::NioPath(Class::Channel(channel::Kind::File));
    let output_ty = linker.classes.load_builtin(output);
    code.push(W::LocalGet(1));
    linker.type_test(output_ty, code);
    code.push(W::If(BlockType::Empty));
    regular(class, 2, linker, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(FILE, "getChannel", CHANNEL_GET, linker)?),
        W::LocalTee(SOURCE),
        W::Call(virtual_call(channel, "position", "()J", linker)?),
        W::LocalSet(POS),
        W::LocalGet(SOURCE),
        W::LocalGet(POS),
        W::I64Const(i64::MAX),
        W::LocalGet(1),
        W::Call(virtual_call(output, "getChannel", CHANNEL_GET, linker)?),
        W::Call(virtual_call(
            channel,
            "transferTo",
            "(JJLjava/nio/channels/WritableByteChannel;)J",
            linker,
        )?),
        W::LocalSet(COUNT),
        W::LocalGet(SOURCE),
        W::LocalGet(POS),
        W::LocalGet(COUNT),
        W::I64Add,
        W::LocalTee(POS),
        W::Call(virtual_call(
            channel,
            "position",
            "(J)Ljava/nio/channels/FileChannel;",
            linker,
        )?),
        W::Drop,
        W::LocalGet(POS),
        W::LocalGet(SOURCE),
        W::Call(virtual_call(channel, "size", "()J", linker)?),
        W::I64GeS,
        W::If(BlockType::Empty),
        W::LocalGet(COUNT),
        W::Return,
        W::End,
        W::End,
        W::End,
        // A partial channel transfer can leave a tail for InputStream's loop.
        W::LocalGet(COUNT),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(parent(
            class,
            "transferTo",
            "(Ljava/io/OutputStream;)J",
            linker,
        )?),
        W::I64Add,
        W::LocalTee(COUNT),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(i64::MAX),
        W::Else,
        W::LocalGet(COUNT),
        W::End,
    ]);
    Ok(vec![
        ValType::I32,
        ValType::I64,
        PAYLOAD,
        ValType::I64,
        ValType::I64,
    ])
}
