//! Search criteria for Java X.509 certificates.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::PUBLIC;
use crate::wasm::bytecode::{collections, documents::virtual_call, exceptions, link::NULL_REF};

use super::{Builtin, Class, Linker, PAYLOAD, STRING, cast, cert_path::fail, field, set_field};

const CERT: u32 = 0;
const SERIAL: u32 = 1;
const ISSUER: u32 = 2;
const SUBJECT: u32 = 3;
const VALID: u32 = 4;
const CONSTRAINTS: u32 = 5;
const MATCH_ALL: u32 = 6;
const KEY_USAGE: u32 = 7;
const X509: Builtin = Builtin::Crypto(Class::X509Certificate);
const PRINCIPAL: Builtin = Builtin::Crypto(Class::X500Principal);
const DATE: &str = "()Ljava/util/Date;";
const CLONE: &str = "()Ljava/lang/Object;";
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
];

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init,
    Set(u32),
    Field(u32),
    Name(u32, bool),
    NameInput(u32, bool),
    Date(bool),
    KeyUsage(bool),
    Constraints,
    Clone,
    Match,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::X509CertSelector, "<init>", "()V") => Self::Init,
        (Class::X509CertSelector, "setCertificate", "(Ljava/security/cert/X509Certificate;)V") => Self::Set(CERT),
        (Class::X509CertSelector, "getCertificate", "()Ljava/security/cert/X509Certificate;") => Self::Field(CERT),
        (Class::X509CertSelector, "setSerialNumber", "(Ljava/math/BigInteger;)V") => Self::Set(SERIAL),
        (Class::X509CertSelector, "getSerialNumber", "()Ljava/math/BigInteger;") => Self::Field(SERIAL),
        (Class::X509CertSelector, "setIssuer" | "setSubject", "(Ljavax/security/auth/x500/X500Principal;)V") => Self::Set(if name == "setIssuer" { ISSUER } else { SUBJECT }),
        (Class::X509CertSelector, "setIssuer" | "setSubject", "(Ljava/lang/String;)V" | "([B)V") => Self::NameInput(if name == "setIssuer" { ISSUER } else { SUBJECT }, descriptor == "([B)V"),
        (Class::X509CertSelector, "getIssuer" | "getSubject", "()Ljavax/security/auth/x500/X500Principal;") => Self::Field(if name == "getIssuer" { ISSUER } else { SUBJECT }),
        (Class::X509CertSelector, "getIssuerAsString" | "getSubjectAsString", STRING) => Self::Name(if name == "getIssuerAsString" { ISSUER } else { SUBJECT }, false),
        (Class::X509CertSelector, "getIssuerAsBytes" | "getSubjectAsBytes", "()[B") => Self::Name(if name == "getIssuerAsBytes" { ISSUER } else { SUBJECT }, true),
        (Class::X509CertSelector, "setCertificateValid", "(Ljava/util/Date;)V") => Self::Date(true),
        (Class::X509CertSelector, "getCertificateValid", DATE) => Self::Date(false),
        (Class::X509CertSelector, "setKeyUsage", "([Z)V") => Self::KeyUsage(true),
        (Class::X509CertSelector, "getKeyUsage", "()[Z") => Self::KeyUsage(false),
        (Class::X509CertSelector, "setBasicConstraints", "(I)V") => Self::Constraints,
        (Class::X509CertSelector, "getBasicConstraints", "()I") => Self::Field(CONSTRAINTS),
        (Class::X509CertSelector, "setMatchAllSubjectAltNames", "(Z)V") => Self::Set(MATCH_ALL),
        (Class::X509CertSelector, "getMatchAllSubjectAltNames", "()Z") => Self::Field(MATCH_ALL),
        (Class::X509CertSelector, "clone", CLONE) => Self::Clone,
        (Class::X509CertSelector, "match", "(Ljava/security/cert/Certificate;)Z") => Self::Match,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
    }
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {
                set_field(class, CONSTRAINTS, [W::I32Const(-1)], code);
                set_field(class, MATCH_ALL, [W::I32Const(1)], code);
            }
            Self::Set(slot) => set_field(class, slot, [W::LocalGet(1)], code),
            Self::Field(slot) => field(class, slot, 0, code),
            Self::Constraints => {
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(-2),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                fail(
                    Builtin::IllegalArgumentException,
                    "basic constraints less than -2",
                    linker,
                    code,
                );
                code.push(W::End);
                set_field(class, CONSTRAINTS, [W::LocalGet(1)], code);
            }
            Self::Clone => code.extend([W::LocalGet(0), W::Call(linker.object_clone())]),
            Self::Name(slot, der) => {
                field(class, slot, 0, code);
                code.push(W::LocalSet(1));
                let (name, descriptor) = if der {
                    ("getEncoded", "()[B")
                } else {
                    ("getName", STRING)
                };
                nullable_call(1, virtual_call(PRINCIPAL, name, descriptor, linker)?, code);
                return Ok(vec![PAYLOAD]);
            }
            Self::NameInput(slot, der) => return set_name(class, slot, der, linker, code),
            Self::Date(set) => return date(class, set, linker, code),
            Self::KeyUsage(set) => return usage(class, set, linker, code),
            Self::Match => return matches(class, linker, code),
        }
        Ok(Vec::new())
    }
}

fn nullable_call(value: u32, call: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(value),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(value),
        W::Call(call),
        W::End,
    ]);
}

fn date<R: Read + Seek>(
    class: u32,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let clone = virtual_call(Builtin::Date, "clone", CLONE, linker)?;
    let date = linker.classes.load_builtin(Builtin::Date);
    if set {
        code.extend([W::LocalGet(0), cast(class)]);
    } else {
        field(class, VALID, 0, code);
        code.push(W::LocalSet(1));
    }
    nullable_call(1, clone, code);
    linker.checked_cast(date, 1, code);
    if set {
        code.push(W::StructSet {
            struct_type_index: class,
            field_index: VALID,
        });
        Ok(Vec::new())
    } else {
        Ok(vec![PAYLOAD])
    }
}

fn set_name<R: Read + Seek>(
    class: u32,
    slot: u32,
    der: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let signature = if der {
        "([B)V"
    } else {
        "(Ljava/lang/String;)V"
    };
    let (principal, init) = collections::constructor(class, PRINCIPAL, signature, linker)?;
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    set_field(class, slot, [W::RefNull(NULL_REF)], code);
    code.extend([W::Return, W::End, W::Block(BlockType::Empty)]);
    exceptions::open_catch(code);
    code.extend([
        W::StructNewDefault(principal),
        W::LocalTee(2),
        W::LocalGet(1),
        W::Call(init),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    let invalid = linker.exception(Builtin::IllegalArgumentException);
    code.extend([
        W::LocalTee(2),
        W::RefTestNonNull(HeapType::Concrete(invalid)),
        W::If(BlockType::Empty),
    ]);
    fail(Builtin::IOException, "Invalid name", linker, code);
    code.extend([W::End, W::LocalGet(2), W::Throw(exceptions::TAG), W::End]);
    set_field(class, slot, [W::LocalGet(2)], code);
    Ok(vec![PAYLOAD])
}

fn matches<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let x509 = linker.classes.load_builtin(X509);
    let equals = virtual_call(Builtin::Object, "equals", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(x509)),
        W::I32Eqz,
    ]);
    reject(code);
    for (slot, getter) in [
        (CERT, None),
        (
            SERIAL,
            Some(("getSerialNumber", "()Ljava/math/BigInteger;")),
        ),
        (
            ISSUER,
            Some((
                "getIssuerX500Principal",
                "()Ljavax/security/auth/x500/X500Principal;",
            )),
        ),
        (
            SUBJECT,
            Some((
                "getSubjectX500Principal",
                "()Ljavax/security/auth/x500/X500Principal;",
            )),
        ),
    ] {
        field(class, slot, 0, code);
        code.extend([
            W::LocalTee(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::LocalGet(1),
        ]);
        if let Some((name, descriptor)) = getter {
            code.push(W::Call(virtual_call(X509, name, descriptor, linker)?));
        }
        code.extend([W::Call(equals), W::I32Eqz]);
        reject(code);
        code.push(W::End);
    }
    let check = virtual_call(X509, "checkValidity", "(Ljava/util/Date;)V", linker)?;
    field(class, VALID, 0, code);
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([W::LocalGet(1), W::LocalGet(2), W::Call(check), W::Br(2)]);
    exceptions::close_catch(code);
    let invalid = linker.exception(Builtin::Crypto(Class::CertificateException));
    code.extend([
        W::LocalTee(2),
        W::RefTestNonNull(HeapType::Concrete(invalid)),
    ]);
    reject(code);
    code.extend([W::LocalGet(2), W::Throw(exceptions::TAG), W::End, W::End]);
    let basic = virtual_call(X509, "getBasicConstraints", "()I", linker)?;
    field(class, CONSTRAINTS, 0, code);
    code.extend([
        W::LocalTee(3),
        W::I32Const(-1),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(basic),
        W::LocalSet(4),
        W::LocalGet(3),
        W::I32Const(-2),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(4),
        W::I32Const(-1),
        W::I32Eq,
        W::Else,
        W::LocalGet(4),
        W::LocalGet(3),
        W::I32GeS,
        W::End,
        W::I32Eqz,
    ]);
    reject(code);
    code.push(W::End);
    usage_matches(class, linker, code)?;
    code.push(W::I32Const(1));
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ])
}

fn reject(code: &mut Vec<W<'static>>) {
    code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
}

fn usage<R: Read + Seek>(
    class: u32,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[Z")?;
    if !set {
        field(class, KEY_USAGE, 0, code);
        code.push(W::LocalSet(1));
    }
    super::clone_array(array, 1, 2, 3, true, code);
    if set {
        set_field(class, KEY_USAGE, [W::LocalGet(2)], code);
        Ok(vec![PAYLOAD, ValType::I32])
    } else {
        code.push(W::LocalGet(2));
        Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
    }
}

fn usage_matches<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const REQUIRED: u32 = 2;
    const ACTUAL: u32 = 5;
    const INDEX: u32 = 6;
    let array = linker.classes.load("[Z")?;
    let read = virtual_call(X509, "getKeyUsage", "()[Z", linker)?;
    field(class, KEY_USAGE, 0, code);
    code.extend([
        W::LocalTee(REQUIRED),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(read),
        W::LocalTee(ACTUAL),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(REQUIRED),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(REQUIRED),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGetU(array),
        W::If(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(ACTUAL),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
    ]);
    reject(code);
    code.extend([
        W::LocalGet(ACTUAL),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGetU(array),
        W::I32Eqz,
    ]);
    reject(code);
    code.extend([
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}
