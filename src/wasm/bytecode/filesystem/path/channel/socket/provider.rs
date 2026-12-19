//! Service providers for selectable channels, selectors, pipes, datagrams and async sockets.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, MethodRef, PROTECTED, PUBLIC, STATIC},
    wasm::{
        archive_runtime::Import,
        bytecode::{
            Body, Value,
            documents::{nonnull, throw},
            exceptions::Builtin,
            filesystem::path::{Class, channel::Kind as ChannelKind},
            link::{Linker, NULL_REF},
        },
    },
};

use super::{Kind, asynchronous, builtin, datagram, fail_if, family, pipe, selector, server};

pub(super) const SELECTOR_PROVIDER: &str = "()Ljava/nio/channels/spi/SelectorProvider;";
pub(super) const ASYNC_PROVIDER: &str = "()Ljava/nio/channels/spi/AsynchronousChannelProvider;";
const OPEN_DATAGRAM: &str = "()Ljava/nio/channels/DatagramChannel;";
const OPEN_DATAGRAM_FAMILY: &str = "(Ljava/net/ProtocolFamily;)Ljava/nio/channels/DatagramChannel;";
const OPEN_PIPE: &str = "()Ljava/nio/channels/Pipe;";
const OPEN_SELECTOR: &str = "()Ljava/nio/channels/spi/AbstractSelector;";
const OPEN_SERVER: &str = "()Ljava/nio/channels/ServerSocketChannel;";
const OPEN_SERVER_FAMILY: &str =
    "(Ljava/net/ProtocolFamily;)Ljava/nio/channels/ServerSocketChannel;";
const OPEN_SOCKET: &str = "()Ljava/nio/channels/SocketChannel;";
const OPEN_SOCKET_FAMILY: &str = "(Ljava/net/ProtocolFamily;)Ljava/nio/channels/SocketChannel;";
const INHERITED: &str = "()Ljava/nio/channels/Channel;";
const OPEN_GROUP_FIXED: &str =
    "(ILjava/util/concurrent/ThreadFactory;)Ljava/nio/channels/AsynchronousChannelGroup;";
const OPEN_GROUP_CACHED: &str =
    "(Ljava/util/concurrent/ExecutorService;I)Ljava/nio/channels/AsynchronousChannelGroup;";
const OPEN_ASYNC_SERVER: &str = "(Ljava/nio/channels/AsynchronousChannelGroup;)Ljava/nio/channels/AsynchronousServerSocketChannel;";
const OPEN_ASYNC_SOCKET: &str =
    "(Ljava/nio/channels/AsynchronousChannelGroup;)Ljava/nio/channels/AsynchronousSocketChannel;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Abstract,
    Provider(bool),
    DefaultInherited,
    DefaultOpenFamily(bool),
    OpenDatagram(bool),
    OpenPipe,
    OpenSelector,
    OpenSocket(bool),
    OpenServer(bool),
    Inherited,
    OpenGroup(bool),
    OpenAsyncChannel(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(ChannelKind::Socket(Kind::SelectorProvider | Kind::AsyncProvider)), "<init>", "()V") => Self::Init,
        (Class::Channel(ChannelKind::Socket(Kind::SelectorProvider)), "provider", SELECTOR_PROVIDER) => Self::Provider(false),
        (Class::Channel(ChannelKind::Socket(Kind::SelectorProvider)), "openDatagramChannel", OPEN_DATAGRAM | OPEN_DATAGRAM_FAMILY) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::SelectorProvider)), "openPipe", OPEN_PIPE) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::SelectorProvider)), "openSelector", OPEN_SELECTOR) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::SelectorProvider)), "openServerSocketChannel", OPEN_SERVER) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::SelectorProvider)), "openSocketChannel", OPEN_SOCKET) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::SelectorProvider)), "inheritedChannel", INHERITED) => Self::DefaultInherited,
        (Class::Channel(ChannelKind::Socket(Kind::SelectorProvider)), "openSocketChannel", OPEN_SOCKET_FAMILY) => Self::DefaultOpenFamily(false),
        (Class::Channel(ChannelKind::Socket(Kind::SelectorProvider)), "openServerSocketChannel", OPEN_SERVER_FAMILY) => Self::DefaultOpenFamily(true),
        (Class::Channel(ChannelKind::Socket(Kind::NativeSelectorProvider)), "openDatagramChannel", OPEN_DATAGRAM | OPEN_DATAGRAM_FAMILY) => Self::OpenDatagram(descriptor == OPEN_DATAGRAM_FAMILY),
        (Class::Channel(ChannelKind::Socket(Kind::NativeSelectorProvider)), "openPipe", OPEN_PIPE) => Self::OpenPipe,
        (Class::Channel(ChannelKind::Socket(Kind::NativeSelectorProvider)), "openSelector", OPEN_SELECTOR) => Self::OpenSelector,
        (Class::Channel(ChannelKind::Socket(Kind::NativeSelectorProvider)), "openSocketChannel", OPEN_SOCKET | OPEN_SOCKET_FAMILY) => Self::OpenSocket(descriptor == OPEN_SOCKET_FAMILY),
        (Class::Channel(ChannelKind::Socket(Kind::NativeSelectorProvider)), "openServerSocketChannel", OPEN_SERVER | OPEN_SERVER_FAMILY) => Self::OpenServer(descriptor == OPEN_SERVER_FAMILY),
        (Class::Channel(ChannelKind::Socket(Kind::NativeSelectorProvider)), "inheritedChannel", INHERITED) => Self::Inherited,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncProvider)), "provider", ASYNC_PROVIDER) => Self::Provider(true),
        (Class::Channel(ChannelKind::Socket(Kind::AsyncProvider)), "openAsynchronousChannelGroup", OPEN_GROUP_FIXED | OPEN_GROUP_CACHED) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncProvider)), "openAsynchronousServerSocketChannel", OPEN_ASYNC_SERVER) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncProvider)), "openAsynchronousSocketChannel", OPEN_ASYNC_SOCKET) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncProvider)), "openAsynchronousChannelGroup", OPEN_GROUP_FIXED | OPEN_GROUP_CACHED) => Self::OpenGroup(descriptor == OPEN_GROUP_FIXED),
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncProvider)), "openAsynchronousServerSocketChannel", OPEN_ASYNC_SERVER) => Self::OpenAsyncChannel(true),
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncProvider)), "openAsynchronousSocketChannel", OPEN_ASYNC_SOCKET) => Self::OpenAsyncChannel(false),
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::DefaultOpenFamily(_) | Self::OpenSocket(true) | Self::OpenServer(true) => 15,
            _ => 8,
        }
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Init => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Provider(_) => PUBLIC | STATIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Init => Vec::new(),
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Provider(asynchronous) => {
                let (base, native, key) = if asynchronous {
                    (
                        Kind::AsyncProvider,
                        Kind::NativeAsyncProvider,
                        "java/nio/channels/spi/AsynchronousChannelProvider/default",
                    )
                } else {
                    (
                        Kind::SelectorProvider,
                        Kind::NativeSelectorProvider,
                        "java/nio/channels/spi/SelectorProvider/default",
                    )
                };
                let base_ty = linker.classes.load_builtin(builtin(base));
                let impl_ty = linker.builtin_instance(builtin(native));
                let slot = linker.builtin_global(key, Value::Ref(base_ty));
                code.extend([
                    W::GlobalGet(slot),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::StructNew(impl_ty),
                    W::GlobalSet(slot),
                    W::End,
                    W::GlobalGet(slot),
                ]);
                Vec::new()
            }
            Self::DefaultInherited => {
                code.push(W::RefNull(NULL_REF));
                Vec::new()
            }
            Self::DefaultOpenFamily(_) => {
                nonnull(1, linker, &mut code);
                throw(Builtin::UnsupportedOperationException, linker, &mut code);
                Vec::new()
            }
            Self::OpenDatagram(with_family) => {
                datagram::open_for_provider(0, with_family.then_some(1), linker, &mut code)?
            }
            Self::OpenPipe => pipe::open_for_provider(0, linker, &mut code)?,
            Self::OpenSelector => selector::open_for_provider(0, linker, &mut code)?,
            Self::OpenSocket(false) => {
                let class = linker.classes.load_builtin(builtin(Kind::Native));
                linker.reflect_allocate(class)?;
                code.extend([
                    W::Call(linker.import(Import::NioSocketOpen)),
                    W::LocalTee(1),
                    W::I32Const(0),
                    W::I32LtS,
                ]);
                fail_if(Builtin::IOException, linker, &mut code);
                super::make_socket_with_provider(
                    class,
                    W::LocalGet(0),
                    1,
                    0,
                    W::RefNull(NULL_REF),
                    &mut code,
                );
                vec![ValType::I32]
            }
            Self::OpenSocket(true) => family::open_for_provider(false, 0, 1, linker, &mut code)?,
            Self::OpenServer(false) => {
                let class = linker.classes.load_builtin(builtin(Kind::NativeServer));
                linker.reflect_allocate(class)?;
                code.extend([
                    W::Call(linker.import(Import::NioSocketOpen)),
                    W::LocalTee(1),
                    W::I32Const(0),
                    W::I32LtS,
                ]);
                fail_if(Builtin::IOException, linker, &mut code);
                server::make_server_with_provider(class, W::LocalGet(0), 1, false, &mut code);
                vec![ValType::I32]
            }
            Self::OpenServer(true) => family::open_for_provider(true, 0, 1, linker, &mut code)?,
            Self::Inherited => {
                let call = linker.call(
                    0,
                    &MethodRef {
                        class: "java/lang/System".into(),
                        name: "inheritedChannel".into(),
                        descriptor: INHERITED.into(),
                    },
                    false,
                )?;
                code.push(W::Call(call));
                Vec::new()
            }
            Self::OpenGroup(fixed) => {
                asynchronous::group::open_for_provider(fixed, 0, 1, 2, linker, &mut code)?
            }
            Self::OpenAsyncChannel(server) => {
                asynchronous::open_for_provider(server, 0, 1, linker, &mut code)?
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn selector_provider<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let call = linker.call(
        0,
        &MethodRef {
            class: Kind::SelectorProvider.name().into(),
            name: "provider".into(),
            descriptor: SELECTOR_PROVIDER.into(),
        },
        false,
    )?;
    code.push(W::Call(call));
    Ok(())
}

pub(super) fn async_provider<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let call = linker.call(
        0,
        &MethodRef {
            class: Kind::AsyncProvider.name().into(),
            name: "provider".into(),
            descriptor: ASYNC_PROVIDER.into(),
        },
        false,
    )?;
    code.push(W::Call(call));
    Ok(())
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    if owner == Kind::SelectorProvider.name() {
        return matches!(
            (name, descriptor),
            ("openDatagramChannel", OPEN_DATAGRAM | OPEN_DATAGRAM_FAMILY)
                | ("openPipe", OPEN_PIPE)
                | ("openSelector", OPEN_SELECTOR)
                | ("openServerSocketChannel", OPEN_SERVER | OPEN_SERVER_FAMILY)
                | ("openSocketChannel", OPEN_SOCKET | OPEN_SOCKET_FAMILY)
                | ("inheritedChannel", INHERITED)
        )
        .then_some(&["java/io/IOException"]);
    }
    if owner == Kind::AsyncProvider.name() {
        return matches!(
            (name, descriptor),
            ("openAsynchronousChannelGroup", OPEN_GROUP_FIXED | OPEN_GROUP_CACHED)
                | ("openAsynchronousServerSocketChannel", OPEN_ASYNC_SERVER)
                | ("openAsynchronousSocketChannel", OPEN_ASYNC_SOCKET)
        )
        .then_some(&["java/io/IOException"]);
    }
    None
}
