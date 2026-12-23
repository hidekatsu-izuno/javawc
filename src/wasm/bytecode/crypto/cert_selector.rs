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
const SUBJECT_ID: u32 = 8;
const AUTHORITY_ID: u32 = 9;
const PUBLIC_KEY: u32 = 10;
const PRIVATE_VALID: u32 = 11;
const KEY_ALG: u32 = 12;
const EXTENDED: u32 = 13;
const POLICY: u32 = 14;
const SAN: u32 = 15;
const PATH_NAMES: u32 = 16;
const NAME_CONSTRAINTS: u32 = 17;
const SET: Builtin = Builtin::Collections(collections::Class::Set);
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
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    super::EXTERN,
    super::EXTERN,
    PAYLOAD,
];

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init,
    Set(u32),
    Field(u32),
    Name(u32, bool),
    NameInput(u32, bool),
    Date(u32, bool),
    PublicKey,
    KeyAlgorithm,
    Oids(u32),
    Bytes(u32, bool),
    Constraints,
    SetNames(u32, bool),
    Names(u32),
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
        (Class::X509CertSelector, "setCertificateValid", "(Ljava/util/Date;)V") => Self::Date(VALID,true),
        (Class::X509CertSelector, "getCertificateValid", DATE) => Self::Date(VALID,false),
        (Class::X509CertSelector, "setPrivateKeyValid","(Ljava/util/Date;)V")=>Self::Date(PRIVATE_VALID,true),
        (Class::X509CertSelector, "getPrivateKeyValid",DATE)=>Self::Date(PRIVATE_VALID,false),
        (Class::X509CertSelector, "setSubjectPublicKey","([B)V")=>Self::PublicKey,
        (Class::X509CertSelector, "setSubjectPublicKeyAlgID","(Ljava/lang/String;)V")=>Self::KeyAlgorithm,
        (Class::X509CertSelector, "getSubjectPublicKeyAlgID",STRING)=>Self::Field(KEY_ALG),
        (Class::X509CertSelector, "getPolicy" | "getExtendedKeyUsage","()Ljava/util/Set;")=>Self::Field(if name=="getPolicy"{POLICY}else{EXTENDED}),
        (Class::X509CertSelector, "setPolicy" | "setExtendedKeyUsage","(Ljava/util/Set;)V")=>Self::Oids(if name=="setPolicy"{POLICY}else{EXTENDED}),
        (Class::X509CertSelector, "setKeyUsage", "([Z)V") => Self::Bytes(KEY_USAGE,true),
        (Class::X509CertSelector, "getKeyUsage", "()[Z") => Self::Bytes(KEY_USAGE,false),
        (Class::X509CertSelector, "setSubjectKeyIdentifier" | "setAuthorityKeyIdentifier", "([B)V") => Self::Bytes(if name=="setSubjectKeyIdentifier" {SUBJECT_ID} else {AUTHORITY_ID},true),
        (Class::X509CertSelector, "getSubjectKeyIdentifier" | "getAuthorityKeyIdentifier", "()[B") => Self::Bytes(if name=="getSubjectKeyIdentifier" {SUBJECT_ID} else {AUTHORITY_ID},false),
        (Class::X509CertSelector, "setSubjectPublicKey", "(Ljava/security/PublicKey;)V") => Self::Set(PUBLIC_KEY),
        (Class::X509CertSelector, "getSubjectPublicKey", "()Ljava/security/PublicKey;") => Self::Field(PUBLIC_KEY),
        (Class::X509CertSelector, "setBasicConstraints", "(I)V") => Self::Constraints,
        (Class::X509CertSelector, "getBasicConstraints", "()I") => Self::Field(CONSTRAINTS),
        (Class::X509CertSelector, "setMatchAllSubjectAltNames", "(Z)V") => Self::Set(MATCH_ALL),
        (Class::X509CertSelector, "getMatchAllSubjectAltNames", "()Z") => Self::Field(MATCH_ALL),
        (Class::X509CertSelector, "addSubjectAlternativeName", "(ILjava/lang/String;)V" | "(I[B)V") => Self::SetNames(SAN,true),
        (Class::X509CertSelector, "setSubjectAlternativeNames", "(Ljava/util/Collection;)V") => Self::SetNames(SAN,false),
        (Class::X509CertSelector, "getSubjectAlternativeNames", "()Ljava/util/Collection;") => Self::Names(SAN),
        (Class::X509CertSelector, "addPathToName", "(ILjava/lang/String;)V" | "(I[B)V") => Self::SetNames(PATH_NAMES,true),
        (Class::X509CertSelector, "setPathToNames", "(Ljava/util/Collection;)V") => Self::SetNames(PATH_NAMES,false),
        (Class::X509CertSelector, "getPathToNames", "()Ljava/util/Collection;") => Self::Names(PATH_NAMES),
        (Class::X509CertSelector, "setNameConstraints", "([B)V") => Self::Bytes(NAME_CONSTRAINTS,true),
        (Class::X509CertSelector, "getNameConstraints", "()[B") => Self::Bytes(NAME_CONSTRAINTS,false),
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
            Self::SetNames(slot, add) => {
                return set_names(class, slot, add, linker, code);
            }
            Self::Names(slot) => {
                return super::alternate_names::selector_names(class, slot, linker, code);
            }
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
            Self::Date(slot, set) => return date(class, slot, set, linker, code),
            Self::Oids(slot) => return set_oids(class, slot, linker, code),
            Self::KeyAlgorithm => {
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                validate_oid(1, linker, code)?;
                code.push(W::End);
                set_field(class, KEY_ALG, [W::LocalGet(1)], code);
            }
            Self::PublicKey => {
                code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                set_field(class, PUBLIC_KEY, [W::RefNull(NULL_REF)], code);
                code.extend([
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    cast(linker.classes.load("[B")?),
                    W::Call(linker.import(super::Import::SelectorPublicKey)),
                    W::LocalTee(2),
                    W::RefIsNull,
                ]);
                super::fail_if(Builtin::IOException, linker, code);
                code.extend([W::LocalGet(0), cast(class)]);
                super::signature::wrap_key(2, false, linker, code);
                code.push(W::StructSet {
                    struct_type_index: class,
                    field_index: PUBLIC_KEY,
                });
                return Ok(vec![super::EXTERN]);
            }
            Self::Bytes(slot, set) => return usage(class, slot, set, linker, code),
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

pub(super) fn date<R: Read + Seek>(
    class: u32,
    slot: u32,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let clone = virtual_call(Builtin::Date, "clone", CLONE, linker)?;
    let date = linker.classes.load_builtin(Builtin::Date);
    if set {
        code.extend([W::LocalGet(0), cast(class)]);
    } else {
        field(class, slot, 0, code);
        code.push(W::LocalSet(1));
    }
    nullable_call(1, clone, code);
    linker.checked_cast(date, 1, code);
    if set {
        code.push(W::StructSet {
            struct_type_index: class,
            field_index: slot,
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
    match_extra(class, linker, code)?;
    let extension = virtual_call(
        Builtin::Crypto(Class::X509Extension),
        "getExtensionValue",
        "(Ljava/lang/String;)[B",
        linker,
    )?;
    for (slot, oid) in [(SUBJECT_ID, "2.5.29.14"), (AUTHORITY_ID, "2.5.29.35")] {
        field(class, slot, 0, code);
        code.extend([
            W::LocalTee(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Call(crate::wasm::bytecode::concat::word(oid, linker)),
            W::Call(extension),
            W::RefCastNullable(crate::wasm::bytecode::arrays::ARRAY_HEAP),
            W::LocalGet(2),
            W::RefCastNonNull(crate::wasm::bytecode::arrays::ARRAY_HEAP),
            W::Call(linker.import(super::Import::CertificateIdentifierMatch)),
            W::I32Eqz,
        ]);
        reject(code);
        code.push(W::End);
    }
    field(class, PUBLIC_KEY, 0, code);
    let encoded = virtual_call(Builtin::Crypto(Class::Key), "getEncoded", "()[B", linker)?;
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(encoded),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Crypto(Class::Certificate),
            "getPublicKey",
            "()Ljava/security/PublicKey;",
            linker,
        )?),
        W::Call(encoded),
        W::Call(crate::wasm::bytecode::instant::static_call(
            class,
            Builtin::Streams(crate::wasm::bytecode::streams::Class::Arrays),
            "equals",
            "([B[B)Z",
            linker,
        )?),
        W::I32Eqz,
    ]);
    reject(code);
    code.push(W::End);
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
    slot: u32,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker
        .classes
        .load(if slot == KEY_USAGE { "[Z" } else { "[B" })?;
    if !set {
        field(class, slot, 0, code);
        code.push(W::LocalSet(1));
    }
    if set && slot == NAME_CONSTRAINTS {
        let chars = linker.classes.load("[C")?;
        code.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            cast(array),
            W::I32Const(0),
            W::ArrayNewDefault(chars),
            W::Call(linker.import(super::Import::CertificateAnchorConstraints)),
            W::LocalTee(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(2),
            cast(chars),
            W::StructNew(linker.runtime_string()),
            W::LocalSet(2),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IOException),
            W::LocalGet(2),
            code,
        );
        code.extend([W::End, W::End]);
    }
    super::clone_array(array, 1, 2, 3, true, code);
    if set {
        set_field(class, slot, [W::LocalGet(2)], code);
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

fn validate_oid<R: Read + Seek>(
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    super::text(local, l, c)?;
    c.extend([
        W::Call(l.import(super::Import::SelectorOidValid)),
        W::I32Eqz,
    ]);
    super::fail_if(Builtin::IOException, l, c);
    Ok(())
}

fn set_oids<R: Read + Seek>(
    class: u32,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use W::*;
    let iter = Builtin::Collections(collections::Class::Iterator);
    c.extend([LocalGet(1), RefIsNull, If(BlockType::Empty)]);
    set_field(class, slot, [RefNull(NULL_REF)], c);
    c.extend([Return, End]);
    let (copy, init) = collections::constructor(
        class,
        Builtin::Collections(collections::Class::HashSet),
        "(Ljava/util/Collection;)V",
        l,
    )?;
    c.extend([StructNewDefault(copy), LocalTee(2), LocalGet(1), Call(init)]);
    if slot == EXTENDED {
        c.extend([
            LocalGet(2),
            Call(virtual_call(SET, "isEmpty", "()Z", l)?),
            If(BlockType::Empty),
        ]);
        set_field(class, slot, [RefNull(NULL_REF)], c);
        c.extend([Return, End]);
    }
    c.extend([
        LocalGet(2),
        Call(virtual_call(SET, "iterator", "()Ljava/util/Iterator;", l)?),
        LocalSet(3),
        Block(BlockType::Empty),
        Loop(BlockType::Empty),
        LocalGet(3),
        Call(virtual_call(iter, "hasNext", "()Z", l)?),
        I32Eqz,
        BrIf(1),
        LocalGet(3),
        Call(virtual_call(iter, "next", CLONE, l)?),
        LocalTee(4),
        RefTestNonNull(HeapType::Concrete(l.runtime_string())),
        I32Eqz,
    ]);
    super::fail_if(
        if slot == POLICY {
            Builtin::IOException
        } else {
            Builtin::ClassCastException
        },
        l,
        c,
    );
    validate_oid(4, l, c)?;
    c.extend([Br(0), End, End]);
    let freeze = crate::wasm::bytecode::instant::static_call(
        class,
        Builtin::Collections(collections::Class::Collections),
        "unmodifiableSet",
        "(Ljava/util/Set;)Ljava/util/Set;",
        l,
    )?;
    set_field(class, slot, [LocalGet(2), Call(freeze)], c);
    Ok(vec![PAYLOAD; 3])
}

fn match_extra<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::arrays::ARRAY_HEAP;
    use W::*;
    field(class, KEY_ALG, 0, c);
    c.extend([
        LocalTee(2),
        RefIsNull,
        I32Eqz,
        If(BlockType::Empty),
        LocalGet(1),
        Call(virtual_call(
            Builtin::Crypto(Class::Certificate),
            "getPublicKey",
            "()Ljava/security/PublicKey;",
            l,
        )?),
        Call(virtual_call(
            Builtin::Crypto(Class::Key),
            "getEncoded",
            "()[B",
            l,
        )?),
        LocalTee(5),
        RefIsNull,
    ]);
    reject(c);
    c.extend([LocalGet(5), RefCastNonNull(ARRAY_HEAP)]);
    super::text(2, l, c)?;
    c.extend([Call(l.import(super::Import::SelectorKeyAlgorithm)), I32Eqz]);
    reject(c);
    c.push(End);
    let getter = virtual_call(
        Builtin::Crypto(Class::X509Extension),
        "getExtensionValue",
        "(Ljava/lang/String;)[B",
        l,
    )?;
    field(class, PATH_NAMES, 0, c);
    c.extend([RefIsNull, I32Eqz, If(BlockType::Empty)]);
    field(class, PATH_NAMES, 0, c);
    c.extend([
        RefAsNonNull,
        LocalGet(1),
        Call(crate::wasm::bytecode::concat::word("2.5.29.30", l)),
        Call(getter),
        RefCastNullable(ARRAY_HEAP),
        Call(l.import(super::Import::SelectorPathNames)),
        I32Eqz,
    ]);
    reject(c);
    c.push(End);
    field(class, NAME_CONSTRAINTS, 0, c);
    c.extend([RefIsNull, I32Eqz, If(BlockType::Empty)]);
    field(class, NAME_CONSTRAINTS, 0, c);
    c.extend([
        RefCastNonNull(ARRAY_HEAP),
        LocalGet(1),
        Call(virtual_call(
            X509,
            "getSubjectX500Principal",
            "()Ljavax/security/auth/x500/X500Principal;",
            l,
        )?),
        Call(virtual_call(PRINCIPAL, "getEncoded", "()[B", l)?),
        RefCastNonNull(ARRAY_HEAP),
        LocalGet(1),
        Call(crate::wasm::bytecode::concat::word("2.5.29.17", l)),
        Call(getter),
        RefCastNullable(ARRAY_HEAP),
        Call(l.import(super::Import::SelectorConstraints)),
        I32Eqz,
    ]);
    reject(c);
    c.push(End);
    field(class, SAN, 0, c);
    c.extend([RefIsNull, I32Eqz, If(BlockType::Empty)]);
    field(class, SAN, 0, c);
    c.extend([
        RefAsNonNull,
        LocalGet(1),
        Call(crate::wasm::bytecode::concat::word("2.5.29.17", l)),
        Call(getter),
        RefCastNullable(ARRAY_HEAP),
    ]);
    field(class, MATCH_ALL, 0, c);
    c.extend([Call(l.import(super::Import::SelectorMatchNames)), I32Eqz]);
    reject(c);
    c.push(End);
    for (slot, oid, mode) in [
        (EXTENDED, "2.5.29.37", 0),
        (POLICY, "2.5.29.32", 1),
        (PRIVATE_VALID, "2.5.29.16", 2),
    ] {
        field(class, slot, 0, c);
        c.extend([
            LocalTee(2),
            RefIsNull,
            I32Eqz,
            If(BlockType::Empty),
            LocalGet(1),
            Call(crate::wasm::bytecode::concat::word(oid, l)),
            Call(getter),
            RefCastNullable(ARRAY_HEAP),
        ]);
        if slot == PRIVATE_VALID {
            c.extend([
                RefNull(ARRAY_HEAP),
                LocalGet(2),
                Call(virtual_call(Builtin::Date, "getTime", "()J", l)?),
            ]);
        } else {
            c.extend([
                LocalGet(2),
                Call(virtual_call(SET, "toArray", "()[Ljava/lang/Object;", l)?),
                RefCastNonNull(ARRAY_HEAP),
                I64Const(0),
            ]);
        }
        c.extend([
            I32Const(mode),
            Call(l.import(super::Import::SelectorExtension)),
            I32Eqz,
        ]);
        reject(c);
        c.push(End);
    }
    Ok(())
}

// Build an immutable snapshot. A malformed row must leave the original selector intact,
// and Object.clone can then safely share the snapshot until either selector changes.
fn set_names<R: Read + Seek>(
    class: u32,
    slot: u32,
    add: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::{arrays::ARRAY_HEAP, boxing::Primitive};
    use W::*;
    const HANDLE: u32 = 3;
    const KIND: u32 = 4;
    const VALUE: u32 = 5;
    const ITER: u32 = 6;
    const ROW: u32 = 7;
    let mut locals = vec![];
    if add {
        field(class, slot, 0, c);
        c.extend([
            LocalSet(HANDLE),
            LocalGet(1),
            LocalSet(KIND),
            LocalGet(2),
            LocalSet(VALUE),
        ]);
    } else {
        locals.push(PAYLOAD); // local 2, the second argument in the add overloads
        let collection = Builtin::Collections(collections::Class::Collection);
        let iterator = Builtin::Collections(collections::Class::Iterator);
        let list = Builtin::Collections(collections::Class::List);
        let integer = Builtin::Wrapper(Primitive::Int);
        let get = virtual_call(list, "get", "(I)Ljava/lang/Object;", l)?;
        c.extend([
            LocalGet(1),
            RefIsNull,
            I32Eqz,
            If(BlockType::Empty),
            LocalGet(1),
            Call(virtual_call(
                collection,
                "iterator",
                "()Ljava/util/Iterator;",
                l,
            )?),
            LocalSet(ITER),
            Block(BlockType::Empty),
            Loop(BlockType::Empty),
            LocalGet(ITER),
            Call(virtual_call(iterator, "hasNext", "()Z", l)?),
            I32Eqz,
            BrIf(1),
            LocalGet(ITER),
            Call(virtual_call(iterator, "next", CLONE, l)?),
            LocalTee(ROW),
        ]);
        let list_class = l.classes.load_builtin(list);
        l.type_test(list_class, c);
        c.push(I32Eqz);
        super::fail_if(Builtin::IOException, l, c);
        c.extend([
            LocalGet(ROW),
            Call(virtual_call(list, "size", "()I", l)?),
            I32Const(2),
            I32Ne,
        ]);
        super::fail_if(Builtin::IOException, l, c);
        c.extend([
            LocalGet(ROW),
            I32Const(0),
            Call(get),
            LocalTee(VALUE),
            RefTestNonNull(HeapType::Concrete(l.builtin_instance(integer))),
            I32Eqz,
        ]);
        super::fail_if(Builtin::IOException, l, c);
        c.extend([
            LocalGet(VALUE),
            Call(virtual_call(integer, "intValue", "()I", l)?),
            LocalSet(KIND),
            LocalGet(ROW),
            I32Const(1),
            Call(get),
            LocalSet(VALUE),
        ]);
    }
    locals.extend([super::EXTERN, ValType::I32, PAYLOAD]);
    c.extend([
        LocalGet(VALUE),
        RefTestNonNull(HeapType::Concrete(l.runtime_string())),
        If(BlockType::Empty),
        LocalGet(HANDLE),
        LocalGet(KIND),
    ]);
    super::text(VALUE, l, c)?;
    let append = l.import(super::Import::SelectorAddName);
    c.extend([
        RefNull(ARRAY_HEAP),
        Call(append),
        LocalSet(HANDLE),
        Else,
        LocalGet(VALUE),
        RefTestNonNull(HeapType::Concrete(l.classes.load("[B")?)),
        I32Eqz,
    ]);
    super::fail_if(Builtin::IOException, l, c);
    c.extend([
        LocalGet(HANDLE),
        LocalGet(KIND),
        RefNull(ARRAY_HEAP),
        LocalGet(VALUE),
        RefCastNonNull(ARRAY_HEAP),
        Call(append),
        LocalSet(HANDLE),
        End,
        LocalGet(HANDLE),
        RefIsNull,
    ]);
    super::fail_if(Builtin::IOException, l, c);
    if !add {
        c.extend([Br(0), End, End, End]);
        locals.extend([PAYLOAD, PAYLOAD]);
    }
    set_field(class, slot, [LocalGet(HANDLE)], c);
    Ok(locals)
}
