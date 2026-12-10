//! Asynchronous TCP listeners and accepted connections.

use super::{
    BACKING, Kind, Request, Work, builtin, close_member, field, group, pending_array,
    submit_operation, virtual_call,
};
use crate::{
    java::classfile::{ABSTRACT, BRIDGE, FINAL, PUBLIC, STATIC, SYNTHETIC},
    wasm::bytecode::{
        Body,
        exceptions::PAYLOAD,
        filesystem::path::channel::{Class, Kind as ChannelKind},
        link::{Linker, NULL_REF},
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use super::super::{ADDRESS, NETWORK_ARG, fail_if};

const LISTENER: &str = "()Ljava/nio/channels/AsynchronousServerSocketChannel;";
const OPEN_GROUP: &str = "(Ljava/nio/channels/AsynchronousChannelGroup;)Ljava/nio/channels/AsynchronousServerSocketChannel;";
const BIND: &str = "(Ljava/net/SocketAddress;)Ljava/nio/channels/AsynchronousServerSocketChannel;";
const BACKLOG: &str =
    "(Ljava/net/SocketAddress;I)Ljava/nio/channels/AsynchronousServerSocketChannel;";
const SERVER_BIND: &str = "(Ljava/net/SocketAddress;I)Ljava/nio/channels/ServerSocketChannel;";
const ACCEPT: &str = "()Ljava/util/concurrent/Future;";
const HANDLER: &str = "(Ljava/lang/Object;Ljava/nio/channels/CompletionHandler;)V";

pub(super) const FIELDS: &[ValType] = &[PAYLOAD; 3];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Open(bool),
    DefaultBind,
    BridgeBind,
    Bind,
    Endpoint,
    Submit(bool),
    Close,
    IsOpen,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(ChannelKind::Socket(Kind::AsyncServer)), "open", LISTENER | OPEN_GROUP) => Self::Open(descriptor == OPEN_GROUP),
        (Class::Channel(ChannelKind::Socket(Kind::AsyncServer)), "bind", BIND) => Self::DefaultBind,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncServer)), "bind", NETWORK_ARG) => Self::BridgeBind,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncServer)), "bind", BACKLOG) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncServer)), "getLocalAddress", ADDRESS) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncServer)), "accept", ACCEPT | HANDLER) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncServer)), "bind", BACKLOG) => Self::Bind,
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncServer)), "getLocalAddress", ADDRESS) => Self::Endpoint,
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncServer)), "accept", ACCEPT | HANDLER) => Self::Submit(descriptor == HANDLER),
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncServer)), "close", "()V") => Self::Close,
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncServer)), "isOpen", "()Z") => Self::IsOpen,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Open(_) => PUBLIC | STATIC,
            Self::DefaultBind => PUBLIC | FINAL,
            Self::BridgeBind => PUBLIC | BRIDGE | SYNTHETIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let native = linker
            .classes
            .load_builtin(builtin(Kind::NativeAsyncServer));
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                vec![]
            }
            Self::Open(grouped) => {
                let array = pending_array(linker)?;
                linker.reflect_allocate(native)?;
                let fd = u32::from(grouped);
                if grouped {
                    group::check_open(0, linker, &mut code)?;
                }
                super::super::open_for_options(true, fd, linker, &mut code)?;
                code.extend([
                    W::I32Const(Work::Accept as i32 + 1),
                    W::ArrayNewDefault(array),
                    if grouped {
                        W::LocalGet(0)
                    } else {
                        W::RefNull(NULL_REF)
                    },
                    W::StructNew(native),
                ]);
                if grouped {
                    let channel = fd + 1;
                    code.push(W::LocalSet(channel));
                    group::attach(0, channel, linker, &mut code)?;
                    code.push(W::LocalGet(channel));
                    vec![ValType::I32, PAYLOAD]
                } else {
                    vec![ValType::I32]
                }
            }
            Self::DefaultBind | Self::BridgeBind => {
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                let descriptor = if matches!(self, Self::DefaultBind) {
                    code.push(W::I32Const(0));
                    BACKLOG
                } else {
                    BIND
                };
                code.push(W::Call(virtual_call(
                    builtin(Kind::AsyncServer),
                    "bind",
                    descriptor,
                    linker,
                )?));
                vec![]
            }
            Self::Bind => {
                field(native, BACKING, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(server_call("bind", SERVER_BIND, linker)?),
                    W::Drop,
                    W::LocalGet(0),
                ]);
                vec![]
            }
            Self::Endpoint => {
                field(native, BACKING, 0, &mut code);
                code.push(W::Call(server_call("getLocalAddress", ADDRESS, linker)?));
                vec![]
            }
            Self::IsOpen => {
                field(native, BACKING, 0, &mut code);
                code.push(W::Call(virtual_call(
                    super::super::super::builtin(ChannelKind::AbstractInterruptible),
                    "isOpen",
                    "()Z",
                    linker,
                )?));
                vec![]
            }
            Self::Close => close_member(native, linker, &mut code)?,
            Self::Submit(handler) => {
                let operation = if handler { 3 } else { 1 };
                let open = operation + 4;
                if handler {
                    super::nonnull(2, linker, &mut code);
                }
                field(native, BACKING, 0, &mut code);
                code.extend([
                    W::Call(server_call("isOpen", "()Z", linker)?),
                    W::LocalTee(open),
                    W::If(BlockType::Empty),
                ]);
                field(native, BACKING, 0, &mut code);
                code.extend([
                    W::Call(server_call("getLocalAddress", ADDRESS, linker)?),
                    W::RefIsNull,
                ]);
                fail_if(builtin(Kind::NotBound), linker, &mut code);
                code.push(W::End);
                let mut locals = submit_operation(
                    native,
                    Request {
                        kind: Work::Accept,
                        argument: W::RefNull(NULL_REF),
                        handler: handler.then_some([1, 2]),
                        operation,
                        deadline: None,
                        count: None,
                        open: W::LocalGet(open),
                    },
                    linker,
                    &mut code,
                )?;
                locals.push(ValType::I32);
                locals
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn server_call<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    virtual_call(builtin(Kind::Server), name, descriptor, linker)
}

pub(super) fn signature(name: &str, descriptor: &str) -> Option<&'static str> {
    match (name, descriptor) {
        ("accept", ACCEPT) => {
            Some("()Ljava/util/concurrent/Future<Ljava/nio/channels/AsynchronousSocketChannel;>;")
        }
        ("accept", HANDLER) => Some(
            "<A:Ljava/lang/Object;>(TA;Ljava/nio/channels/CompletionHandler<Ljava/nio/channels/AsynchronousSocketChannel;-TA;>;)V",
        ),
        _ => None,
    }
}

pub(super) fn checked_exceptions(name: &str, descriptor: &str) -> Option<&'static [&'static str]> {
    matches!(
        (name, descriptor),
        ("open", LISTENER | OPEN_GROUP)
            | ("bind", BIND | BACKLOG | NETWORK_ARG)
            | ("getLocalAddress", ADDRESS)
    )
    .then_some(&["java/io/IOException"])
}
