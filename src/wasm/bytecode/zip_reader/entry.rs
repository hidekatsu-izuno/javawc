use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use super::super::{
    concat::word,
    documents::{field, nonnull, virtual_call},
    exceptions::{self, PAYLOAD},
    link::Linker,
};
use super::{Builtin, Class, set};

pub(super) const NAME: u32 = 0;
pub(super) const SIZE: u32 = 1;
pub(super) const COMPRESSED: u32 = 2;
pub(super) const CRC: u32 = 3;
pub(super) const METHOD: u32 = 4;
pub(super) const EXTRA: u32 = 5;
pub(super) const COMMENT: u32 = 6;
pub(super) const TIME: u32 = 7;
pub(super) const EXPLICIT_COMPRESSED: u32 = 8;
pub(super) const MISSING_TIME: i64 = i64::MIN;
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I64,
    ValType::I64,
    ValType::I64,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    ValType::I64,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Field(u32),
    Set(u32),
    Time,
    Directory,
    Hash,
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Entry | Class::JarEntry, "<init>", "(Ljava/lang/String;)V") => Self::Init,
        (Class::Entry, "getName", "()Ljava/lang/String;") => Self::Field(NAME),
        (Class::Entry, "toString", "()Ljava/lang/String;") => Self::Text,
        (Class::Entry, "getSize", "()J") => Self::Field(SIZE),
        (Class::Entry, "getCompressedSize", "()J") => Self::Field(COMPRESSED),
        (Class::Entry, "getCrc", "()J") => Self::Field(CRC),
        (Class::Entry, "getMethod", "()I") => Self::Field(METHOD),
        (Class::Entry, "getExtra", "()[B") => Self::Field(EXTRA),
        (Class::Entry, "getComment", "()Ljava/lang/String;") => Self::Field(COMMENT),
        (Class::Entry, "getTime", "()J") => Self::Time,
        (Class::Entry, "setTime", "(J)V") => Self::Set(TIME),
        (Class::Entry, "setSize", "(J)V") => Self::Set(SIZE),
        (Class::Entry, "setCompressedSize", "(J)V") => Self::Set(COMPRESSED),
        (Class::Entry, "setCrc", "(J)V") => Self::Set(CRC),
        (Class::Entry, "setMethod", "(I)V") => Self::Set(METHOD),
        (Class::Entry, "setExtra", "([B)V") => Self::Set(EXTRA),
        (Class::Entry, "setComment", "(Ljava/lang/String;)V") => Self::Set(COMMENT),
        (Class::Entry, "isDirectory", "()Z") => Self::Directory,
        (Class::Entry, "hashCode", "()I") => Self::Hash,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {
                nonnull(1, linker, code);
                let length = virtual_call(Builtin::String, "length", "()I", linker)?;
                code.extend([
                    W::LocalGet(1),
                    W::Call(length),
                    W::I32Const(65535),
                    W::I32GtU,
                    W::If(BlockType::Empty),
                ]);
                let invalid = linker.exception(Builtin::IllegalArgumentException);
                exceptions::throw_new_with_message(
                    invalid,
                    W::Call(word("entry name too long", linker)),
                    code,
                );
                code.push(W::End);
                set(class, 0, NAME, [W::LocalGet(1)], code);
                for key in [SIZE, COMPRESSED, CRC] {
                    set(class, 0, key, [W::I64Const(-1)], code);
                }
                set(class, 0, METHOD, [W::I32Const(-1)], code);
                set(class, 0, TIME, [W::I64Const(MISSING_TIME)], code);
            }
            Self::Field(key) => field(class, key, 0, code),
            Self::Text => code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::ZipReader(Class::Entry),
                    "getName",
                    "()Ljava/lang/String;",
                    linker,
                )?),
            ]),
            Self::Time => {
                field(class, TIME, 0, code);
                code.extend([
                    W::LocalTee(1),
                    W::I64Const(MISSING_TIME),
                    W::I64Eq,
                    W::If(BlockType::Result(ValType::I64)),
                    W::I64Const(-1),
                    W::Else,
                    W::LocalGet(1),
                    W::End,
                ]);
                return Ok(vec![ValType::I64]);
            }
            Self::Set(key) => {
                let message = match key {
                    SIZE => {
                        code.extend([W::LocalGet(1), W::I64Const(0), W::I64LtS]);
                        Some("invalid entry size")
                    }
                    CRC => {
                        code.extend([W::LocalGet(1), W::I64Const(u32::MAX as i64), W::I64GtU]);
                        Some("invalid entry crc-32")
                    }
                    METHOD => {
                        invalid_method(code);
                        Some("invalid compression method")
                    }
                    EXTRA => {
                        let bytes = linker.classes.load("[B")?;
                        code.extend([
                            W::LocalGet(1),
                            W::RefIsNull,
                            W::If(BlockType::Result(ValType::I32)),
                            W::I32Const(0),
                            W::Else,
                            W::LocalGet(1),
                            super::super::documents::cast(bytes),
                            W::ArrayLen,
                            W::I32Const(u16::MAX as i32),
                            W::I32GtU,
                            W::End,
                        ]);
                        Some("invalid extra field length")
                    }
                    _ => None,
                };
                if let Some(message) = message {
                    code.push(W::If(BlockType::Empty));
                    exceptions::throw_new_with_message(
                        linker.exception(Builtin::IllegalArgumentException),
                        W::Call(word(message, linker)),
                        code,
                    );
                    code.push(W::End);
                }
                set(class, 0, key, [W::LocalGet(1)], code);
                if key == COMPRESSED {
                    set(class, 0, EXPLICIT_COMPRESSED, [W::I32Const(1)], code);
                }
            }
            Self::Directory => {
                let ends =
                    virtual_call(Builtin::String, "endsWith", "(Ljava/lang/String;)Z", linker)?;
                field(class, NAME, 0, code);
                code.extend([W::Call(word("/", linker)), W::Call(ends)]);
            }
            Self::Hash => {
                let hash = virtual_call(Builtin::String, "hashCode", "()I", linker)?;
                field(class, NAME, 0, code);
                code.push(W::Call(hash));
            }
        }
        Ok(Vec::new())
    }
}

pub(super) fn invalid_method(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::I32Ne,
        W::LocalGet(1),
        W::I32Const(8),
        W::I32Ne,
        W::I32And,
    ]);
}
