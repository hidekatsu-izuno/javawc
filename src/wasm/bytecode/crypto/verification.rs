//! Invoke the guest trust manager while OpenSSL has paused verification.

pub(super) mod endpoint;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use super::{
    Builtin,
    Class::*,
    EXTERN, Linker, PAYLOAD, field, instance,
    key_selection::{ChainLocals, prepare_chain},
    matcher::{FAILURE, TICKET},
    session::{array, handshake::Connection, string_witness},
    set_field,
    trust::{CHAIN, CHAIN_ENGINE, CHAIN_SOCKET},
};
use crate::wasm::{
    archive_runtime::{Import, crypto as jca, socket},
    bytecode::{documents::virtual_call, exceptions},
};

const NULL: W<'static> = W::RefNull(RefType::EQREF.heap_type);
const NO_TICKET: W<'static> = W::RefNull(RefType::EXTERNREF.heap_type);
pub(super) const ENGINE_TRUST: u32 = 15;

const OWNER: u32 = 2;
const MANAGER: u32 = 3;
const CERTIFICATES: u32 = 4;
const AUTHENTICATION: u32 = 5;
const IS_ENGINE: u32 = 3;
const IS_CLIENT_MODE: u32 = 10;
const CONNECTION: u32 = 11;
const PEER_CHAIN: u32 = 12;
const ISSUERS: ChainLocals = ChainLocals {
    source: 4,
    prepared: 5,
    count: 6,
    index: 7,
    certificate: 8,
    handle: 9,
};

pub(super) fn task<R: Read + Seek>(
    owner: u32,
    receiver: u32,
    engine: bool,
    ticket: u32,
    chain: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let manager = if engine {
        ENGINE_TRUST
    } else {
        socket::TRUST_MANAGER_FIELD
    };
    let authentication = chain + 1;
    field(owner, manager, receiver, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NULL.clone(),
        W::Else,
    ]);
    field(owner, 0, receiver, code);
    code.push(W::RefAsNonNull);
    array("[Ljava/security/cert/X509Certificate;", linker, code)?;
    code.push(W::StructNewDefault(instance(CertificateImpl, linker)));
    string_witness(linker, code)?;
    let import = if engine {
        Import::TlsEngineTrustTask
    } else {
        Import::SocketTrustTask
    };
    code.extend([
        W::Call(linker.import(import)),
        W::LocalSet(authentication),
        W::LocalSet(chain),
        W::LocalTee(ticket),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NULL.clone(),
        W::Else,
        W::LocalGet(ticket),
        NULL.clone(),
        W::LocalGet(receiver),
    ]);
    field(owner, manager, receiver, code);
    code.extend([
        W::LocalGet(chain),
        W::LocalGet(authentication),
        W::StructNew(instance(TrustCheckTask, linker)),
        W::End,
        W::End,
    ]);
    Ok(())
}

pub(super) fn run<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const HANDLE: u32 = 1;
    const ERROR: u32 = 2;
    let decision = linker.import(Import::TlsTrustDecision);
    field(class, TICKET, 0, code);
    code.extend([
        W::LocalTee(HANDLE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    set_field(class, TICKET, [NO_TICKET.clone()], code);
    exceptions::open_catch(code);
    field(class, CERTIFICATES, 0, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(HANDLE),
        W::RefAsNonNull,
    ]);
    field(class, MANAGER, 0, code);
    let issuers = virtual_call(
        Builtin::Crypto(X509TrustManager),
        "getAcceptedIssuers",
        "()[Ljava/security/cert/X509Certificate;",
        linker,
    )?;
    code.extend([W::Call(issuers), W::LocalSet(ISSUERS.source)]);
    prepare_chain(ISSUERS, linker, code)?;
    code.extend([
        W::Call(linker.import(Import::TlsTrustSetIssuers)),
        W::Return,
        W::End,
    ]);
    field(class, OWNER, 0, code);
    let engine_type = instance(SslEngine, linker);
    let engine_mode = virtual_call(
        Builtin::Crypto(SslEngine),
        "getUseClientMode",
        "()Z",
        linker,
    )?;
    let socket_mode = virtual_call(
        Builtin::Crypto(SslSocket),
        "getUseClientMode",
        "()Z",
        linker,
    )?;
    code.extend([
        W::RefTestNonNull(HeapType::Concrete(engine_type)),
        W::LocalTee(IS_ENGINE),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    field(class, OWNER, 0, code);
    code.extend([W::Call(engine_mode), W::Else]);
    field(class, OWNER, 0, code);
    code.extend([
        W::Call(socket_mode),
        W::End,
        W::LocalTee(IS_CLIENT_MODE),
        W::If(BlockType::Empty),
    ]);
    check(class, "checkServerTrusted", linker, code)?;
    code.push(W::Else);
    check(class, "checkClientTrusted", linker, code)?;
    code.push(W::End);
    field(class, MANAGER, 0, code);
    let extended = instance(X509ExtendedTrustManager, linker);
    code.extend([
        W::RefTestNonNull(HeapType::Concrete(extended)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(class, OWNER, 0, code);
    code.push(W::LocalSet(CONNECTION));
    field(class, CERTIFICATES, 0, code);
    code.extend([
        W::LocalSet(PEER_CHAIN),
        W::LocalGet(IS_ENGINE),
        W::If(BlockType::Empty),
    ]);
    for connection in [Connection::Engine, Connection::Socket] {
        endpoint::validate(
            connection,
            CONNECTION,
            PEER_CHAIN,
            W::LocalGet(IS_CLIENT_MODE),
            endpoint::Locals::new(13),
            linker,
            code,
        )?;
        code.push(if matches!(connection, Connection::Engine) {
            W::Else
        } else {
            W::End
        });
    }
    code.extend([
        W::End,
        W::LocalGet(HANDLE),
        W::RefAsNonNull,
        W::I32Const(jca::TRUST_ACCEPT_VERIFIED),
        W::Call(decision),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(ERROR),
        W::LocalGet(HANDLE),
        W::RefAsNonNull,
        W::I32Const(jca::TRUST_REJECT),
        W::Call(decision),
    ]);
    set_field(class, FAILURE, [W::LocalGet(ERROR)], code);
    Ok(vec![
        EXTERN,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        EXTERN,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn check<R: Read + Seek>(
    class: u32,
    method: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let basic = virtual_call(Builtin::Crypto(X509TrustManager), method, CHAIN, linker)?;
    let engine = virtual_call(
        Builtin::Crypto(X509ExtendedTrustManager),
        method,
        CHAIN_ENGINE,
        linker,
    )?;
    let socket = virtual_call(
        Builtin::Crypto(X509ExtendedTrustManager),
        method,
        CHAIN_SOCKET,
        linker,
    )?;
    field(class, MANAGER, 0, code);
    let extended = instance(X509ExtendedTrustManager, linker);
    code.extend([
        W::RefTestNonNull(HeapType::Concrete(extended)),
        W::If(BlockType::Empty),
    ]);
    code.extend([W::LocalGet(IS_ENGINE), W::If(BlockType::Empty)]);
    call(class, engine, true, code);
    code.push(W::Else);
    call(class, socket, true, code);
    code.extend([W::End, W::Else]);
    call(class, basic, false, code);
    code.push(W::End);
    Ok(())
}

fn call(class: u32, method: u32, extended: bool, code: &mut Vec<W<'static>>) {
    for field_index in [MANAGER, CERTIFICATES, AUTHENTICATION] {
        field(class, field_index, 0, code);
    }
    if extended {
        field(class, OWNER, 0, code);
    }
    code.push(W::Call(method));
}
