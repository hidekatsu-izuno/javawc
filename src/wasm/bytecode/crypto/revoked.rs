//! Java's certificate revocation exception and reason codes.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, MethodRef, PUBLIC, STATIC};
use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    concat::word,
    documents::{nonnull, virtual_call},
    enums,
    exceptions::THROWABLE_FIELDS,
    instant::static_call,
};

use super::{Builtin, Class, Import, Linker, PAYLOAD, STRING, cast, field, set_field};
use crate::wasm::bytecode::link::NULL_REF;

pub(in crate::wasm::bytecode) const REASONS: &[&str] = &[
    "UNSPECIFIED",
    "KEY_COMPROMISE",
    "CA_COMPROMISE",
    "AFFILIATION_CHANGED",
    "SUPERSEDED",
    "CESSATION_OF_OPERATION",
    "CERTIFICATE_HOLD",
    "UNUSED",
    "REMOVE_FROM_CRL",
    "PRIVILEGE_WITHDRAWN",
    "AA_COMPROMISE",
];

const REVOKED: Class = Class::CertificateRevoked;
const DATE: u32 = THROWABLE_FIELDS.len() as u32;
const REASON: u32 = DATE + 1;
const AUTHORITY: u32 = DATE + 2;
const EXTENSIONS: u32 = DATE + 3;
const MAP: Builtin = Builtin::Collections(Collection::Map);
const COLLECTIONS: Builtin = Builtin::Collections(Collection::Collections);
const MAP_RETURN: &str = "()Ljava/util/Map;";
const VALUES: &str = "()[Ljava/security/cert/CRLReason;";
const GET_DATE: &str = "()Ljava/util/Date;";
const DATE_TIME: &str = "()J";
pub(super) const INIT: &str = "(Ljava/util/Date;Ljava/security/cert/CRLReason;Ljavax/security/auth/x500/X500Principal;Ljava/util/Map;)V";
pub(super) const FIELDS: &[ValType] = &[ValType::I64, PAYLOAD, PAYLOAD, PAYLOAD];

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init,
    Date,
    InvalidityDate,
    Field(u32),
    Message,
    Values,
    ValueOf,
    ExtensionId,
    ExtensionCritical,
    ExtensionBytes,
    ExtensionEncode,
    Abstract,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (REVOKED, "<init>", INIT) => Self::Init,
        (REVOKED, "getRevocationDate", GET_DATE) => Self::Date,
        (REVOKED, "getInvalidityDate", GET_DATE) => Self::InvalidityDate,
        (REVOKED, "getRevocationReason", "()Ljava/security/cert/CRLReason;") => Self::Field(REASON),
        (REVOKED, "getAuthorityName", "()Ljavax/security/auth/x500/X500Principal;") => Self::Field(AUTHORITY),
        (REVOKED, "getExtensions", MAP_RETURN) => Self::Field(EXTENSIONS),
        (REVOKED, "getMessage", STRING) => Self::Message,
        (Class::CrlReason, "values", VALUES) => Self::Values,
        (Class::CrlReason, "valueOf", "(Ljava/lang/String;)Ljava/security/cert/CRLReason;") => Self::ValueOf,
        (Class::CertExtension | Class::CrlReasonExtension, "getId", STRING) => if class == Class::CertExtension { Self::Abstract } else { Self::ExtensionId },
        (Class::CertExtension | Class::CrlReasonExtension, "isCritical", "()Z") => if class == Class::CertExtension { Self::Abstract } else { Self::ExtensionCritical },
        (Class::CertExtension | Class::CrlReasonExtension, "getValue", "()[B") => if class == Class::CertExtension { Self::Abstract } else { Self::ExtensionBytes },
        (Class::CertExtension | Class::CrlReasonExtension, "encode", "(Ljava/io/OutputStream;)V") => if class == Class::CertExtension { Self::Abstract } else { Self::ExtensionEncode },
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Values | Self::ValueOf => STATIC,
                Self::Abstract => ABSTRACT,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {
                init(class, linker, code)?;
                return Ok(vec![PAYLOAD]);
            }
            Self::Date => {
                field(class, DATE, 0, code);
                code.extend([
                    crate::wasm::bytecode::date::EMPTY_PENDING,
                    W::StructNew(linker.builtin_instance(Builtin::Date)),
                ]);
            }
            Self::InvalidityDate => return invalidity_date(linker, code),
            Self::Field(slot) => field(class, slot, 0, code),
            Self::Message => message(class, linker, code)?,
            Self::Values => enums::values(Builtin::Crypto(Class::CrlReason), linker, code)?,
            Self::ValueOf => enums::value_of(Builtin::Crypto(Class::CrlReason), linker, code),
            Self::ExtensionId => code.push(W::Call(word("2.5.29.21", linker))),
            Self::ExtensionCritical => field(class, 1, 0, code),
            Self::ExtensionBytes => extension_bytes(class, false, linker, code)?,
            Self::ExtensionEncode => {
                nonnull(1, linker, code);
                let write = virtual_call(Builtin::OutputStream, "write", "([B)V", linker)?;
                code.push(W::LocalGet(1));
                extension_bytes(class, true, linker, code)?;
                code.push(W::Call(write));
            }
            Self::Abstract => code.push(W::Unreachable),
        }
        Ok(Vec::new())
    }
}

fn invalidity_date<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let extensions = virtual_call(
        Builtin::Crypto(REVOKED),
        "getExtensions",
        MAP_RETURN,
        linker,
    )?;
    let get = virtual_call(MAP, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", linker)?;
    let extension = Builtin::Crypto(Class::CertExtension);
    let get_value = virtual_call(extension, "getValue", "()[B", linker)?;
    let bytes = linker.classes.load("[B")?;
    code.extend([
        W::LocalGet(0),
        W::Call(extensions),
        W::Call(word("2.5.29.24", linker)),
        W::Call(get),
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(get_value),
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(1),
        cast(bytes),
        W::Call(linker.import(Import::CertificateInvalidityDate)),
        W::LocalTee(2),
        W::I64Const(i64::MIN),
        W::I64Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(2),
        crate::wasm::bytecode::date::EMPTY_PENDING,
        W::StructNew(linker.builtin_instance(Builtin::Date)),
        W::End,
    ]);
    Ok(vec![PAYLOAD, ValType::I64])
}

fn init<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let parent = Builtin::Crypto(Class::CertificateException);
    let parent_type = linker.classes.load_builtin(parent);
    let initialize = linker
        .construct(
            class,
            &MethodRef {
                class: parent.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            parent_type,
            class,
        )?
        .context("CertificateException initializer")?;
    code.extend([W::LocalGet(0), W::Call(initialize)]);
    for argument in 1..=4 {
        nonnull(argument, linker, code);
    }
    let get_time = virtual_call(Builtin::Date, "getTime", DATE_TIME, linker)?;
    let (map, init) = collections::constructor(
        class,
        Builtin::Collections(Collection::HashMap),
        "()V",
        linker,
    )?;
    let key = linker.runtime_string();
    let value = linker
        .classes
        .load_builtin(Builtin::Crypto(Class::CertExtension));
    let key = linker.class_mirror(key).1;
    let value = linker.class_mirror(value).1;
    let checked = static_call(
        class,
        COLLECTIONS,
        "checkedMap",
        "(Ljava/util/Map;Ljava/lang/Class;Ljava/lang/Class;)Ljava/util/Map;",
        linker,
    )?;
    let put_all = virtual_call(MAP, "putAll", "(Ljava/util/Map;)V", linker)?;
    let wrap = static_call(
        class,
        COLLECTIONS,
        "unmodifiableMap",
        "(Ljava/util/Map;)Ljava/util/Map;",
        linker,
    )?;
    set_field(class, DATE, [W::LocalGet(1), W::Call(get_time)], code);
    set_field(class, REASON, [W::LocalGet(2)], code);
    set_field(class, AUTHORITY, [W::LocalGet(3)], code);
    code.extend([
        W::StructNewDefault(map),
        W::LocalTee(5),
        W::Call(init),
        W::LocalGet(5),
        W::Call(key),
        W::Call(value),
        W::Call(checked),
        W::LocalTee(5),
        W::LocalGet(4),
        W::Call(put_all),
    ]);
    set_field(class, EXTENSIONS, [W::LocalGet(5), W::Call(wrap)], code);
    Ok(())
}

fn message<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let concat = virtual_call(
        Builtin::String,
        "concat",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    let text = virtual_call(Builtin::Object, "toString", STRING, linker)?;
    let keys = virtual_call(MAP, "keySet", "()Ljava/util/Set;", linker)?;
    for (label, slot) in [
        ("Certificate has been revoked, reason: ", REASON),
        (", revocation date: ", DATE),
        (", authority: ", AUTHORITY),
        (", extension OIDs: ", EXTENSIONS),
    ] {
        code.push(W::Call(word(label, linker)));
        if slot != REASON {
            code.push(W::Call(concat));
        }
        field(class, slot, 0, code);
        if slot == DATE {
            code.extend([
                crate::wasm::bytecode::date::EMPTY_PENDING,
                W::StructNew(linker.builtin_instance(Builtin::Date)),
            ]);
        } else if slot == EXTENSIONS {
            code.push(W::Call(keys));
        }
        code.extend([W::Call(text), W::Call(concat)]);
    }
    Ok(())
}

fn extension_bytes<R: Read + Seek>(
    class: u32,
    wrapped: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[B")?;
    let append = |bytes: &[i32], code: &mut Vec<W<'static>>| {
        code.extend(bytes.iter().copied().map(W::I32Const));
    };
    if wrapped {
        field(class, 1, 0, code);
        code.push(W::If(BlockType::Result(PAYLOAD)));
        append(
            &[
                0x30, 0x0d, 0x06, 0x03, 0x55, 0x1d, 0x15, 0x01, 0x01, 0xff, 0x04, 0x03, 0x0a, 0x01,
            ],
            code,
        );
        field(class, 0, 0, code);
        code.extend([
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 15,
            },
            W::Else,
        ]);
        append(
            &[0x30, 0x0a, 0x06, 0x03, 0x55, 0x1d, 0x15, 0x04, 0x03],
            code,
        );
    }
    append(&[0x0a, 0x01], code);
    field(class, 0, 0, code);
    code.push(W::ArrayNewFixed {
        array_type_index: array,
        array_size: if wrapped { 12 } else { 3 },
    });
    if wrapped {
        code.push(W::End);
    }
    Ok(())
}
