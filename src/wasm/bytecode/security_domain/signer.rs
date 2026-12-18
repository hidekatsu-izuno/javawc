//! Code-signing values backed by Java certification paths.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::{Builtin, Class, Linker, PAYLOAD, field, virtual_call};
use crate::wasm::bytecode::{
    builder::TextBuilder, collections, concat::word, crypto, documents::nonnull,
    instant::static_call,
};

const PATH: u32 = 0;
const TIME: u32 = 1;
const HASH: u32 = 2;
const PATH_API: Builtin = Builtin::Crypto(crypto::Class::CertPath);
const LIST: Builtin = Builtin::Collections(collections::Class::List);
const STRING: &str = "()Ljava/lang/String;";
const CERTS: &str = "()Ljava/util/List;";

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Path,
    Time(bool),
    Equals,
    Hash(bool),
    Display(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (Class::CodeSigner, "<init>", "(Ljava/security/cert/CertPath;Ljava/security/Timestamp;)V") => Self::Init(false),
        (Class::Timestamp, "<init>", "(Ljava/util/Date;Ljava/security/cert/CertPath;)V") => Self::Init(true),
        (Class::CodeSigner | Class::Timestamp, "getSignerCertPath", "()Ljava/security/cert/CertPath;") => Self::Path,
        (Class::CodeSigner, "getTimestamp", "()Ljava/security/Timestamp;") => Self::Time(false),
        (Class::Timestamp, "getTimestamp", "()Ljava/util/Date;") => Self::Time(true),
        (Class::CodeSigner | Class::Timestamp, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Class::CodeSigner | Class::Timestamp, "hashCode", "()I") => Self::Hash(class == Class::Timestamp),
        (Class::CodeSigner | Class::Timestamp, "toString", STRING) => Self::Display(class == Class::Timestamp),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(date) => {
                nonnull(1, linker, code);
                if date {
                    nonnull(2, linker, code);
                }
                receiver(class, code);
                code.extend([W::LocalGet(if date { 2 } else { 1 }), set(class, PATH)]);
                receiver(class, code);
                code.push(W::LocalGet(if date { 1 } else { 2 }));
                if date {
                    copy_date(linker, code)?;
                }
                code.push(set(class, TIME));
                receiver(class, code);
                code.extend([W::I32Const(-1), set(class, HASH)]);
            }
            Self::Path => field(class, PATH, 0, code),
            Self::Time(date) => {
                field(class, TIME, 0, code);
                if date {
                    copy_date(linker, code)?;
                }
            }
            Self::Equals => equal(class, linker, code)?,
            Self::Hash(date) => hash(class, date, linker, code)?,
            Self::Display(date) => return display(class, date, linker, code),
        }
        Ok(Vec::new())
    }
}

fn receiver(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))]);
}

fn set(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}

fn copy_date<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    code.extend([
        W::Call(virtual_call(Builtin::Date, "getTime", "()J", linker)?),
        crate::wasm::bytecode::date::EMPTY_PENDING,
        W::StructNew(linker.builtin_instance(Builtin::Date)),
    ]);
    Ok(())
}

fn equal<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let stamp_equal = static_call(
        class,
        Builtin::Objects,
        "equals",
        "(Ljava/lang/Object;Ljava/lang/Object;)Z",
        linker,
    )?;
    let path_equal = virtual_call(PATH_API, "equals", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    field(class, TIME, 0, code);
    field(class, TIME, 1, code);
    code.extend([W::Call(stamp_equal), W::If(BlockType::Result(ValType::I32))]);
    field(class, PATH, 0, code);
    field(class, PATH, 1, code);
    code.extend([W::Call(path_equal), W::Else, W::I32Const(0), W::End]);
    Ok(())
}

fn hash<R: Read + Seek>(
    class: u32,
    date: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let hash = static_call(
        class,
        Builtin::Objects,
        "hashCode",
        "(Ljava/lang/Object;)I",
        linker,
    )?;
    field(class, HASH, 0, code);
    code.extend([W::I32Const(-1), W::I32Eq, W::If(BlockType::Empty)]);
    receiver(class, code);
    for index in if date { [TIME, PATH] } else { [PATH, TIME] } {
        field(class, index, 0, code);
        code.push(W::Call(hash));
    }
    code.extend([W::I32Add, set(class, HASH), W::End]);
    field(class, HASH, 0, code);
    Ok(())
}

fn display<R: Read + Seek>(
    class: u32,
    date: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BUILDER: u32 = 1;
    const CERTS_LOCAL: u32 = 2;
    let builder = TextBuilder::start(BUILDER, linker, code)?;
    let value_of = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        linker,
    )?;
    let get_list = virtual_call(PATH_API, "getCertificates", CERTS, linker)?;
    let get_first = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", linker)?;
    if date {
        let date_string = virtual_call(Builtin::Date, "toString", STRING, linker)?;
        builder.append([W::Call(word("(timestamp: ", linker))], code);
        builder.append(
            [
                W::LocalGet(0),
                W::RefCastNonNull(HeapType::Concrete(class)),
                W::StructGet {
                    struct_type_index: class,
                    field_index: TIME,
                },
                W::Call(date_string),
            ],
            code,
        );
    } else {
        builder.append([W::Call(word("(Signer: ", linker))], code);
    }
    field(class, PATH, 0, code);
    code.extend([W::Call(get_list), W::LocalSet(CERTS_LOCAL)]);
    if date {
        let empty = virtual_call(LIST, "isEmpty", "()Z", linker)?;
        builder.append([W::Call(word("TSA: ", linker))], code);
        code.extend([
            W::LocalGet(CERTS_LOCAL),
            W::Call(empty),
            W::If(BlockType::Empty),
        ]);
        builder.append([W::Call(word("<empty>", linker))], code);
        code.push(W::Else);
    }
    builder.append(
        [
            W::LocalGet(CERTS_LOCAL),
            W::I32Const(0),
            W::Call(get_first),
            W::Call(value_of),
        ],
        code,
    );
    if date {
        code.push(W::End);
    } else {
        field(class, TIME, 0, code);
        code.extend([
            W::LocalTee(CERTS_LOCAL),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        builder.append([W::Call(word("timestamp: ", linker))], code);
        builder.append([W::LocalGet(CERTS_LOCAL), W::Call(value_of)], code);
        code.push(W::End);
    }
    builder.append([W::Call(word(")", linker))], code);
    builder.finish(code);
    Ok(vec![PAYLOAD, PAYLOAD])
}
