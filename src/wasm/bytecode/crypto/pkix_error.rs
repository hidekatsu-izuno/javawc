//! Java's indexed certification-path validation failures.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{MethodRef, PUBLIC, STATIC};
use crate::wasm::bytecode::{
    collections::Class as Collection,
    documents::{throw, virtual_call},
    enums,
    exceptions::THROWABLE_FIELDS,
    link::NULL_REF,
};

use super::{Builtin, Class, Linker, PAYLOAD, cert_path::fail, field, set_field};

const PATH: u32 = THROWABLE_FIELDS.len() as u32;
const INDEX: u32 = PATH + 1;
const REASON: u32 = PATH + 2;
const PATH_API: Builtin = Builtin::Crypto(Class::CertPath);
const VALIDATOR_ERROR: Class = Class::CertPathValidatorError;

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, PAYLOAD];
pub(in crate::wasm::bytecode) const BASIC: &[&str] = &[
    "UNSPECIFIED",
    "EXPIRED",
    "NOT_YET_VALID",
    "REVOKED",
    "UNDETERMINED_REVOCATION_STATUS",
    "INVALID_SIGNATURE",
    "ALGORITHM_CONSTRAINED",
];
pub(in crate::wasm::bytecode) const PKIX: &[&str] = &[
    "NAME_CHAINING",
    "INVALID_KEY_USAGE",
    "INVALID_POLICY",
    "NO_TRUST_ANCHOR",
    "UNRECOGNIZED_CRIT_EXT",
    "NOT_CA_CERT",
    "PATH_TOO_LONG",
    "INVALID_NAME",
];

#[derive(Clone, Copy)]
pub(super) enum Constructor {
    Empty,
    Message,
    Cause,
    MessageCause,
    Path,
    Reason,
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init(Constructor),
    Field(u32),
    Values(Class),
    ValueOf(Class),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (VALIDATOR_ERROR, "<init>", "()V") => Self::Init(Constructor::Empty),
        (VALIDATOR_ERROR, "<init>", "(Ljava/lang/String;)V") => Self::Init(Constructor::Message),
        (VALIDATOR_ERROR, "<init>", "(Ljava/lang/Throwable;)V") => Self::Init(Constructor::Cause),
        (VALIDATOR_ERROR, "<init>", "(Ljava/lang/String;Ljava/lang/Throwable;)V") => Self::Init(Constructor::MessageCause),
        (VALIDATOR_ERROR, "<init>", "(Ljava/lang/String;Ljava/lang/Throwable;Ljava/security/cert/CertPath;I)V") => Self::Init(Constructor::Path),
        (VALIDATOR_ERROR, "<init>", "(Ljava/lang/String;Ljava/lang/Throwable;Ljava/security/cert/CertPath;ILjava/security/cert/CertPathValidatorException$Reason;)V") => Self::Init(Constructor::Reason),
        (VALIDATOR_ERROR, "getCertPath", "()Ljava/security/cert/CertPath;") => Self::Field(PATH),
        (VALIDATOR_ERROR, "getIndex", "()I") => Self::Field(INDEX),
        (VALIDATOR_ERROR, "getReason", "()Ljava/security/cert/CertPathValidatorException$Reason;") => Self::Field(REASON),
        (Class::CertPathBasicReason, "values", "()[Ljava/security/cert/CertPathValidatorException$BasicReason;") => Self::Values(class),
        (Class::CertPathBasicReason, "valueOf", "(Ljava/lang/String;)Ljava/security/cert/CertPathValidatorException$BasicReason;") => Self::ValueOf(class),
        (Class::PkixReason, "values", "()[Ljava/security/cert/PKIXReason;") => Self::Values(class),
        (Class::PkixReason, "valueOf", "(Ljava/lang/String;)Ljava/security/cert/PKIXReason;") => Self::ValueOf(class),
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Values(_) | Self::ValueOf(_)) {
                STATIC
            } else {
                0
            }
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
            Self::Field(slot) => field(class, slot, 0, code),
            Self::Init(kind) => construct(class, kind, linker, code)?,
            Self::Values(kind) => enums::values(Builtin::Crypto(kind), linker, code)?,
            Self::ValueOf(kind) => enums::value_of(Builtin::Crypto(kind), linker, code),
        }
        Ok(Vec::new())
    }
}

fn construct<R: Read + Seek>(
    class: u32,
    kind: Constructor,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let parent = Builtin::Crypto(Class::SecurityException);
    let parent_class = linker.classes.load_builtin(parent);
    let constructor = linker
        .construct(
            class,
            &MethodRef {
                class: parent.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/lang/String;Ljava/lang/Throwable;)V".into(),
            },
            parent_class,
            class,
        )?
        .context("GeneralSecurityException initializer")?;
    code.push(W::LocalGet(0));
    match kind {
        Constructor::Empty => code.push(W::RefNull(NULL_REF)),
        Constructor::Cause => {
            let text = linker.object_to_string()?;
            code.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::RefNull(NULL_REF),
                W::Else,
                W::LocalGet(1),
                W::Call(text),
                W::End,
            ]);
        }
        _ => code.push(W::LocalGet(1)),
    }
    code.push(match kind {
        Constructor::Empty | Constructor::Message => W::RefNull(NULL_REF),
        Constructor::Cause => W::LocalGet(1),
        _ => W::LocalGet(2),
    });
    code.push(W::Call(constructor));
    if matches!(kind, Constructor::Path | Constructor::Reason) {
        check_path(linker, code)?;
        set_field(class, PATH, [W::LocalGet(3)], code);
        set_field(class, INDEX, [W::LocalGet(4)], code);
    } else {
        set_field(class, INDEX, [W::I32Const(-1)], code);
    }
    if matches!(kind, Constructor::Reason) {
        code.extend([W::LocalGet(5), W::RefIsNull, W::If(BlockType::Empty)]);
        fail(
            Builtin::NullPointerException,
            "reason can't be null",
            linker,
            code,
        );
        code.push(W::End);
        set_field(class, REASON, [W::LocalGet(5)], code);
    } else {
        let basic = Builtin::Crypto(Class::CertPathBasicReason);
        let reason_class = linker.classes.load_builtin(basic);
        let init = linker.initialize(reason_class);
        let value = linker.object_constant(basic, "UNSPECIFIED").index;
        set_field(class, REASON, [W::Call(init), W::GlobalGet(value)], code);
    }
    Ok(())
}

fn check_path<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let certificates = virtual_call(PATH_API, "getCertificates", "()Ljava/util/List;", linker)?;
    let size = virtual_call(
        Builtin::Collections(Collection::List),
        "size",
        "()I",
        linker,
    )?;
    code.extend([
        W::LocalGet(3),
        W::RefIsNull,
        W::LocalGet(4),
        W::I32Const(-1),
        W::I32Ne,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(4),
        W::I32Const(-1),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IndexOutOfBoundsException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(3),
        W::Call(certificates),
        W::Call(size),
        W::I32GeS,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IndexOutOfBoundsException, linker, code);
    code.extend([W::End, W::End]);
    Ok(())
}
