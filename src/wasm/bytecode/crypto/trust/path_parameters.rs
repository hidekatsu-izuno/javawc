//! JSSE snapshots of caller-provided certification path parameters.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    documents::virtual_call,
};

use super::{Builtin, Class, Linker, PAYLOAD, cast, field, instance, literal, set_field};
use crate::wasm::bytecode::crypto::cert_path::fail;

const PARAMETERS: Builtin = Builtin::Crypto(Class::CertPathParameters);
const WRAPPER: Builtin = Builtin::Crypto(Class::CertPathTrustManagerParameters);
pub(super) const PKIX_PARAMETERS: Builtin = Builtin::Crypto(Class::PkixParameters);
pub(super) const BUILDER_PARAMETERS: Builtin = Builtin::Crypto(Class::PkixBuilderParameters);
const TRUST_ANCHOR: Builtin = Builtin::Crypto(Class::TrustAnchor);
const ISSUER_SET: Builtin = Builtin::Collections(Collection::LinkedHashSet);
const SET: Builtin = Builtin::Collections(Collection::Set);
const ITERATOR: Builtin = Builtin::Collections(Collection::Iterator);
const INVALID: Builtin = Builtin::Crypto(Class::InvalidParameters);
pub(super) const CERTIFICATES: &str = "[Ljava/security/cert/X509Certificate;";
const CLONE: &str = "()Ljava/lang/Object;";
pub(super) const PARAMETER_FIELD: u32 = 0;
pub(super) const ISSUER_FIELD: u32 = 1;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    initialize: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let clone_input = if initialize {
        code.extend([W::LocalGet(0), cast(class), W::LocalGet(1)]);
        2
    } else {
        field(class, PARAMETER_FIELD, 0, code);
        1
    };
    code.extend([
        W::LocalTee(clone_input),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    if linker.classes.target_release() >= 17 {
        let name = match (initialize, linker.classes.target_release()) {
            (false, _) => "this.parameters",
            (true, 17) => "<parameter1>",
            (true, _) => "parameters",
        };
        let message = format!(
            "Cannot invoke \"java.security.cert.CertPathParameters.clone()\" because \"{name}\" is null",
        );
        fail(Builtin::NullPointerException, &message, linker, code);
    } else {
        code.extend(super::exceptions::throw_new(
            linker.exception(Builtin::NullPointerException),
        ));
    }
    code.extend([
        W::End,
        W::LocalGet(clone_input),
        W::Call(virtual_call(PARAMETERS, "clone", CLONE, linker)?),
    ]);
    let ty = linker.classes.load_builtin(PARAMETERS);
    linker.checked_cast(ty, clone_input, code);
    if initialize {
        code.push(W::StructSet {
            struct_type_index: class,
            field_index: PARAMETER_FIELD,
        });
    }
    Ok(vec![PAYLOAD])
}

pub(super) fn factory_init<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PARAMS: u32 = 2;
    const ISSUERS: u32 = 3;
    const ITER: u32 = 4;
    const CERTIFICATE: u32 = 5;
    let equals = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    field(class, 0, 0, code);
    code.extend([
        literal("SunX509", linker),
        W::Call(equals),
        W::If(BlockType::Empty),
    ]);
    fail(
        INVALID,
        "SunX509 TrustManagerFactory does not use ManagerFactoryParameters",
        linker,
        code,
    );
    code.push(W::End);
    let wrapper = linker.classes.load_builtin(WRAPPER);
    let builder = linker.classes.load_builtin(BUILDER_PARAMETERS);
    let get = virtual_call(
        WRAPPER,
        "getParameters",
        "()Ljava/security/cert/CertPathParameters;",
        linker,
    )?;
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(wrapper)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    fail(
        INVALID,
        "Parameters must be CertPathTrustManagerParameters",
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(1),
        W::Call(get),
        W::LocalTee(PARAMS),
        W::RefTestNonNull(HeapType::Concrete(builder)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    fail(
        INVALID,
        "Encapsulated parameters must be PKIXBuilderParameters",
        linker,
        code,
    );
    code.push(W::End);

    let anchors = virtual_call(
        PKIX_PARAMETERS,
        "getTrustAnchors",
        "()Ljava/util/Set;",
        linker,
    )?;
    let iterator = virtual_call(SET, "iterator", "()Ljava/util/Iterator;", linker)?;
    let has_next = virtual_call(ITERATOR, "hasNext", "()Z", linker)?;
    let next = virtual_call(ITERATOR, "next", CLONE, linker)?;
    let certificate = virtual_call(
        TRUST_ANCHOR,
        "getTrustedCert",
        "()Ljava/security/cert/X509Certificate;",
        linker,
    )?;
    let add = virtual_call(SET, "add", "(Ljava/lang/Object;)Z", linker)?;
    let (issuers, init) = collections::constructor(class, ISSUER_SET, "()V", linker)?;
    code.extend([
        W::StructNewDefault(issuers),
        W::LocalTee(ISSUERS),
        W::Call(init),
        W::LocalGet(PARAMS),
        W::Call(anchors),
        W::Call(iterator),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(next),
        W::Call(certificate),
        W::LocalTee(CERTIFICATE),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(ISSUERS),
        W::LocalGet(CERTIFICATE),
        W::Call(add),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
    ]);
    let manager = instance(Class::PkixTrustManager, linker);
    set_field(
        class,
        1,
        [
            W::LocalGet(PARAMS),
            W::LocalGet(ISSUERS),
            W::StructNew(manager),
        ],
        code,
    );
    Ok(vec![PAYLOAD; 4])
}
