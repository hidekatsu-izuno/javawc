//! Typed StandardSocketOptions and option dispatch for TCP channels.

use super::{
    Body, Builtin, ChannelKind, Class, Kind, Linker, PAYLOAD, ValType, W, builtin, cast_heap,
    fail_if, field, nonnull, virtual_call,
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::BlockType;

use crate::{
    java::classfile::{ABSTRACT, BRIDGE, MethodRef, PUBLIC, SYNTHETIC},
    wasm::{
        archive_runtime::{Import, nio_socket as abi},
        bytecode::{boxing::Primitive, collections, concat},
        datagram_address::OPTION_FAILED,
    },
};

const STRING: &str = "()Ljava/lang/String;";
const TYPE: &str = "()Ljava/lang/Class;";
const SET_NETWORK: &str =
    "(Ljava/net/SocketOption;Ljava/lang/Object;)Ljava/nio/channels/NetworkChannel;";
const SET_SOCKET: &str =
    "(Ljava/net/SocketOption;Ljava/lang/Object;)Ljava/nio/channels/SocketChannel;";
const SET_LISTENER: &str =
    "(Ljava/net/SocketOption;Ljava/lang/Object;)Ljava/nio/channels/ServerSocketChannel;";
const SET_CLIENT: &str =
    "(Ljava/net/SocketOption;Ljava/lang/Object;)Ljava/nio/channels/AsynchronousSocketChannel;";
const SET_SERVER: &str = "(Ljava/net/SocketOption;Ljava/lang/Object;)Ljava/nio/channels/AsynchronousServerSocketChannel;";
const GET: &str = "(Ljava/net/SocketOption;)Ljava/lang/Object;";
const SUPPORTED: &str = "()Ljava/util/Set;";
const NAME: u32 = 0;
const MIRROR: u32 = 1;
pub(in crate::wasm::bytecode) const KEY: u32 = 2;
pub(in crate::wasm::bytecode) const OPTION_TYPE: Builtin = builtin(Kind::SocketOption);
pub(in crate::wasm::bytecode) const OPTION_IMPL: Builtin = builtin(Kind::StandardOption);
pub(in crate::wasm::bytecode) const OPTION_OWNER: Builtin = builtin(Kind::StandardOptions);
pub(in crate::wasm::bytecode) const EXTENDED_OPTION: Builtin = builtin(Kind::ExtendedOption);
pub(in crate::wasm::bytecode) const EXTENDED_OWNER: Builtin = builtin(Kind::ExtendedOptions);
const HASH_SET: Builtin = Builtin::Collections(collections::Class::HashSet);
const SET_TYPE: Builtin = Builtin::Collections(collections::Class::Set);

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, ValType::I32];
const NAMES: &[&str] = &[
    "SO_RCVBUF",
    "SO_SNDBUF",
    "SO_KEEPALIVE",
    "SO_REUSEADDR",
    "SO_LINGER",
    "TCP_NODELAY",
    "SO_BROADCAST",
    "IP_TOS",
    "IP_MULTICAST_TTL",
    "IP_MULTICAST_LOOP",
    "IP_MULTICAST_IF",
    "SO_REUSEPORT",
];

// Keep the host ABI stable. SO_REUSEPORT is last so Java 8 can omit it.
pub(in crate::wasm::bytecode) fn standard_key(index: usize) -> i32 {
    match NAMES[index] {
        "IP_MULTICAST_IF" => abi::MULTICAST_IF,
        "SO_REUSEPORT" => abi::REUSE_PORT,
        _ => index as i32,
    }
}

pub(in crate::wasm::bytecode) fn extended_names(release: u16) -> &'static [&'static str] {
    if release >= 10 {
        &["TCP_QUICKACK"]
    } else {
        &[]
    }
}

pub(in crate::wasm::bytecode) fn names(release: u16) -> &'static [&'static str] {
    if release >= 9 {
        NAMES
    } else {
        &NAMES[..NAMES.len() - 1]
    }
}

pub(in crate::wasm::bytecode) fn constants(
    owner: Builtin,
    release: u16,
) -> Option<&'static [&'static str]> {
    match owner {
        OPTION_OWNER => Some(names(release)),
        EXTENDED_OWNER if !extended_names(release).is_empty() => Some(extended_names(release)),
        _ => None,
    }
}

pub(in crate::wasm::bytecode) fn constant_type(owner: Builtin) -> Option<Builtin> {
    matches!(owner, OPTION_OWNER | EXTENDED_OWNER).then_some(OPTION_TYPE)
}

pub(in crate::wasm::bytecode) const BOOLEAN_KEYS: i32 = (1 << abi::KEEP_ALIVE)
    | (1 << abi::REUSE_ADDRESS)
    | (1 << abi::NO_DELAY)
    | (1 << abi::BROADCAST)
    | (1 << abi::MULTICAST_LOOP)
    | (1 << abi::REUSE_PORT)
    | (1 << abi::QUICK_ACK);

pub(in crate::wasm::bytecode) fn emit_constant<R: Read + Seek>(
    owner: Builtin,
    key: usize,
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let (kind, key) = if owner == EXTENDED_OWNER {
        (EXTENDED_OPTION, abi::QUICK_ACK as usize + key)
    } else {
        (OPTION_IMPL, standard_key(key) as usize)
    };
    let implementation = linker.builtin_instance(kind);
    let kind = if BOOLEAN_KEYS & (1 << key) != 0 {
        Primitive::Boolean
    } else {
        Primitive::Int
    };
    let wrapper = linker
        .classes
        .load_builtin(if key == abi::MULTICAST_IF as usize {
            Builtin::Http(crate::wasm::bytecode::http::Class::NetworkInterface)
        } else {
            Builtin::Wrapper(kind)
        });
    code.extend([
        W::Call(concat::word(name, linker)),
        W::Call(linker.class_mirror(wrapper).1),
        W::I32Const(key as i32),
        W::StructNew(implementation),
    ]);
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Endpoint {
    Client,
    Server,
    AsyncClient,
    AsyncServer,
}

impl Endpoint {
    fn server(self) -> bool {
        matches!(self, Self::Server | Self::AsyncServer)
    }
    fn asynchronous(self) -> bool {
        matches!(self, Self::AsyncClient | Self::AsyncServer)
    }
    fn backing(self) -> Builtin {
        builtin(if self.server() {
            Kind::NativeServer
        } else {
            Kind::Native
        })
    }
    fn setter(self) -> (Kind, &'static str) {
        match self {
            Self::Client => (Kind::Socket, SET_SOCKET),
            Self::Server => (Kind::Server, SET_LISTENER),
            Self::AsyncClient => (Kind::AsyncSocket, SET_CLIENT),
            Self::AsyncServer => (Kind::AsyncServer, SET_SERVER),
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    ReadField(u32, bool),
    Bridge(Endpoint),
    Option(Endpoint, bool),
    Supported(Endpoint),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(ChannelKind::Socket(Kind::SocketOption)), "name", STRING) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::SocketOption)), "type", TYPE) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::StandardOption | Kind::ExtendedOption)), "name" | "toString", STRING) => Self::ReadField(NAME, class == Class::Channel(ChannelKind::Socket(Kind::ExtendedOption))),
        (Class::Channel(ChannelKind::Socket(Kind::StandardOption | Kind::ExtendedOption)), "type", TYPE) => Self::ReadField(MIRROR, class == Class::Channel(ChannelKind::Socket(Kind::ExtendedOption))),
        (Class::Channel(ChannelKind::Socket(Kind::Network)), "setOption", SET_NETWORK) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Network)), "getOption", GET) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Network)), "supportedOptions", SUPPORTED) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Socket)), "setOption", SET_SOCKET) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Socket)), "setOption", SET_NETWORK) => Self::Bridge(Endpoint::Client),
        (Class::Channel(ChannelKind::Socket(Kind::Native)), "setOption", SET_SOCKET) => Self::Option(Endpoint::Client, true),
        (Class::Channel(ChannelKind::Socket(Kind::Native)), "getOption", GET) => Self::Option(Endpoint::Client, false),
        (Class::Channel(ChannelKind::Socket(Kind::Native)), "supportedOptions", SUPPORTED) => Self::Supported(Endpoint::Client),
        (Class::Channel(ChannelKind::Socket(Kind::Server)), "setOption", SET_LISTENER) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Server)), "setOption", SET_NETWORK) => Self::Bridge(Endpoint::Server),
        (Class::Channel(ChannelKind::Socket(Kind::NativeServer)), "setOption", SET_LISTENER) => Self::Option(Endpoint::Server, true),
        (Class::Channel(ChannelKind::Socket(Kind::NativeServer)), "getOption", GET) => Self::Option(Endpoint::Server, false),
        (Class::Channel(ChannelKind::Socket(Kind::NativeServer)), "supportedOptions", SUPPORTED) => Self::Supported(Endpoint::Server),
        (Class::Channel(ChannelKind::Socket(Kind::AsyncSocket)), "setOption", SET_CLIENT) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncSocket)), "setOption", SET_NETWORK) => Self::Bridge(Endpoint::AsyncClient),
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncSocket)), "setOption", SET_CLIENT) => Self::Option(Endpoint::AsyncClient, true),
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncSocket)), "getOption", GET) => Self::Option(Endpoint::AsyncClient, false),
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncSocket)), "supportedOptions", SUPPORTED) => Self::Supported(Endpoint::AsyncClient),
        (Class::Channel(ChannelKind::Socket(Kind::AsyncServer)), "setOption", SET_SERVER) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncServer)), "setOption", SET_NETWORK) => Self::Bridge(Endpoint::AsyncServer),
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncServer)), "setOption", SET_SERVER) => Self::Option(Endpoint::AsyncServer, true),
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncServer)), "getOption", GET) => Self::Option(Endpoint::AsyncServer, false),
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncServer)), "supportedOptions", SUPPORTED) => Self::Supported(Endpoint::AsyncServer),
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Bridge(_) => PUBLIC | BRIDGE | SYNTHETIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                vec![]
            }
            Self::ReadField(index, extended) => {
                field(
                    linker.classes.load_builtin(if extended {
                        EXTENDED_OPTION
                    } else {
                        OPTION_IMPL
                    }),
                    index,
                    0,
                    &mut code,
                );
                vec![]
            }
            Self::Bridge(endpoint) => {
                let (kind, descriptor) = endpoint.setter();
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        builtin(kind),
                        "setOption",
                        descriptor,
                        linker,
                    )?),
                ]);
                vec![]
            }
            Self::Option(endpoint, set) => option(endpoint, set, linker, &mut code)?,
            Self::Supported(endpoint) => supported(endpoint, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn mask<R: Read + Seek>(endpoint: Endpoint, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    if endpoint.asynchronous() {
        code.push(W::I32Const(-1));
    } else {
        field(
            linker.classes.load_builtin(endpoint.backing()),
            super::FD,
            0,
            code,
        );
    }
    code.extend([
        W::I32Const(-1),
        W::I32Const(0),
        W::I32Const(0),
        W::Call(linker.import(Import::NioSocketOption)),
        W::I32WrapI64,
        W::I32Const(match endpoint {
            Endpoint::Server | Endpoint::AsyncServer => abi::SERVER_OPTIONS,
            Endpoint::Client => abi::CLIENT_OPTIONS | (1 << abi::LINGER),
            Endpoint::AsyncClient => abi::CLIENT_OPTIONS,
        }),
        W::I32And,
    ]);
}

fn option<R: Read + Seek>(
    endpoint: Endpoint,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let key = 2 + u32::from(set);
    let boolean = key + 1;
    let value = key + 2;
    let status = key + 3;
    let delegate = key + 4;
    let option = linker.classes.load_builtin(OPTION_IMPL);
    let backing = linker.classes.load_builtin(endpoint.backing());
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(cast_heap(option)),
        W::I32Eqz,
    ]);
    fail_if(Builtin::UnsupportedOperationException, linker, code);
    mask(endpoint, linker, code);
    code.push(W::I32Const(1));
    field(option, KEY, 1, code);
    code.extend([W::LocalTee(key), W::I32Shl, W::I32And, W::I32Eqz]);
    fail_if(Builtin::UnsupportedOperationException, linker, code);
    if endpoint.asynchronous() {
        let channel = linker.classes.load_builtin(builtin(if endpoint.server() {
            Kind::NativeAsyncServer
        } else {
            Kind::NativeAsyncSocket
        }));
        field(channel, super::asynchronous::BACKING, 0, code);
    } else {
        code.push(W::LocalGet(0));
    }
    code.extend([
        W::LocalTee(delegate),
        W::Call(virtual_call(
            super::super::builtin(ChannelKind::AbstractInterruptible),
            "isOpen",
            "()Z",
            linker,
        )?),
        W::I32Eqz,
    ]);
    fail_if(
        Builtin::IoException(crate::wasm::bytecode::exceptions::io::Class::ClosedChannel),
        linker,
        code,
    );
    code.extend([
        W::I32Const(1),
        W::LocalGet(key),
        W::I32Shl,
        W::I32Const(BOOLEAN_KEYS),
        W::I32And,
        W::LocalSet(boolean),
    ]);
    if set {
        code.extend([W::LocalGet(boolean), W::If(BlockType::Result(ValType::I32))]);
        unbox(Primitive::Boolean, endpoint, linker, code);
        code.push(W::Else);
        unbox(Primitive::Int, endpoint, linker, code);
        code.push(W::End);
        code.push(W::LocalSet(value));
        for option in [abi::SEND_BUFFER, abi::RECEIVE_BUFFER] {
            code.extend([
                W::LocalGet(key),
                W::I32Const(option),
                W::I32Eq,
                W::LocalGet(value),
                W::I32Const(0),
                W::I32LtS,
                W::I32And,
            ]);
            fail_if(Builtin::IllegalArgumentException, linker, code);
        }
    }
    field(backing, super::FD, delegate, code);
    code.extend([
        W::LocalGet(key),
        W::I32Const(i32::from(set)),
        W::LocalGet(value),
        W::Call(linker.import(Import::NioSocketOption)),
        W::LocalTee(status),
        W::I64Const(OPTION_FAILED),
        W::I64Eq,
    ]);
    fail_if(Builtin::IOException, linker, code);
    if set {
        code.push(W::LocalGet(0));
    } else {
        code.extend([
            W::LocalGet(boolean),
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(status),
            W::I32WrapI64,
            W::Call(linker.wrapper_factory(Primitive::Boolean)),
            W::Else,
            W::LocalGet(status),
            W::I32WrapI64,
            W::Call(linker.wrapper_factory(Primitive::Int)),
            W::End,
        ]);
    }
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I64,
        PAYLOAD,
    ])
}

fn unbox<R: Read + Seek>(
    kind: Primitive,
    endpoint: Endpoint,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let wrapper = linker.classes.load_builtin(Builtin::Wrapper(kind));
    if endpoint.asynchronous() {
        nonnull(2, linker, code);
    }
    code.extend([
        W::LocalGet(2),
        W::RefTestNonNull(cast_heap(wrapper)),
        W::I32Eqz,
    ]);
    fail_if(
        if endpoint.asynchronous() {
            Builtin::ClassCastException
        } else {
            Builtin::IllegalArgumentException
        },
        linker,
        code,
    );
    field(wrapper, 0, 2, code);
}

fn supported<R: Read + Seek>(
    endpoint: Endpoint,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.builtin_instance(HASH_SET);
    let owner = linker.classes.load_builtin(OPTION_OWNER);
    let descriptor = MethodRef {
        class: HASH_SET.name().into(),
        name: "<init>".into(),
        descriptor: "()V".into(),
    };
    let create = linker
        .construct(class, &descriptor, class, class)?
        .expect("HashSet()");
    let add = virtual_call(SET_TYPE, "add", "(Ljava/lang/Object;)Z", linker)?;
    mask(endpoint, linker, code);
    code.extend([
        W::LocalSet(1),
        W::Call(linker.initialize(class)),
        W::StructNewDefault(class),
        W::LocalTee(2),
        W::Call(create),
        W::Call(linker.initialize(owner)),
    ]);
    for (key, name) in names(linker.classes.target_release()).iter().enumerate() {
        let key = standard_key(key);
        let value = linker.object_constant(OPTION_OWNER, name);
        code.extend([
            W::LocalGet(1),
            W::I32Const(1 << key),
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::GlobalGet(value.index),
            W::Call(add),
            W::Drop,
            W::End,
        ]);
    }
    let freeze = MethodRef {
        class: "java/util/Collections".into(),
        name: "unmodifiableSet".into(),
        descriptor: "(Ljava/util/Set;)Ljava/util/Set;".into(),
    };
    code.extend([W::LocalGet(2), W::Call(linker.call(owner, &freeze, false)?)]);
    Ok(vec![ValType::I32, PAYLOAD])
}

pub(in crate::wasm::bytecode) fn class_signature(owner: &str) -> Option<&'static str> {
    (owner == OPTION_TYPE.name()).then_some("<T:Ljava/lang/Object;>Ljava/lang/Object;")
}

pub(in crate::wasm::bytecode) fn signature(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static str> {
    if (owner, name, descriptor) == (OPTION_TYPE.name(), "type", TYPE) {
        return Some("()Ljava/lang/Class<TT;>;");
    }
    if !matches!(
        owner,
        "java/nio/channels/NetworkChannel"
            | "java/nio/channels/SocketChannel"
            | "java/nio/channels/ServerSocketChannel"
            | "java/nio/channels/AsynchronousSocketChannel"
            | "java/nio/channels/AsynchronousServerSocketChannel"
    ) {
        return None;
    }
    match (name, descriptor) {
        ("setOption", SET_NETWORK) if owner == "java/nio/channels/NetworkChannel" => Some(
            "<T:Ljava/lang/Object;>(Ljava/net/SocketOption<TT;>;TT;)Ljava/nio/channels/NetworkChannel;",
        ),
        ("setOption", SET_SOCKET) => Some(
            "<T:Ljava/lang/Object;>(Ljava/net/SocketOption<TT;>;TT;)Ljava/nio/channels/SocketChannel;",
        ),
        ("setOption", SET_LISTENER) => Some(
            "<T:Ljava/lang/Object;>(Ljava/net/SocketOption<TT;>;TT;)Ljava/nio/channels/ServerSocketChannel;",
        ),
        ("setOption", SET_CLIENT) => Some(
            "<T:Ljava/lang/Object;>(Ljava/net/SocketOption<TT;>;TT;)Ljava/nio/channels/AsynchronousSocketChannel;",
        ),
        ("setOption", SET_SERVER) => Some(
            "<T:Ljava/lang/Object;>(Ljava/net/SocketOption<TT;>;TT;)Ljava/nio/channels/AsynchronousServerSocketChannel;",
        ),
        ("getOption", GET) => Some("<T:Ljava/lang/Object;>(Ljava/net/SocketOption<TT;>;)TT;"),
        ("supportedOptions", SUPPORTED) => Some("()Ljava/util/Set<Ljava/net/SocketOption<*>;>;"),
        _ => None,
    }
}

pub(in crate::wasm::bytecode) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    (matches!(
        owner,
        "java/nio/channels/NetworkChannel"
            | "java/nio/channels/SocketChannel"
            | "java/nio/channels/ServerSocketChannel"
            | "java/nio/channels/AsynchronousSocketChannel"
            | "java/nio/channels/AsynchronousServerSocketChannel"
    ) && matches!(
        (name, descriptor),
        (
            "setOption",
            SET_NETWORK | SET_SOCKET | SET_LISTENER | SET_CLIENT | SET_SERVER
        ) | ("getOption", GET)
    ))
    .then_some(&["java/io/IOException"])
}
