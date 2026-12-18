//! Filesystem and decoder exceptions produced by the Rust runtime.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::{Builtin, DETAIL_FIELD, PAYLOAD, THROWABLE_FIELDS};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{Body, concat, documents::virtual_call, link::Linker},
};

const FILE: u32 = THROWABLE_FIELDS.len() as u32;
const OTHER: u32 = FILE + 1;
const LENGTH: u32 = THROWABLE_FIELDS.len() as u32;
const STRING: &str = "()Ljava/lang/String;";
pub(in crate::wasm::bytecode) const SINGLE_FILE: &str = "(Ljava/lang/String;)V";
pub(in crate::wasm::bytecode) const FILES_REASON: &str =
    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
pub(in crate::wasm::bytecode) const OPTIONAL_LENGTH: u32 = LENGTH;
pub(in crate::wasm::bytecode) const OPTIONAL_EOF: u32 = LENGTH + 1;
pub(in crate::wasm::bytecode) const INVALID_CLASS_NAME: u32 = LENGTH;
pub(in crate::wasm::bytecode) const BYTES_TRANSFERRED: u32 = LENGTH;
pub(in crate::wasm::bytecode) const ABORT_DETAIL: u32 = LENGTH;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Class {
    FileSystem,
    AtomicMoveUnsupported,
    NoSuchFile,
    AccessDenied,
    AlreadyExists,
    NotDirectory,
    DirectoryNotEmpty,
    FileSystemLoop,
    NotLink,
    DirectoryIterator,
    ClosedChannel,
    NonReadableChannel,
    NonWritableChannel,
    CharacterCoding,
    CoderMalfunction,
    MalformedInput,
    UnmappableCharacter,
    ObjectStream,
    StreamCorrupted,
    OptionalData,
    NotSerializable,
    NotActive,
    InvalidClass,
    InvalidObject,
    WriteAborted,
    InvalidPropertiesFormat,
}

impl Class {
    pub const ALL: &[Self] = &[
        Self::FileSystem,
        Self::AtomicMoveUnsupported,
        Self::NoSuchFile,
        Self::AccessDenied,
        Self::AlreadyExists,
        Self::NotDirectory,
        Self::DirectoryNotEmpty,
        Self::FileSystemLoop,
        Self::NotLink,
        Self::DirectoryIterator,
        Self::ClosedChannel,
        Self::NonReadableChannel,
        Self::NonWritableChannel,
        Self::CharacterCoding,
        Self::CoderMalfunction,
        Self::MalformedInput,
        Self::UnmappableCharacter,
        Self::ObjectStream,
        Self::StreamCorrupted,
        Self::OptionalData,
        Self::NotSerializable,
        Self::NotActive,
        Self::InvalidClass,
        Self::InvalidObject,
        Self::WriteAborted,
        Self::InvalidPropertiesFormat,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::FileSystem => "java/nio/file/FileSystemException",
            Self::AtomicMoveUnsupported => "java/nio/file/AtomicMoveNotSupportedException",
            Self::NoSuchFile => "java/nio/file/NoSuchFileException",
            Self::AccessDenied => "java/nio/file/AccessDeniedException",
            Self::AlreadyExists => "java/nio/file/FileAlreadyExistsException",
            Self::NotDirectory => "java/nio/file/NotDirectoryException",
            Self::DirectoryNotEmpty => "java/nio/file/DirectoryNotEmptyException",
            Self::FileSystemLoop => "java/nio/file/FileSystemLoopException",
            Self::NotLink => "java/nio/file/NotLinkException",
            Self::DirectoryIterator => "java/nio/file/DirectoryIteratorException",
            Self::ClosedChannel => "java/nio/channels/ClosedChannelException",
            Self::NonReadableChannel => "java/nio/channels/NonReadableChannelException",
            Self::NonWritableChannel => "java/nio/channels/NonWritableChannelException",
            Self::CharacterCoding => "java/nio/charset/CharacterCodingException",
            Self::CoderMalfunction => "java/nio/charset/CoderMalfunctionError",
            Self::MalformedInput => "java/nio/charset/MalformedInputException",
            Self::UnmappableCharacter => "java/nio/charset/UnmappableCharacterException",
            Self::ObjectStream => "java/io/ObjectStreamException",
            Self::StreamCorrupted => "java/io/StreamCorruptedException",
            Self::OptionalData => "java/io/OptionalDataException",
            Self::NotSerializable => "java/io/NotSerializableException",
            Self::NotActive => "java/io/NotActiveException",
            Self::InvalidClass => "java/io/InvalidClassException",
            Self::InvalidObject => "java/io/InvalidObjectException",
            Self::WriteAborted => "java/io/WriteAbortedException",
            Self::InvalidPropertiesFormat => "java/util/InvalidPropertiesFormatException",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::FileSystem | Self::CharacterCoding | Self::ClosedChannel => Builtin::IOException,
            Self::CoderMalfunction => Builtin::Error,
            Self::NonReadableChannel | Self::NonWritableChannel => Builtin::IllegalStateException,
            Self::NoSuchFile
            | Self::AtomicMoveUnsupported
            | Self::AccessDenied
            | Self::AlreadyExists
            | Self::NotDirectory
            | Self::DirectoryNotEmpty
            | Self::FileSystemLoop
            | Self::NotLink => Builtin::IoException(Self::FileSystem),
            Self::DirectoryIterator => Builtin::ConcurrentModificationException,
            Self::MalformedInput | Self::UnmappableCharacter => {
                Builtin::IoException(Self::CharacterCoding)
            }
            Self::ObjectStream | Self::InvalidPropertiesFormat => Builtin::IOException,
            Self::StreamCorrupted
            | Self::OptionalData
            | Self::NotSerializable
            | Self::NotActive
            | Self::InvalidClass
            | Self::InvalidObject
            | Self::WriteAborted => Builtin::IoException(Self::ObjectStream),
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::FileSystem => &[PAYLOAD, PAYLOAD],
            Self::MalformedInput | Self::UnmappableCharacter => &[ValType::I32],
            Self::OptionalData => &[ValType::I32, ValType::I32],
            Self::InvalidClass | Self::WriteAborted => &[PAYLOAD],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    FileInit(bool),
    IteratorInit,
    IteratorCause,
    CodeInit(bool),
    FileField(u32),
    FileMessage,
    InputLength,
    InputMessage,
    StreamInit { base: bool, message: bool },
    StreamCause(bool),
    InvalidInit { named: bool, cause: bool },
    InvalidMessage,
    PropertiesFormatCause,
    OptionalInit(bool),
    AbortedInit,
    AbortedMessage,
    AbortedCause,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Class::FileSystem | Class::NoSuchFile | Class::AccessDenied | Class::AlreadyExists | Class::NotDirectory | Class::DirectoryNotEmpty | Class::FileSystemLoop | Class::NotLink, "<init>", SINGLE_FILE) => Self::FileInit(false),
        (Class::FileSystem | Class::AtomicMoveUnsupported | Class::NoSuchFile | Class::AccessDenied | Class::AlreadyExists | Class::NotLink, "<init>", FILES_REASON) => Self::FileInit(true),
        (Class::FileSystem, "getFile", STRING) => Self::FileField(FILE),
        (Class::FileSystem, "getOtherFile", STRING) => Self::FileField(OTHER),
        (Class::FileSystem, "getReason", STRING) => Self::FileField(DETAIL_FIELD),
        (Class::FileSystem, "getMessage", STRING) => Self::FileMessage,
        (Class::DirectoryIterator, "<init>", "(Ljava/io/IOException;)V") => Self::IteratorInit,
        (Class::DirectoryIterator, "getCause", "()Ljava/io/IOException;" | "()Ljava/lang/Throwable;") => Self::IteratorCause,
        (Class::CharacterCoding | Class::ClosedChannel | Class::NonReadableChannel | Class::NonWritableChannel, "<init>", "()V") => Self::CodeInit(false),
        (Class::MalformedInput | Class::UnmappableCharacter, "<init>", "(I)V") => Self::CodeInit(true),
        (Class::MalformedInput | Class::UnmappableCharacter, "getInputLength", "()I") => Self::InputLength,
        (Class::MalformedInput | Class::UnmappableCharacter, "getMessage", STRING) => Self::InputMessage,
        (Class::ObjectStream | Class::StreamCorrupted | Class::NotSerializable | Class::NotActive, "<init>", "()V" | SINGLE_FILE) => Self::StreamInit {
            base: class == Class::ObjectStream,
            message: descriptor == SINGLE_FILE,
        },
        (Class::InvalidClass | Class::InvalidObject, "<init>", SINGLE_FILE) => Self::StreamInit { base: false, message: true },
        (Class::InvalidClass, "<init>", "(Ljava/lang/String;Ljava/lang/String;)V") => Self::InvalidInit { named: true, cause: false },
        (Class::InvalidClass, "<init>", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Throwable;)V") => Self::InvalidInit { named: true, cause: true },
        (Class::InvalidClass | Class::InvalidObject, "<init>", "(Ljava/lang/String;Ljava/lang/Throwable;)V") => Self::InvalidInit { named: false, cause: true },
        (Class::InvalidClass, "getMessage", STRING) => Self::InvalidMessage,
        (Class::InvalidPropertiesFormat, "<init>", SINGLE_FILE) => Self::StreamInit { base: false, message: true },
        (Class::InvalidPropertiesFormat, "<init>", "(Ljava/lang/Throwable;)V") => Self::PropertiesFormatCause,
        (Class::ObjectStream, "<init>", "(Ljava/lang/Throwable;)V") => Self::StreamCause(false),
        (Class::ObjectStream, "<init>", "(Ljava/lang/String;Ljava/lang/Throwable;)V") => Self::StreamCause(true),
        (Class::OptionalData, "<init>", "(I)V" | "(Z)V") => Self::OptionalInit(descriptor == "(Z)V"),
        (Class::WriteAborted, "<init>", "(Ljava/lang/String;Ljava/lang/Exception;)V") => Self::AbortedInit,
        (Class::WriteAborted, "getMessage", STRING) => Self::AbortedMessage,
        (Class::WriteAborted, "getCause", "()Ljava/lang/Throwable;") => Self::AbortedCause,
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    pub fn access(self) -> u16 {
        match self {
            Self::OptionalInit(_) => 0,
            Self::StreamInit { base: true, .. } | Self::StreamCause(_) => {
                crate::java::classfile::PROTECTED
            }
            _ => crate::java::classfile::PUBLIC,
        }
    }

    pub fn since(self) -> u16 {
        if matches!(
            self,
            Self::StreamCause(_) | Self::InvalidInit { cause: true, .. }
        ) {
            19
        } else {
            8
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::StreamInit { message, .. } => {
                capture(linker, &mut code)?;
                if message {
                    set(class, DETAIL_FIELD, W::LocalGet(1), &mut code);
                }
                vec![]
            }
            Self::StreamCause(_) | Self::PropertiesFormatCause => {
                let message = matches!(self, Self::StreamCause(true));
                capture(linker, &mut code)?;
                let cause = if message { 2 } else { 1 };
                set(class, super::CAUSE_FIELD, W::LocalGet(cause), &mut code);
                set(
                    class,
                    super::FLAGS_FIELD,
                    W::I32Const(super::CAUSE_LOCKED),
                    &mut code,
                );
                if message {
                    set(class, DETAIL_FIELD, W::LocalGet(1), &mut code);
                    vec![]
                } else {
                    code.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    let text = virtual_call(Builtin::Throwable, "toString", STRING, linker)?;
                    code.extend([W::LocalGet(1), W::Call(text), W::LocalSet(2)]);
                    set(class, DETAIL_FIELD, W::LocalGet(2), &mut code);
                    code.push(W::End);
                    vec![PAYLOAD]
                }
            }
            Self::OptionalInit(eof) => {
                capture(linker, &mut code)?;
                let slot = if eof { OPTIONAL_EOF } else { OPTIONAL_LENGTH };
                set(class, slot, W::LocalGet(1), &mut code);
                vec![]
            }
            Self::InvalidInit { named, cause } => {
                capture(linker, &mut code)?;
                if named {
                    set(class, INVALID_CLASS_NAME, W::LocalGet(1), &mut code);
                }
                let reason = if named { 2 } else { 1 };
                set(class, DETAIL_FIELD, W::LocalGet(reason), &mut code);
                if cause {
                    set(
                        class,
                        super::CAUSE_FIELD,
                        W::LocalGet(reason + 1),
                        &mut code,
                    );
                    set(
                        class,
                        super::FLAGS_FIELD,
                        W::I32Const(super::CAUSE_LOCKED),
                        &mut code,
                    );
                }
                vec![]
            }
            Self::InvalidMessage => {
                get(class, INVALID_CLASS_NAME, &mut code);
                code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
                get(class, DETAIL_FIELD, &mut code);
                code.extend([
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::Call(concat::word("; ", linker)),
                ]);
                get(class, DETAIL_FIELD, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(concat::word("null", linker)),
                    W::Else,
                    W::LocalGet(1),
                    W::End,
                    W::Call(linker.concatenate_strings(3)),
                ]);
                vec![PAYLOAD]
            }
            Self::AbortedInit => {
                capture(linker, &mut code)?;
                set(class, DETAIL_FIELD, W::LocalGet(1), &mut code);
                set(class, ABORT_DETAIL, W::LocalGet(2), &mut code);
                set(
                    class,
                    super::FLAGS_FIELD,
                    W::I32Const(super::CAUSE_LOCKED),
                    &mut code,
                );
                vec![]
            }
            Self::AbortedCause => {
                get(class, ABORT_DETAIL, &mut code);
                vec![]
            }
            Self::AbortedMessage => {
                get(class, ABORT_DETAIL, &mut code);
                code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
                get(class, DETAIL_FIELD, &mut code);
                code.extend([W::Return, W::End]);
                get(class, DETAIL_FIELD, &mut code);
                code.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(concat::word("null", linker)),
                    W::Else,
                    W::LocalGet(2),
                    W::End,
                    W::Call(concat::word("; ", linker)),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Throwable,
                        "toString",
                        STRING,
                        linker,
                    )?),
                    W::Call(linker.concatenate_strings(3)),
                ]);
                vec![PAYLOAD, PAYLOAD]
            }
            Self::FileInit(details) => {
                capture(linker, &mut code)?;
                set(class, FILE, W::LocalGet(1), &mut code);
                if details {
                    set(class, OTHER, W::LocalGet(2), &mut code);
                    set(class, DETAIL_FIELD, W::LocalGet(3), &mut code);
                }
                Vec::new()
            }
            Self::IteratorInit => {
                crate::wasm::bytecode::documents::nonnull(1, linker, &mut code);
                capture(linker, &mut code)?;
                let to_string = virtual_call(Builtin::Throwable, "toString", STRING, linker)?;
                code.extend([W::LocalGet(1), W::Call(to_string), W::LocalSet(2)]);
                set(class, super::CAUSE_FIELD, W::LocalGet(1), &mut code);
                set(class, DETAIL_FIELD, W::LocalGet(2), &mut code);
                set(
                    class,
                    super::FLAGS_FIELD,
                    W::I32Const(super::CAUSE_LOCKED),
                    &mut code,
                );
                vec![PAYLOAD]
            }
            Self::IteratorCause => {
                get(class, super::CAUSE_FIELD, &mut code);
                vec![]
            }
            Self::CodeInit(length) => {
                capture(linker, &mut code)?;
                if length {
                    set(class, LENGTH, W::LocalGet(1), &mut code);
                }
                Vec::new()
            }
            Self::FileField(index) => {
                get(class, index, &mut code);
                Vec::new()
            }
            Self::FileMessage => {
                file_message(class, linker, &mut code)?;
                vec![PAYLOAD; 3]
            }
            Self::InputLength => {
                get(class, LENGTH, &mut code);
                Vec::new()
            }
            Self::InputMessage => {
                let decimal = linker.call(
                    class,
                    &MethodRef {
                        class: Builtin::String.name().into(),
                        name: "valueOf".into(),
                        descriptor: "(I)Ljava/lang/String;".into(),
                    },
                    false,
                )?;
                code.push(W::Call(concat::word("Input length = ", linker)));
                get(class, LENGTH, &mut code);
                code.extend([W::Call(decimal), W::Call(linker.concatenate_strings(2))]);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(in crate::wasm::bytecode) fn capture<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let fill = virtual_call(
        Builtin::Throwable,
        "fillInStackTrace",
        "()Ljava/lang/Throwable;",
        linker,
    )?;
    code.extend([W::LocalGet(0), W::Call(fill), W::Drop]);
    Ok(())
}

fn get(class: u32, field_index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

fn set(class: u32, field_index: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

fn file_message<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let reason = virtual_call(
        Builtin::IoException(Class::FileSystem),
        "getReason",
        STRING,
        linker,
    )?;
    get(class, FILE, code);
    code.push(W::LocalSet(1));
    get(class, OTHER, code);
    code.push(W::LocalSet(2));
    code.extend([
        W::LocalGet(0),
        W::Call(reason),
        W::LocalSet(3),
        W::LocalGet(1),
        W::RefIsNull,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::Return,
        W::End,
    ]);
    let empty = concat::word("", linker);
    for (value, prefix) in [(1, ""), (2, " -> ")] {
        if !prefix.is_empty() {
            code.extend([
                W::LocalGet(value),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::Call(empty),
                W::Else,
                W::Call(concat::word(prefix, linker)),
                W::End,
            ]);
        }
        code.extend([
            W::LocalGet(value),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(empty),
            W::Else,
            W::LocalGet(value),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(3),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(empty),
        W::Else,
        W::Call(concat::word(": ", linker)),
        W::LocalGet(0),
        W::Call(reason),
        W::LocalTee(3),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("null", linker)),
        W::Else,
        W::LocalGet(3),
        W::End,
        W::Call(linker.concatenate_strings(2)),
        W::End,
        W::Call(linker.concatenate_strings(4)),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn coding_error<R: Read + Seek>(
    from: u32,
    status: u32,
    throwable: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    for (kind, negative) in [
        (Class::MalformedInput, false),
        (Class::UnmappableCharacter, true),
    ] {
        let builtin = Builtin::IoException(kind);
        let class = linker.exception(builtin);
        let initialize = linker
            .construct(
                from,
                &MethodRef {
                    class: builtin.name().into(),
                    name: "<init>".into(),
                    descriptor: "(I)V".into(),
                },
                class,
                class,
            )?
            .expect("coding exception constructor");
        if !negative {
            code.extend([
                W::LocalGet(status),
                W::I32Const(0),
                W::I32GtS,
                W::If(BlockType::Empty),
            ]);
        }
        code.extend([W::StructNewDefault(class), W::LocalTee(throwable)]);
        if negative {
            code.push(W::I32Const(0));
        }
        code.push(W::LocalGet(status));
        if negative {
            code.push(W::I32Sub);
        }
        code.extend([
            W::Call(initialize),
            W::LocalGet(throwable),
            W::Throw(super::TAG),
        ]);
        if !negative {
            code.push(W::End);
        }
    }
    Ok(())
}
