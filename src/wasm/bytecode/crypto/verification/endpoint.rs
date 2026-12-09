//! Perform JSSE endpoint checks against the active Java handshake session.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, RefType};

use super::super::{
    Builtin, Class::*, Linker, cast, engine::optional_text, fail_if, instance, literal,
    session::handshake::Connection, text,
};
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{collections, documents::virtual_call, exceptions},
};

const NULL: W<'static> = W::RefNull(RefType::EQREF.heap_type);
const ARRAY: HeapType = HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::Array,
};

pub(in crate::wasm::bytecode::crypto) struct Locals {
    pub session: u32,
    pub algorithm: u32,
    pub peer: u32,
}

impl Locals {
    pub(in crate::wasm::bytecode::crypto) fn new(first: u32) -> Self {
        Self {
            session: first,
            algorithm: first + 1,
            peer: first + 2,
        }
    }
}

pub(in crate::wasm::bytecode::crypto) fn validate<R: Read + Seek>(
    connection: Connection,
    receiver: u32,
    chain: u32,
    server_peer: W<'static>,
    locals: Locals,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = match connection {
        Connection::Engine => SslEngine,
        Connection::Socket => SslSocket,
    };
    let native_class = instance(class, linker);
    let certificate_error = Builtin::Crypto(CertificateException);
    let get_session = virtual_call(
        Builtin::Crypto(class),
        "getHandshakeSession",
        "()Ljavax/net/ssl/SSLSession;",
        linker,
    )?;
    let get_parameters = virtual_call(
        Builtin::Crypto(class),
        "getSSLParameters",
        "()Ljavax/net/ssl/SSLParameters;",
        linker,
    )?;
    let get_algorithm = virtual_call(
        Builtin::Crypto(SslParameters),
        "getEndpointIdentificationAlgorithm",
        "()Ljava/lang/String;",
        linker,
    )?;
    let get_peer = virtual_call(
        Builtin::Crypto(SslSession),
        "getPeerHost",
        "()Ljava/lang/String;",
        linker,
    )?;
    let chain_type = linker
        .classes
        .load("[Ljava/security/cert/X509Certificate;")?;

    code.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(receiver),
        W::RefTestNonNull(HeapType::Concrete(native_class)),
        W::I32Eqz,
        W::BrIf(0),
    ]);
    if matches!(connection, Connection::Socket) {
        let connected = virtual_call(Builtin::Crypto(Socket), "isConnected", "()Z", linker)?;
        code.extend([
            W::LocalGet(receiver),
            W::Call(connected),
            W::I32Eqz,
            W::BrIf(0),
        ]);
    }
    code.extend([
        W::LocalGet(receiver),
        W::Call(get_session),
        W::LocalTee(locals.session),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let exception = linker.exception(certificate_error);
    let message = literal("No handshake session", linker);
    code.extend(exceptions::new_throwable(
        exception,
        NULL.clone(),
        message,
        false,
    ));
    code.extend([
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(receiver),
        W::Call(get_parameters),
        W::Call(get_algorithm),
        W::LocalTee(locals.algorithm),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    text(locals.algorithm, linker, code)?;
    code.extend([
        W::LocalTee(locals.algorithm),
        W::RefCastNonNull(ARRAY),
        W::ArrayLen,
        W::I32Eqz,
        W::BrIf(0),
    ]);
    code.extend([
        W::LocalGet(chain),
        cast(chain_type),
        W::LocalGet(locals.algorithm),
        W::RefCastNonNull(ARRAY),
        W::LocalGet(locals.session),
        W::Call(get_peer),
        W::LocalSet(locals.peer),
    ]);
    optional_text(locals.peer, linker, code)?;
    server_names(locals.session, server_peer, linker, code)?;
    code.push(W::Call(linker.import(Import::TlsTrustEndpoint)));
    fail_if(certificate_error, linker, code);
    code.push(W::End);
    Ok(())
}

fn server_names<R: Read + Seek>(
    session: u32,
    server_peer: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let extended = instance(ExtendedSslSession, linker);
    let names = virtual_call(
        Builtin::Crypto(ExtendedSslSession),
        "getRequestedServerNames",
        "()Ljava/util/List;",
        linker,
    )?;
    let to_array = virtual_call(
        Builtin::Collections(collections::Class::List),
        "toArray",
        "()[Ljava/lang/Object;",
        linker,
    )?;
    code.extend([
        server_peer,
        W::LocalGet(session),
        W::RefTestNonNull(HeapType::Concrete(extended)),
        W::I32And,
        W::If(BlockType::Result(
            RefType {
                nullable: true,
                heap_type: ARRAY,
            }
            .into(),
        )),
        W::LocalGet(session),
        W::Call(names),
        W::Call(to_array),
        W::RefCastNonNull(ARRAY),
        W::Else,
        W::RefNull(ARRAY),
        W::End,
    ]);
    Ok(())
}
