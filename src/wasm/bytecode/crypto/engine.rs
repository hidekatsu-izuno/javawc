//! JSSE engine and session methods over the shared NIO storage.

pub(super) mod result;
mod vector;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{ABSTRACT, FINAL, PROTECTED, PUBLIC, STATIC},
    wasm::archive_runtime::{Import, crypto as jca},
};

use super::matcher::{GET_SELECTOR, SELECTOR};
use super::session::handshake::{Connection, Locals as HandshakeLocals};
use super::{
    Builtin, Class, Class::*, EXTERN, Linker, PAYLOAD, PROTOCOLS, STRING, array_length, cast,
    fail_if, field, instance, literal, native, nonnull, nonnull_with, set_field, text, throw,
};
use crate::wasm::bytecode::{enums, nio};
use result::{INIT, INIT_SEQUENCE, STATUS};
use vector::{SINGLE, UNWRAP_ALL, UNWRAP_RANGE, WRAP_ALL, WRAP_RANGE};

pub(in crate::wasm::bytecode) const STATUSES: &[&str] =
    &["BUFFER_UNDERFLOW", "BUFFER_OVERFLOW", "OK", "CLOSED"];
pub(in crate::wasm::bytecode) const HANDSHAKES: &[&str] = &[
    "NOT_HANDSHAKING",
    "FINISHED",
    "NEED_TASK",
    "NEED_WRAP",
    "NEED_UNWRAP",
    "NEED_UNWRAP_AGAIN",
];
const HANDSHAKE: &str = "()Ljavax/net/ssl/SSLEngineResult$HandshakeStatus;";
const PEER_HOST: &str = "()Ljava/lang/String;";
const APPLICATION_PROTOCOLS: u32 = 6;
const SERVER_NAMES: u32 = 7;
const SNI_MATCHERS: u32 = 8;
const HANDSHAKE_MATCHERS: u32 = 9;
const MATCH_TASK: u32 = 10;
const ALPN_SELECTOR: u32 = 11;
const HANDSHAKE_SELECTOR: u32 = 12;
const PACKET_SETTINGS: u32 = 16;
const CERTIFICATES: &str = "()[Ljava/security/cert/Certificate;";
const PRINCIPAL: &str = "()Ljava/security/Principal;";
const SESSION_CERTIFICATES: u32 = 4;

#[derive(Clone, Copy)]
pub(super) enum Op {
    Constructor(bool),
    Open(bool),
    Control(i32, bool),
    SetMode,
    ClientAuth(i32, bool),
    Protocols(bool, bool),
    Configure(bool),
    Ciphers(bool),
    ConfigureCiphers,
    Alpn(bool),
    Selector(bool),
    Handshake,
    Transfer(bool),
    TransferConvenience(bool, bool),
    TransferRange(bool),
    Session,
    HandshakeSession,
    SessionChain(bool),
    SessionPrincipal(bool),
    PeerHost,
    PeerPort,
    Task,
    ResultEnum(Class, u32),
    ResultInit(bool),
    ResultCount(u32),
    ResultSequence,
    ResultText,
    Field(u32),
    Size(i32),
    Abstract,
    Values,
    ValueOf,
}

impl Op {
    runtime_methods! {
        class, name, descriptor => Self;
        (SslEngine, "<init>", "()V") => Self::Constructor(false),
        (SslEngine, "<init>", "(Ljava/lang/String;I)V") => Self::Constructor(true),
        (SslContext, "createSSLEngine", "()Ljavax/net/ssl/SSLEngine;") => Self::Open(false),
        (SslContext, "createSSLEngine", "(Ljava/lang/String;I)Ljavax/net/ssl/SSLEngine;") => Self::Open(true),
        (SslEngine, "beginHandshake", "()V") => Self::Control(jca::ENGINE_BEGIN, false),
        (SslEngine, "getUseClientMode", "()Z") => Self::Control(jca::ENGINE_GET_MODE, true),
        (SslEngine, "setUseClientMode", "(Z)V") => Self::SetMode,
        (SslEngine, "getNeedClientAuth", "()Z") => Self::ClientAuth(jca::CLIENT_AUTH_NEED, false),
        (SslEngine, "getWantClientAuth", "()Z") => Self::ClientAuth(jca::CLIENT_AUTH_WANT, false),
        (SslEngine, "setNeedClientAuth", "(Z)V") => Self::ClientAuth(jca::CLIENT_AUTH_NEED, true),
        (SslEngine, "setWantClientAuth", "(Z)V") => Self::ClientAuth(jca::CLIENT_AUTH_WANT, true),
        (SslEngine, "getSupportedProtocols", PROTOCOLS) => Self::Protocols(true, false),
        (SslEngine, "getEnabledProtocols", PROTOCOLS) => Self::Protocols(false, false),
        (SslEngine, "getSupportedCipherSuites", PROTOCOLS) => Self::Ciphers(true),
        (SslEngine, "getEnabledCipherSuites", PROTOCOLS) => Self::Ciphers(false),
        (SslEngine, "setEnabledCipherSuites", "([Ljava/lang/String;)V") => Self::ConfigureCiphers,
        (SslEngine, "getApplicationProtocol", STRING) => Self::Alpn(false),
        (SslEngine, "getHandshakeApplicationProtocol", STRING) => Self::Alpn(true),
        (SslEngine, "setHandshakeApplicationProtocolSelector", SELECTOR) => Self::Selector(true),
        (SslEngine, "getHandshakeApplicationProtocolSelector", GET_SELECTOR) => Self::Selector(false),
        (SslEngine, "getSSLParameters", "()Ljavax/net/ssl/SSLParameters;") => Self::Protocols(false, true),
        (SslEngine, "setEnabledProtocols", "([Ljava/lang/String;)V") => Self::Configure(false),
        (SslEngine, "setSSLParameters", "(Ljavax/net/ssl/SSLParameters;)V") => Self::Configure(true),
        (SslEngine, "getHandshakeStatus", HANDSHAKE) => Self::Handshake,
        (SslEngine, "wrap", SINGLE | WRAP_ALL) => Self::TransferConvenience(true, descriptor == SINGLE),
        (SslEngine, "unwrap", SINGLE | UNWRAP_ALL) => Self::TransferConvenience(false, descriptor == SINGLE),
        (SslEngine, "wrap", WRAP_RANGE) => Self::Abstract,
        (SslEngine, "unwrap", UNWRAP_RANGE) => Self::Abstract,
        (SslEngineImpl, "wrap" | "unwrap", SINGLE) => Self::Transfer(name == "wrap"),
        (SslEngineImpl, "wrap", WRAP_RANGE) => Self::TransferRange(true),
        (SslEngineImpl, "unwrap", UNWRAP_RANGE) => Self::TransferRange(false),
        (SslEngine, "getSession", "()Ljavax/net/ssl/SSLSession;") => Self::Session,
        (SslEngine, "getHandshakeSession", "()Ljavax/net/ssl/SSLSession;") => Self::HandshakeSession,
        (SslEngine, "getPeerHost", PEER_HOST) => Self::PeerHost,
        (SslEngine, "getPeerPort", "()I") => Self::PeerPort,
        (SslEngine, "getDelegatedTask", "()Ljava/lang/Runnable;") => Self::Task,
        (SslEngine, "closeInbound", "()V") => Self::Control(jca::ENGINE_CLOSE_INBOUND, false),
        (SslEngine, "closeOutbound", "()V") => Self::Control(jca::ENGINE_CLOSE_OUTBOUND, false),
        (SslEngine, "isInboundDone", "()Z") => Self::Control(jca::ENGINE_INBOUND_DONE, true),
        (SslEngine, "isOutboundDone", "()Z") => Self::Control(jca::ENGINE_OUTBOUND_DONE, true),
        (EngineResult, "<init>", INIT | INIT_SEQUENCE) => Self::ResultInit(descriptor == INIT_SEQUENCE),
        (EngineResult, "getStatus", STATUS) => Self::ResultEnum(EngineStatus, 0),
        (EngineResult, "getHandshakeStatus", HANDSHAKE) => Self::ResultEnum(HandshakeStatus, 1),
        (EngineResult, "bytesConsumed" | "bytesProduced", "()I") => Self::ResultCount(if name == "bytesConsumed" { 2 } else { 3 }),
        (EngineResult, "sequenceNumber", "()J") => Self::ResultSequence,
        (EngineResult, "toString", STRING) => Self::ResultText,
        (KeyRepType, "values", "()[Ljava/security/KeyRep$Type;") => Self::Values,
        (KeyRepType, "valueOf", "(Ljava/lang/String;)Ljava/security/KeyRep$Type;") => Self::ValueOf,
        (CryptoPrimitive, "values", "()[Ljava/security/CryptoPrimitive;") => Self::Values,
        (CryptoPrimitive, "valueOf", "(Ljava/lang/String;)Ljava/security/CryptoPrimitive;") => Self::ValueOf,
        (EngineStatus, "values", "()[Ljavax/net/ssl/SSLEngineResult$Status;") => Self::Values,
        (HandshakeStatus, "values", "()[Ljavax/net/ssl/SSLEngineResult$HandshakeStatus;") => Self::Values,
        (EngineStatus, "valueOf", "(Ljava/lang/String;)Ljavax/net/ssl/SSLEngineResult$Status;") => Self::ValueOf,
        (HandshakeStatus, "valueOf", "(Ljava/lang/String;)Ljavax/net/ssl/SSLEngineResult$HandshakeStatus;") => Self::ValueOf,
        (SslSession, "getProtocol" | "getCipherSuite" | "getPeerHost", STRING) => Self::Abstract,
        (SslSession, "getPeerPort" | "getPacketBufferSize" | "getApplicationBufferSize", "()I") => Self::Abstract,
        (SslSession, "getPeerCertificates" | "getLocalCertificates", CERTIFICATES) => Self::Abstract,
        (SslSession, "getPeerPrincipal" | "getLocalPrincipal", PRINCIPAL) => Self::Abstract,
        (SessionImpl, "getProtocol", STRING) => Self::Field(0),
        (SessionImpl, "getCipherSuite", STRING) => Self::Field(1),
        (SessionImpl, "getPeerHost", PEER_HOST) => Self::Field(2),
        (SessionImpl, "getPeerPort", "()I") => Self::Field(3),
        (SessionImpl, "getPacketBufferSize", "()I") => Self::Size(jca::PACKET_SIZE),
        (SessionImpl, "getApplicationBufferSize", "()I") => Self::Size(jca::APPLICATION_SIZE),
        (SessionImpl, "getPeerCertificates", CERTIFICATES) => Self::SessionChain(true),
        (SessionImpl, "getLocalCertificates", CERTIFICATES) => Self::SessionChain(false),
        (SessionImpl, "getPeerPrincipal", PRINCIPAL) => Self::SessionPrincipal(true),
        (SessionImpl, "getLocalPrincipal", PRINCIPAL) => Self::SessionPrincipal(false),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::Constructor(_)) {
            return PROTECTED;
        }
        PUBLIC
            | match self {
                Self::Values | Self::ValueOf => STATIC,
                Self::Abstract => ABSTRACT,
                Self::ResultEnum(_, _) | Self::ResultCount(_) | Self::ResultSequence => FINAL,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = Vec::new();
        match self {
            Self::Constructor(named) => {
                if named {
                    set_field(class, 1, [W::LocalGet(1)], code);
                }
                set_field(
                    class,
                    2,
                    [if named {
                        W::LocalGet(2)
                    } else {
                        W::I32Const(-1)
                    }],
                    code,
                );
            }
            Self::Open(named) => {
                let handle = if named { 3 } else { 1 };
                locals.push(EXTERN);
                native(class, code);
                if named {
                    optional_text(1, linker, code)?;
                } else {
                    code.push(W::RefNull(ARRAY.heap_type));
                }
                code.extend([
                    if named {
                        W::LocalGet(2)
                    } else {
                        W::I32Const(-1)
                    },
                    W::Call(linker.import(Import::TlsEngineWithPeer)),
                    W::LocalSet(handle),
                    W::I32Const(0),
                    W::I32LtS,
                ]);
                fail_if(Builtin::IllegalStateException, linker, code);
                code.extend([
                    W::LocalGet(handle),
                    if named {
                        W::LocalGet(1)
                    } else {
                        W::RefNull(RefType::EQREF.heap_type)
                    },
                    if named {
                        W::LocalGet(2)
                    } else {
                        W::I32Const(-1)
                    },
                ]);
                finish_engine(class, 0, W::RefNull(RefType::EQREF.heap_type), linker, code);
            }
            Self::Control(op, output) => {
                if op == jca::ENGINE_BEGIN {
                    super::constraints::check(class, 0, true, 2, linker, code)?;
                    super::matcher::snapshot(class, 0, SNI_MATCHERS, HANDSHAKE_MATCHERS, code);
                    super::matcher::snapshot(class, 0, ALPN_SELECTOR, HANDSHAKE_SELECTOR, code);
                }
                native(class, code);
                code.extend([
                    W::I32Const(op),
                    W::Call(linker.import(Import::TlsEngineControl)),
                ]);
                if !output {
                    locals.push(ValType::I32);
                    code.push(W::LocalSet(1));
                    check_error(1, linker, code);
                    if op == jca::ENGINE_BEGIN {
                        locals.extend(super::constraints::LOCALS);
                    }
                }
            }
            Self::SetMode => {
                native(class, code);
                code.extend([
                    W::I32Const(jca::ENGINE_SET_CLIENT),
                    W::I32Const(jca::ENGINE_SET_SERVER),
                    W::LocalGet(1),
                    W::Select,
                    W::Call(linker.import(Import::TlsEngineControl)),
                    W::I32Const(0),
                    W::I32LtS,
                ]);
                fail_if(Builtin::IllegalArgumentException, linker, code);
            }
            Self::Selector(set) => {
                if set {
                    native(class, code);
                    code.extend([
                        W::I32Const(jca::ENGINE_CLEAR_ALPN_SELECTOR),
                        W::I32Const(jca::ENGINE_SET_ALPN_SELECTOR),
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::Select,
                        W::Call(linker.import(Import::TlsEngineControl)),
                        W::Drop,
                    ]);
                    set_field(class, ALPN_SELECTOR, [W::LocalGet(1)], code);
                } else {
                    field(class, ALPN_SELECTOR, 0, code);
                }
            }
            Self::ClientAuth(mode, setter) => {
                native(class, code);
                if setter {
                    code.extend([
                        W::I32Const(jca::ENGINE_SET_CLIENT_AUTH + mode),
                        W::I32Const(jca::ENGINE_SET_CLIENT_AUTH),
                        W::LocalGet(1),
                        W::Select,
                        W::Call(linker.import(Import::TlsEngineControl)),
                        W::Drop,
                    ]);
                } else {
                    code.extend([
                        W::I32Const(jca::ENGINE_CLIENT_AUTH),
                        W::Call(linker.import(Import::TlsEngineControl)),
                        W::I32Const(mode),
                        W::I32Eq,
                    ]);
                }
            }
            Self::Protocols(supported, parameters) => {
                locals.push(ValType::I32);
                if supported {
                    code.push(W::I32Const(jca::TLS_1_2 | jca::TLS_1_3));
                } else {
                    native(class, code);
                    code.extend([
                        W::I32Const(jca::ENGINE_PROTOCOLS),
                        W::Call(linker.import(Import::TlsEngineControl)),
                    ]);
                }
                code.push(W::LocalSet(1));
                protocol_array(1, linker, code)?;
                if parameters {
                    locals.push(PAYLOAD);
                    field(class, 3, 0, code);
                    cipher_suites(class, jca::CIPHERS_ENGINE_ENABLED, linker, code)?;
                    field(class, APPLICATION_PROTOCOLS, 0, code);
                    native(class, code);
                    code.extend([
                        W::I32Const(jca::ENGINE_CLIENT_AUTH),
                        W::Call(linker.import(Import::TlsEngineControl)),
                    ]);
                    super::sni::configured_names(
                        class,
                        SERVER_NAMES,
                        2,
                        Import::TlsEngineDefaultName,
                        linker,
                        code,
                    )?;
                    field(class, SNI_MATCHERS, 0, code);
                    native(class, code);
                    code.extend([
                        W::I32Const(jca::ENGINE_CIPHER_ORDER),
                        W::Call(linker.import(Import::TlsEngineControl)),
                    ]);
                    field(class, PACKET_SETTINGS, 0, code);
                    field(class, PACKET_SETTINGS + 1, 0, code);
                    super::security_fields(class, super::ENGINE_SECURITY, code);
                    code.push(W::StructNew(instance(SslParameters, linker)));
                }
            }
            Self::Ciphers(supported) => {
                let source = if supported {
                    jca::CIPHERS_ENGINE_SUPPORTED
                } else {
                    jca::CIPHERS_ENGINE_ENABLED
                };
                cipher_suites(class, source, linker, code)?;
            }
            Self::ConfigureCiphers => {
                nonnull_with(1, Builtin::IllegalArgumentException, linker, code);
                native(class, code);
                code.extend([
                    W::I32Const(-1),
                    W::I32Const(0),
                    W::RefNull(ARRAY.heap_type),
                    W::LocalGet(1),
                    W::RefCastNonNull(ARRAY.heap_type),
                    W::RefNull(ARRAY.heap_type),
                ]);
                finish_configuration(Import::TlsEngineOptions, linker, code);
            }
            Self::Configure(parameters) => {
                let params = linker.classes.load_builtin(Builtin::Crypto(SslParameters));
                let (source, index, mask) = if parameters {
                    locals.extend([PAYLOAD, PAYLOAD]);
                    nonnull(1, linker, code);
                    field(params, jca::PARAMETERS_PROTOCOLS as u32, 1, code);
                    code.push(W::LocalSet(2));
                    field(params, jca::PARAMETERS_ENDPOINT as u32, 1, code);
                    code.push(W::LocalSet(3));
                    (2, 4, 5)
                } else {
                    nonnull_with(1, Builtin::IllegalArgumentException, linker, code);
                    (1, 2, 3)
                };
                locals.extend([ValType::I32, ValType::I32]);
                protocol_mask(source, index, mask, linker, code)?;
                native(class, code);
                code.push(W::LocalGet(mask));
                if parameters {
                    code.extend([W::LocalGet(1), cast(params)]);
                    finish_configuration(Import::TlsEngineParameters, linker, code);
                    let application = [
                        W::LocalGet(1),
                        cast(params),
                        W::StructGet {
                            struct_type_index: params,
                            field_index: jca::PARAMETERS_APPLICATION_PROTOCOLS as u32,
                        },
                    ];
                    set_field(class, APPLICATION_PROTOCOLS, application, code);
                    code.extend([
                        W::LocalGet(3),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    set_field(class, 3, [W::LocalGet(3)], code);
                    code.push(W::End);
                    super::sni::copy_requested_names(class, SERVER_NAMES, params, code);
                    super::sni::copy_matchers(class, SNI_MATCHERS, params, code);
                    super::copy_packet_parameters(class, PACKET_SETTINGS, params, code);
                    super::copy_security_parameters(class, super::ENGINE_SECURITY, params, code);
                } else {
                    code.push(W::I32Const(0));
                    code.extend((0..3).map(|_| W::RefNull(ARRAY.heap_type)));
                    finish_configuration(Import::TlsEngineOptions, linker, code);
                }
            }
            Self::Alpn(handshake) => {
                let chars = linker.classes.load("[C")?;
                locals.push(PAYLOAD);
                native(class, code);
                code.extend([
                    W::I32Const(i32::from(handshake)),
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::Call(linker.import(Import::TlsEngineAlpn)),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(RefType::EQREF.heap_type),
                    W::Else,
                    W::LocalGet(1),
                    W::StructNew(linker.runtime_string()),
                    W::End,
                ]);
            }
            Self::Handshake => {
                locals.push(ValType::I32);
                native(class, code);
                code.extend([
                    W::I32Const(jca::ENGINE_HANDSHAKE),
                    W::Call(linker.import(Import::TlsEngineControl)),
                    W::LocalSet(1),
                ]);
                enum_value(HandshakeStatus, 1, linker, code);
            }
            Self::Transfer(wrap) => {
                locals.extend([ValType::I32; 4]);
                locals.extend([PAYLOAD, PAYLOAD, ValType::I32, EXTERN, PAYLOAD]);
                for local in 1..=2 {
                    nonnull_with(local, Builtin::IllegalArgumentException, linker, code);
                }
                code.extend([W::LocalGet(1), W::LocalGet(2), W::RefEq]);
                fail_if(Builtin::IllegalArgumentException, linker, code);
                let buffer = nio::Layout::load(linker)?;
                buffer.require_writable(2, linker, code);
                super::constraints::check(class, 0, true, 12, linker, code)?;
                locals.extend(super::constraints::LOCALS);
                super::matcher::snapshot(class, 0, SNI_MATCHERS, HANDSHAKE_MATCHERS, code);
                super::matcher::snapshot(class, 0, ALPN_SELECTOR, HANDSHAKE_SELECTOR, code);
                native(class, code);
                code.push(W::I32Const(i32::from(wrap)));
                for local in 1..=2 {
                    buffer.positioned_contents(local, code);
                    buffer.remaining(local, code);
                }
                code.extend([
                    W::Call(linker.import(Import::TlsEngineTransfer)),
                    W::LocalSet(6),
                    W::LocalSet(5),
                    W::LocalSet(4),
                    W::LocalSet(3),
                ]);
                super::constraints::peer_key(class, linker, code)?;
                Connection::Engine.refresh(
                    0,
                    HandshakeLocals {
                        stage: 9,
                        handle: 10,
                        view: 11,
                    },
                    linker,
                    code,
                );
                code.extend([
                    W::LocalGet(3),
                    W::I32Const(jca::TLS_HANDSHAKE_FAILURE),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                field(class, MATCH_TASK, 0, code);
                code.push(W::LocalSet(7));
                super::matcher::throw_failure(7, 8, linker, code);
                code.push(W::End);
                check_error(3, linker, code);
                for (local, count) in [(1, 5), (2, 6)] {
                    buffer.set(local, nio::POSITION, code, |code| {
                        buffer.get(local, nio::POSITION, code);
                        code.extend([W::LocalGet(count), W::I32Add]);
                    });
                }
                code.extend([
                    W::LocalGet(3),
                    W::LocalGet(4),
                    W::LocalGet(5),
                    W::LocalGet(6),
                    W::I64Const(-1),
                    W::StructNew(instance(EngineResult, linker)),
                ]);
            }
            Self::TransferConvenience(wrap, single) => {
                vector::convenience(wrap, single, linker, code)?
            }
            Self::TransferRange(wrap) => locals = vector::transfer(class, wrap, linker, code)?,
            Self::Session => {
                locals.extend([PAYLOAD, ValType::I32]);
                native(class, code);
                code.extend([
                    W::I32Const(jca::ENGINE_SESSION_READY),
                    W::Call(linker.import(Import::TlsEngineControl)),
                    W::LocalSet(2),
                ]);
                field(class, 4, 0, code);
                code.extend([W::LocalTee(1), W::RefIsNull]);
                field(class, 5, 0, code);
                code.extend([W::LocalGet(2), W::I32Ne, W::I32Or, W::If(BlockType::Empty)]);
                native(class, code);
                code.extend([
                    W::Call(linker.import(Import::TlsEngineSessionCertificates)),
                    W::RefAsNonNull,
                ]);
                super::session::templates(linker, code)?;
                code.extend([
                    W::Call(linker.import(Import::TlsSessionView)),
                    W::LocalSet(1),
                ]);
                set_field(class, 4, [W::LocalGet(1)], code);
                set_field(class, 5, [W::LocalGet(2)], code);
                code.extend([W::End, W::LocalGet(1)]);
            }
            Self::HandshakeSession => return Connection::Engine.getter(class, linker, code),
            Self::SessionChain(peer) => {
                let array = linker
                    .classes
                    .load("[Ljava/security/cert/X509Certificate;")?;
                field(class, SESSION_CERTIFICATES, 0, code);
                code.extend([
                    W::I32Const(i32::from(peer)),
                    W::I32Const(0),
                    W::ArrayNewDefault(array),
                    W::StructNewDefault(instance(CertificateImpl, linker)),
                    W::Call(linker.import(Import::TlsSessionChain)),
                ]);
                if peer {
                    locals.push(PAYLOAD);
                    code.extend([W::LocalTee(1), W::RefIsNull]);
                    fail_if(Builtin::Crypto(PeerUnverifiedException), linker, code);
                    code.push(W::LocalGet(1));
                }
            }
            Self::SessionPrincipal(peer) => {
                locals.push(EXTERN);
                field(class, SESSION_CERTIFICATES, 0, code);
                code.extend([
                    W::I32Const(i32::from(peer)),
                    W::Call(linker.import(Import::TlsSessionPrincipal)),
                    W::LocalTee(1),
                    W::RefIsNull,
                ]);
                let principal = instance(X500Principal, linker);
                if peer {
                    fail_if(Builtin::Crypto(PeerUnverifiedException), linker, code);
                    code.extend([W::LocalGet(1), W::StructNew(principal)]);
                } else {
                    code.extend([
                        W::If(BlockType::Result(PAYLOAD)),
                        W::RefNull(RefType::EQREF.heap_type),
                        W::Else,
                        W::LocalGet(1),
                        W::StructNew(principal),
                        W::End,
                    ]);
                }
            }
            Self::PeerHost => field(class, 1, 0, code),
            Self::PeerPort => field(class, 2, 0, code),
            Self::Task => {
                locals.extend([EXTERN, PAYLOAD, PAYLOAD]);
                super::matcher::task(
                    class,
                    0,
                    HANDSHAKE_MATCHERS,
                    HANDSHAKE_SELECTOR,
                    true,
                    1,
                    2,
                    linker,
                    code,
                )?;
                code.extend([
                    W::LocalTee(3),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                set_field(class, MATCH_TASK, [W::LocalGet(3)], code);
                code.extend([W::End, W::LocalGet(3)]);
            }
            Self::ResultEnum(kind, index) => {
                locals.push(ValType::I32);
                field(class, index, 0, code);
                code.push(W::LocalSet(1));
                enum_value(kind, 1, linker, code);
            }
            Self::ResultInit(sequence) => result::construct(class, sequence, linker, code)?,
            Self::ResultCount(index) => field(class, index, 0, code),
            Self::ResultSequence => field(class, result::SEQUENCE, 0, code),
            Self::ResultText => result::text(class, linker, code)?,
            Self::Field(index) => field(class, index, 0, code),
            Self::Size(size) => code.push(W::I32Const(size)),
            Self::Abstract => code.push(W::Unreachable),
            Self::Values => enums::values(Builtin::Crypto(owner), linker, code)?,
            Self::ValueOf => enums::value_of(Builtin::Crypto(owner), linker, code),
        }
        Ok(locals)
    }
}

fn finish_engine<R: Read + Seek>(
    context: u32,
    receiver: u32,
    endpoint: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let null = W::RefNull(RefType::EQREF.heap_type);
    code.extend([endpoint, null.clone(), W::I32Const(0)]);
    code.extend((0..7).map(|_| null.clone()));
    field(context, jca::SSL_CONTEXT_KEYS, receiver, code);
    code.push(null);
    field(context, jca::SSL_CONTEXT_TRUST, receiver, code);
    code.extend([W::I32Const(super::DEFAULT_TLS_PACKET_SIZE), W::I32Const(0)]);
    code.extend((0..3).map(|_| W::RefNull(RefType::EQREF.heap_type)));
    code.extend([
        W::I32Const(1),
        W::StructNew(instance(SslEngineImpl, linker)),
    ]);
}

pub(in crate::wasm::bytecode) fn http_engine<R: Read + Seek>(
    context: u32,
    context_local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend([
        W::RefNull(RefType::EXTERNREF.heap_type),
        W::LocalGet(1),
        cast(chars),
        W::StructNew(string),
        W::LocalGet(2),
    ]);
    let endpoint = literal("HTTPS", linker);
    finish_engine(context, context_local, endpoint, linker, code);
    Ok(())
}

// The host has attached the live HTTP engine handle before invoking this callback.
pub(in crate::wasm::bytecode) fn http_constraints<R: Read + Seek>(
    client: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::archive_runtime::http_layout::CLIENT_SSL_PARAMETERS;
    let engine = instance(SslEngineImpl, linker);
    let params = instance(SslParameters, linker);
    field(client, CLIENT_SSL_PARAMETERS, 1, code);
    code.extend([W::LocalSet(2), W::LocalGet(0), cast(engine)]);
    field(params, jca::PARAMETERS_CONSTRAINTS as u32, 2, code);
    code.push(W::StructSet {
        struct_type_index: engine,
        field_index: super::ENGINE_SECURITY,
    });
    super::constraints::check(engine, 0, true, 3, linker, code)?;
    let mut locals = vec![PAYLOAD];
    locals.extend(super::constraints::LOCALS);
    Ok(locals)
}

pub(in crate::wasm::bytecode) fn http_tls_task<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TASK: u32 = 1;
    const ERROR: u32 = 2;
    let engine = instance(SslEngineImpl, linker);
    native(engine, code);
    code.extend([
        W::I32Const(jca::ENGINE_HAS_PEER_KEY),
        W::Call(linker.import(Import::TlsEngineControl)),
        W::If(BlockType::Empty),
    ]);
    super::constraints::decide_peer_key(engine, None, 3, linker, code)?;
    code.extend([W::Drop, W::Return, W::End]);
    let delegated = super::virtual_call(
        Builtin::Crypto(SslEngine),
        "getDelegatedTask",
        "()Ljava/lang/Runnable;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(delegated),
        W::LocalTee(TASK),
        W::RefIsNull,
    ]);
    fail_if(Builtin::Crypto(SslException), linker, code);
    code.extend([
        W::LocalGet(TASK),
        W::Call(super::matcher::run_method(linker)?),
    ]);
    super::matcher::throw_failure(TASK, ERROR, linker, code);
    Ok(vec![PAYLOAD, PAYLOAD, EXTERN])
}

const ARRAY: RefType = RefType {
    nullable: true,
    heap_type: HeapType::Abstract {
        shared: false,
        ty: AbstractHeapType::Array,
    },
};

pub(super) fn optional_text<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::Ref(ARRAY))),
        W::RefNull(ARRAY.heap_type),
        W::Else,
    ]);
    text(local, linker, code)?;
    code.push(W::End);
    Ok(())
}

pub(super) fn protocol_array<R: Read + Seek>(
    mask: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[Ljava/lang/String;")?;
    for (bits, protocols) in [
        (jca::TLS_1_2 | jca::TLS_1_3, &["TLSv1.3", "TLSv1.2"][..]),
        (jca::TLS_1_3, &["TLSv1.3"][..]),
        (jca::TLS_1_2, &["TLSv1.2"][..]),
    ] {
        code.extend([
            W::LocalGet(mask),
            W::I32Const(bits),
            W::I32Eq,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        code.extend(protocols.iter().map(|protocol| literal(protocol, linker)));
        code.extend([
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: protocols.len() as u32,
            },
            W::Else,
        ]);
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 0,
        },
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

pub(super) fn cipher_suites<R: Read + Seek>(
    class: u32,
    source: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[Ljava/lang/String;")?;
    native(class, code);
    code.extend([
        W::I32Const(source),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        literal("", linker),
        cast(linker.runtime_string()),
        W::Call(linker.import(Import::TlsCipherSuites)),
    ]);
    Ok(())
}

fn finish_configuration<R: Read + Seek>(
    import: Import,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::Call(linker.import(import)), W::I32Const(0), W::I32LtS]);
    fail_if(Builtin::IllegalArgumentException, linker, code);
}

pub(super) fn protocol_mask<R: Read + Seek>(
    source: u32,
    index: u32,
    mask: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[Ljava/lang/String;")?;
    let equals = linker.string_equals();
    code.extend([
        W::LocalGet(source),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(-1),
        W::Else,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
    ]);
    array_length(source, array, code);
    code.extend([W::I32GeU, W::BrIf(1), W::LocalGet(mask)]);
    for (protocol, bit) in [("TLSv1.2", jca::TLS_1_2), ("TLSv1.3", jca::TLS_1_3)] {
        code.extend([
            literal(protocol, linker),
            W::LocalGet(source),
            cast(array),
            W::LocalGet(index),
            W::ArrayGet(array),
            W::Call(equals),
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(bit),
            W::Else,
        ]);
    }
    throw(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::End,
        W::End,
        W::I32Or,
        W::LocalSet(mask),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(mask),
        W::End,
        W::LocalSet(mask),
    ]);
    Ok(())
}

fn check_error<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    for (status, error) in [
        (jca::TLS_STATE_ERROR, Builtin::IllegalStateException),
        (
            jca::TLS_HANDSHAKE_FAILURE,
            Builtin::Crypto(HandshakeException),
        ),
    ] {
        code.extend([W::LocalGet(local), W::I32Const(status), W::I32Eq]);
        fail_if(error, linker, code);
    }
    code.extend([W::LocalGet(local), W::I32Const(0), W::I32LtS]);
    fail_if(Builtin::Crypto(SslException), linker, code);
}

fn enum_value<R: Read + Seek>(
    kind: Class,
    ordinal: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let builtin = Builtin::Crypto(kind);
    let class = linker.classes.load_builtin(builtin);
    let names =
        enums::constants(builtin, linker.classes.target_release()).expect("engine result enum");
    code.push(W::Call(linker.initialize(class)));
    for (index, name) in names.iter().enumerate() {
        code.extend([
            W::LocalGet(ordinal),
            W::I32Const(index as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::GlobalGet(linker.object_constant(builtin, name).index),
            W::Return,
            W::End,
        ]);
    }
    throw(Builtin::IllegalStateException, linker, code);
}
