pub(super) mod times;
use std::io::{Read, Seek};
use times::{ACCESS, CREATION, MODIFIED};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use super::super::{
    concat::word,
    documents::{cast, field, virtual_call},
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
pub(super) const MISSING_TIME: i64 = -1;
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
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Copy,
    Clone,
    Field(u32),
    Set(u32),
    Time,
    Modified,
    SetLocal,
    GetLocal,
    SetTime(u32),
    Directory,
    Hash,
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Entry | Class::JarEntry, "<init>", "(Ljava/lang/String;)V") => Self::Init,
        (Class::Entry, "<init>", "(Ljava/util/zip/ZipEntry;)V") => Self::Copy,
        (Class::Entry, "clone", "()Ljava/lang/Object;") => Self::Clone,
        (Class::Entry, "getName", "()Ljava/lang/String;") => Self::Field(NAME),
        (Class::Entry, "toString", "()Ljava/lang/String;") => Self::Text,
        (Class::Entry, "getSize", "()J") => Self::Field(SIZE),
        (Class::Entry, "getCompressedSize", "()J") => Self::Field(COMPRESSED),
        (Class::Entry, "getCrc", "()J") => Self::Field(CRC),
        (Class::Entry, "getMethod", "()I") => Self::Field(METHOD),
        (Class::Entry, "getExtra", "()[B") => Self::Field(EXTRA),
        (Class::Entry, "getComment", "()Ljava/lang/String;") => Self::Field(COMMENT),
        (Class::Entry, "getCreationTime", "()Ljava/nio/file/attribute/FileTime;") => Self::Field(CREATION),
        (Class::Entry, "setCreationTime", "(Ljava/nio/file/attribute/FileTime;)Ljava/util/zip/ZipEntry;") => Self::SetTime(CREATION),
        (Class::Entry, "getLastAccessTime", "()Ljava/nio/file/attribute/FileTime;") => Self::Field(ACCESS),
        (Class::Entry, "setLastAccessTime", "(Ljava/nio/file/attribute/FileTime;)Ljava/util/zip/ZipEntry;") => Self::SetTime(ACCESS),
        (Class::Entry, "getLastModifiedTime", "()Ljava/nio/file/attribute/FileTime;") => Self::Modified,
        (Class::Entry, "setLastModifiedTime", "(Ljava/nio/file/attribute/FileTime;)Ljava/util/zip/ZipEntry;") => Self::SetTime(MODIFIED),
        (Class::Entry, "setTimeLocal", "(Ljava/time/LocalDateTime;)V") => Self::SetLocal,
        (Class::Entry, "getTimeLocal", "()Ljava/time/LocalDateTime;") => Self::GetLocal,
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
            Self::Copy => copy(class, linker, code),
            Self::Clone => {
                // Object.clone preserves the concrete JarEntry or user subclass.
                // Only the mutable extra bytes need an independent copy.
                let clone = linker.object_clone();
                code.extend([W::LocalGet(0), W::Call(clone), W::LocalSet(1)]);
                field(class, EXTRA, 0, code);
                code.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                set(class, 1, EXTRA, [W::LocalGet(2), W::Call(clone)], code);
                code.extend([W::End, W::LocalGet(1)]);
                return Ok(vec![PAYLOAD, PAYLOAD]);
            }
            Self::Init => {
                require_argument("name", linker, code);
                let length = virtual_call(Builtin::String, "length", "()I", linker)?;
                code.extend([
                    W::LocalGet(1),
                    W::Call(length),
                    W::I32Const(max_name_length(linker.classes.target_release())),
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
            Self::Modified => times::get_modified(class, linker, code)?,
            Self::SetTime(slot) => times::store(class, slot, linker, code)?,
            Self::Time => times::get_time(class, linker, code)?,
            Self::GetLocal => return times::get_local(class, linker, code),
            Self::SetLocal => return times::set_local(class, linker, code),
            Self::Set(TIME) => return times::set_millis(class, linker, code),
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
                    EXTRA | COMMENT if linker.classes.target_release() >= 25 => {
                        exceeds_header(class, key, linker, code)?;
                        Some(if key == EXTRA {
                            "invalid extra field length"
                        } else {
                            "entry comment too long"
                        })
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
                if key == EXTRA {
                    times::decode(class, 0, 1, 2, linker, code)?;
                    return Ok(vec![ValType::I64]);
                }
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

fn require_argument<R: Read + Seek>(
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(word(name, linker)),
        code,
    );
    code.push(W::End);
}

pub(super) fn copy<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    require_argument("entry", linker, code);
    let source = linker
        .classes
        .load_builtin(Builtin::ZipReader(Class::Entry));
    for slot in 0..FIELDS.len() as u32 {
        code.extend([W::LocalGet(0), cast(class)]);
        field(source, slot, 1, code);
        code.push(W::StructSet {
            struct_type_index: class,
            field_index: slot,
        });
    }
}

// JDK 25 reserves the fixed central directory header before counting
// UTF-16 name/comment units and extra bytes. Encoding is checked at output.
fn max_name_length(release: u16) -> i32 {
    if release >= 25 { 65535 - 46 } else { 65535 }
}

fn exceeds_header<R: Read + Seek>(
    class: u32,
    changed: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let length = virtual_call(Builtin::String, "length", "()I", linker)?;
    let bytes = linker.classes.load("[B")?;
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
    ]);
    field(class, NAME, 0, code);
    code.extend([W::Call(length), W::I64ExtendI32U]);
    for slot in [COMMENT, EXTRA] {
        if slot == changed {
            code.push(W::LocalGet(1));
        } else {
            field(class, slot, 0, code);
            code.extend([
                W::RefIsNull,
                W::If(BlockType::Result(ValType::I32)),
                W::I32Const(0),
                W::Else,
            ]);
            field(class, slot, 0, code);
        }
        if slot == COMMENT {
            code.push(W::Call(length));
        } else {
            code.extend([cast(bytes), W::ArrayLen]);
        }
        if slot != changed {
            code.push(W::End);
        }
        code.extend([W::I64ExtendI32U, W::I64Add]);
    }
    code.extend([
        W::I64Const(i64::from(max_name_length(linker.classes.target_release()))),
        W::I64GtU,
        W::End,
    ]);
    Ok(())
}
