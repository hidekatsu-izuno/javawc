//! Java CertStore facades and their in-memory Collection provider.

mod provider;
mod selection;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, FINAL, PROTECTED, PUBLIC, STATIC};
use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    concat::word,
    documents::virtual_call,
    exceptions,
    instant::static_call,
    link::NULL_REF,
    security_domain::Class as Security,
};

use super::{
    Builtin, Class, Linker, PAYLOAD, STRING, cast, cert_path::fail, field, instance, set_field,
};

pub(super) const FIELDS: &[ValType] = &[PAYLOAD; 4];

const SPI: Builtin = Builtin::Crypto(Class::CertStoreSpi);
const PARAMS: Builtin = Builtin::Crypto(Class::CertStoreParameters);
const COLLECTION_PARAMS: Builtin = Builtin::Crypto(Class::CollectionCertStoreParameters);
const COLLECTION: Builtin = Builtin::Collections(Collection::Collection);
const SPIC: &str = "(Ljava/security/cert/CertStoreParameters;)V";
const OBJECT: &str = "()Ljava/lang/Object;";
const COL: &str = "()Ljava/util/Collection;";
const CERTIFICATES: &str = "(Ljava/security/cert/CertSelector;)Ljava/util/Collection;";
const CRLS: &str = "(Ljava/security/cert/CRLSelector;)Ljava/util/Collection;";
const CERT_MATCH: &str = "(Ljava/security/cert/Certificate;)Z";
const CRL_MATCH: &str = "(Ljava/security/cert/CRL;)Z";
const CONCAT: &str = "(Ljava/lang/String;)Ljava/lang/String;";

const ENGINE: u32 = 0;
const PROVIDER: u32 = 1;
const TYPE: u32 = 2;
const PARAMETERS: u32 = 3;

#[derive(Clone, Copy)]
pub(super) enum Method {
    Open(u8),
    Init,
    DefaultType,
    Delegate(bool),
    Field(u32),
    CopyParameters,
    CollectionParameters(bool),
    CollectionText,
    Ldap(bool, bool),
    LdapText,
    Port,
    UriText,
    UriEqual,
    UriHash,
    UriBridge,
    Clone,
    SpiInit(bool),
    Select(bool),
    Abstract,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::CertStore, "getInstance", "(Ljava/lang/String;Ljava/security/cert/CertStoreParameters;)Ljava/security/cert/CertStore;") => Self::Open(0),
        (Class::CertStore, "getInstance", "(Ljava/lang/String;Ljava/security/cert/CertStoreParameters;Ljava/lang/String;)Ljava/security/cert/CertStore;") => Self::Open(1),
        (Class::CertStore, "getInstance", "(Ljava/lang/String;Ljava/security/cert/CertStoreParameters;Ljava/security/Provider;)Ljava/security/cert/CertStore;") => Self::Open(2),
        (Class::CertStore, "<init>", "(Ljava/security/cert/CertStoreSpi;Ljava/security/Provider;Ljava/lang/String;Ljava/security/cert/CertStoreParameters;)V") => Self::Init,
        (Class::CertStore, "getDefaultType", STRING) => Self::DefaultType,
        (Class::CertStore, "getType", STRING) => Self::Field(TYPE),
        (Class::CertStore, "getProvider", "()Ljava/security/Provider;") => Self::Field(PROVIDER),
        (Class::CertStore, "getCertStoreParameters", "()Ljava/security/cert/CertStoreParameters;") => Self::CopyParameters,
        (Class::CertStore, "getCertificates", CERTIFICATES) => Self::Delegate(false),
        (Class::CertStore, "getCRLs", CRLS) => Self::Delegate(true),
        (Class::CertStoreSpi | Class::CollectionCertStore, "<init>", SPIC) => Self::SpiInit(class == Class::CollectionCertStore),
        (Class::CertStoreSpi | Class::CollectionCertStore, "engineGetCertificates", CERTIFICATES) => if class == Class::CertStoreSpi { Self::Abstract } else { Self::Select(false) },
        (Class::CertStoreSpi | Class::CollectionCertStore, "engineGetCRLs", CRLS) => if class == Class::CertStoreSpi { Self::Abstract } else { Self::Select(true) },
        (Class::CollectionCertStoreParameters, "<init>", "()V") => Self::CollectionParameters(false),
        (Class::CollectionCertStoreParameters, "<init>", "(Ljava/util/Collection;)V") => Self::CollectionParameters(true),
        (Class::CollectionCertStoreParameters, "getCollection", COL) => Self::Field(0),
        (Class::LdapStoreParams, "<init>", "()V" | "(Ljava/lang/String;)V" | "(Ljava/lang/String;I)V") => Self::Ldap(descriptor != "()V", descriptor.ends_with("I)V")),
        (Class::LdapStoreParams, "getServerName", STRING) => Self::Field(0),
        (Class::LdapStoreParams, "getPort", "()I") => Self::Port,
        (Class::LdapStoreParams, "toString", STRING) => Self::LdapText,
        (Class::UriStoreParams, "<init>", "(Ljava/net/URI;)V") => Self::CollectionParameters(true),
        (Class::UriStoreParams, "getURI", "()Ljava/net/URI;") => Self::Field(0),
        (Class::UriStoreParams, "toString", STRING) => Self::UriText,
        (Class::UriStoreParams, "hashCode", "()I") => Self::UriHash,
        (Class::UriStoreParams, "equals", "(Ljava/lang/Object;)Z") => Self::UriEqual,
        (Class::UriStoreParams, "clone", "()Ljava/security/cert/URICertStoreParameters;") => Self::Clone,
        (Class::UriStoreParams, "clone", OBJECT) => Self::UriBridge,
        (Class::LdapStoreParams | Class::CollectionCertStoreParameters, "clone", OBJECT) => Self::Clone,
        (Class::CollectionCertStoreParameters, "toString", STRING) => Self::CollectionText,
        (Class::CertStoreParameters | Class::CertSelector | Class::CrlSelector, "clone", OBJECT) => Self::Abstract,
        (Class::CertSelector, "match", CERT_MATCH) => Self::Abstract,
        (Class::CrlSelector, "match", CRL_MATCH) => Self::Abstract,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::UriBridge => {
                PUBLIC | crate::java::classfile::BRIDGE | crate::java::classfile::SYNTHETIC
            }
            Self::Open(_) => PUBLIC | STATIC,
            Self::DefaultType => PUBLIC | STATIC | FINAL,
            Self::Init => PROTECTED,
            Self::Field(TYPE | PROVIDER) | Self::CopyParameters | Self::Delegate(_) => {
                PUBLIC | FINAL
            }
            Self::Abstract => PUBLIC | ABSTRACT,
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
            Self::Open(mode) => return provider::open(class, mode, linker, code),
            Self::Init => {
                for slot in [ENGINE, PROVIDER, TYPE] {
                    set_field(class, slot, [W::LocalGet(slot + 1)], code);
                }
                code.extend([W::LocalGet(0), cast(class)]);
                clone_parameters(4, 5, linker, code)?;
                code.push(W::StructSet {
                    struct_type_index: class,
                    field_index: PARAMETERS,
                });
                return Ok(vec![PAYLOAD]);
            }
            Self::DefaultType => {
                return crate::wasm::bytecode::security_domain::default_security_property(
                    class,
                    "certstore.type",
                    "LDAP",
                    linker,
                    code,
                );
            }
            Self::Delegate(crls) => {
                let (name, descriptor) = if crls {
                    ("engineGetCRLs", CRLS)
                } else {
                    ("engineGetCertificates", CERTIFICATES)
                };
                field(class, ENGINE, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(SPI, name, descriptor, linker)?),
                ]);
            }
            Self::Field(slot) => field(class, slot, 0, code),
            Self::CopyParameters => {
                field(class, PARAMETERS, 0, code);
                code.push(W::LocalSet(1));
                clone_parameters(1, 2, linker, code)?;
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::CollectionParameters(from_argument) => {
                let value = if from_argument {
                    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::NullPointerException),
                    ));
                    code.push(W::End);
                    W::LocalGet(1)
                } else {
                    W::Call(static_call(
                        class,
                        Builtin::Collections(Collection::Collections),
                        "emptySet",
                        "()Ljava/util/Set;",
                        linker,
                    )?)
                };
                set_field(class, 0, [value], code);
            }
            Self::CollectionText => {
                let concat = virtual_call(Builtin::String, "concat", CONCAT, linker)?;
                let text = virtual_call(Builtin::Object, "toString", STRING, linker)?;
                code.push(W::Call(word(
                    "CollectionCertStoreParameters: [\n collection: ",
                    linker,
                )));
                field(class, 0, 0, code);
                code.extend([
                    W::Call(text),
                    W::Call(concat),
                    W::Call(word("\n]", linker)),
                    W::Call(concat),
                ]);
            }
            Self::Ldap(host, port) => {
                let name = if host {
                    crate::wasm::bytecode::documents::nonnull(1, linker, code);
                    W::LocalGet(1)
                } else {
                    W::Call(word("localhost", linker))
                };
                set_field(class, 0, [name], code);
                set_field(
                    class,
                    1,
                    [if port {
                        W::LocalGet(2)
                    } else {
                        W::I32Const(389)
                    }],
                    code,
                );
            }
            Self::Port => field(class, 1, 0, code),
            Self::LdapText => {
                code.push(W::Call(word(
                    "LDAPCertStoreParameters: [\n  serverName: ",
                    linker,
                )));
                field(class, 0, 0, code);
                code.push(W::Call(word("\n  port: ", linker)));
                field(class, 1, 0, code);
                code.extend([
                    W::Call(static_call(
                        class,
                        Builtin::String,
                        "valueOf",
                        "(I)Ljava/lang/String;",
                        linker,
                    )?),
                    W::Call(word("\n]", linker)),
                    W::Call(linker.concatenate_strings(5)),
                ]);
            }
            Self::UriText => {
                code.push(W::Call(word("URICertStoreParameters: ", linker)));
                field(class, 0, 0, code);
                code.extend([
                    W::Call(linker.object_to_string()?),
                    W::Call(linker.concatenate_strings(2)),
                ]);
            }
            Self::UriEqual => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                field(class, 0, 0, code);
                field(class, 0, 1, code);
                code.extend([
                    W::Call(virtual_call(
                        Builtin::Object,
                        "equals",
                        "(Ljava/lang/Object;)Z",
                        linker,
                    )?),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
            Self::UriHash => {
                field(class, 0, 0, code);
                code.extend([
                    W::Call(virtual_call(Builtin::Object, "hashCode", "()I", linker)?),
                    W::I32Const(7),
                    W::I32Mul,
                ]);
            }
            Self::Clone | Self::UriBridge => {
                code.extend([W::LocalGet(0), W::Call(linker.object_clone())])
            }
            Self::SpiInit(true) => {
                code.extend([W::LocalGet(0), cast(class)]);
                configured_collection(1, linker, code)?;
                code.push(W::StructSet {
                    struct_type_index: class,
                    field_index: 0,
                });
            }
            Self::SpiInit(false) => {}
            Self::Select(crls) => return selection::select(class, crls, linker, code),
            Self::Abstract => code.push(W::Unreachable),
        }
        Ok(Vec::new())
    }
}

fn clone_parameters<R: Read + Seek>(
    input: u32,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let clone = virtual_call(PARAMS, "clone", OBJECT, linker)?;
    let ty = linker.classes.load_builtin(PARAMS);
    code.extend([
        W::LocalGet(input),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(input),
        W::Call(clone),
    ]);
    linker.checked_cast(ty, result, code);
    code.push(W::End);
    Ok(())
}

fn configured_collection<R: Read + Seek>(
    input: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let params = linker.classes.load_builtin(COLLECTION_PARAMS);
    code.extend([
        W::LocalGet(input),
        W::RefTestNonNull(HeapType::Concrete(params)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    fail(
        Builtin::Crypto(Class::InvalidParameters),
        "parameters must be CollectionCertStoreParameters",
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(input),
        W::Call(virtual_call(
            COLLECTION_PARAMS,
            "getCollection",
            COL,
            linker,
        )?),
    ]);
    Ok(())
}
