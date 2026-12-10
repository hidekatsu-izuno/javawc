//! Selectable TCP listeners and adoption of accepted socket channels.

use super::super::{
    ABSTRACT, BRIDGE, BlockType, Body, Builtin, Class, FINAL, Import, Linker, PROTECTED, PUBLIC,
    Read, Result, STATIC, SYNTHETIC, Seek, ValType, W, check_interrupted, check_open, field,
    virtual_call,
};
use super::Kind::{AlreadyBound, Native, NativeServer, NotBound, Server};
use super::{
    ADDRESS, BLOCKING, BOUND, CLOSED, CONNECTED, ChannelKind, FD, NETWORK_ARG, builtin, control,
    endpoint_from_host, fail_if, make_socket, poll, socket, store,
};
use crate::wasm::bytecode::{crypto, exceptions::PAYLOAD, link::NULL_REF};

const SERVER: &str = "()Ljava/nio/channels/ServerSocketChannel;";
const SERVER_BIND: &str = "(Ljava/net/SocketAddress;)Ljava/nio/channels/ServerSocketChannel;";
const SERVER_BACKLOG: &str = "(Ljava/net/SocketAddress;I)Ljava/nio/channels/ServerSocketChannel;";
const ACCEPT: &str = "()Ljava/nio/channels/SocketChannel;";
const FLAGS: u32 = 4;
const LOCAL_ADDRESS: u32 = 5;

pub(super) const FIELDS: &[ValType] = &[ValType::I32, ValType::I32, PAYLOAD, PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Open,
    ValidOps,
    BindDefault,
    BridgeBind,
    Bind,
    Accept(bool, bool),
    LocalAddress,
    Close,
    Configure,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(ChannelKind::Socket(Server)), "open", SERVER) => Self::Open,
        (Class::Channel(ChannelKind::Socket(Server)), "validOps", "()I") => Self::ValidOps,
        (Class::Channel(ChannelKind::Socket(Server)), "bind", SERVER_BIND) => Self::BindDefault,
        (Class::Channel(ChannelKind::Socket(Server)), "bind", NETWORK_ARG) => Self::BridgeBind,
        (Class::Channel(ChannelKind::Socket(Server)), "bind", SERVER_BACKLOG) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Server)), "accept", ACCEPT) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Server)), "getLocalAddress", ADDRESS) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(NativeServer)), "bind", SERVER_BACKLOG) => Self::Bind,
        (Class::Channel(ChannelKind::Socket(NativeServer)), "accept", ACCEPT) => Self::Accept(false, false),
        (Class::Channel(ChannelKind::Socket(NativeServer)), "blockingAccept", "(J)Ljava/nio/channels/SocketChannel;") => Self::Accept(true, false),
        (Class::Channel(ChannelKind::Socket(NativeServer)), "acceptAsynchronously", ACCEPT) => Self::Accept(false, true),
        (Class::Channel(ChannelKind::Socket(NativeServer)), "getLocalAddress", ADDRESS) => Self::LocalAddress,
        (Class::Channel(ChannelKind::Socket(NativeServer)), "implCloseSelectableChannel", "()V") => Self::Close,
        (Class::Channel(ChannelKind::Socket(NativeServer)), "implConfigureBlocking", "(Z)V") => Self::Configure,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Open => PUBLIC | STATIC,
            Self::ValidOps | Self::BindDefault => PUBLIC | FINAL,
            Self::BridgeBind => PUBLIC | BRIDGE | SYNTHETIC,
            Self::Close | Self::Configure => PROTECTED,
            Self::Accept(true, _) | Self::Accept(_, true) => 0,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let class = linker.classes.load_builtin(builtin(NativeServer));
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                vec![]
            }
            Self::Open => {
                linker.reflect_allocate(class)?;
                code.extend([
                    W::Call(linker.import(Import::NioSocketOpen)),
                    W::LocalTee(0),
                    W::I32Const(0),
                    W::I32LtS,
                ]);
                fail_if(Builtin::IOException, linker, &mut code);
                make_server(class, 0, &mut code);
                vec![ValType::I32]
            }
            Self::ValidOps => {
                code.push(W::I32Const(16));
                vec![]
            }
            Self::BindDefault => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::Call(virtual_call(
                        builtin(Server),
                        "bind",
                        SERVER_BACKLOG,
                        linker,
                    )?),
                ]);
                vec![]
            }
            Self::BridgeBind => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(builtin(Server), "bind", SERVER_BIND, linker)?),
                ]);
                vec![]
            }
            Self::Bind => bind(class, linker, &mut code)?,
            Self::Accept(timed, asynchronous) => {
                accept(class, timed, asynchronous, linker, &mut code)?
            }
            Self::LocalAddress => local_address(class, linker, &mut code)?,
            Self::Close | Self::Configure => {
                let (operation, value) = if matches!(self, Self::Close) {
                    (socket::CLOSE, W::I32Const(0))
                } else {
                    (socket::BLOCKING, W::LocalGet(1))
                };
                let locals = if matches!(self, Self::Close) {
                    super::adaptor::cache_on_close(class, true, linker, &mut code)?
                } else {
                    vec![]
                };
                control(class, operation, value, linker, &mut code);
                code.push(W::Drop);
                locals
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn make_server(class: u32, fd: u32, code: &mut Vec<W<'static>>) {
    make_server_bound(class, fd, false, code);
}

pub(super) fn make_server_bound(class: u32, fd: u32, bound: bool, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Const(0),
        W::I32Const(1),
        W::RefNull(NULL_REF),
        W::LocalGet(fd),
        W::I32Const(if bound { BOUND } else { 0 }),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(class),
    ]);
}

fn bind<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check_open(linker, code);
    field(class, FLAGS, 0, code);
    fail_if(builtin(AlreadyBound), linker, code);
    super::bind_address(class, 3, linker, code)?;
    code.extend([W::I32Const(0), W::I32LtS]);
    fail_if(Builtin::Crypto(crypto::Class::BindException), linker, code);
    field(class, FD, 0, code);
    code.extend([
        W::I32Const(socket::LISTEN),
        W::LocalGet(2),
        W::I32Const(0),
        W::I32LeS,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(50),
        W::Else,
        W::LocalGet(2),
        W::End,
        W::Call(linker.import(Import::NioSocketControl)),
        W::I32Const(0),
        W::I32LtS,
    ]);
    fail_if(Builtin::IOException, linker, code);
    store(class, FLAGS, W::I32Const(BOUND), code);
    code.push(W::LocalGet(0));
    Ok(vec![PAYLOAD])
}

fn accept<R: Read + Seek>(
    class: u32,
    timed: bool,
    asynchronous: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let accepted = 1 + u32::from(timed);
    let port = accepted + 1;
    let bytes = accepted + 2;
    let peer = accepted + 3;
    let deadline = accepted + 4;
    if asynchronous || (11..25).contains(&linker.classes.target_release()) {
        field(class, CLOSED, 0, code);
        if !asynchronous {
            field(class, BLOCKING, 0, code);
            code.push(W::I32And);
        }
        fail_if(super::super::builtin(ChannelKind::AsyncClose), linker, code);
    }
    check_open(linker, code);
    if timed {
        super::adaptor::require_blocking(class, linker, code);
        super::adaptor::deadline(1, deadline, linker, code);
    }
    field(class, FLAGS, 0, code);
    code.push(W::I32Eqz);
    fail_if(builtin(NotBound), linker, code);
    field(class, BLOCKING, 0, code);
    code.push(W::If(BlockType::Empty));
    check_interrupted(linker, code)?;
    code.extend([
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    control(class, socket::ACCEPT, W::I32Const(0), linker, code);
    code.extend([
        W::LocalTee(accepted),
        W::I32Const(socket::WOULD_BLOCK),
        W::I32Ne,
        W::BrIf(1),
    ]);
    if timed {
        super::adaptor::expired(deadline, linker, code);
        code.push(W::If(BlockType::Empty));
        super::adaptor::timeout_error("Accept timed out", linker, code);
        code.push(W::End);
    } else {
        field(class, BLOCKING, 0, code);
        code.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
    }
    poll(class, linker, code)?;
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(accepted),
        W::I32Const(0),
        W::I32LtS,
    ]);
    fail_if(Builtin::IOException, linker, code);

    endpoint_from_host(
        class,
        W::LocalGet(accepted),
        Import::NioSocketPeer,
        [port, bytes, peer],
        linker,
        code,
    )?;
    let client = linker.classes.load_builtin(builtin(Native));
    linker.reflect_allocate(client)?;
    make_socket(client, accepted, CONNECTED, W::LocalGet(peer), code);
    let mut locals = vec![ValType::I32, ValType::I32, PAYLOAD, PAYLOAD];
    if timed {
        locals.push(ValType::I64);
    }
    Ok(locals)
}

fn local_address<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check_open(linker, code);
    field(class, FLAGS, 0, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    field(class, LOCAL_ADDRESS, 0, code);
    code.extend([
        W::LocalTee(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::Return,
        W::End,
    ]);
    field(class, FD, 0, code);
    code.push(W::LocalSet(4));
    endpoint_from_host(
        class,
        W::LocalGet(4),
        Import::NioSocketEndpoint,
        [1, 2, 3],
        linker,
        code,
    )?;
    store(class, LOCAL_ADDRESS, W::LocalGet(3), code);
    code.push(W::LocalGet(3));
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, ValType::I32])
}
