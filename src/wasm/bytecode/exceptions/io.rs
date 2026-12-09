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

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Class {
    FileSystem,
    NoSuchFile,
    AccessDenied,
    AlreadyExists,
    NotDirectory,
    NotLink,
    DirectoryIterator,
    ClosedChannel,
    NonWritableChannel,
    CharacterCoding,
    MalformedInput,
    UnmappableCharacter,
}

impl Class {
    pub const ALL: [Self; 12] = [
        Self::FileSystem,
        Self::NoSuchFile,
        Self::AccessDenied,
        Self::AlreadyExists,
        Self::NotDirectory,
        Self::NotLink,
        Self::DirectoryIterator,
        Self::ClosedChannel,
        Self::NonWritableChannel,
        Self::CharacterCoding,
        Self::MalformedInput,
        Self::UnmappableCharacter,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::FileSystem => "java/nio/file/FileSystemException",
            Self::NoSuchFile => "java/nio/file/NoSuchFileException",
            Self::AccessDenied => "java/nio/file/AccessDeniedException",
            Self::AlreadyExists => "java/nio/file/FileAlreadyExistsException",
            Self::NotDirectory => "java/nio/file/NotDirectoryException",
            Self::NotLink => "java/nio/file/NotLinkException",
            Self::DirectoryIterator => "java/nio/file/DirectoryIteratorException",
            Self::ClosedChannel => "java/nio/channels/ClosedChannelException",
            Self::NonWritableChannel => "java/nio/channels/NonWritableChannelException",
            Self::CharacterCoding => "java/nio/charset/CharacterCodingException",
            Self::MalformedInput => "java/nio/charset/MalformedInputException",
            Self::UnmappableCharacter => "java/nio/charset/UnmappableCharacterException",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::FileSystem | Self::CharacterCoding | Self::ClosedChannel => Builtin::IOException,
            Self::NonWritableChannel => Builtin::IllegalStateException,
            Self::NoSuchFile
            | Self::AccessDenied
            | Self::AlreadyExists
            | Self::NotDirectory
            | Self::NotLink => Builtin::IoException(Self::FileSystem),
            Self::DirectoryIterator => Builtin::ConcurrentModificationException,
            Self::MalformedInput | Self::UnmappableCharacter => {
                Builtin::IoException(Self::CharacterCoding)
            }
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::FileSystem => &[PAYLOAD, PAYLOAD],
            Self::MalformedInput | Self::UnmappableCharacter => &[ValType::I32],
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
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Class::FileSystem | Class::NoSuchFile | Class::AccessDenied | Class::AlreadyExists | Class::NotDirectory | Class::NotLink, "<init>", SINGLE_FILE) => Self::FileInit(false),
        (Class::FileSystem | Class::NoSuchFile | Class::AccessDenied | Class::AlreadyExists | Class::NotLink, "<init>", FILES_REASON) => Self::FileInit(true),
        (Class::FileSystem, "getFile", STRING) => Self::FileField(FILE),
        (Class::FileSystem, "getOtherFile", STRING) => Self::FileField(OTHER),
        (Class::FileSystem, "getReason", STRING) => Self::FileField(DETAIL_FIELD),
        (Class::FileSystem, "getMessage", STRING) => Self::FileMessage,
        (Class::DirectoryIterator, "<init>", "(Ljava/io/IOException;)V") => Self::IteratorInit,
        (Class::DirectoryIterator, "getCause", "()Ljava/io/IOException;" | "()Ljava/lang/Throwable;") => Self::IteratorCause,
        (Class::CharacterCoding | Class::ClosedChannel | Class::NonWritableChannel, "<init>", "()V") => Self::CodeInit(false),
        (Class::MalformedInput | Class::UnmappableCharacter, "<init>", "(I)V") => Self::CodeInit(true),
        (Class::MalformedInput | Class::UnmappableCharacter, "getInputLength", "()I") => Self::InputLength,
        (Class::MalformedInput | Class::UnmappableCharacter, "getMessage", STRING) => Self::InputMessage,
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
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
