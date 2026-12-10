//! Java PKIX trust-anchor metadata.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{FINAL, PUBLIC};
use crate::wasm::bytecode::{
    arrays::Helper as ArrayHelper,
    collections,
    documents::virtual_call,
    exceptions::{self, TAG},
    link::NULL_REF,
};

use super::{
    Builtin, Class, Import, Linker, PAYLOAD, STRING, cast, cert_path::fail, field, set_field,
};

const CERT: u32 = 0;
const KEY: u32 = 1;
const NAME: u32 = 2;
const PRINCIPAL: u32 = 3;
const CONSTRAINTS: u32 = 4;
const X500: Builtin = Builtin::Crypto(Class::X500Principal);
const NPE: Builtin = Builtin::NullPointerException;

pub(super) const FIELDS: &[ValType] = &[PAYLOAD; 5];

#[derive(Clone, Copy)]
pub(super) enum Method {
    Certificate,
    Key(bool),
    Field(u32),
    Constraints,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::TrustAnchor, "<init>", "(Ljava/security/cert/X509Certificate;[B)V") => Self::Certificate,
        (Class::TrustAnchor, "<init>", "(Ljavax/security/auth/x500/X500Principal;Ljava/security/PublicKey;[B)V") => Self::Key(false),
        (Class::TrustAnchor, "<init>", "(Ljava/lang/String;Ljava/security/PublicKey;[B)V") => Self::Key(true),
        (Class::TrustAnchor, "getTrustedCert", "()Ljava/security/cert/X509Certificate;") => Self::Field(CERT),
        (Class::TrustAnchor, "getCAPublicKey", "()Ljava/security/PublicKey;") => Self::Field(KEY),
        (Class::TrustAnchor, "getCAName", STRING) => Self::Field(NAME),
        (Class::TrustAnchor, "getCA", "()Ljavax/security/auth/x500/X500Principal;") => Self::Field(PRINCIPAL),
        (Class::TrustAnchor, "getNameConstraints", "()[B") => Self::Constraints,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Field(_) | Self::Constraints) {
                FINAL
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Certificate => {
                check(
                    1,
                    "the trustedCert parameter must be non-null",
                    linker,
                    code,
                );
                set_field(class, CERT, [W::LocalGet(1)], code);
                constraints(class, 2, linker, code)?;
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Key(text) => {
                key(class, text, linker, code)?;
                constraints(class, 3, linker, code)?;
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Field(slot) => field(class, slot, 0, code),
            Self::Constraints => {
                field(class, CONSTRAINTS, 0, code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                    W::LocalGet(1),
                    W::Call(linker.array_helper(ArrayHelper::Clone)),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(Vec::new())
    }
}

fn check<R: Read + Seek>(
    local: u32,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    fail(NPE, message, linker, code);
    code.push(W::End);
}

fn key<R: Read + Seek>(
    class: u32,
    text: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if text {
        check(2, "the pubKey parameter must be non-null", linker, code);
        check(1, "the caName parameter must be non-null", linker, code);
        let empty = virtual_call(Builtin::String, "isEmpty", "()Z", linker)?;
        code.extend([W::LocalGet(1), W::Call(empty), W::If(BlockType::Empty)]);
        fail(
            Builtin::IllegalArgumentException,
            "the caName parameter must be a non-empty String",
            linker,
            code,
        );
        code.push(W::End);
        let (principal, init) =
            collections::constructor(class, X500, "(Ljava/lang/String;)V", linker)?;
        code.extend([
            W::StructNewDefault(principal),
            W::LocalTee(4),
            W::LocalGet(1),
            W::Call(init),
        ]);
        set_field(class, PRINCIPAL, [W::LocalGet(4)], code);
        set_field(class, NAME, [W::LocalGet(1)], code);
    } else {
        code.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::LocalGet(2),
            W::RefIsNull,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        use crate::wasm::bytecode::documents::throw;
        throw(NPE, linker, code);
        code.push(W::End);
        set_field(class, PRINCIPAL, [W::LocalGet(1)], code);
        let name = virtual_call(X500, "getName", STRING, linker)?;
        set_field(class, NAME, [W::LocalGet(1), W::Call(name)], code);
    }
    set_field(class, KEY, [W::LocalGet(2)], code);
    Ok(())
}

fn constraints<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (detail, cause) = (bytes + 1, bytes + 2);
    let array = linker.classes.load("[B")?;
    let chars = linker.classes.load("[C")?;
    code.extend([
        W::LocalGet(bytes),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(bytes),
        W::Call(linker.array_helper(ArrayHelper::Clone)),
        W::LocalTee(bytes),
        cast(array),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::CertificateAnchorConstraints)),
        W::LocalTee(detail),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(detail),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(linker.runtime_string()),
        W::LocalSet(detail),
    ]);
    let io = linker.exception(Builtin::IOException);
    code.extend(exceptions::new_throwable(
        io,
        W::RefNull(NULL_REF),
        W::LocalGet(detail),
        false,
    ));
    code.push(W::LocalSet(cause));
    let error = linker.exception(Builtin::IllegalArgumentException);
    code.extend(exceptions::new_throwable(
        error,
        W::LocalGet(cause),
        W::LocalGet(detail),
        true,
    ));
    code.extend([W::Throw(TAG), W::End, W::End]);
    set_field(class, CONSTRAINTS, [W::LocalGet(bytes)], code);
    Ok(())
}
