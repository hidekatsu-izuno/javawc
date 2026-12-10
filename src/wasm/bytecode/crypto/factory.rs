//! Java certificate factories and provider selection.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, FINAL, PROTECTED, PUBLIC, STATIC};
use crate::wasm::archive_runtime::crypto as jca;
use crate::wasm::bytecode::{
    concat::word,
    documents::{nonnull, throw, virtual_call},
    exceptions::{self, TAG},
    instant::static_call,
    link::NULL_REF,
    security_domain::Class as Security,
};

use super::{Builtin, Class, Import, Linker, PAYLOAD, STRING, field, instance, set_field, text};

const TYPE: u32 = 0;
const PROVIDER: u32 = 1;
const SPI: u32 = 2;
const PROVIDER_API: Builtin = Builtin::SecurityDomain(Security::Provider);
const SECURITY: Builtin = Builtin::SecurityDomain(Security::Security);
const SERVICE: Builtin = Builtin::SecurityDomain(Security::ProviderService);
const SPI_API: Builtin = Builtin::Crypto(Class::CertificateFactorySpi);
const FACTORY_ERROR: Builtin = Builtin::Crypto(Class::CertificateException);
const ALGORITHM_ERROR: Builtin = Builtin::Crypto(Class::NoAlgorithm);
const CONCAT: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const PROVIDER_RETURN: &str = "()Ljava/security/Provider;";
const CERT: &str = "(Ljava/io/InputStream;)Ljava/security/cert/Certificate;";
const CRL: &str = "(Ljava/io/InputStream;)Ljava/security/cert/CRL;";
const MANY: &str = "(Ljava/io/InputStream;)Ljava/util/Collection;";
const LIST: &str = "(Ljava/util/List;)Ljava/security/cert/CertPath;";
const PATH: &str = "(Ljava/io/InputStream;)Ljava/security/cert/CertPath;";
const NAMED_PATH: &str = "(Ljava/io/InputStream;Ljava/lang/String;)Ljava/security/cert/CertPath;";
const ENCODINGS: &str = "()Ljava/util/Iterator;";

#[derive(Clone, Copy)]
pub(super) enum Method {
    Open(u8),
    Init,
    Empty,
    Provider,
    Type,
    Delegate(&'static str, &'static str, u32),
    NativeCollection(bool),
    Abstract,
    Unsupported,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::CertificateFactory, "getInstance", "(Ljava/lang/String;)Ljava/security/cert/CertificateFactory;") => Self::Open(0),
        (Class::CertificateFactory, "getInstance", "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/cert/CertificateFactory;") => Self::Open(1),
        (Class::CertificateFactory, "getInstance", "(Ljava/lang/String;Ljava/security/Provider;)Ljava/security/cert/CertificateFactory;") => Self::Open(2),
        (Class::CertificateFactory, "<init>", "(Ljava/security/cert/CertificateFactorySpi;Ljava/security/Provider;Ljava/lang/String;)V") => Self::Init,
        (Class::CertificateFactory, "getProvider", PROVIDER_RETURN) => Self::Provider,
        (Class::CertificateFactory, "getType", STRING) => Self::Type,
        (Class::CertificateFactory, "generateCertificate", CERT) => Self::Delegate("engineGenerateCertificate", CERT, 1),
        (Class::CertificateFactory, "generateCRL", CRL) => Self::Delegate("engineGenerateCRL", CRL, 1),
        (Class::CertificateFactory, "generateCertificates", MANY) => Self::Delegate("engineGenerateCertificates", MANY, 1),
        (Class::CertificateFactory, "generateCRLs", MANY) => Self::Delegate("engineGenerateCRLs", MANY, 1),
        (Class::CertificateFactory, "generateCertPath", LIST | PATH) => Self::Delegate("engineGenerateCertPath", if descriptor == LIST { LIST } else { PATH }, 1),
        (Class::CertificateFactory, "generateCertPath", NAMED_PATH) => Self::Delegate("engineGenerateCertPath", NAMED_PATH, 2),
        (Class::CertificateFactory, "getCertPathEncodings", ENCODINGS) => Self::Delegate("engineGetCertPathEncodings", ENCODINGS, 0),
        (Class::CertificateFactorySpi | Class::X509Factory, "<init>", "()V") => Self::Empty,
        (Class::CertificateFactorySpi, "engineGenerateCertificate", CERT) => Self::Abstract,
        (Class::CertificateFactorySpi, "engineGenerateCRL", CRL) => Self::Abstract,
        (Class::CertificateFactorySpi, "engineGenerateCertificates" | "engineGenerateCRLs", MANY) => Self::Abstract,
        (Class::X509Factory, "engineGenerateCertificates", MANY) => Self::NativeCollection(false),
        (Class::X509Factory, "engineGenerateCRLs", MANY) => Self::NativeCollection(true),
        (Class::CertificateFactorySpi, "engineGenerateCertPath", LIST | PATH | NAMED_PATH) => Self::Unsupported,
        (Class::CertificateFactorySpi, "engineGetCertPathEncodings", ENCODINGS) => Self::Unsupported,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Open(_) => PUBLIC | STATIC | FINAL,
            Self::Init => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Provider | Self::Type | Self::Delegate(..) => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Open(mode) => return open(class, mode, linker, code),
            Self::Init => {
                set_field(class, TYPE, [W::LocalGet(3)], code);
                set_field(class, PROVIDER, [W::LocalGet(2)], code);
                set_field(class, SPI, [W::LocalGet(1)], code);
            }
            Self::Empty => {}
            Self::Provider => field(class, PROVIDER, 0, code),
            Self::Type => field(class, TYPE, 0, code),
            Self::Delegate(name, descriptor, arguments) => {
                field(class, SPI, 0, code);
                code.extend((1..=arguments).map(W::LocalGet));
                code.push(W::Call(virtual_call(SPI_API, name, descriptor, linker)?));
            }
            Self::Abstract => code.push(W::Unreachable),
            Self::NativeCollection(crl) => {
                return super::factory_native::many(class, crl, linker, code);
            }
            Self::Unsupported => throw(Builtin::UnsupportedOperationException, linker, code),
        }
        Ok(Vec::new())
    }
}

fn open<R: Read + Seek>(
    class: u32,
    mode: u8,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let provider = if mode == 0 { 1 } else { 2 };
    let (spi, cause, message) = (provider + 1, provider + 2, provider + 3);
    let concat = virtual_call(Builtin::String, "concat", CONCAT, linker)?;
    let name = virtual_call(PROVIDER_API, "getName", "()Ljava/lang/String;", linker)?;
    let modern = linker.classes.target_release() >= 11;
    if modern {
        code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
        fail(
            Builtin::NullPointerException,
            "null type name",
            linker,
            code,
        );
        code.push(W::End);
    }
    resolve_provider(class, mode, [1, provider, message], concat, linker, code)?;
    if !modern {
        nonnull(0, linker, code);
    }
    if mode == 2 {
        let native = linker.builtin_instance(Builtin::SecurityDomain(Security::SunProvider));
        code.extend([
            W::LocalGet(provider),
            W::RefTestNonNull(HeapType::Concrete(native)),
            W::If(BlockType::Empty),
        ]);
    }
    code.push(W::I32Const(jca::X509_CERTIFICATES));
    text(0, linker, code)?;
    code.extend([
        W::Call(linker.import(Import::TrustAlgorithm)),
        W::If(BlockType::Empty),
    ]);
    missing_algorithm(
        (mode != 0).then_some(provider),
        [cause, message],
        name,
        concat,
        linker,
        code,
    );
    code.extend([
        W::End,
        W::StructNewDefault(instance(Class::X509Factory, linker)),
        W::LocalSet(spi),
    ]);
    if mode == 2 {
        code.push(W::Else);
        custom_spi([provider, spi, cause, message], name, concat, linker, code)?;
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(provider),
        W::LocalGet(spi),
        W::StructNew(instance(Class::CertificateFactory, linker)),
    ]);
    Ok(vec![PAYLOAD; 4])
}

pub(super) fn resolve_provider<R: Read + Seek>(
    class: u32,
    mode: u8,
    [selector, provider, message]: [u32; 3],
    concat: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let lookup = static_call(
        class,
        SECURITY,
        "getProvider",
        "(Ljava/lang/String;)Ljava/security/Provider;",
        linker,
    )?;
    if mode != 0 {
        code.extend([W::LocalGet(selector), W::RefIsNull, W::If(BlockType::Empty)]);
        fail(
            Builtin::IllegalArgumentException,
            "missing provider",
            linker,
            code,
        );
        code.push(W::End);
    }
    match mode {
        0 => code.extend([
            W::Call(word("SUN", linker)),
            W::Call(lookup),
            W::LocalSet(provider),
        ]),
        1 => {
            let empty = virtual_call(Builtin::String, "isEmpty", "()Z", linker)?;
            code.extend([W::LocalGet(selector), W::Call(empty), W::If(BlockType::Empty)]);
            fail(
                Builtin::IllegalArgumentException,
                "missing provider",
                linker,
                code,
            );
            code.extend([
                W::End,
                W::LocalGet(selector),
                W::Call(lookup),
                W::LocalTee(provider),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::Call(word("no such provider: ", linker)),
                W::LocalGet(selector),
                W::Call(concat),
                W::LocalSet(message),
            ]);
            exceptions::throw_new_with_message(
                linker.exception(Builtin::Crypto(Class::NoProvider)),
                W::LocalGet(message),
                code,
            );
            code.push(W::End);
        }
        _ => code.extend([W::LocalGet(selector), W::LocalSet(provider)]),
    }
    Ok(())
}

fn fail<R: Read + Seek>(
    error: Builtin,
    detail: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.exception(error);
    exceptions::throw_new_with_message(class, W::Call(word(detail, linker)), code);
}

fn missing_algorithm<R: Read + Seek>(
    provider: Option<u32>,
    [cause, message]: [u32; 2],
    name: u32,
    concat: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if let Some(provider) = provider {
        code.extend([
            W::Call(word("no such algorithm: ", linker)),
            W::LocalGet(0),
            W::Call(concat),
            W::Call(word(" for provider ", linker)),
            W::Call(concat),
            W::LocalGet(provider),
            W::Call(name),
            W::Call(concat),
        ]);
    } else {
        code.extend([
            W::LocalGet(0),
            W::Call(word(" CertificateFactory not available", linker)),
            W::Call(concat),
        ]);
    }
    code.push(W::LocalSet(message));
    let error = linker.exception(ALGORITHM_ERROR);
    code.extend(exceptions::new_throwable(
        error,
        W::RefNull(NULL_REF),
        W::LocalGet(message),
        true,
    ));
    code.push(W::LocalSet(cause));
    certificate_error(cause, message, concat, linker, code);
}

fn certificate_error<R: Read + Seek>(
    cause: u32,
    message: u32,
    concat: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(0),
        W::Call(word(" not found", linker)),
        W::Call(concat),
        W::LocalSet(message),
    ]);
    let error = linker.exception(FACTORY_ERROR);
    code.extend(exceptions::new_throwable(
        error,
        W::LocalGet(cause),
        W::LocalGet(message),
        true,
    ));
    code.push(W::Throw(TAG));
}

fn custom_spi<R: Read + Seek>(
    [provider, spi, cause, message]: [u32; 4],
    name: u32,
    concat: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let service = virtual_call(
        PROVIDER_API,
        "getService",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Provider$Service;",
        linker,
    )?;
    let create = virtual_call(
        SERVICE,
        "newInstance",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    code.extend([
        W::LocalGet(provider),
        W::Call(word("CertificateFactory", linker)),
        W::LocalGet(0),
        W::Call(service),
        W::LocalTee(spi),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    missing_algorithm(Some(provider), [cause, message], name, concat, linker, code);
    code.extend([W::End, W::Block(BlockType::Empty)]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(spi),
        W::RefNull(NULL_REF),
        W::Call(create),
        W::LocalSet(spi),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    let error = linker.exception(ALGORITHM_ERROR);
    code.extend([
        W::LocalTee(cause),
        W::RefTestNonNull(HeapType::Concrete(error)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(cause),
        W::Throw(TAG),
        W::End,
    ]);
    certificate_error(cause, message, concat, linker, code);
    code.extend([
        W::End,
        W::LocalGet(spi),
        W::RefTestNonNull(HeapType::Concrete(linker.builtin_instance(SPI_API))),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    missing_algorithm(Some(provider), [cause, message], name, concat, linker, code);
    code.push(W::End);
    Ok(())
}
