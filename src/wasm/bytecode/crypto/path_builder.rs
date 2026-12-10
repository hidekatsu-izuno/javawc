//! Provider-backed Java certificate-path construction.

mod search;

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, FINAL, MethodRef, PROTECTED, PUBLIC, STATIC},
    wasm::bytecode::{documents::virtual_call, security_domain::default_security_property},
};

use super::{
    Builtin, Class, Linker, PAYLOAD, STRING,
    cert_path::fail,
    field, set_field,
    validator::provider::{Engine, open},
};

const BUILD: &str =
    "(Ljava/security/cert/CertPathParameters;)Ljava/security/cert/CertPathBuilderResult;";
const PATH: &str = "()Ljava/security/cert/CertPath;";
const SPI: Builtin = Builtin::Crypto(Class::CertPathBuilderSpi);
const VALIDATION_RESULT: Builtin = Builtin::Crypto(Class::PkixValidatorResult);

#[derive(Clone, Copy)]
pub(super) enum Method {
    Open(u8),
    Default,
    Init,
    Empty,
    Read(u32),
    Build,
    Native,
    InitResult,
    Clone(bool),
    Abstract,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::CertPathBuilder, "getInstance", "(Ljava/lang/String;)Ljava/security/cert/CertPathBuilder;") => Self::Open(0),
        (Class::CertPathBuilder, "getInstance", "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/cert/CertPathBuilder;") => Self::Open(1),
        (Class::CertPathBuilder, "getInstance", "(Ljava/lang/String;Ljava/security/Provider;)Ljava/security/cert/CertPathBuilder;") => Self::Open(2),
        (Class::CertPathBuilder, "getDefaultType", STRING) => Self::Default,
        (Class::CertPathBuilder, "getAlgorithm", STRING) => Self::Read(0),
        (Class::CertPathBuilder, "getProvider", "()Ljava/security/Provider;") => Self::Read(1),
        (Class::CertPathBuilder, "build", BUILD) => Self::Build,
        (Class::CertPathBuilder, "<init>", "(Ljava/security/cert/CertPathBuilderSpi;Ljava/security/Provider;Ljava/lang/String;)V") => Self::Init,
        (Class::CertPathBuilderSpi | Class::PkixBuilderSpi, "<init>", "()V") => Self::Empty,
        (Class::CertPathBuilderSpi, "engineBuild", BUILD) => Self::Abstract,
        (Class::PkixBuilderSpi, "engineBuild", BUILD) => Self::Native,
        (Class::PkixBuilderResult, "<init>", "(Ljava/security/cert/CertPath;Ljava/security/cert/TrustAnchor;Ljava/security/cert/PolicyNode;Ljava/security/PublicKey;)V") => Self::InitResult,
        (Class::CertPathBuilderResult, "getCertPath", PATH) => Self::Abstract,
        (Class::PkixBuilderResult, "getCertPath", PATH) => Self::Read(3),
        (Class::CertPathBuilderResult | Class::PkixBuilderResult, "clone", "()Ljava/lang/Object;") => Self::Clone(class == Class::CertPathBuilderResult),
    }

    pub(super) fn access(self, class: Class) -> u16 {
        match self {
            Self::Open(_) | Self::Default => PUBLIC | STATIC,
            Self::Init => PROTECTED,
            Self::Build => PUBLIC | FINAL,
            Self::Read(_) if class == Class::CertPathBuilder => PUBLIC | FINAL,
            Self::Clone(true) | Self::Abstract => PUBLIC | ABSTRACT,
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
            Self::Open(mode) => return open(class, Engine::Builder, mode, linker, code),
            Self::Default => {
                return default_security_property(
                    class,
                    "certpathbuilder.type",
                    "PKIX",
                    linker,
                    code,
                );
            }
            Self::Init => {
                for (slot, parameter) in [(0, 3), (1, 2), (2, 1)] {
                    set_field(class, slot, [W::LocalGet(parameter)], code);
                }
            }
            Self::Empty => {}
            Self::Read(slot) => field(class, slot, 0, code),
            Self::Build => {
                field(class, 2, 0, code);
                let build = virtual_call(SPI, "engineBuild", BUILD, linker)?;
                code.extend([W::LocalGet(1), W::Call(build)]);
            }
            Self::Native => return search::emit(class, linker, code),
            Self::InitResult => init_result(class, linker, code)?,
            Self::Clone(true) | Self::Abstract => code.push(W::Unreachable),
            Self::Clone(false) => code.extend([W::LocalGet(0), W::Call(linker.object_clone())]),
        }
        Ok(Vec::new())
    }
}

fn init_result<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let constructor = MethodRef {
        class: VALIDATION_RESULT.name().into(),
        name: "<init>".into(),
        descriptor: "(Ljava/security/cert/TrustAnchor;Ljava/security/cert/PolicyNode;Ljava/security/PublicKey;)V".into(),
    };
    let parent = linker.builtin_instance(VALIDATION_RESULT);
    let init = linker
        .construct(class, &constructor, parent, class)?
        .context("missing PKIXCertPathValidatorResult constructor")?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(4),
        W::Call(init),
    ]);
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    fail(
        Builtin::NullPointerException,
        "certPath must be non-null",
        linker,
        code,
    );
    code.push(W::End);
    set_field(class, 3, [W::LocalGet(1)], code);
    Ok(())
}
