//! Invoke Java key managers while OpenSSL is waiting for a certificate.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, RefType, ValType};

use super::{
    Builtin,
    Class::*,
    EXTERN, Linker, PAYLOAD, cast, clone_array, field, instance, literal,
    matcher::{FAILURE, TICKET},
    session::array,
    set_field, text,
    trust::{CLIENT_ENGINE, CLIENT_SOCKET, GET_CHAIN, PRIVATE_KEY, SERVER_ENGINE, SERVER_SOCKET},
};
use crate::wasm::{
    archive_runtime::{Import, crypto as jca, socket as sock},
    bytecode::{documents::virtual_call, exceptions},
};

const NULL: W<'static> = W::RefNull(RefType::EQREF.heap_type);
const NO_HANDLE: W<'static> = W::RefNull(RefType::EXTERNREF.heap_type);
const ARRAY: HeapType = HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::Array,
};
const NO_ARRAY: W<'static> = W::RefNull(ARRAY);
pub(super) const ENGINE_KEYS: u32 = 13;
const OWNER: u32 = 2;
const KEY_MANAGER: u32 = 3;
const TYPES: u32 = 4;
const ISSUERS: u32 = 5;
const TYPE_ARRAY: &str = "[Ljava/lang/String;";
const ISSUER_ARRAY: &str = "[Ljavax/security/auth/x500/X500Principal;";

pub(super) fn task<R: Read + Seek>(
    owner: u32,
    receiver: u32,
    engine: bool,
    ticket: u32,
    types: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let keys = if engine {
        ENGINE_KEYS
    } else {
        sock::KEY_MANAGER_FIELD
    };
    let issuers = types + 1;
    field(owner, keys, receiver, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NULL.clone(),
        W::Else,
    ]);
    field(owner, 0, receiver, code);
    code.push(W::RefAsNonNull);
    array(TYPE_ARRAY, linker, code)?;
    code.extend([literal("", linker), cast(linker.runtime_string())]);
    array(ISSUER_ARRAY, linker, code)?;
    code.push(W::StructNewDefault(instance(X500Principal, linker)));
    let import = if engine {
        Import::TlsEngineKeyTask
    } else {
        Import::SocketKeyTask
    };
    code.extend([
        W::Call(linker.import(import)),
        W::LocalSet(issuers),
        W::LocalSet(types),
        W::LocalTee(ticket),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NULL.clone(),
        W::Else,
        W::LocalGet(ticket),
        NULL.clone(),
        W::LocalGet(receiver),
    ]);
    field(owner, keys, receiver, code);
    code.extend([
        W::LocalGet(types),
        W::LocalGet(issuers),
        W::StructNew(instance(KeySelectionTask, linker)),
        W::End,
        W::End,
    ]);
    Ok(())
}

const HANDLE: u32 = 1;
const RECEIVER: u32 = 2;
const MANAGER: u32 = 3;
const KEY_TYPES: u32 = 4;
const AUTHORITIES: u32 = 5;
const TYPE: u32 = 6;
const ALIAS: u32 = 7;
const KEY: u32 = 8;
const FAILURE_VALUE: u32 = 9;
const INDEX: u32 = 10;
const IS_ENGINE: u32 = 11;
const ISSUER_COPY: u32 = 12;
const COUNT: u32 = 13;
const CHAIN: u32 = 14;
const PREPARED_CHAIN: u32 = 15;
const CERT_INDEX: u32 = 16;
const CERTIFICATE: u32 = 17;
const CERT_HANDLE: u32 = 18;

pub(super) fn run<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, TICKET, 0, code);
    code.extend([
        W::LocalTee(HANDLE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    set_field(class, TICKET, [NO_HANDLE.clone()], code);
    let decision = linker.import(Import::TlsKeyDecision);
    exceptions::open_catch(code);
    for (field_index, local) in [
        (OWNER, RECEIVER),
        (KEY_MANAGER, MANAGER),
        (TYPES, KEY_TYPES),
        (ISSUERS, AUTHORITIES),
    ] {
        field(class, field_index, 0, code);
        code.push(W::LocalSet(local));
    }
    let engine = instance(SslEngine, linker);
    let extended = instance(X509ExtendedKeyManager, linker);
    code.extend([
        W::LocalGet(RECEIVER),
        W::RefTestNonNull(HeapType::Concrete(engine)),
        W::LocalTee(IS_ENGINE),
        W::If(BlockType::Empty),
        W::LocalGet(MANAGER),
        W::RefTestNonNull(HeapType::Concrete(extended)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    finish(decision, jca::TLS_KEY_EMPTY, code);
    code.extend([W::Return, W::End, W::End]);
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
        W::LocalGet(IS_ENGINE),
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(RECEIVER),
        W::Call(engine_mode),
        W::Else,
        W::LocalGet(RECEIVER),
        W::Call(socket_mode),
        W::End,
        W::If(BlockType::Empty),
    ]);
    choose(true, linker, code)?;
    try_identity(decision, true, linker, code)?;
    code.push(W::Else);
    let array = linker.classes.load(TYPE_ARRAY)?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(KEY_TYPES),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(KEY_TYPES),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(TYPE),
    ]);
    choose(false, linker, code)?;
    try_identity(decision, false, linker, code)?;
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    finish(decision, jca::TLS_KEY_EMPTY, code);
    code.push(W::Return);
    exceptions::close_catch(code);
    code.push(W::LocalSet(FAILURE_VALUE));
    finish(decision, jca::TLS_KEY_ERROR, code);
    set_field(class, FAILURE, [W::LocalGet(FAILURE_VALUE)], code);
    Ok(vec![
        EXTERN,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        EXTERN,
    ])
}

fn choose<R: Read + Seek>(
    client: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (engine_descriptor, socket_descriptor, engine_name, socket_name, argument) = if client {
        (
            CLIENT_ENGINE,
            CLIENT_SOCKET,
            "chooseEngineClientAlias",
            "chooseClientAlias",
            KEY_TYPES,
        )
    } else {
        (
            SERVER_ENGINE,
            SERVER_SOCKET,
            "chooseEngineServerAlias",
            "chooseServerAlias",
            TYPE,
        )
    };
    let engine = virtual_call(
        Builtin::Crypto(X509ExtendedKeyManager),
        engine_name,
        engine_descriptor,
        linker,
    )?;
    let socket = virtual_call(
        Builtin::Crypto(X509KeyManager),
        socket_name,
        socket_descriptor,
        linker,
    )?;
    let issuers = linker.classes.load(ISSUER_ARRAY)?;
    code.extend([NULL.clone(), W::LocalSet(ISSUER_COPY)]);
    clone_array(issuers, AUTHORITIES, ISSUER_COPY, COUNT, true, code);
    code.extend([W::LocalGet(IS_ENGINE), W::If(BlockType::Result(PAYLOAD))]);
    for (is_engine, method) in [(true, engine), (false, socket)] {
        if !is_engine {
            code.push(W::Else);
        }
        code.extend([
            W::LocalGet(MANAGER),
            W::LocalGet(argument),
            W::LocalGet(ISSUER_COPY),
            W::LocalGet(RECEIVER),
            W::Call(method),
        ]);
    }
    code.extend([W::End, W::LocalSet(ALIAS)]);
    Ok(())
}

fn try_identity<R: Read + Seek>(
    decision: u32,
    client: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let manager = Builtin::Crypto(X509KeyManager);
    let get_key = virtual_call(manager, "getPrivateKey", PRIVATE_KEY, linker)?;
    let get_chain = virtual_call(manager, "getCertificateChain", GET_CHAIN, linker)?;
    code.extend([
        W::LocalGet(ALIAS),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(MANAGER),
        W::LocalGet(ALIAS),
        W::Call(get_key),
        W::LocalTee(KEY),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(HANDLE),
        W::RefAsNonNull,
    ]);
    private_key_parts(KEY, linker, code)?;
    code.extend([
        W::LocalGet(MANAGER),
        W::LocalGet(ALIAS),
        W::Call(get_chain),
        W::LocalSet(CHAIN),
    ]);
    prepare_chain(
        ChainLocals {
            source: CHAIN,
            prepared: PREPARED_CHAIN,
            count: COUNT,
            index: CERT_INDEX,
            certificate: CERTIFICATE,
            handle: CERT_HANDLE,
        },
        linker,
        code,
    )?;
    if client {
        code.push(NO_ARRAY.clone());
    } else {
        text(TYPE, linker, code)?;
    }
    code.extend([
        W::I32Const(jca::TLS_KEY_TRY),
        W::Call(decision),
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

pub(super) fn private_key_parts<R: Read + Seek>(
    key: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let key_type = instance(PrivateKeyImpl, linker);
    let encode = virtual_call(
        Builtin::Crypto(super::Class::Key),
        "getEncoded",
        "()[B",
        linker,
    )?;
    code.extend([
        W::LocalGet(key),
        W::RefTestNonNull(HeapType::Concrete(key_type)),
        W::If(BlockType::Result(EXTERN)),
    ]);
    field(key_type, 0, key, code);
    code.extend([
        W::Else,
        NO_HANDLE.clone(),
        W::End,
        W::LocalGet(key),
        W::RefTestNonNull(HeapType::Concrete(key_type)),
        W::If(BlockType::Result(ValType::Ref(RefType {
            nullable: true,
            heap_type: ARRAY,
        }))),
        NO_ARRAY.clone(),
        W::Else,
        W::LocalGet(key),
        W::Call(encode),
        W::RefCastNullable(ARRAY),
        W::End,
    ]);
    Ok(())
}

pub(super) struct ChainLocals {
    pub(super) source: u32,
    pub(super) prepared: u32,
    pub(super) count: u32,
    pub(super) index: u32,
    pub(super) certificate: u32,
    pub(super) handle: u32,
}

pub(super) fn prepare_chain<R: Read + Seek>(
    ChainLocals {
        source,
        prepared,
        count,
        index,
        certificate: element,
        handle,
    }: ChainLocals,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let output = linker
        .classes
        .load("[Ljava/security/cert/X509Certificate;")?;
    let input = linker.classes.reference_array().expect("reference array");
    let certificate = instance(CertificateImpl, linker);
    let encode = virtual_call(
        Builtin::Crypto(super::Class::Certificate),
        "getEncoded",
        "()[B",
        linker,
    )?;
    let decode = linker.import(Import::TlsKeyCertificate);
    code.extend([
        NULL.clone(),
        W::LocalSet(prepared),
        W::LocalGet(source),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(index),
        W::LocalGet(source),
        cast(input),
        W::ArrayLen,
        W::LocalSet(count),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(count),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(source),
        cast(input),
        W::LocalGet(index),
        W::ArrayGet(input),
        W::LocalTee(element),
        W::RefIsNull,
        W::LocalGet(element),
        W::RefTestNonNull(HeapType::Concrete(certificate)),
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(prepared),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(count),
        W::ArrayNewDefault(output),
        W::LocalTee(prepared),
        cast(output),
        W::I32Const(0),
        W::LocalGet(source),
        cast(input),
        W::I32Const(0),
        W::LocalGet(count),
        W::ArrayCopy {
            array_type_index_dst: output,
            array_type_index_src: input,
        },
        W::End,
        W::LocalGet(prepared),
        cast(output),
        W::LocalGet(index),
        W::LocalGet(element),
        W::Call(encode),
        W::RefCastNullable(ARRAY),
        W::Call(decode),
        W::LocalTee(handle),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NULL.clone(),
        W::Else,
        W::LocalGet(handle),
        W::StructNew(certificate),
        W::End,
        W::ArraySet(output),
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::LocalGet(source),
        W::LocalGet(prepared),
        W::LocalGet(prepared),
        W::RefIsNull,
        W::TypedSelect(PAYLOAD),
        W::RefCastNullable(ARRAY),
    ]);
    Ok(())
}

fn finish(decision: u32, outcome: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(HANDLE),
        W::RefAsNonNull,
        NO_HANDLE.clone(),
        NO_ARRAY.clone(),
        NO_ARRAY.clone(),
        NO_ARRAY.clone(),
        W::I32Const(outcome),
        W::Call(decision),
        W::Drop,
    ]);
}
