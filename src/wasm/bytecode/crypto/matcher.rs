//! Java SNI matchers and ALPN selectors delegated from OpenSSL's ClientHello.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, RefType, ValType};

use super::{
    Builtin, Class, Class::*, EXTERN, Linker, PAYLOAD, cast, engine::optional_text, fail_if, field,
    instance, literal, nonnull, session::array, set_field,
};
use crate::{
    java::classfile::{ABSTRACT, FINAL, MethodRef, PROTECTED, PUBLIC, STATIC},
    wasm::archive_runtime::{Import, crypto as jca},
    wasm::bytecode::{
        classes::OBJECT,
        collections,
        exceptions::{self, TAG},
    },
};

const NULL: W<'static> = W::RefNull(RefType::EQREF.heap_type);
const NO_TICKET: W<'static> = W::RefNull(RefType::EXTERNREF.heap_type);
pub(super) const TICKET: u32 = 0;
pub(super) const FAILURE: u32 = 1;
const NAMES: u32 = 2;
const MATCHERS: u32 = 3;
const RECEIVER: u32 = 4;
const MATCHES: &str = "(Ljavax/net/ssl/SNIServerName;)Z";
const RUN: &str = "()V";
pub(super) const SELECTOR: &str = "(Ljava/util/function/BiFunction;)V";
pub(super) const GET_SELECTOR: &str = "()Ljava/util/function/BiFunction;";

#[derive(Clone, Copy)]
pub(super) enum Op {
    Init,
    Type,
    Abstract,
    HostFactory,
    HostMatches,
    Run,
    ChooseKey,
    VerifyPeer,
}

impl Op {
    runtime_methods! {
        class, name, descriptor => Self;
        (SniMatcher, "<init>", "(I)V") => Self::Init,
        (SniMatcher, "getType", "()I") => Self::Type,
        (SniMatcher, "matches", MATCHES) => Self::Abstract,
        (SniHostName, "createSNIMatcher", "(Ljava/lang/String;)Ljavax/net/ssl/SNIMatcher;") => Self::HostFactory,
        (SniHostNameMatcher, "matches", MATCHES) => Self::HostMatches,
        (ClientHelloTask, "run", RUN) => Self::Run,
        (KeySelectionTask, "run", RUN) => Self::ChooseKey,
        (TrustCheckTask, "run", RUN) => Self::VerifyPeer,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Init => PROTECTED,
            Self::Type => PUBLIC | FINAL,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::HostFactory => PUBLIC | STATIC,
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
            Self::Init => {
                code.extend([W::LocalGet(1), W::I32Const(255), W::I32GtU]);
                fail_if(Builtin::IllegalArgumentException, linker, code);
                set_field(class, 0, [W::LocalGet(1)], code);
            }
            Self::Type => field(class, 0, 0, code),
            Self::Abstract => code.push(W::Unreachable),
            Self::HostFactory => {
                nonnull(0, linker, code);
                let string = linker.runtime_string();
                code.extend([
                    W::I32Const(0),
                    W::LocalGet(0),
                    cast(string),
                    W::StructGet {
                        struct_type_index: string,
                        field_index: 0,
                    },
                    cast(linker.classes.load("[C")?),
                    W::I32Const(i32::from(linker.classes.target_release())),
                    W::Call(linker.import(Import::SniRegexCompileVersioned)),
                    W::LocalSet(4),
                    W::LocalSet(3),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                let (exception, init) =
                    crate::wasm::bytecode::text::regular::syntax_constructor(class, linker)?;
                code.extend([
                    W::StructNewDefault(exception),
                    W::LocalTee(2),
                    W::LocalGet(3),
                    cast(linker.classes.load("[C")?),
                    W::StructNew(string),
                    W::LocalGet(0),
                    W::LocalGet(4),
                    W::Call(init),
                    W::LocalGet(2),
                ]);
                code.extend([
                    W::Throw(TAG),
                    W::End,
                    W::LocalGet(1),
                    W::StructNew(instance(SniHostNameMatcher, linker)),
                ]);
                return Ok(vec![EXTERN, PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::HostMatches => {
                nonnull(1, linker, code);
                let name = instance(SniServerName, linker);
                field(name, 0, 1, code);
                fail_if(Builtin::IllegalArgumentException, linker, code);
                field(class, 1, 0, code);
                code.push(W::RefAsNonNull);
                field(name, 1, 1, code);
                code.extend([
                    cast(linker.classes.load("[B")?),
                    W::Call(linker.import(Import::SniRegexMatches)),
                ]);
            }
            Self::Run => return run(class, linker, code),
            Self::ChooseKey => return super::key_selection::run(class, linker, code),
            Self::VerifyPeer => return super::verification::run(class, linker, code),
        }
        Ok(Vec::new())
    }
}

fn run<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const HANDLE: u32 = 1;
    const PROTOCOL: u32 = 6;
    const ERROR: u32 = 8;
    let decide = linker.import(Import::SniDecision);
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
    field(class, RECEIVER, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    run_sni(class, decide, linker, code)?;
    code.push(W::End);
    let select = linker
        .virtual_call(
            OBJECT,
            &MethodRef {
                class: "java/util/function/BiFunction".into(),
                name: "apply".into(),
                descriptor: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;".into(),
            },
            true,
        )?
        .0;
    field(class, MATCHERS, 0, code);
    field(class, RECEIVER, 0, code);
    code.push(W::I32Const(0));
    field(class, NAMES, 0, code);
    let list = linker.builtin_instance(Builtin::Collections(collections::Class::ImmutableList));
    code.extend([
        W::StructNew(list),
        W::Call(select),
        W::LocalTee(PROTOCOL),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PROTOCOL),
        W::RefTestNonNull(HeapType::Concrete(linker.runtime_string())),
        W::I32Eqz,
    ]);
    fail_if(Builtin::ClassCastException, linker, code);
    code.extend([W::End, W::LocalGet(HANDLE), W::RefAsNonNull]);
    optional_text(PROTOCOL, linker, code)?;
    let decide_alpn = linker.import(Import::AlpnDecision);
    code.extend([W::I32Const(0), W::Call(decide_alpn), W::Return]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(ERROR));
    field(class, RECEIVER, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    decide_task(HANDLE, jca::SNI_FAILED, decide, code);
    code.extend([
        W::Else,
        W::LocalGet(HANDLE),
        W::RefAsNonNull,
        W::RefNull(HeapType::Abstract {
            shared: false,
            ty: AbstractHeapType::Array,
        }),
        W::I32Const(1),
        W::Call(decide_alpn),
        W::End,
    ]);
    set_field(class, FAILURE, [W::LocalGet(ERROR)], code);
    Ok(vec![
        EXTERN,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn run_sni<R: Read + Seek>(
    class: u32,
    decide: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const HANDLE: u32 = 1;
    const RECEIVED: u32 = 2;
    const CONFIGURED: u32 = 3;
    const MATCHER_INDEX: u32 = 4;
    const NAME_INDEX: u32 = 5;
    const MATCHER: u32 = 6;
    const NAME: u32 = 7;
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let matcher = instance(SniMatcher, linker);
    let name = instance(SniServerName, linker);
    let snapshot = linker.builtin_instance(Builtin::Collections(collections::Class::ImmutableList));
    let matches = linker
        .virtual_call(
            OBJECT,
            &MethodRef {
                class: SniMatcher.name().into(),
                name: "matches".into(),
                descriptor: MATCHES.into(),
            },
            false,
        )?
        .0;
    field(class, NAMES, 0, code);
    code.push(W::LocalSet(RECEIVED));
    field(class, MATCHERS, 0, code);
    code.extend([
        W::LocalTee(CONFIGURED),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    decide_task(HANDLE, jca::SNI_REJECT, decide, code);
    code.extend([W::Return, W::End]);
    field(snapshot, 1, CONFIGURED, code);
    code.push(W::LocalSet(CONFIGURED));
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    next_entry(CONFIGURED, MATCHER_INDEX, MATCHER, array, code);
    code.extend([
        W::I32Const(0),
        W::LocalSet(NAME_INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    next_entry(RECEIVED, NAME_INDEX, NAME, array, code);
    field(matcher, 0, MATCHER, code);
    field(name, 0, NAME, code);
    code.extend([
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(MATCHER),
        W::LocalGet(NAME),
        W::Call(matches),
        W::If(BlockType::Empty),
    ]);
    decide_task(HANDLE, jca::SNI_ACCEPT, decide, code);
    code.extend([W::Return, W::End, W::Br(2), W::End]);
    increment(NAME_INDEX, code);
    code.extend([W::End, W::End]);
    increment(MATCHER_INDEX, code);
    code.extend([W::End, W::End]);
    decide_task(HANDLE, jca::SNI_REJECT, decide, code);
    code.push(W::Return);
    Ok(())
}

fn decide_task(handle: u32, outcome: i32, decide: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(handle),
        W::RefAsNonNull,
        W::I32Const(outcome),
        W::Call(decide),
    ]);
}

fn next_entry(array: u32, index: u32, entry: u32, ty: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::LocalGet(array),
        cast(ty),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(array),
        cast(ty),
        W::LocalGet(index),
        W::ArrayGet(ty),
        W::LocalSet(entry),
    ]);
}

fn increment(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(local),
        W::Br(0),
    ]);
}

pub(super) fn snapshot(
    owner: u32,
    receiver: u32,
    configured: u32,
    active: u32,
    code: &mut Vec<W<'static>>,
) {
    field(owner, active, receiver, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(receiver),
        cast(owner),
    ]);
    field(owner, configured, receiver, code);
    code.extend([
        W::StructSet {
            struct_type_index: owner,
            field_index: active,
        },
        W::End,
    ]);
}

pub(super) fn task<R: Read + Seek>(
    owner: u32,
    receiver: u32,
    active: u32,
    selector: u32,
    engine: bool,
    ticket: u32,
    names: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    super::verification::task(owner, receiver, engine, ticket, names, linker, code)?;
    code.extend([
        W::LocalTee(names),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(owner, 0, receiver, code);
    code.push(W::RefAsNonNull);
    array("[Ljava/lang/Object;", linker, code)?;
    super::sni::witnesses(linker, code)?;
    let (sni, alpn) = if engine {
        (Import::TlsEngineSniTask, Import::TlsEngineAlpnTask)
    } else {
        (Import::SocketSniTask, Import::SocketAlpnTask)
    };
    code.extend([
        W::Call(linker.import(sni)),
        W::LocalSet(names),
        W::LocalTee(ticket),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(owner, 0, receiver, code);
    code.push(W::RefAsNonNull);
    array("[Ljava/lang/Object;", linker, code)?;
    code.extend([literal("", linker), cast(linker.runtime_string())]);
    code.extend([
        W::Call(linker.import(alpn)),
        W::LocalSet(names),
        W::LocalTee(ticket),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    super::key_selection::task(owner, receiver, engine, ticket, names, linker, code)?;
    code.extend([
        W::Else,
        W::LocalGet(ticket),
        NULL.clone(),
        W::LocalGet(names),
    ]);
    field(owner, selector, receiver, code);
    code.extend([
        W::LocalGet(receiver),
        W::StructNew(instance(ClientHelloTask, linker)),
        W::End,
        W::Else,
        W::LocalGet(ticket),
        NULL.clone(),
        W::LocalGet(names),
    ]);
    field(owner, active, receiver, code);
    code.extend([
        NULL.clone(),
        W::StructNew(instance(ClientHelloTask, linker)),
        W::End,
        W::Else,
        W::LocalGet(names),
        W::End,
    ]);
    Ok(())
}

pub(super) fn run_method<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    let runnable = Builtin::Sam(super::super::sam::RUNNABLE);
    Ok(linker
        .virtual_call(
            OBJECT,
            &MethodRef {
                class: runnable.name().into(),
                name: "run".into(),
                descriptor: RUN.into(),
            },
            true,
        )?
        .0)
}

pub(super) fn throw_failure<R: Read + Seek>(
    task: u32,
    error: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = instance(TlsTask, linker);
    code.extend([
        W::LocalGet(task),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(class, FAILURE, task, code);
    code.push(W::LocalSet(error));
    code.extend([
        W::LocalGet(task),
        cast(class),
        NULL.clone(),
        W::StructSet {
            struct_type_index: class,
            field_index: FAILURE,
        },
        W::End,
    ]);
    code.extend([
        W::LocalGet(error),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let trust = instance(TrustCheckTask, linker);
    let certificate = instance(CertificateException, linker);
    code.extend([
        W::LocalGet(task),
        W::RefTestNonNull(HeapType::Concrete(trust)),
        W::LocalGet(error),
        W::RefTestNonNull(HeapType::Concrete(certificate)),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    let handshake = linker.exception(Builtin::Crypto(HandshakeException));
    let message = literal("Certificate verification rejected", linker);
    code.extend(exceptions::new_throwable(
        handshake,
        W::LocalGet(error),
        message,
        true,
    ));
    code.extend([W::Throw(TAG), W::End]);
    let exception = linker.exception(Builtin::Crypto(SslException));
    let message = literal("Unhandled exception", linker);
    code.extend(exceptions::new_throwable(
        exception,
        W::LocalGet(error),
        message,
        true,
    ));
    code.extend([W::Throw(TAG), W::End]);
}
