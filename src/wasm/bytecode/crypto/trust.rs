use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{ABSTRACT, PROTECTED, PUBLIC, STATIC},
    wasm::{
        archive_runtime::{Import, crypto as jca},
        bytecode::documents::read_stream,
    },
};

use super::{
    Builtin, Class,
    Class::*,
    EXTERN, Linker, PAYLOAD, STRING, array_length, cast, fail_if, field, instance,
    key_selection::{ChainLocals, prepare_chain},
    literal, native, nonnull, nonnull_with,
    session::handshake::Connection,
    set_field, text,
    verification::endpoint,
};

const ARRAY: HeapType = HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::Array,
};
const NULL: W<'static> = W::RefNull(RefType::EQREF.heap_type);
const NULL_HANDLE: W<'static> = W::RefNull(RefType::EXTERNREF.heap_type);
const CERT: &str = "(Ljava/lang/String;)Ljava/security/cert/Certificate;";
const ALIAS: &str = "(Ljava/lang/String;)Z";
pub(super) const CHAIN: &str = "([Ljava/security/cert/X509Certificate;Ljava/lang/String;)V";
pub(super) const CHAIN_ENGINE: &str =
    "([Ljava/security/cert/X509Certificate;Ljava/lang/String;Ljavax/net/ssl/SSLEngine;)V";
pub(super) const CHAIN_SOCKET: &str =
    "([Ljava/security/cert/X509Certificate;Ljava/lang/String;Ljava/net/Socket;)V";
pub(super) const GET_CHAIN: &str = "(Ljava/lang/String;)[Ljava/security/cert/X509Certificate;";
pub(super) const PRIVATE_KEY: &str = "(Ljava/lang/String;)Ljava/security/PrivateKey;";
const ALIASES: &str = "(Ljava/lang/String;[Ljava/security/Principal;)[Ljava/lang/String;";
pub(super) const CLIENT_ENGINE: &str =
    "([Ljava/lang/String;[Ljava/security/Principal;Ljavax/net/ssl/SSLEngine;)Ljava/lang/String;";
pub(super) const SERVER_ENGINE: &str =
    "(Ljava/lang/String;[Ljava/security/Principal;Ljavax/net/ssl/SSLEngine;)Ljava/lang/String;";
pub(super) const CLIENT_SOCKET: &str =
    "([Ljava/lang/String;[Ljava/security/Principal;Ljava/net/Socket;)Ljava/lang/String;";
pub(super) const SERVER_SOCKET: &str =
    "(Ljava/lang/String;[Ljava/security/Principal;Ljava/net/Socket;)Ljava/lang/String;";

#[derive(Clone, Copy)]
pub(super) enum Op {
    Open(i32),
    Algorithm(u32),
    Literal(&'static str),
    Load(bool),
    Size,
    FindCertificate,
    AliasType(i32),
    StorePrivateKey,
    KeyChain(bool),
    ManagerPrivateKey,
    ProtectedConstructor,
    PublicConstructor,
    NullAlias,
    Aliases { choose: bool, multiple_types: bool },
    PrivateKeyData(bool),
    SetCertificate(bool),
    Read(bool),
    Encode(Import),
    CrlRevoked,
    CrlIssuer,
    SerialNumber,
    Equal(bool),
    Hash(bool),
    CertificatePrincipal(bool),
    X500Read(bool),
    X500Name(i32),
    TrustInit,
    Managers(bool),
    KeyInit,
    Issuers,
    Verify(bool, Option<Connection>),
    Abstract,
}

impl Op {
    runtime_methods! {
        class, name, descriptor => Self;
        (KeyStore, "getInstance", "(Ljava/lang/String;)Ljava/security/KeyStore;") => Self::Open(jca::PKCS12_KEYSTORE),
        (KeyStore, "getDefaultType", STRING) => Self::Literal("pkcs12"),
        (KeyStore, "getType", STRING) => Self::Algorithm(1),
        (KeyStore, "load", "(Ljava/io/InputStream;[C)V") => Self::Load(false),
        (KeyStore, "load", "(Ljava/security/KeyStore$LoadStoreParameter;)V") => Self::Load(true),
        (KeyStore, "size", "()I") => Self::Size,
        (KeyStore, "getCertificate", CERT) => Self::FindCertificate,
        (KeyStore, "containsAlias", ALIAS) => Self::AliasType(0),
        (KeyStore, "isCertificateEntry", ALIAS) => Self::AliasType(jca::STORE_TRUSTED_CERTIFICATE),
        (KeyStore, "isKeyEntry", ALIAS) => Self::AliasType(jca::STORE_PRIVATE_KEY),
        (KeyStore, "getKey", "(Ljava/lang/String;[C)Ljava/security/Key;") => Self::StorePrivateKey,
        (KeyStore, "getCertificateChain", "(Ljava/lang/String;)[Ljava/security/cert/Certificate;") => Self::KeyChain(false),
        (KeyStore, "setCertificateEntry", "(Ljava/lang/String;Ljava/security/cert/Certificate;)V") => Self::SetCertificate(false),
        (KeyStore, "deleteEntry", "(Ljava/lang/String;)V") => Self::SetCertificate(true),
        (CertificateFactory, "getInstance", "(Ljava/lang/String;)Ljava/security/cert/CertificateFactory;") => Self::Open(jca::X509_CERTIFICATES),
        (CertificateFactory, "getType", STRING) => Self::Algorithm(0),
        (CertificateFactory, "generateCertificate", "(Ljava/io/InputStream;)Ljava/security/cert/Certificate;") => Self::Read(false),
        (CertificateFactory, "generateCRL", "(Ljava/io/InputStream;)Ljava/security/cert/CRL;") => Self::Read(true),
        (X509Certificate, "getSerialNumber", "()Ljava/math/BigInteger;") => Self::Abstract,
        (CertificateImpl, "getSerialNumber", "()Ljava/math/BigInteger;") => Self::SerialNumber,
        (Crl, "getType", STRING) => Self::Literal("X.509"),
        (Crl, "isRevoked", "(Ljava/security/cert/Certificate;)Z") => Self::Abstract,
        (X509CrlImpl, "isRevoked", "(Ljava/security/cert/Certificate;)Z") => Self::CrlRevoked,
        (X509Crl, "getEncoded", "()[B") => Self::Abstract,
        (X509CrlImpl, "getEncoded", "()[B") => Self::Encode(Import::CrlEncode),
        (X509Crl | X509CrlImpl, "getIssuerX500Principal", "()Ljavax/security/auth/x500/X500Principal;") => Self::CrlIssuer,

        (Certificate | X509Certificate | CertificateImpl, "getType", STRING) => Self::Literal("X.509"),
        (Certificate | X509Certificate, "getEncoded", "()[B") => Self::Abstract,
        (Certificate | X509Certificate, "equals", "(Ljava/lang/Object;)Z") => Self::Abstract,
        (Certificate | X509Certificate, "hashCode", "()I") => Self::Abstract,
        (CertificateImpl, "getEncoded", "()[B") => Self::Encode(Import::CertificateEncode),
        (CertificateImpl, "equals", "(Ljava/lang/Object;)Z") => Self::Equal(false),
        (CertificateImpl, "hashCode", "()I") => Self::Hash(false),
        (X509Certificate, "getSubjectX500Principal" | "getIssuerX500Principal", "()Ljavax/security/auth/x500/X500Principal;") => Self::Abstract,
        (CertificateImpl, "getSubjectX500Principal", "()Ljavax/security/auth/x500/X500Principal;") => Self::CertificatePrincipal(false),
        (CertificateImpl, "getIssuerX500Principal", "()Ljavax/security/auth/x500/X500Principal;") => Self::CertificatePrincipal(true),
        (Principal, "getName", STRING) => Self::Abstract,
        (X500Principal, "<init>", "([B)V") => Self::X500Read(false),
        (X500Principal, "<init>", "(Ljava/lang/String;)V") => Self::X500Read(true),
        (X500Principal, "getName", STRING) => Self::X500Name(0),
        (X500Principal, "getName", "(Ljava/lang/String;)Ljava/lang/String;") => Self::X500Name(1),
        (X500Principal, "toString", STRING) => Self::X500Name(2),
        (X500Principal, "getEncoded", "()[B") => Self::Encode(Import::X500Encode),
        (X500Principal, "equals", "(Ljava/lang/Object;)Z") => Self::Equal(true),
        (X500Principal, "hashCode", "()I") => Self::Hash(true),
        (TrustFactory, "getInstance", "(Ljava/lang/String;)Ljavax/net/ssl/TrustManagerFactory;") => Self::Open(jca::X509_TRUST_MANAGER),
        (TrustFactory, "getDefaultAlgorithm", STRING) => Self::Literal("PKIX"),
        (TrustFactory, "getAlgorithm", STRING) => Self::Algorithm(0),
        (TrustFactory, "init", "(Ljava/security/KeyStore;)V") => Self::TrustInit,
        (TrustFactory, "getTrustManagers", "()[Ljavax/net/ssl/TrustManager;") => Self::Managers(false),
        (KeyFactory, "getInstance", "(Ljava/lang/String;)Ljavax/net/ssl/KeyManagerFactory;") => Self::Open(jca::X509_KEY_MANAGER),
        (KeyFactory, "getDefaultAlgorithm", STRING) => Self::Literal("SunX509"),
        (KeyFactory, "getAlgorithm", STRING) => Self::Algorithm(0),
        (KeyFactory, "init", "(Ljava/security/KeyStore;[C)V") => Self::KeyInit,
        (KeyFactory, "getKeyManagers", "()[Ljavax/net/ssl/KeyManager;") => Self::Managers(true),
        (X509ExtendedKeyManager | X509Certificate, "<init>", "()V") => Self::ProtectedConstructor,
        (X509ExtendedKeyManager, "chooseEngineClientAlias", CLIENT_ENGINE) => Self::NullAlias,
        (X509ExtendedKeyManager, "chooseEngineServerAlias", SERVER_ENGINE) => Self::NullAlias,
        (X509KeyManager, "chooseClientAlias", CLIENT_SOCKET) => Self::Abstract,
        (X509KeyManager, "chooseServerAlias", SERVER_SOCKET) => Self::Abstract,
        (X509KeyManager, "getClientAliases" | "getServerAliases", ALIASES) => Self::Abstract,
        (X509KeyManager, "getCertificateChain", GET_CHAIN) => Self::Abstract,
        (X509KeyManager, "getPrivateKey", PRIVATE_KEY) => Self::Abstract,
        (KeyManagerImpl, "getCertificateChain", GET_CHAIN) => Self::KeyChain(true),
        (KeyManagerImpl, "getPrivateKey", PRIVATE_KEY) => Self::ManagerPrivateKey,
        (KeyManagerImpl, "getClientAliases" | "getServerAliases", ALIASES) => Self::Aliases { choose: false, multiple_types: false },
        (KeyManagerImpl, "chooseEngineClientAlias", CLIENT_ENGINE) => Self::Aliases { choose: true, multiple_types: true },
        (KeyManagerImpl, "chooseClientAlias", CLIENT_SOCKET) => Self::Aliases { choose: true, multiple_types: true },
        (KeyManagerImpl, "chooseEngineServerAlias", SERVER_ENGINE) => Self::Aliases { choose: true, multiple_types: false },
        (KeyManagerImpl, "chooseServerAlias", SERVER_SOCKET) => Self::Aliases { choose: true, multiple_types: false },
        (PrivateKeyImpl, "getAlgorithm", STRING) => Self::PrivateKeyData(false),
        (PrivateKeyImpl, "getEncoded", "()[B") => Self::PrivateKeyData(true),
        (PrivateKeyImpl, "getFormat", STRING) => Self::Literal("PKCS#8"),
        (X509TrustManager, "getAcceptedIssuers", "()[Ljava/security/cert/X509Certificate;") => Self::Abstract,
        (X509TrustManager, "checkClientTrusted" | "checkServerTrusted", CHAIN) => Self::Abstract,
        (X509ExtendedTrustManager, "<init>", "()V") => Self::PublicConstructor,
        (X509ExtendedTrustManager, "checkClientTrusted" | "checkServerTrusted", CHAIN_ENGINE | CHAIN_SOCKET) => Self::Abstract,
        (TrustManagerImpl, "getAcceptedIssuers", "()[Ljava/security/cert/X509Certificate;") => Self::Issuers,
        (TrustManagerImpl, "checkClientTrusted", CHAIN) => Self::Verify(true, None),
        (TrustManagerImpl, "checkServerTrusted", CHAIN) => Self::Verify(false, None),
        (TrustManagerImpl, "checkClientTrusted", CHAIN_ENGINE) => Self::Verify(true, Some(Connection::Engine)),
        (TrustManagerImpl, "checkServerTrusted", CHAIN_ENGINE) => Self::Verify(false, Some(Connection::Engine)),
        (TrustManagerImpl, "checkClientTrusted", CHAIN_SOCKET) => Self::Verify(true, Some(Connection::Socket)),
        (TrustManagerImpl, "checkServerTrusted", CHAIN_SOCKET) => Self::Verify(false, Some(Connection::Socket)),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::ProtectedConstructor) {
            return PROTECTED;
        }
        PUBLIC
            | match self {
                Self::Open(_) | Self::Literal("pkcs12" | "PKIX" | "SunX509") => STATIC,
                Self::Abstract => ABSTRACT,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = Vec::new();
        let key_store_error = Builtin::Crypto(KeyStoreException);
        let cert_error = Builtin::Crypto(CertificateException);
        match self {
            Self::Open(kind) => {
                nonnull(0, linker, code);
                code.push(W::I32Const(kind));
                text(0, linker, code)?;
                code.push(W::Call(linker.import(Import::TrustAlgorithm)));
                fail_if(
                    if kind == jca::X509_CERTIFICATES {
                        cert_error
                    } else {
                        Builtin::Crypto(NoAlgorithm)
                    },
                    linker,
                    code,
                );
                let implementation = match kind {
                    jca::PKCS12_KEYSTORE => {
                        code.extend([W::Call(linker.import(Import::KeyStoreOpen)), W::LocalGet(0)]);
                        KeyStore
                    }
                    jca::X509_TRUST_MANAGER | jca::X509_KEY_MANAGER => {
                        code.extend([W::LocalGet(0), NULL.clone()]);
                        if kind == jca::X509_TRUST_MANAGER {
                            TrustFactory
                        } else {
                            KeyFactory
                        }
                    }
                    _ => {
                        code.push(W::LocalGet(0));
                        CertificateFactory
                    }
                };
                code.push(W::StructNew(instance(implementation, linker)));
            }
            Self::Algorithm(index) => field(class, index, 0, code),
            Self::Literal(value) => code.push(literal(value, linker)),
            Self::Load(parameter) => {
                native(class, code);
                if parameter {
                    code.extend([W::LocalGet(1), W::RefIsNull, W::I32Eqz]);
                    fail_if(Builtin::UnsupportedOperationException, linker, code);
                    code.extend([NULL_HANDLE.clone(), W::RefNull(ARRAY)]);
                } else {
                    locals.extend([PAYLOAD, EXTERN, ValType::I32]);
                    code.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::If(BlockType::Result(EXTERN)),
                        NULL_HANDLE.clone(),
                        W::Else,
                    ]);
                    read_stream(1, 3, false, linker, code)?;
                    code.extend([W::End, W::LocalGet(2), W::RefCastNullable(ARRAY)]);
                }
                code.push(W::Call(linker.import(Import::KeyStoreLoad)));
                fail_if(Builtin::IOException, linker, code);
            }
            Self::Size => {
                locals.push(ValType::I32);
                native(class, code);
                code.extend([
                    W::Call(linker.import(Import::KeyStoreSize)),
                    W::LocalTee(1),
                    W::I32Const(0),
                    W::I32LtS,
                ]);
                fail_if(key_store_error, linker, code);
                code.push(W::LocalGet(1));
            }
            Self::FindCertificate => {
                check_store(class, linker, code);
                nonnull(1, linker, code);
                native(class, code);
                text(1, linker, code)?;
                code.push(W::Call(linker.import(Import::KeyStoreCertificate)));
                locals.push(EXTERN);
                nullable_wrapper(2, CertificateImpl, linker, code);
            }
            Self::AliasType(expected) => {
                check_store(class, linker, code);
                nonnull(1, linker, code);
                native(class, code);
                text(1, linker, code)?;
                code.extend([
                    W::Call(linker.import(Import::KeyStoreEntryType)),
                    W::I32Const(expected),
                    if expected == 0 { W::I32Ne } else { W::I32Eq },
                ]);
            }
            Self::StorePrivateKey => {
                locals.push(EXTERN);
                check_store(class, linker, code);
                nonnull(1, linker, code);
                native(class, code);
                text(1, linker, code)?;
                code.extend([
                    W::LocalGet(2),
                    W::RefCastNullable(ARRAY),
                    W::Call(linker.import(Import::KeyStorePrivateKey)),
                    W::LocalSet(3),
                ]);
                fail_if(Builtin::Crypto(UnrecoverableKey), linker, code);
                code.push(W::LocalGet(3));
                nullable_wrapper(3, PrivateKeyImpl, linker, code);
            }
            Self::KeyChain(manager) => {
                if manager {
                    return_null_for_null_alias(code);
                } else {
                    check_store(class, linker, code);
                    nonnull(1, linker, code);
                }
                native(class, code);
                code.push(W::I32Const(i32::from(manager)));
                text(1, linker, code)?;
                let descriptor = if manager {
                    "[Ljava/security/cert/X509Certificate;"
                } else {
                    "[Ljava/security/cert/Certificate;"
                };
                array_template(descriptor, linker, code)?;
                code.extend([
                    NULL_HANDLE.clone(),
                    W::StructNew(instance(CertificateImpl, linker)),
                    W::Call(linker.import(Import::KeyCertificateChain)),
                ]);
            }
            Self::ProtectedConstructor | Self::PublicConstructor => {}
            Self::NullAlias => code.push(NULL.clone()),
            Self::Aliases {
                choose,
                multiple_types,
            } => {
                let strings = linker.classes.load("[Ljava/lang/String;")?;
                native(class, code);
                code.push(W::LocalGet(1));
                if multiple_types {
                    code.push(W::RefCastNullable(HeapType::Concrete(strings)));
                } else {
                    code.push(W::ArrayNewFixed {
                        array_type_index: strings,
                        array_size: 1,
                    });
                }
                code.extend([
                    W::LocalGet(2),
                    W::RefCastNullable(ARRAY),
                    W::I32Const(i32::from(choose)),
                    W::I32Const(0),
                    W::ArrayNewDefault(strings),
                    literal("", linker),
                    cast(linker.runtime_string()),
                    W::Call(linker.import(Import::KeyManagerAliases)),
                ]);
                if choose {
                    locals.push(PAYLOAD);
                    code.extend([
                        W::LocalTee(4),
                        W::RefIsNull,
                        W::If(BlockType::Result(PAYLOAD)),
                        NULL.clone(),
                        W::Else,
                        W::LocalGet(4),
                        cast(strings),
                        W::I32Const(0),
                        W::ArrayGet(strings),
                        W::End,
                    ]);
                }
            }
            Self::ManagerPrivateKey => {
                return_null_for_null_alias(code);
                native(class, code);
                text(1, linker, code)?;
                code.push(W::Call(linker.import(Import::KeyManagerPrivateKey)));
                locals.push(EXTERN);
                nullable_wrapper(2, PrivateKeyImpl, linker, code);
            }
            Self::PrivateKeyData(encoded) => {
                native(class, code);
                array_template(if encoded { "[B" } else { "[C" }, linker, code)?;
                code.push(W::Call(linker.import(if encoded {
                    Import::PrivateKeyEncode
                } else {
                    Import::PrivateKeyAlgorithm
                })));
                if !encoded {
                    code.push(W::StructNew(linker.runtime_string()));
                }
            }
            Self::SetCertificate(delete) => {
                check_store(class, linker, code);
                nonnull(1, linker, code);
                native(class, code);
                text(1, linker, code)?;
                if delete {
                    code.push(NULL_HANDLE.clone());
                } else {
                    nonnull(2, linker, code);
                    let certificate = instance(CertificateImpl, linker);
                    code.extend([
                        W::LocalGet(2),
                        W::RefTestNonNull(HeapType::Concrete(certificate)),
                        W::I32Eqz,
                    ]);
                    fail_if(key_store_error, linker, code);
                    field(certificate, 0, 2, code);
                }
                code.push(W::Call(linker.import(Import::KeyStoreSetCertificate)));
                fail_if(key_store_error, linker, code);
            }
            Self::Read(crl) => {
                let error = if crl {
                    Builtin::Crypto(CrlError)
                } else {
                    cert_error
                };
                locals.extend([PAYLOAD, EXTERN, ValType::I32, EXTERN]);
                nonnull_with(1, error, linker, code);
                read_stream(1, 2, false, linker, code)?;
                code.extend([
                    W::Call(linker.import(if crl {
                        Import::CrlRead
                    } else {
                        Import::CertificateRead
                    })),
                    W::LocalTee(5),
                    W::RefIsNull,
                ]);
                fail_if(error, linker, code);
                code.extend([
                    W::LocalGet(5),
                    W::StructNew(instance(
                        if crl { X509CrlImpl } else { CertificateImpl },
                        linker,
                    )),
                ]);
            }
            Self::SerialNumber => {
                native(class, code);
                code.extend([
                    W::Call(linker.import(Import::CertificateSerial)),
                    W::StructNew(instance(BigInteger, linker)),
                ]);
            }
            Self::CrlIssuer => {
                native(class, code);
                code.extend([
                    W::Call(linker.import(Import::CrlIssuer)),
                    W::StructNew(instance(X500Principal, linker)),
                ]);
            }
            Self::CrlRevoked => {
                let certificate = instance(CertificateImpl, linker);
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(certificate)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                native(class, code);
                field(certificate, 0, 1, code);
                code.extend([
                    W::RefAsNonNull,
                    W::Call(linker.import(Import::CrlRevoked)),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
            Self::Encode(import) => {
                native(class, code);
                array_template("[B", linker, code)?;
                code.push(W::Call(linker.import(import)));
            }
            Self::Equal(principal) => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                native(class, code);
                field(class, 0, 1, code);
                code.extend([
                    W::RefAsNonNull,
                    W::Call(linker.import(if principal {
                        Import::X500Equal
                    } else {
                        Import::CertificateCompare
                    })),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
            Self::Hash(principal) => {
                native(class, code);
                code.push(W::Call(linker.import(if principal {
                    Import::X500Hash
                } else {
                    Import::CertificateHash
                })));
            }
            Self::CertificatePrincipal(issuer) => {
                native(class, code);
                code.extend([
                    W::I32Const(i32::from(issuer)),
                    W::Call(linker.import(Import::CertificatePrincipal)),
                    W::StructNew(instance(X500Principal, linker)),
                ]);
            }
            Self::X500Read(from_text) => {
                locals.push(EXTERN);
                if from_text {
                    nonnull(1, linker, code);
                    text(1, linker, code)?;
                    code.push(W::Call(linker.import(Import::X500Parse)));
                } else {
                    nonnull_with(1, Builtin::IllegalArgumentException, linker, code);
                    code.extend([
                        W::LocalGet(1),
                        cast(linker.classes.load("[B")?),
                        W::Call(linker.import(Import::X500Read)),
                    ]);
                }
                code.extend([W::LocalTee(2), W::RefIsNull]);
                fail_if(Builtin::IllegalArgumentException, linker, code);
                set_field(class, 0, [W::LocalGet(2)], code);
            }
            Self::X500Name(mode) => {
                let result = if mode == 1 { 2 } else { 1 };
                locals.push(PAYLOAD);
                native(class, code);
                code.push(W::I32Const(mode));
                if mode == 1 {
                    super::engine::optional_text(1, linker, code)?;
                } else {
                    code.push(W::RefNull(ARRAY));
                }
                array_template("[C", linker, code)?;
                code.extend([
                    W::Call(linker.import(Import::X500Name)),
                    W::LocalTee(result),
                    W::RefIsNull,
                ]);
                fail_if(Builtin::IllegalArgumentException, linker, code);
                code.extend([W::LocalGet(result), W::StructNew(linker.runtime_string())]);
            }
            Self::TrustInit => {
                locals.push(EXTERN);
                load_store(1, linker, code);
                code.extend([
                    W::Call(linker.import(Import::TlsTrustManager)),
                    W::LocalTee(2),
                    W::RefIsNull,
                ]);
                fail_if(key_store_error, linker, code);
                let manager = instance(TrustManagerImpl, linker);
                set_field(class, 1, [W::LocalGet(2), W::StructNew(manager)], code);
            }
            Self::KeyInit => {
                locals.extend([ValType::I32, EXTERN]);
                load_store(1, linker, code);
                code.extend([
                    W::LocalGet(2),
                    W::RefCastNullable(ARRAY),
                    W::Call(linker.import(Import::KeyManagerOpen)),
                    W::LocalSet(4),
                    W::LocalTee(3),
                    W::I32Const(jca::UNINITIALIZED),
                    W::I32Eq,
                ]);
                fail_if(key_store_error, linker, code);
                code.push(W::LocalGet(3));
                fail_if(Builtin::Crypto(UnrecoverableKey), linker, code);
                let manager = instance(KeyManagerImpl, linker);
                set_field(class, 1, [W::LocalGet(4), W::StructNew(manager)], code);
            }
            Self::Managers(key) => {
                locals.push(PAYLOAD);
                let array = linker.classes.load(if key {
                    "[Ljavax/net/ssl/KeyManager;"
                } else {
                    "[Ljavax/net/ssl/TrustManager;"
                })?;
                field(class, 1, 0, code);
                code.extend([W::LocalTee(1), W::RefIsNull]);
                fail_if(Builtin::IllegalStateException, linker, code);
                code.extend([
                    W::LocalGet(1),
                    W::ArrayNewFixed {
                        array_type_index: array,
                        array_size: 1,
                    },
                ]);
            }
            Self::Issuers => {
                native(class, code);
                array_template("[Ljava/security/cert/X509Certificate;", linker, code)?;
                code.extend([
                    NULL_HANDLE.clone(),
                    W::StructNew(instance(CertificateImpl, linker)),
                    W::Call(linker.import(Import::TlsTrustIssuers)),
                ]);
            }
            Self::Verify(client, connection) => {
                let invalid = Builtin::IllegalArgumentException;
                nonnull_with(1, invalid, linker, code);
                nonnull_with(2, invalid, linker, code);
                let array = linker
                    .classes
                    .load("[Ljava/security/cert/X509Certificate;")?;
                array_length(1, array, code);
                code.push(W::I32Eqz);
                fail_if(invalid, linker, code);
                text(2, linker, code)?;
                code.extend([W::ArrayLen, W::I32Eqz]);
                fail_if(invalid, linker, code);
                let prepared = 3 + u32::from(connection.is_some());
                locals.extend([PAYLOAD, ValType::I32, ValType::I32, PAYLOAD, EXTERN]);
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
                code.push(W::LocalSet(prepared));
                native(class, code);
                code.extend([
                    W::LocalGet(prepared),
                    cast(array),
                    W::I32Const(i32::from(client)),
                    W::Call(linker.import(Import::TlsTrustCheck)),
                ]);
                fail_if(cert_error, linker, code);
                if let Some(connection) = connection {
                    locals.extend([PAYLOAD; 3]);
                    endpoint::validate(
                        connection,
                        3,
                        prepared,
                        W::I32Const(i32::from(!client)),
                        endpoint::Locals::new(prepared + 5),
                        linker,
                        code,
                    )?;
                }
            }
            Self::Abstract => code.push(W::Unreachable),
        }
        Ok(locals)
    }
}

fn return_null_for_null_alias(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        NULL.clone(),
        W::Return,
        W::End,
    ]);
}

fn load_store<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let store = instance(KeyStore, linker);
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(EXTERN)),
        NULL_HANDLE.clone(),
        W::Else,
    ]);
    field(store, 0, local, code);
    code.push(W::End);
}

fn nullable_wrapper<R: Read + Seek>(
    local: u32,
    class: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalTee(local),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NULL.clone(),
        W::Else,
        W::LocalGet(local),
        W::StructNew(instance(class, linker)),
        W::End,
    ]);
}

fn check_store<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    native(class, code);
    code.extend([
        W::Call(linker.import(Import::KeyStoreSize)),
        W::I32Const(0),
        W::I32LtS,
    ]);
    fail_if(Builtin::Crypto(KeyStoreException), linker, code);
}

fn array_template<R: Read + Seek>(
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load(name)?;
    code.extend([W::I32Const(0), W::ArrayNewDefault(array)]);
    Ok(())
}

pub(super) fn initialize_context<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TRUST: u32 = 6;
    const KEYS: u32 = 7;
    const ANCHORS: u32 = 8;
    const IDENTITIES: u32 = 9;
    let unsupported = Builtin::Crypto(KeyManagement);
    code.extend([W::LocalGet(3), W::RefIsNull, W::I32Eqz]);
    fail_if(unsupported, linker, code);
    first_manager(
        1,
        KEYS,
        "[Ljavax/net/ssl/KeyManager;",
        X509KeyManager,
        linker,
        code,
    )?;
    first_manager(
        2,
        TRUST,
        "[Ljavax/net/ssl/TrustManager;",
        X509TrustManager,
        linker,
        code,
    )?;
    unwrap_native_manager(instance(TrustManagerImpl, linker), TRUST, ANCHORS, code);
    unwrap_native_manager(instance(KeyManagerImpl, linker), KEYS, IDENTITIES, code);
    code.extend([
        W::LocalGet(TRUST),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    code.extend([
        W::LocalGet(KEYS),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    init_arguments(class, ANCHORS, code);
    code.extend([
        W::LocalGet(IDENTITIES),
        W::Call(linker.import(Import::TlsInitManagers)),
        W::Else,
    ]);
    init_arguments(class, ANCHORS, code);
    code.extend([
        W::Call(linker.import(Import::TlsInitJavaKeys)),
        W::End,
        W::Else,
    ]);
    native(class, code);
    code.extend([
        W::LocalGet(IDENTITIES),
        W::LocalGet(KEYS),
        W::RefIsNull,
        W::I32Eqz,
        W::Call(linker.import(Import::TlsInitJavaPeerTrust)),
        W::End,
    ]);
    fail_if(unsupported, linker, code);
    set_field(class, jca::SSL_CONTEXT_KEYS, [W::LocalGet(KEYS)], code);
    set_field(class, jca::SSL_CONTEXT_TRUST, [W::LocalGet(TRUST)], code);
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        EXTERN,
        EXTERN,
    ])
}

fn unwrap_native_manager(class: u32, object: u32, handle: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(object),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::If(BlockType::Empty),
    ]);
    field(class, 0, object, code);
    code.extend([
        W::LocalSet(handle),
        NULL.clone(),
        W::LocalSet(object),
        W::End,
    ]);
}

fn init_arguments(class: u32, anchors: u32, code: &mut Vec<W<'static>>) {
    native(class, code);
    code.extend([
        W::LocalGet(anchors),
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
    ]);
}

fn first_manager<R: Read + Seek>(
    local: u32,
    target: u32,
    descriptor: &str,
    interface: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const POSITION: u32 = 4;
    const OBJECT: u32 = 5;
    linker.classes.load(descriptor)?;
    let array = linker.classes.reference_array().expect("reference array");
    let x509 = linker.classes.load_builtin(Builtin::Crypto(interface));
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(POSITION),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(POSITION),
    ]);
    array_length(local, array, code);
    code.extend([
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(local),
        cast(array),
        W::LocalGet(POSITION),
        W::ArrayGet(array),
        W::LocalTee(OBJECT),
    ]);
    linker.type_test(x509, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(OBJECT),
        W::LocalSet(target),
        W::Br(2),
        W::End,
        W::LocalGet(POSITION),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(POSITION),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}
