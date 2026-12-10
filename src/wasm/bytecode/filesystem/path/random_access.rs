//! RandomAccessFile and its attached FileChannel refer to one WASI file cursor.

mod data;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{FINAL, PUBLIC},
    wasm::{
        archive_runtime::{
            Import,
            filesystem::{channel as abi, output as options, text},
        },
        bytecode::{
            Body, concat,
            documents::{field, nonnull, throw, virtual_call},
            exceptions::{self, Builtin, DETAIL_FIELD, PAYLOAD},
            link::{Linker, NULL_REF},
            resource::{data_input::DATA_INPUT, data_output::DATA_OUTPUT},
            standard,
        },
    },
};

use super::{
    Class, cast, channel, descriptor,
    file_stream::{
        self, CHANNEL, DESCRIPTOR, RAW_BYTE, array_transfer, close, get_channel, host_state,
        io_error, read_single, set, write_single,
    },
    output,
    system::EXTERN,
};

const DATA_BYTES: u32 = file_stream::FIELDS.len() as u32;
const GET_CHANNEL: &str = "()Ljava/nio/channels/FileChannel;";
const GET_DESCRIPTOR: &str = "()Ljava/io/FileDescriptor;";
const READ_RANGE: &str = "([BII)I";
const WRITE_RANGE: &str = "([BII)V";

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Kind {
    RandomFile,
    FileDescriptor,
    SyncFailure,
}

pub(super) const RANDOM: Builtin = Builtin::NioPath(Class::Random(Kind::RandomFile));
const FD: Builtin = descriptor::KIND;
const SYNC_FAILURE: Builtin = Builtin::NioPath(Class::Random(Kind::SyncFailure));
const NATIVE: Builtin = Builtin::NioPath(Class::Channel(channel::Kind::WasiFile));

impl Kind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::RandomFile => "java/io/RandomAccessFile",
            Self::FileDescriptor => "java/io/FileDescriptor",
            Self::SyncFailure => "java/io/SyncFailedException",
        }
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if self == Self::FileDescriptor {
                FINAL
            } else {
                0
            }
    }

    pub(super) fn parent(self) -> Builtin {
        match self {
            Self::SyncFailure => Builtin::IOException,
            _ => Builtin::Object,
        }
    }

    pub(super) fn interfaces(self) -> &'static [Builtin] {
        match self {
            Self::RandomFile => &[DATA_OUTPUT, DATA_INPUT, Builtin::Closeable],
            _ => &[],
        }
    }

    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            Self::RandomFile => &[
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
            ],
            Self::FileDescriptor => descriptor::FIELDS,
            Self::SyncFailure => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    State(i32),
    Seek,
    GetChannel,
    GetDescriptor,
    Close,
    ReadByte,
    ReadArray(bool),
    WriteByte,
    WriteArray(bool),
    Skip,
    DescriptorInit,
    Valid,
    Sync,
    SyncFailureInit,
    Data(data::Method),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Random(Kind::RandomFile), "<init>", "(Ljava/io/File;Ljava/lang/String;)V" | "(Ljava/lang/String;Ljava/lang/String;)V") =>
            Self::Init(descriptor.starts_with("(Ljava/io/File;")),
        (Class::Random(Kind::RandomFile), "getFilePointer", "()J") => Self::State(abi::POSITION),
        (Class::Random(Kind::RandomFile), "length", "()J") => Self::State(abi::SIZE),
        (Class::Random(Kind::RandomFile), "setLength", "(J)V") => Self::State(abi::SET_LENGTH),
        (Class::Random(Kind::RandomFile), "seek", "(J)V") => Self::Seek,
        (Class::Random(Kind::RandomFile), "getChannel", GET_CHANNEL) => Self::GetChannel,
        (Class::Random(Kind::RandomFile), "getFD", GET_DESCRIPTOR) => Self::GetDescriptor,
        (Class::Random(Kind::RandomFile), "close", "()V") => Self::Close,
        (Class::Random(Kind::RandomFile), "read", "()I") => Self::ReadByte,
        (Class::Random(Kind::RandomFile), "read", "([B)I" | READ_RANGE) => Self::ReadArray(descriptor == READ_RANGE),
        (Class::Random(Kind::RandomFile), "write", "(I)V") => Self::WriteByte,
        (Class::Random(Kind::RandomFile), "write", "([B)V" | WRITE_RANGE) => Self::WriteArray(descriptor == WRITE_RANGE),
        (Class::Random(Kind::RandomFile), "skipBytes", "(I)I") => Self::Skip,
        (Class::Random(Kind::FileDescriptor), "<init>", "()V") => Self::DescriptorInit,
        (Class::Random(Kind::FileDescriptor), "valid", "()Z") => Self::Valid,
        (Class::Random(Kind::FileDescriptor), "sync", "()V") => Self::Sync,
        (Class::Random(Kind::SyncFailure), "<init>", "(Ljava/lang/String;)V") => Self::SyncFailureInit,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| data::Method::operation(class, name, descriptor).map(Self::Data))
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class).chain(data::Method::operation_signatures(class))
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::GetChannel | Self::GetDescriptor | Self::Data(_) => FINAL,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let random = linker.classes.load_builtin(RANDOM);
        let locals = match self {
            Self::Init(file) => initialize(file, random, linker, &mut code)?,
            Self::State(operation) => file_state(random, operation, linker, &mut code),
            Self::Seek => {
                code.extend([
                    W::LocalGet(1),
                    W::I64Const(0),
                    W::I64LtS,
                    W::If(BlockType::Empty),
                ]);
                io_error("Negative seek offset", linker, &mut code);
                code.push(W::End);
                file_state(random, abi::SEEK, linker, &mut code)
            }
            Self::GetChannel => get_channel(random, linker, &mut code)?,
            Self::GetDescriptor => {
                field(random, DESCRIPTOR, 0, &mut code);
                Vec::new()
            }
            Self::Close => close(random, linker, &mut code)?,
            Self::ReadByte => {
                read_single(random, 1, linker, &mut code)?;
                vec![ValType::I32]
            }
            Self::WriteByte => write_single(random, linker, &mut code)?,
            Self::ReadArray(range) | Self::WriteArray(range) => array_transfer(
                random,
                matches!(self, Self::ReadArray(_)),
                range,
                linker,
                &mut code,
            )?,
            Self::Skip => skip(linker, &mut code)?,
            Self::DescriptorInit => Vec::new(),
            Self::Valid | Self::Sync => {
                descriptor_state(matches!(self, Self::Sync), linker, &mut code)
            }
            Self::SyncFailureInit => {
                let exception = linker.exception(SYNC_FAILURE);
                set(exception, DETAIL_FIELD, [W::LocalGet(1)], &mut code);
                Vec::new()
            }
            Self::Data(method) => method.emit(random, linker, &mut code)?,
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
    if owner == Kind::RandomFile.name() {
        return match Method::find(Class::Random(Kind::RandomFile), name, descriptor)? {
            Method::Init(_) => Some(&["java/io/FileNotFoundException"]),
            Method::GetChannel => None,
            _ => Some(&["java/io/IOException"]),
        };
    }
    (owner == Kind::FileDescriptor.name() && name == "sync" && descriptor == "()V")
        .then_some(&["java/io/SyncFailedException"])
}

fn initialize<R: Read + Seek>(
    file: bool,
    random: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const NAME: u32 = 3;
    const FLAGS: u32 = 4;
    const HANDLE: u32 = 5;
    const STATUS: u32 = 6;
    const REASON: u32 = 7;
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let bytes = linker.classes.load("[B")?;
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    if file {
        let path = virtual_call(Builtin::File, "getPath", "()Ljava/lang/String;", linker)?;
        code.extend([W::LocalGet(1), W::Call(path)]);
    } else {
        code.extend(standard::text(1, string, chars));
        code.extend([
            W::RefNull(wasm_encoder::HeapType::Concrete(chars)),
            W::I32Const(text::NORMALIZE),
            W::Call(linker.import(Import::FilePathText)),
            cast(chars),
            W::StructNew(string),
        ]);
    }
    code.extend([W::End, W::LocalSet(NAME)]);
    mode(linker, code)?;
    code.push(W::LocalSet(FLAGS));
    nonnull(NAME, linker, code);
    code.extend(standard::text(NAME, string, chars));
    code.extend([
        W::LocalGet(FLAGS),
        W::I32Const(options::NATIVE_CHANNEL | options::FILE_OUTPUT_STREAM),
        W::I32Or,
    ]);
    output::open_legacy_name(NAME, HANDLE, STATUS, REASON, linker, code);
    let channel = linker.builtin_instance(NATIVE);
    set(
        random,
        CHANNEL,
        [
            W::I32Const(0),
            W::LocalGet(FLAGS),
            W::LocalGet(HANDLE),
            W::RefAsNonNull,
            W::LocalGet(0),
            W::StructNew(channel),
        ],
        code,
    );
    code.extend([W::LocalGet(0), cast(random)]);
    field(random, CHANNEL, 0, code);
    descriptor::make(linker, code);
    code.extend([W::StructSet {
        struct_type_index: random,
        field_index: DESCRIPTOR,
    }]);
    for (field, length) in [(RAW_BYTE, 1), (DATA_BYTES, 8)] {
        set(
            random,
            field,
            [W::I32Const(length), W::ArrayNewDefault(bytes)],
            code,
        );
    }
    Ok(vec![PAYLOAD, ValType::I32, EXTERN, ValType::I32, PAYLOAD])
}

fn mode<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let release = linker.classes.target_release();
    if release <= 11 {
        nonnull(2, linker, code);
    } else {
        let parameter = if release == 17 {
            "<parameter2>"
        } else {
            "mode"
        };
        code.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
        output::throw_message(
            Builtin::NullPointerException,
            &format!(r#"Cannot invoke "String.equals(Object)" because "{parameter}" is null"#),
            linker,
            code,
        );
        code.push(W::End);
    }
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    for (text, flags) in [
        ("r", 0),
        ("rw", options::WRITE),
        ("rws", options::WRITE | options::SYNC),
        ("rwd", options::WRITE | options::DSYNC),
    ] {
        code.extend([
            W::LocalGet(2),
            W::Call(concat::word(text, linker)),
            W::Call(equals),
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(options::READ | flags | if flags != 0 { options::CREATE } else { 0 }),
            W::Else,
        ]);
    }
    code.extend([
        W::Call(concat::word("Illegal mode \"", linker)),
        W::LocalGet(2),
        W::Call(concat::word(
            "\" must be one of \"r\", \"rw\", \"rws\", or \"rwd\"",
            linker,
        )),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(3),
    ]);
    let class = linker.exception(Builtin::IllegalArgumentException);
    exceptions::throw_new_with_message(class, W::LocalGet(3), code);
    code.extend([W::End, W::End, W::End, W::End]);
    Ok(())
}

fn descriptor_state<R: Read + Seek>(
    sync: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let descriptor = linker.classes.load_builtin(FD);
    field(descriptor, descriptor::CHANNEL, 0, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(i64::from(abi::CLOSED)),
        W::Else,
    ]);
    host_state(
        descriptor,
        descriptor::CHANNEL,
        if sync { abi::FORCE } else { abi::POSITION },
        W::I64Const(1),
        linker,
        code,
    );
    code.extend([W::End, W::I64Const(0), W::I64LtS]);
    if sync {
        code.push(W::If(BlockType::Empty));
        output::throw_message(SYNC_FAILURE, "sync failed", linker, code);
        code.push(W::End);
    } else {
        code.push(W::I32Eqz);
    }
    Vec::new()
}

fn file_state<R: Read + Seek>(
    random: u32,
    operation: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let takes_offset = matches!(operation, abi::SEEK | abi::SET_LENGTH);
    let result = if takes_offset { 2 } else { 1 };
    host_state(
        random,
        CHANNEL,
        operation,
        if takes_offset {
            W::LocalGet(1)
        } else {
            W::I64Const(0)
        },
        linker,
        code,
    );
    code.extend([
        W::LocalTee(result),
        W::I64Const(i64::from(abi::CLOSED)),
        W::I64Eq,
        W::If(BlockType::Empty),
    ]);
    io_error("Stream Closed", linker, code);
    code.extend([
        W::End,
        W::LocalGet(result),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
    ]);
    io_error(
        if operation == abi::SET_LENGTH {
            "Invalid argument"
        } else {
            "Input/output error"
        },
        linker,
        code,
    );
    code.push(W::End);
    if !takes_offset {
        code.push(W::LocalGet(result));
    }
    vec![ValType::I64]
}

fn skip<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let pointer = virtual_call(RANDOM, "getFilePointer", "()J", linker)?;
    let length = virtual_call(RANDOM, "length", "()J", linker)?;
    let seek = virtual_call(RANDOM, "seek", "(J)V", linker)?;
    code.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::I32LeS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(pointer),
        W::LocalSet(2),
        W::LocalGet(0),
        W::Call(length),
        W::LocalSet(3),
        W::LocalGet(2),
        W::LocalGet(1),
        W::I64ExtendI32S,
        W::I64Add,
        W::LocalSet(4),
        W::LocalGet(0),
        W::LocalGet(4),
        W::LocalGet(3),
        W::LocalGet(4),
        W::LocalGet(3),
        W::I64LtS,
        W::Select,
        W::LocalTee(4),
        W::Call(seek),
        W::LocalGet(4),
        W::LocalGet(2),
        W::I64Sub,
        W::I32WrapI64,
    ]);
    Ok(vec![ValType::I64; 3])
}
