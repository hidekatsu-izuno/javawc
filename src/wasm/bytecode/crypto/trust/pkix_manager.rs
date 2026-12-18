//! JSSE trust checks using a defensive snapshot of PKIX builder parameters.

mod supplied_path;
pub(super) use supplied_path::NEEDS_BUILDER;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        collections::{self, Class as Collection},
        documents::virtual_call,
        instant::static_call,
        streams,
    },
};

use super::super::{
    cert_path::fail,
    key_selection::{ChainLocals, prepare_chain},
    session::handshake::Connection,
    verification::endpoint,
};
use super::path_parameters::{CERTIFICATES, ISSUER_FIELD, PARAMETER_FIELD, PKIX_PARAMETERS};
use super::{
    Builtin, Class, EXTERN, Linker, PAYLOAD, cast, exceptions, field, instance, literal, text,
};

const SELECTOR: Builtin = Builtin::Crypto(Class::X509CertSelector);
const CERT_SELECTOR: Builtin = Builtin::Crypto(Class::CertSelector);
const COLLECTION_PARAMS: Builtin = Builtin::Crypto(Class::CollectionCertStoreParameters);
const STORE: Builtin = Builtin::Crypto(Class::CertStore);
const BUILDER: Builtin = Builtin::Crypto(Class::CertPathBuilderSpi);
const PATH: Builtin = Builtin::Crypto(Class::CertPath);
const RESULT: Builtin = Builtin::Crypto(Class::CertPathBuilderResult);
const CERTIFICATE_ERROR: Builtin = Builtin::Crypto(Class::CertificateException);
const LIST: Builtin = Builtin::Collections(Collection::List);
const SET: Builtin = Builtin::Collections(Collection::Set);
const ARRAYS: Builtin = Builtin::Streams(streams::Class::Arrays);
const PATH_RESULT: &str = "()Ljava/security/cert/CertPath;";

pub(super) fn issuers<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load(CERTIFICATES)?;
    let to_array = virtual_call(
        SET,
        "toArray",
        "([Ljava/lang/Object;)[Ljava/lang/Object;",
        linker,
    )?;
    field(class, ISSUER_FIELD, 0, code);
    code.extend([
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 0,
        },
        W::Call(to_array),
    ]);
    Ok(Vec::new())
}

pub(super) fn verify<R: Read + Seek>(
    class: u32,
    client: bool,
    connection: Option<Connection>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // The checker reuses slots 9..16. Keep the search and cloned inputs
    // alive outside that scratch space, local to this handshake.
    const BUILDER_INSTANCE: u32 = 17;
    const SAVED_PARAMS: u32 = 18;
    let chain = linker.classes.load(CERTIFICATES)?;
    let prepared = 3 + u32::from(connection.is_some());
    let parameters = prepared + 5;
    let selector = parameters + 1;
    let leaf = selector + 1;
    let failure = leaf + 1;
    let invalid_argument = Builtin::IllegalArgumentException;
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(1),
        cast(chain),
        W::ArrayLen,
        W::I32Eqz,
        W::End,
        W::If(BlockType::Empty),
    ]);
    fail(
        invalid_argument,
        "null or zero-length certificate chain",
        linker,
        code,
    );
    let is_empty = virtual_call(Builtin::String, "isEmpty", "()Z", linker)?;
    code.extend([
        W::End,
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(2),
        W::Call(is_empty),
        W::End,
        W::If(BlockType::Empty),
    ]);
    fail(
        invalid_argument,
        "null or zero-length authentication type",
        linker,
        code,
    );
    code.push(W::End);
    prepare_chain(
        ChainLocals {
            source: 1,
            prepared,
            count: prepared + 1,
            index: prepared + 2,
            certificate: prepared + 3,
            handle: prepared + 4,
        },
        linker,
        code,
    )?;
    code.extend([
        W::LocalTee(prepared),
        cast(chain),
        W::I32Const(0),
        W::ArrayGet(chain),
        W::LocalTee(leaf),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    fail(
        CERTIFICATE_ERROR,
        "Missing end entity certificate",
        linker,
        code,
    );
    code.push(W::End);

    if connection.is_some() {
        code.push(W::Loop(BlockType::Empty));
    }
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    if connection.is_some() {
        code.extend([
            W::LocalGet(BUILDER_INSTANCE),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
        ]);
    }
    let clone = virtual_call(PKIX_PARAMETERS, "clone", "()Ljava/lang/Object;", linker)?;
    field(class, PARAMETER_FIELD, 0, code);
    code.extend([W::Call(clone), W::LocalSet(parameters)]);
    select_leaf(class, parameters, selector, leaf, linker, code)?;
    supplied_path::validate(
        class,
        chain,
        supplied_path::Locals {
            chain: prepared,
            parameters,
            path: selector,
            index: prepared + 2,
            certificate: prepared + 3,
            failure,
        },
        linker,
        code,
    )?;
    if connection.is_some() {
        code.extend([
            W::Else,
            W::LocalGet(SAVED_PARAMS),
            W::LocalSet(parameters),
            W::I32Const(NEEDS_BUILDER),
            W::End,
        ]);
    }
    let path_status = prepared + 1;
    code.extend([
        W::LocalTee(path_status),
        W::I32Const(supplied_path::NEEDS_BUILDER),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    let spi = instance(Class::PkixBuilderSpi, linker);
    if connection.is_some() {
        code.extend([
            W::LocalGet(BUILDER_INSTANCE),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
    }
    add_certificates(class, parameters, prepared, linker, code)?;
    if connection.is_some() {
        code.extend([
            W::LocalGet(parameters),
            W::LocalSet(SAVED_PARAMS),
            W::Call(linker.import(Import::CertificatePathSearch)),
            W::StructNew(spi),
            W::LocalSet(BUILDER_INSTANCE),
            W::End,
            W::LocalGet(BUILDER_INSTANCE),
        ]);
    } else {
        code.push(W::StructNewDefault(spi));
    }

    let build = virtual_call(
        BUILDER,
        "engineBuild",
        "(Ljava/security/cert/CertPathParameters;)Ljava/security/cert/CertPathBuilderResult;",
        linker,
    )?;
    let path = virtual_call(RESULT, "getCertPath", PATH_RESULT, linker)?;
    let path_certs = virtual_call(PATH, "getCertificates", "()Ljava/util/List;", linker)?;
    let path_empty = virtual_call(LIST, "isEmpty", "()Z", linker)?;
    code.extend([
        W::LocalGet(parameters),
        W::Call(build),
        // Retain the chosen anchor and the actual built path, which can
        // contain issuers missing from the peer-provided certificates.
        W::LocalTee(leaf),
        W::Call(path),
        W::Call(path_certs),
        W::LocalTee(selector),
        W::Call(path_empty),
        W::I32Eqz,
        W::Else,
        W::LocalGet(path_status),
        W::I32Const(supplied_path::TRUSTED_LEAF),
        W::I32Ne,
        W::End,
        W::If(BlockType::Empty),
        W::LocalGet(prepared),
        cast(chain),
    ]);
    text(2, linker, code)?;
    code.extend([
        W::I32Const(i32::from(client)),
        W::Call(linker.import(Import::TlsTrustPurpose)),
        W::If(BlockType::Empty),
    ]);
    fail(
        CERTIFICATE_ERROR,
        "Certificate is unsuitable for TLS authentication",
        linker,
        code,
    );
    code.extend([W::End, W::End, W::Br(2)]);
    exceptions::close_catch(code);
    code.push(W::LocalTee(failure));
    let security = linker
        .classes
        .load_builtin(Builtin::Crypto(Class::SecurityException));
    linker.type_test(security, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(failure),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    let does_not_validate = linker.exception(CERTIFICATE_ERROR);
    code.extend(exceptions::new_throwable(
        does_not_validate,
        W::LocalGet(failure),
        literal("PKIX path validation failed", linker),
        true,
    ));
    code.extend([W::Throw(exceptions::TAG), W::End]);

    let mut locals = vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD, EXTERN];
    locals.extend([PAYLOAD; 4]);
    if let Some(connection) = connection {
        locals.extend(super::constraints::verify(
            class,
            connection,
            super::constraints::Path::Pkix {
                list: selector,
                result: leaf,
                status: path_status,
            },
            linker,
            code,
        )?);
        locals.extend([PAYLOAD; 2]);
        code.extend([W::End, W::End]);
        endpoint::validate(
            connection,
            3,
            prepared,
            W::I32Const(i32::from(!client)),
            endpoint::Locals::new(failure + 1),
            linker,
            code,
        )?;
    }
    Ok(locals)
}

fn select_leaf<R: Read + Seek>(
    class: u32,
    parameters: u32,
    selector: u32,
    leaf: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let current = virtual_call(
        PKIX_PARAMETERS,
        "getTargetCertConstraints",
        "()Ljava/security/cert/CertSelector;",
        linker,
    )?;
    let matches = virtual_call(
        CERT_SELECTOR,
        "match",
        "(Ljava/security/cert/Certificate;)Z",
        linker,
    )?;
    code.extend([
        W::LocalGet(parameters),
        W::Call(current),
        W::LocalTee(selector),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(selector),
        W::LocalGet(leaf),
        W::Call(matches),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    fail(
        CERTIFICATE_ERROR,
        "Certificate does not match target constraints",
        linker,
        code,
    );
    let (ty, init) = collections::constructor(class, SELECTOR, "()V", linker)?;
    let pin = virtual_call(
        SELECTOR,
        "setCertificate",
        "(Ljava/security/cert/X509Certificate;)V",
        linker,
    )?;
    let set = virtual_call(
        PKIX_PARAMETERS,
        "setTargetCertConstraints",
        "(Ljava/security/cert/CertSelector;)V",
        linker,
    )?;
    code.extend([
        W::End,
        W::End,
        W::StructNewDefault(ty),
        W::LocalTee(selector),
        W::Call(init),
        W::LocalGet(selector),
        W::LocalGet(leaf),
        W::Call(pin),
        W::LocalGet(parameters),
        W::LocalGet(selector),
        W::Call(set),
    ]);
    Ok(())
}

fn add_certificates<R: Read + Seek>(
    class: u32,
    parameters: u32,
    chain: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let as_list = static_call(
        class,
        ARRAYS,
        "asList",
        "([Ljava/lang/Object;)Ljava/util/List;",
        linker,
    )?;
    let open = static_call(
        class,
        STORE,
        "getInstance",
        "(Ljava/lang/String;Ljava/security/cert/CertStoreParameters;)Ljava/security/cert/CertStore;",
        linker,
    )?;
    let add = virtual_call(
        PKIX_PARAMETERS,
        "addCertStore",
        "(Ljava/security/cert/CertStore;)V",
        linker,
    )?;
    let (ty, init) = collections::constructor(
        class,
        COLLECTION_PARAMS,
        "(Ljava/util/Collection;)V",
        linker,
    )?;
    code.extend([
        W::LocalGet(parameters),
        literal("Collection", linker),
        W::StructNewDefault(ty),
        W::LocalTee(parameters + 1),
        W::LocalGet(chain),
        W::Call(as_list),
        W::Call(init),
        W::LocalGet(parameters + 1),
        W::Call(open),
        W::Call(add),
    ]);
    Ok(())
}
