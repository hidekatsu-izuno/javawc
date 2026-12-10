//! Platform provider instances used by native security engines.

mod algorithms;
mod jsse;
mod properties;
pub(in crate::wasm::bytecode) use properties::defaulted as default_security_property;
pub(super) mod random;

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    concat::word,
    instant::static_call,
};

use super::{Builtin, Class, Linker, NULL_REF, PAYLOAD, virtual_call};

const SUN: Builtin = Builtin::SecurityDomain(Class::SunProvider);
const PROVIDER: Builtin = Builtin::SecurityDomain(Class::Provider);
const SERVICE: Builtin = Builtin::SecurityDomain(Class::ProviderService);
const LOOKUP: Builtin = Builtin::SecurityDomain(Class::Security);
const COLLECTIONS: Builtin = Builtin::Collections(Collection::Collections);
const SERVICE_CTOR: &str = "(Ljava/security/Provider;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/util/List;Ljava/util/Map;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Lookup,
    Algorithms,
    Providers,
    Property(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Security, "getProvider", "(Ljava/lang/String;)Ljava/security/Provider;") => Self::Lookup,
        (Class::Security, "getAlgorithms", "(Ljava/lang/String;)Ljava/util/Set;") => Self::Algorithms,
        (Class::Security, "getProviders", "()[Ljava/security/Provider;") => Self::Providers,
        (Class::Security, "getProperty", "(Ljava/lang/String;)Ljava/lang/String;") => Self::Property(false),
        (Class::Security, "setProperty", "(Ljava/lang/String;Ljava/lang/String;)V") => Self::Property(true),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Algorithms => return algorithms::emit(class, linker, code),
            Self::Property(set) => return properties::emit(class, set, linker, code),
            Self::Providers => {
                let array = linker.classes.load("[Ljava/security/Provider;")?;
                let lookup = static_call(
                    class,
                    LOOKUP,
                    "getProvider",
                    "(Ljava/lang/String;)Ljava/security/Provider;",
                    linker,
                )?;
                code.extend([
                    W::Call(word("SUN", linker)),
                    W::Call(lookup),
                    W::Call(word("SunJSSE", linker)),
                    W::Call(lookup),
                    W::ArrayNewFixed {
                        array_type_index: array,
                        array_size: 2,
                    },
                ]);
                return Ok(Vec::new());
            }
            Self::Lookup => {}
        }
        let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
        code.extend([
            W::Call(word("SUN", linker)),
            W::LocalGet(0),
            W::Call(equals),
            W::If(BlockType::Empty),
        ]);
        sun(class, linker, code)?;
        code.extend([
            W::Return,
            W::End,
            W::Call(word("SunJSSE", linker)),
            W::LocalGet(0),
            W::Call(equals),
            W::If(BlockType::Empty),
        ]);
        jsse::instance(linker, code)?;
        code.extend([W::Return, W::End, W::RefNull(NULL_REF)]);
        Ok(vec![PAYLOAD, PAYLOAD])
    }
}

fn sun<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const INSTANCE: u32 = 1;
    const SERVICE_LOCAL: u32 = 2;
    let cache = linker.object_constant(LOOKUP, "sunProvider").index;
    let sun = linker.builtin_instance(SUN);
    let base = linker.classes.load_builtin(PROVIDER);
    let release = linker.classes.target_release();
    let modern = release >= 11;
    let init = linker
        .construct(
            sun,
            &MethodRef {
                class: PROVIDER.name().into(),
                name: "<init>".into(),
                descriptor: if modern {
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V"
                } else {
                    "(Ljava/lang/String;DLjava/lang/String;)V"
                }
                .into(),
            },
            base,
            sun,
        )?
        .context("SUN provider initializer")?;
    let (service, init_service) = collections::constructor(caller, SERVICE, SERVICE_CTOR, linker)?;
    let aliases = static_call(
        caller,
        COLLECTIONS,
        "singletonList",
        "(Ljava/lang/Object;)Ljava/util/List;",
        linker,
    )?;
    let thread_safe = if modern {
        Some(static_call(
            caller,
            COLLECTIONS,
            "singletonMap",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;",
            linker,
        )?)
    } else {
        None
    };
    let (put_service, _) = linker.special_call(
        sun,
        &MethodRef {
            class: PROVIDER.name().into(),
            name: "putService".into(),
            descriptor: "(Ljava/security/Provider$Service;)V".into(),
        },
        false,
    )?;
    code.extend([
        W::GlobalGet(cache),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(sun),
        W::LocalTee(INSTANCE),
        W::Call(word("SUN", linker)),
    ]);
    code.push(if modern {
        W::Call(word(&release.to_string(), linker))
    } else {
        W::F64Const(1.8.into())
    });
    code.extend([
        W::Call(word(
            "SUN (X.509 certificates, PKIX and secure random)",
            linker,
        )),
        W::Call(init),
    ]);
    for (kind, algorithm, implementation, alias) in [
        (
            "CertificateFactory",
            "X.509",
            "sun.security.provider.X509Factory",
            Some("X509"),
        ),
        (
            "CertPathValidator",
            "PKIX",
            "sun.security.provider.certpath.PKIXCertPathValidator",
            None,
        ),
        (
            "CertPathBuilder",
            "PKIX",
            "sun.security.provider.certpath.SunCertPathBuilder",
            None,
        ),
        (
            "CertStore",
            "Collection",
            "sun.security.provider.certpath.CollectionCertStore",
            None,
        ),
        (
            "SecureRandom",
            "SHA1PRNG",
            "sun.security.provider.SecureRandom",
            None,
        ),
        (
            "SecureRandom",
            "NativePRNG",
            "sun.security.provider.NativePRNG",
            None,
        ),
    ] {
        code.extend([
            W::StructNewDefault(service),
            W::LocalTee(SERVICE_LOCAL),
            W::LocalGet(INSTANCE),
            W::Call(word(kind, linker)),
            W::Call(word(algorithm, linker)),
            W::Call(word(implementation, linker)),
        ]);
        if let Some(alias) = alias {
            code.extend([W::Call(word(alias, linker)), W::Call(aliases)]);
        } else {
            code.push(W::RefNull(NULL_REF));
        }
        if let Some(attributes) = thread_safe.filter(|_| kind == "SecureRandom") {
            code.extend([
                W::Call(word("ThreadSafe", linker)),
                W::Call(word("true", linker)),
                W::Call(attributes),
            ]);
        } else {
            code.push(W::RefNull(NULL_REF));
        }
        code.extend([
            W::Call(init_service),
            W::LocalGet(INSTANCE),
            W::LocalGet(SERVICE_LOCAL),
            W::Call(put_service),
        ]);
    }
    code.extend([
        W::LocalGet(INSTANCE),
        W::GlobalSet(cache),
        W::End,
        W::GlobalGet(cache),
    ]);
    Ok(())
}
