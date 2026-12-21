//! MulticastChannel, MembershipKey, DatagramChannel and UDP socket-backed implementation.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, BRIDGE, FINAL, MethodRef, PROTECTED, PUBLIC, STATIC, SYNTHETIC},
    wasm::{
        archive_runtime::Import,
        bytecode::{
            Body,
            arrays::ARRAY_HEAP,
            boxing::Primitive,
            collections, crypto,
            documents::{cast, field, nonnull, throw, virtual_call},
            exceptions::{self, Builtin, PAYLOAD, TAG},
            filesystem::path::{
                Class,
                channel::{
                    BYTES, CLOSED, FULL_VECTOR, Kind as ChannelKind, VECTOR, check_destination,
                    check_interrupted, check_open,
                },
            },
            http,
            link::{Linker, NULL_REF},
            nio,
            threads::scheduler::Operation,
        },
    },
};

use super::{
    ADDRESS, BLOCKING, Kind, NETWORK_ARG, builtin, cast_heap, fail_if, option, provider,
    vector_bounds,
};

const PROVIDER_INIT: &str = "(Ljava/nio/channels/spi/SelectorProvider;)V";
const DATAGRAM_RESULT: &str = "()Ljava/nio/channels/DatagramChannel;";
const OPEN_FAMILY: &str = "(Ljava/net/ProtocolFamily;)Ljava/nio/channels/DatagramChannel;";
const DATAGRAM_BIND: &str = "(Ljava/net/SocketAddress;)Ljava/nio/channels/DatagramChannel;";
const DATAGRAM_OPTION: &str =
    "(Ljava/net/SocketOption;Ljava/lang/Object;)Ljava/nio/channels/DatagramChannel;";
const NETWORK_OPTION: &str =
    "(Ljava/net/SocketOption;Ljava/lang/Object;)Ljava/nio/channels/NetworkChannel;";
const GET_OPTION: &str = "(Ljava/net/SocketOption;)Ljava/lang/Object;";
const SUPPORTED_OPTIONS: &str = "()Ljava/util/Set;";
const SOCKET_RESULT: &str = "()Ljava/net/DatagramSocket;";
const RECEIVE: &str = "(Ljava/nio/ByteBuffer;)Ljava/net/SocketAddress;";
const SEND: &str = "(Ljava/nio/ByteBuffer;Ljava/net/SocketAddress;)I";
const JOIN_TWO: &str =
    "(Ljava/net/InetAddress;Ljava/net/NetworkInterface;)Ljava/nio/channels/MembershipKey;";
const JOIN_THREE: &str = "(Ljava/net/InetAddress;Ljava/net/NetworkInterface;Ljava/net/InetAddress;)Ljava/nio/channels/MembershipKey;";
const BLOCK_KEY: &str = "(Ljava/net/InetAddress;)Ljava/nio/channels/MembershipKey;";
const MULTICAST_CHANNEL: &str = "()Ljava/nio/channels/MulticastChannel;";
const INET_RESULT: &str = "()Ljava/net/InetAddress;";
const INTERF_RESULT: &str = "()Ljava/net/NetworkInterface;";

const DATAGRAM_SOCKET: Builtin = Builtin::Http(http::Class::DatagramSocket);
const DATAGRAM_PACKET: Builtin = Builtin::Http(http::Class::DatagramPacket);
const INET_ADDRESS: Builtin = Builtin::Http(http::Class::InetAddress);
const NETWORK_INTERFACE: Builtin = Builtin::Http(http::Class::NetworkInterface);
const INET_SOCKET_ADDRESS: Builtin = Builtin::Crypto(crypto::Class::InetSocketAddress);

// NativeDatagram extends DatagramChannel -> AbstractSelectable (slots 0..=4)
const CHANNEL_SOCKET: u32 = 5;
// DatagramAdaptor extends DatagramSocket (slots 0..=10, FD is slot 0)
const SOCKET_FD: u32 = 0;
const ADAPTOR_CHANNEL: u32 = 11;

// NativeMembershipKey fields
const MK_CHANNEL: u32 = 0;
const MK_GROUP: u32 = 1;
const MK_INTERF: u32 = 2;
const MK_SOURCE: u32 = 3;
const MK_VALID: u32 = 4;
const MK_BLOCKED: u32 = 5;

pub(super) const CHANNEL_FIELDS: &[ValType] = &[PAYLOAD];
pub(super) const ADAPTOR_FIELDS: &[ValType] = &[PAYLOAD];
pub(super) const KEY_FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    InitDatagram,
    InitKey,
    Open(bool),
    ValidOps,
    BridgeBind,
    BridgeOption,
    FullVector(bool),
    Socket,
    IsConnected,
    Bind,
    Connect,
    Disconnect,
    Endpoint(bool),
    Close,
    Configure,
    SetOption,
    GetOption,
    SupportedOptions,
    Send,
    Receive,
    Read,
    Write,
    Vector(bool),
    Join(bool),
    AdaptorChannel,
    AdaptorClose,
    AdaptorCloseRaw,
    KeyValid,
    KeyDrop,
    KeyBlock(bool),
    KeyField(u32),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(ChannelKind::Socket(Kind::Multicast)), "close", "()V") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Multicast)), "join", JOIN_TWO | JOIN_THREE) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::MembershipKey)), "<init>", "()V") => Self::InitKey,
        (Class::Channel(ChannelKind::Socket(Kind::MembershipKey)), "isValid", "()Z") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::MembershipKey)), "drop", "()V") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::MembershipKey)), "block" | "unblock", BLOCK_KEY) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::MembershipKey)), "channel", MULTICAST_CHANNEL) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::MembershipKey)), "group" | "sourceAddress", INET_RESULT) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::MembershipKey)), "networkInterface", INTERF_RESULT) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::NativeMembershipKey)), "isValid", "()Z") => Self::KeyValid,
        (Class::Channel(ChannelKind::Socket(Kind::NativeMembershipKey)), "drop", "()V") => Self::KeyDrop,
        (Class::Channel(ChannelKind::Socket(Kind::NativeMembershipKey)), "block" | "unblock", BLOCK_KEY) => Self::KeyBlock(name == "block"),
        (Class::Channel(ChannelKind::Socket(Kind::NativeMembershipKey)), "channel", MULTICAST_CHANNEL) => Self::KeyField(MK_CHANNEL),
        (Class::Channel(ChannelKind::Socket(Kind::NativeMembershipKey)), "group", INET_RESULT) => Self::KeyField(MK_GROUP),
        (Class::Channel(ChannelKind::Socket(Kind::NativeMembershipKey)), "networkInterface", INTERF_RESULT) => Self::KeyField(MK_INTERF),
        (Class::Channel(ChannelKind::Socket(Kind::NativeMembershipKey)), "sourceAddress", INET_RESULT) => Self::KeyField(MK_SOURCE),
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "<init>", PROVIDER_INIT) => Self::InitDatagram,
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "open", DATAGRAM_RESULT | OPEN_FAMILY) => Self::Open(descriptor == OPEN_FAMILY),
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "validOps", "()I") => Self::ValidOps,
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "bind", DATAGRAM_BIND) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "bind", NETWORK_ARG) => Self::BridgeBind,
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "setOption", DATAGRAM_OPTION) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "setOption", NETWORK_OPTION) => Self::BridgeOption,
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "socket", SOCKET_RESULT) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "isConnected", "()Z") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "connect", DATAGRAM_BIND) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "disconnect", DATAGRAM_RESULT) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "getRemoteAddress" | "getLocalAddress", ADDRESS) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "receive", RECEIVE) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "send", SEND) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "read" | "write", BYTES) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "read" | "write", VECTOR) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Datagram)), "read" | "write", FULL_VECTOR) => Self::FullVector(name == "read"),
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "socket", SOCKET_RESULT) => Self::Socket,
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "isConnected", "()Z") => Self::IsConnected,
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "bind", DATAGRAM_BIND) => Self::Bind,
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "connect", DATAGRAM_BIND) => Self::Connect,
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "disconnect", DATAGRAM_RESULT) => Self::Disconnect,
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "getLocalAddress" | "getRemoteAddress", ADDRESS) => Self::Endpoint(name == "getRemoteAddress"),
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "implCloseSelectableChannel", "()V") => Self::Close,
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "implConfigureBlocking", "(Z)V") => Self::Configure,
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "setOption", DATAGRAM_OPTION) => Self::SetOption,
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "getOption", GET_OPTION) => Self::GetOption,
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "supportedOptions", SUPPORTED_OPTIONS) => Self::SupportedOptions,
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "send", SEND) => Self::Send,
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "receive", RECEIVE) => Self::Receive,
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "read", BYTES) => Self::Read,
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "write", BYTES) => Self::Write,
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "read" | "write", VECTOR) => Self::Vector(name == "read"),
        (Class::Channel(ChannelKind::Socket(Kind::NativeDatagram)), "join", JOIN_TWO | JOIN_THREE) => Self::Join(descriptor == JOIN_THREE),
        (Class::Channel(ChannelKind::Socket(Kind::DatagramAdaptor)), "getChannel", DATAGRAM_RESULT) => Self::AdaptorChannel,
        (Class::Channel(ChannelKind::Socket(Kind::DatagramAdaptor)), "close", "()V") => Self::AdaptorClose,
        (Class::Channel(ChannelKind::Socket(Kind::DatagramAdaptor)), "closeRaw", "()V") => Self::AdaptorCloseRaw,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::InitDatagram | Self::InitKey | Self::Close | Self::Configure => PROTECTED,
            Self::Open(_) => PUBLIC | STATIC,
            Self::ValidOps | Self::FullVector(_) => PUBLIC | FINAL,
            Self::BridgeBind | Self::BridgeOption => PUBLIC | BRIDGE | SYNTHETIC,
            Self::AdaptorCloseRaw => 0,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let class = linker.classes.load_builtin(builtin(Kind::NativeDatagram));
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::InitKey | Self::Configure => Vec::new(),
            Self::InitDatagram => {
                super::init_abstract_selectable(linker, &mut code)?;
                Vec::new()
            }
            Self::Open(with_family) => {
                provider::selector_provider(linker, &mut code)?;
                if with_family {
                    code.push(W::LocalGet(0));
                }
                code.push(W::Call(virtual_call(
                    builtin(Kind::SelectorProvider),
                    "openDatagramChannel",
                    if with_family {
                        OPEN_FAMILY
                    } else {
                        DATAGRAM_RESULT
                    },
                    linker,
                )?));
                Vec::new()
            }
            Self::ValidOps => {
                code.push(W::I32Const(5));
                Vec::new()
            }
            Self::BridgeBind => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        builtin(Kind::Datagram),
                        "bind",
                        DATAGRAM_BIND,
                        linker,
                    )?),
                ]);
                Vec::new()
            }
            Self::BridgeOption => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        builtin(Kind::Datagram),
                        "setOption",
                        DATAGRAM_OPTION,
                        linker,
                    )?),
                ]);
                Vec::new()
            }
            Self::FullVector(read) => {
                nonnull(1, linker, &mut code);
                let array = linker.classes.load("[Ljava/nio/ByteBuffer;")?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(array),
                    W::ArrayLen,
                    W::Call(virtual_call(
                        builtin(Kind::Datagram),
                        if read { "read" } else { "write" },
                        VECTOR,
                        linker,
                    )?),
                ]);
                Vec::new()
            }
            Self::Socket => {
                field(class, CHANNEL_SOCKET, 0, &mut code);
                Vec::new()
            }
            Self::IsConnected => {
                field(class, CLOSED, 0, &mut code);
                code.extend([
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                ]);
                field(class, CHANNEL_SOCKET, 0, &mut code);
                code.extend([
                    W::Call(virtual_call(
                        DATAGRAM_SOCKET,
                        "isConnected",
                        "()Z",
                        linker,
                    )?),
                    W::End,
                ]);
                Vec::new()
            }
            Self::Bind => {
                check_open(linker, &mut code);
                field(class, CHANNEL_SOCKET, 0, &mut code);
                code.push(W::Call(virtual_call(
                    DATAGRAM_SOCKET,
                    "isBound",
                    "()Z",
                    linker,
                )?));
                fail_if(builtin(Kind::AlreadyBound), linker, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                check_socket_address(1, linker, &mut code)?;
                code.push(W::End);
                field(class, CHANNEL_SOCKET, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        DATAGRAM_SOCKET,
                        "bind",
                        "(Ljava/net/SocketAddress;)V",
                        linker,
                    )?),
                    W::LocalGet(0),
                ]);
                Vec::new()
            }
            Self::Connect => {
                check_open(linker, &mut code);
                nonnull(1, linker, &mut code);
                check_socket_address(1, linker, &mut code)?;
                field(class, CHANNEL_SOCKET, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        DATAGRAM_SOCKET,
                        "connect",
                        "(Ljava/net/SocketAddress;)V",
                        linker,
                    )?),
                    W::LocalGet(0),
                ]);
                Vec::new()
            }
            Self::Disconnect => {
                check_open(linker, &mut code);
                field(class, CHANNEL_SOCKET, 0, &mut code);
                code.extend([
                    W::Call(virtual_call(DATAGRAM_SOCKET, "disconnect", "()V", linker)?),
                    W::LocalGet(0),
                ]);
                Vec::new()
            }
            Self::Endpoint(remote) => {
                check_open(linker, &mut code);
                field(class, CHANNEL_SOCKET, 0, &mut code);
                code.push(W::Call(virtual_call(
                    DATAGRAM_SOCKET,
                    if remote {
                        "getRemoteSocketAddress"
                    } else {
                        "getLocalSocketAddress"
                    },
                    ADDRESS,
                    linker,
                )?));
                Vec::new()
            }
            Self::Close => {
                let adaptor = linker.classes.load_builtin(builtin(Kind::DatagramAdaptor));
                let close_raw = MethodRef {
                    class: Kind::DatagramAdaptor.name().into(),
                    name: "closeRaw".into(),
                    descriptor: "()V".into(),
                };
                let (call, _) = linker.virtual_call(adaptor, &close_raw, false)?;
                field(class, CHANNEL_SOCKET, 0, &mut code);
                code.push(W::Call(call));
                Vec::new()
            }
            Self::SetOption => emit_option(class, Some(true), linker, &mut code)?,
            Self::GetOption => emit_option(class, Some(false), linker, &mut code)?,
            Self::SupportedOptions => emit_option(class, None, linker, &mut code)?,
            Self::Send => emit_send(class, linker, &mut code)?,
            Self::Receive => emit_receive(class, linker, &mut code)?,
            Self::Read => emit_read(class, linker, &mut code)?,
            Self::Write => emit_write(class, linker, &mut code)?,
            Self::Vector(read) => emit_vector(class, read, linker, &mut code)?,
            Self::Join(with_source) => emit_join(class, with_source, linker, &mut code)?,
            Self::AdaptorChannel => {
                let adaptor = linker.classes.load_builtin(builtin(Kind::DatagramAdaptor));
                field(adaptor, ADAPTOR_CHANNEL, 0, &mut code);
                Vec::new()
            }
            Self::AdaptorClose => {
                let adaptor = linker.classes.load_builtin(builtin(Kind::DatagramAdaptor));
                field(adaptor, ADAPTOR_CHANNEL, 0, &mut code);
                code.push(W::Call(virtual_call(
                    super::super::builtin(ChannelKind::AbstractInterruptible),
                    "close",
                    "()V",
                    linker,
                )?));
                Vec::new()
            }
            Self::AdaptorCloseRaw => {
                let adaptor = linker.classes.load_builtin(builtin(Kind::DatagramAdaptor));
                let target = MethodRef {
                    class: DATAGRAM_SOCKET.name().into(),
                    name: "close".into(),
                    descriptor: "()V".into(),
                };
                let (super_close, _) = linker.special_call(adaptor, &target, false)?;
                code.extend([W::LocalGet(0), W::Call(super_close)]);
                Vec::new()
            }
            Self::KeyValid => {
                let key = linker
                    .classes
                    .load_builtin(builtin(Kind::NativeMembershipKey));
                field(key, MK_VALID, 0, &mut code);
                code.push(W::If(BlockType::Result(ValType::I32)));
                field(key, MK_CHANNEL, 0, &mut code);
                code.extend([
                    W::Call(virtual_call(
                        super::super::builtin(ChannelKind::Channel),
                        "isOpen",
                        "()Z",
                        linker,
                    )?),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
                Vec::new()
            }
            Self::KeyDrop => emit_key_drop(linker, &mut code)?,
            Self::KeyBlock(block) => emit_key_block(block, linker, &mut code)?,
            Self::KeyField(slot) => {
                let key = linker
                    .classes
                    .load_builtin(builtin(Kind::NativeMembershipKey));
                field(key, slot, 0, &mut code);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn ready_ops<R: Read + Seek>(
    class: u32,
    channel: u32,
    interest: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let socket = linker.classes.load_builtin(DATAGRAM_SOCKET);
    field(class, CHANNEL_SOCKET, channel, code);
    code.extend([
        cast(socket),
        W::StructGet {
            struct_type_index: socket,
            field_index: SOCKET_FD,
        },
        W::I32Const(-4), // DatagramControl: non-blocking readiness snapshot
        W::LocalGet(interest),
        W::I32Const(0),
        W::Call(linker.import(Import::DatagramControl)),
    ]);
}

pub(super) fn open_for_provider<R: Read + Seek>(
    provider_local: u32,
    family_local: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let base = family_local.map_or(1, |f| f + 1);
    let adaptor_local = base;
    let channel_local = base + 1;
    if let Some(family) = family_local {
        let standard = linker.classes.load_builtin(builtin(Kind::StandardFamily));
        let enumeration = linker.classes.load_builtin(Builtin::Enum);
        nonnull(family, linker, code);
        code.extend([
            W::LocalGet(family),
            W::RefTestNonNull(cast_heap(standard)),
            W::I32Eqz,
        ]);
        fail_if(Builtin::UnsupportedOperationException, linker, code);
        field(enumeration, 1, family, code);
        code.extend([W::I32Const(1), W::I32GtU]);
        fail_if(Builtin::UnsupportedOperationException, linker, code);
    }
    let adaptor = linker.builtin_instance(builtin(Kind::DatagramAdaptor));
    let channel = linker.builtin_instance(builtin(Kind::NativeDatagram));
    let socket_class = linker.classes.load_builtin(DATAGRAM_SOCKET);
    let init = linker
        .construct(
            adaptor,
            &MethodRef {
                class: DATAGRAM_SOCKET.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/net/SocketAddress;)V".into(),
            },
            socket_class,
            adaptor,
        )?
        .expect("DatagramSocket(SocketAddress)");
    code.extend([
        W::StructNewDefault(adaptor),
        W::LocalTee(adaptor_local),
        W::RefNull(NULL_REF),
        W::Call(init),
        W::I32Const(0),
        W::I32Const(1),
        W::RefNull(NULL_REF),
        W::LocalGet(provider_local),
        W::RefNull(NULL_REF),
        W::LocalGet(adaptor_local),
        W::StructNew(channel),
        W::LocalTee(channel_local),
        W::LocalGet(adaptor_local),
        cast(adaptor),
        W::LocalGet(channel_local),
        W::StructSet {
            struct_type_index: adaptor,
            field_index: ADAPTOR_CHANNEL,
        },
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn check_socket_address<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let isa = linker.classes.load_builtin(INET_SOCKET_ADDRESS);
    code.extend([
        W::LocalGet(local),
        W::RefTestNonNull(cast_heap(isa)),
        W::I32Eqz,
    ]);
    fail_if(builtin(Kind::UnsupportedAddress), linker, code);
    code.extend([
        W::LocalGet(local),
        W::Call(virtual_call(INET_SOCKET_ADDRESS, "isUnresolved", "()Z", linker)?),
    ]);
    fail_if(builtin(Kind::Unresolved), linker, code);
    Ok(())
}

fn emit_option<R: Read + Seek>(
    class: u32,
    set: Option<bool>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if set.is_some() {
        check_open(linker, code);
        nonnull(1, linker, code);
    }
    if linker.classes.target_release() >= 9 {
        field(class, CHANNEL_SOCKET, 0, code);
        match set {
            Some(true) => {
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        DATAGRAM_SOCKET,
                        "setOption",
                        "(Ljava/net/SocketOption;Ljava/lang/Object;)Ljava/net/DatagramSocket;",
                        linker,
                    )?),
                    W::Drop,
                    W::LocalGet(0),
                ]);
            }
            Some(false) => {
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        DATAGRAM_SOCKET,
                        "getOption",
                        GET_OPTION,
                        linker,
                    )?),
                ]);
            }
            None => {
                code.push(W::Call(virtual_call(
                    DATAGRAM_SOCKET,
                    "supportedOptions",
                    SUPPORTED_OPTIONS,
                    linker,
                )?));
            }
        }
        return Ok(Vec::new());
    }
    // Java 8 fallback: DatagramSocket.setOption/getOption/supportedOptions are @since 9.
    let owner = linker.classes.load_builtin(option::OPTION_OWNER);
    let sock = linker.classes.load_builtin(DATAGRAM_SOCKET);
    if set.is_none() {
        let (set_cls, init) = collections::constructor(
            class,
            Builtin::Collections(collections::Class::HashSet),
            "()V",
            linker,
        )?;
        let add = virtual_call(
            Builtin::Collections(collections::Class::Set),
            "add",
            "(Ljava/lang/Object;)Z",
            linker,
        )?;
        code.extend([
            W::Call(linker.initialize(set_cls)),
            W::StructNewDefault(set_cls),
            W::LocalTee(1),
            W::Call(init),
            W::Call(linker.initialize(owner)),
        ]);
        for name in [
            "SO_BROADCAST",
            "SO_RCVBUF",
            "SO_SNDBUF",
            "SO_REUSEADDR",
            "IP_TOS",
            "IP_MULTICAST_TTL",
            "IP_MULTICAST_LOOP",
            "IP_MULTICAST_IF",
        ] {
            let slot = linker.object_constant(option::OPTION_OWNER, name).index;
            code.extend([W::LocalGet(1), W::GlobalGet(slot), W::Call(add), W::Drop]);
        }
        let freeze = MethodRef {
            class: "java/util/Collections".into(),
            name: "unmodifiableSet".into(),
            descriptor: "(Ljava/util/Set;)Ljava/util/Set;".into(),
        };
        code.extend([W::LocalGet(1), W::Call(linker.call(owner, &freeze, false)?)]);
        return Ok(vec![PAYLOAD]);
    }
    let is_set = set == Some(true);
    let status = if is_set { 3 } else { 2 };
    code.push(W::Call(linker.initialize(owner)));
    for (name, level, key, boolean) in [
        ("IP_MULTICAST_TTL", 0, 33, false),
        ("IP_MULTICAST_LOOP", 0, 34, true),
        ("SO_RCVBUF", 1, 8, false),
        ("SO_SNDBUF", 1, 7, false),
        ("SO_REUSEADDR", 1, 2, true),
        ("SO_BROADCAST", 1, 6, true),
        ("IP_TOS", 0, 1, false),
    ] {
        let slot = linker.object_constant(option::OPTION_OWNER, name).index;
        let prim = if boolean {
            Primitive::Boolean
        } else {
            Primitive::Int
        };
        code.extend([
            W::LocalGet(1),
            W::GlobalGet(slot),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        if is_set {
            let wrapper = linker.classes.load_builtin(Builtin::Wrapper(prim));
            code.extend([
                W::LocalGet(2),
                W::RefTestNonNull(cast_heap(wrapper)),
                W::I32Eqz,
            ]);
            fail_if(Builtin::IllegalArgumentException, linker, code);
            field(wrapper, 0, 2, code);
            code.push(W::LocalSet(status));
        }
        field(class, CHANNEL_SOCKET, 0, code);
        code.extend([
            cast(sock),
            W::StructGet {
                struct_type_index: sock,
                field_index: SOCKET_FD,
            },
            W::I32Const(level),
            W::I32Const(key),
            if is_set {
                W::LocalGet(status)
            } else {
                W::I32Const(-1)
            },
            W::Call(linker.import(Import::DatagramControl)),
            W::LocalTee(status),
            W::I32Const(0),
            W::I32LtS,
        ]);
        fail_if(Builtin::IOException, linker, code);
        if is_set {
            code.push(W::LocalGet(0));
        } else {
            code.extend([
                W::LocalGet(status),
                W::Call(linker.wrapper_factory(prim)),
            ]);
        }
        code.extend([W::Return, W::End]);
    }
    throw(Builtin::UnsupportedOperationException, linker, code);
    Ok(vec![ValType::I32])
}

fn emit_send<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // params: 0=this, 1=src ByteBuffer, 2=target SocketAddress
    const REM: u32 = 3;
    const BUF: u32 = 4;
    const PACKET: u32 = 5;
    let layout = nio::Layout::load(linker)?;
    let bytes = linker.classes.load("[B")?;
    nonnull(1, linker, code);
    nonnull(2, linker, code);
    check_socket_address(2, linker, code)?;
    check_open(linker, code);
    // If connected, target must equal connected remote address
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            builtin(Kind::Datagram),
            "isConnected",
            "()Z",
            linker,
        )?),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(
            builtin(Kind::Datagram),
            "getRemoteAddress",
            ADDRESS,
            linker,
        )?),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Object,
            "equals",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::I32Eqz,
    ]);
    fail_if(Builtin::IllegalArgumentException, linker, code);
    code.push(W::End);
    field(class, BLOCKING, 0, code);
    code.push(W::If(BlockType::Empty));
    check_interrupted(linker, code)?;
    code.push(W::End);
    layout.remaining(1, code);
    code.extend([
        W::LocalTee(REM),
        W::ArrayNewDefault(bytes),
        W::LocalSet(BUF),
        W::LocalGet(REM),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(BUF),
        W::I32Const(0),
        W::LocalGet(REM),
        W::Call(virtual_call(
            Builtin::Nio(nio::Class::ByteBuffer),
            "get",
            "([BII)Ljava/nio/ByteBuffer;",
            linker,
        )?),
        W::Drop,
        W::End,
    ]);
    let (pkt_cls, pkt_init) = collections::constructor(
        class,
        DATAGRAM_PACKET,
        "([BILjava/net/SocketAddress;)V",
        linker,
    )?;
    code.extend([
        W::StructNewDefault(pkt_cls),
        W::LocalTee(PACKET),
        W::LocalGet(BUF),
        W::LocalGet(REM),
        W::LocalGet(2),
        W::Call(pkt_init),
    ]);
    field(class, CHANNEL_SOCKET, 0, code);
    code.extend([
        W::LocalGet(PACKET),
        W::Call(virtual_call(
            DATAGRAM_SOCKET,
            "send",
            "(Ljava/net/DatagramPacket;)V",
            linker,
        )?),
        W::LocalGet(REM),
    ]);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}

fn emit_receive<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // params: 0=this, 1=dst ByteBuffer
    const REM: u32 = 2;
    const BUF: u32 = 3;
    const PACKET: u32 = 4;
    const OLD_TIMEOUT: u32 = 5;
    const ERR: u32 = 6;
    const COUNT: u32 = 7;
    let layout = nio::Layout::load(linker)?;
    let bytes = linker.classes.load("[B")?;
    nonnull(1, linker, code);
    check_destination(layout, 1, linker, code);
    check_open(linker, code);
    field(class, BLOCKING, 0, code);
    code.push(W::If(BlockType::Empty));
    check_interrupted(linker, code)?;
    code.push(W::End);
    layout.remaining(1, code);
    code.extend([W::LocalTee(REM), W::ArrayNewDefault(bytes), W::LocalSet(BUF)]);
    let (pkt_cls, pkt_init) = collections::constructor(class, DATAGRAM_PACKET, "([BI)V", linker)?;
    code.extend([
        W::StructNewDefault(pkt_cls),
        W::LocalTee(PACKET),
        W::LocalGet(BUF),
        W::LocalGet(REM),
        W::Call(pkt_init),
    ]);
    let get_timeout = virtual_call(DATAGRAM_SOCKET, "getSoTimeout", "()I", linker)?;
    let set_timeout = virtual_call(DATAGRAM_SOCKET, "setSoTimeout", "(I)V", linker)?;
    let recv = virtual_call(
        DATAGRAM_SOCKET,
        "receive",
        "(Ljava/net/DatagramPacket;)V",
        linker,
    )?;
    let timeout_exc = linker
        .classes
        .load_builtin(Builtin::Crypto(crypto::Class::SocketTimeout));
    field(class, CHANNEL_SOCKET, 0, code);
    code.extend([W::Call(get_timeout), W::LocalSet(OLD_TIMEOUT)]);
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    // Set short poll timeout: 1ms if non-blocking, 10ms if blocking
    field(class, CHANNEL_SOCKET, 0, code);
    field(class, BLOCKING, 0, code);
    code.extend([
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(10),
        W::Else,
        W::I32Const(1),
        W::End,
        W::Call(set_timeout),
    ]);
    exceptions::open_catch(code);
    field(class, CHANNEL_SOCKET, 0, code);
    code.extend([W::LocalGet(PACKET), W::Call(recv), W::Br(3)]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(ERR),
        W::RefTestNonNull(cast_heap(timeout_exc)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    // Restore timeout if still open, then check async close or rethrow
    field(class, CLOSED, 0, code);
    code.push(W::If(BlockType::Empty));
    check_interrupted(linker, code)?;
    throw(super::super::builtin(ChannelKind::AsyncClose), linker, code);
    code.push(W::End);
    field(class, CHANNEL_SOCKET, 0, code);
    code.extend([
        W::LocalGet(OLD_TIMEOUT),
        W::Call(set_timeout),
        W::LocalGet(ERR),
        W::Throw(TAG),
        W::End,
    ]);
    // Timed out: if non-blocking, restore timeout and return null
    field(class, BLOCKING, 0, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    field(class, CHANNEL_SOCKET, 0, code);
    code.extend([
        W::LocalGet(OLD_TIMEOUT),
        W::Call(set_timeout),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    // Blocking: yield, check closed/interrupted, loop
    code.push(W::Call(linker.thread_op(Operation::Tick)));
    field(class, CLOSED, 0, code);
    fail_if(super::super::builtin(ChannelKind::AsyncClose), linker, code);
    check_interrupted(linker, code)?;
    code.extend([W::Br(0), W::End, W::End]);
    // Packet received! Restore timeout, copy bytes into dst, return sender address
    field(class, CHANNEL_SOCKET, 0, code);
    code.extend([
        W::LocalGet(OLD_TIMEOUT),
        W::Call(set_timeout),
        W::LocalGet(PACKET),
        W::Call(virtual_call(DATAGRAM_PACKET, "getLength", "()I", linker)?),
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(BUF),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::Call(virtual_call(
            Builtin::Nio(nio::Class::ByteBuffer),
            "put",
            "([BII)Ljava/nio/ByteBuffer;",
            linker,
        )?),
        W::Drop,
        W::End,
        W::LocalGet(PACKET),
        W::Call(virtual_call(
            DATAGRAM_PACKET,
            "getSocketAddress",
            ADDRESS,
            linker,
        )?),
    ]);
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ])
}

fn emit_read<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BEFORE: u32 = 2;
    let layout = nio::Layout::load(linker)?;
    nonnull(1, linker, code);
    check_destination(layout, 1, linker, code);
    check_open(linker, code);
    field(class, CHANNEL_SOCKET, 0, code);
    code.extend([
        W::Call(virtual_call(
            DATAGRAM_SOCKET,
            "isConnected",
            "()Z",
            linker,
        )?),
        W::I32Eqz,
    ]);
    fail_if(builtin(Kind::NotConnected), linker, code);
    layout.get(1, nio::POSITION, code);
    code.extend([
        W::LocalSet(BEFORE),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(
            builtin(Kind::Datagram),
            "receive",
            RECEIVE,
            linker,
        )?),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
    ]);
    layout.get(1, nio::POSITION, code);
    code.extend([W::LocalGet(BEFORE), W::I32Sub, W::End]);
    Ok(vec![ValType::I32])
}

fn emit_write<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    check_open(linker, code);
    field(class, CHANNEL_SOCKET, 0, code);
    code.extend([
        W::Call(virtual_call(
            DATAGRAM_SOCKET,
            "isConnected",
            "()Z",
            linker,
        )?),
        W::I32Eqz,
    ]);
    fail_if(builtin(Kind::NotConnected), linker, code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(0),
        W::Call(virtual_call(
            builtin(Kind::Datagram),
            "getRemoteAddress",
            ADDRESS,
            linker,
        )?),
        W::Call(virtual_call(builtin(Kind::Datagram), "send", SEND, linker)?),
    ]);
    Ok(Vec::new())
}

fn emit_vector<R: Read + Seek>(
    class: u32,
    read: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // params: 0=this, 1=buffers, 2=offset, 3=length
    const END: u32 = 4;
    const INDEX: u32 = 5;
    const ITEM: u32 = 6;
    const TOTAL_REM: u32 = 7;
    const TMP: u32 = 8;
    const COUNT: u32 = 9;
    const CHUNK: u32 = 10;
    const ARR: u32 = 11;
    let array = linker.classes.load("[Ljava/nio/ByteBuffer;")?;
    let bytes = linker.classes.load("[B")?;
    let layout = nio::Layout::load(linker)?;
    vector_bounds(array, linker, code);
    check_open(linker, code);
    field(class, CHANNEL_SOCKET, 0, code);
    code.extend([
        W::Call(virtual_call(
            DATAGRAM_SOCKET,
            "isConnected",
            "()Z",
            linker,
        )?),
        W::I32Eqz,
    ]);
    fail_if(builtin(Kind::NotConnected), linker, code);
    // Validate buffers & compute total remaining bytes for a single UDP datagram.
    code.extend([
        W::LocalGet(2),
        W::LocalGet(3),
        W::I32Add,
        W::LocalSet(END),
        W::LocalGet(2),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(END),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(ITEM),
    ]);
    nonnull(ITEM, linker, code);
    if read {
        check_destination(layout, ITEM, linker, code);
    }
    layout.remaining(ITEM, code);
    code.extend([
        W::LocalGet(TOTAL_REM),
        W::I32Add,
        W::LocalSet(TOTAL_REM),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    let wrap = linker.call(
        class,
        &MethodRef {
            class: "java/nio/ByteBuffer".into(),
            name: "wrap".into(),
            descriptor: "([B)Ljava/nio/ByteBuffer;".into(),
        },
        false,
    )?;
    let buf_get = virtual_call(
        Builtin::Nio(nio::Class::ByteBuffer),
        "get",
        "([BII)Ljava/nio/ByteBuffer;",
        linker,
    )?;
    let buf_put = virtual_call(
        Builtin::Nio(nio::Class::ByteBuffer),
        "put",
        "([BII)Ljava/nio/ByteBuffer;",
        linker,
    )?;
    code.extend([
        W::LocalGet(TOTAL_REM),
        W::ArrayNewDefault(bytes),
        W::LocalTee(ARR),
        W::Call(wrap),
        W::LocalSet(TMP),
    ]);
    if read {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(TMP),
            W::Call(virtual_call(
                builtin(Kind::Datagram),
                "read",
                BYTES,
                linker,
            )?),
            W::LocalTee(COUNT),
            W::I32Const(0),
            W::I32LeS,
            W::If(BlockType::Empty),
            W::LocalGet(COUNT),
            W::I64ExtendI32S,
            W::Return,
            W::End,
            // Scatter ARR[0..COUNT] across buffers[offset..end]
            W::I32Const(0),
            W::LocalSet(TOTAL_REM), // reuse as cursor in ARR
            W::LocalGet(2),
            W::LocalSet(INDEX),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
            W::LocalGet(END),
            W::I32Eq,
            W::LocalGet(TOTAL_REM),
            W::LocalGet(COUNT),
            W::I32GeS,
            W::I32Or,
            W::BrIf(1),
            W::LocalGet(1),
            cast(array),
            W::LocalGet(INDEX),
            W::ArrayGet(array),
            W::LocalSet(ITEM),
        ]);
        layout.remaining(ITEM, code);
        code.extend([
            W::LocalTee(CHUNK),
            W::LocalGet(COUNT),
            W::LocalGet(TOTAL_REM),
            W::I32Sub,
            W::LocalGet(CHUNK),
            W::LocalGet(COUNT),
            W::LocalGet(TOTAL_REM),
            W::I32Sub,
            W::I32LtS,
            W::Select,
            W::LocalTee(CHUNK),
            W::I32Const(0),
            W::I32GtS,
            W::If(BlockType::Empty),
            W::LocalGet(ITEM),
            W::LocalGet(ARR),
            W::LocalGet(TOTAL_REM),
            W::LocalGet(CHUNK),
            W::Call(buf_put),
            W::Drop,
            W::LocalGet(TOTAL_REM),
            W::LocalGet(CHUNK),
            W::I32Add,
            W::LocalSet(TOTAL_REM),
            W::End,
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(COUNT),
            W::I64ExtendI32S,
        ]);
    } else {
        // Gather buffers[offset..end] into ARR[0..TOTAL_REM]
        code.extend([
            W::I32Const(0),
            W::LocalSet(COUNT), // reuse as cursor
            W::LocalGet(2),
            W::LocalSet(INDEX),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
            W::LocalGet(END),
            W::I32Eq,
            W::BrIf(1),
            W::LocalGet(1),
            cast(array),
            W::LocalGet(INDEX),
            W::ArrayGet(array),
            W::LocalSet(ITEM),
        ]);
        layout.remaining(ITEM, code);
        code.extend([
            W::LocalTee(CHUNK),
            W::I32Const(0),
            W::I32GtS,
            W::If(BlockType::Empty),
            W::LocalGet(ITEM),
            W::LocalGet(ARR),
            W::LocalGet(COUNT),
            W::LocalGet(CHUNK),
            W::Call(buf_get),
            W::Drop,
            W::LocalGet(COUNT),
            W::LocalGet(CHUNK),
            W::I32Add,
            W::LocalSet(COUNT),
            W::End,
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(0),
            W::LocalGet(TMP),
            W::Call(virtual_call(
                builtin(Kind::Datagram),
                "write",
                BYTES,
                linker,
            )?),
            W::I64ExtendI32S,
        ]);
    }
    Ok(vec![
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

fn emit_join<R: Read + Seek>(
    class: u32,
    with_source: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // params: 0=this, 1=group, 2=interf, [3=source]
    nonnull(1, linker, code);
    nonnull(2, linker, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            INET_ADDRESS,
            "isMulticastAddress",
            "()Z",
            linker,
        )?),
        W::I32Eqz,
    ]);
    fail_if(Builtin::IllegalArgumentException, linker, code);
    if with_source {
        nonnull(3, linker, code);
        code.extend([
            W::LocalGet(3),
            W::Call(virtual_call(
                INET_ADDRESS,
                "isMulticastAddress",
                "()Z",
                linker,
            )?),
        ]);
        fail_if(Builtin::IllegalArgumentException, linker, code);
    }
    check_open(linker, code);
    let sock = linker.classes.load_builtin(DATAGRAM_SOCKET);
    field(class, CHANNEL_SOCKET, 0, code);
    code.extend([
        cast(sock),
        W::StructGet {
            struct_type_index: sock,
            field_index: SOCKET_FD,
        },
        W::I32Const(2), // join
        W::LocalGet(1),
        W::Call(virtual_call(INET_ADDRESS, "getAddress", "()[B", linker)?),
        W::RefCastNullable(ARRAY_HEAP),
        W::LocalGet(2),
        W::Call(virtual_call(NETWORK_INTERFACE, "getIndex", "()I", linker)?),
        W::Call(linker.import(Import::DatagramEndpoint)),
    ]);
    fail_if(Builtin::IOException, linker, code);
    let key = linker.builtin_instance(builtin(Kind::NativeMembershipKey));
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        if with_source {
            W::LocalGet(3)
        } else {
            W::RefNull(NULL_REF)
        },
        W::I32Const(1),
        W::RefNull(NULL_REF),
        W::StructNew(key),
    ]);
    Ok(Vec::new())
}

fn emit_key_drop<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let key = linker
        .classes
        .load_builtin(builtin(Kind::NativeMembershipKey));
    let ch = linker.classes.load_builtin(builtin(Kind::NativeDatagram));
    let sock = linker.classes.load_builtin(DATAGRAM_SOCKET);
    field(key, MK_VALID, 0, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(key),
        W::I32Const(0),
        W::StructSet {
            struct_type_index: key,
            field_index: MK_VALID,
        },
    ]);
    field(key, MK_CHANNEL, 0, code);
    code.extend([
        cast(ch),
        W::StructGet {
            struct_type_index: ch,
            field_index: CHANNEL_SOCKET,
        },
        cast(sock),
        W::StructGet {
            struct_type_index: sock,
            field_index: SOCKET_FD,
        },
        W::I32Const(3), // leave
    ]);
    field(key, MK_GROUP, 0, code);
    code.extend([
        W::Call(virtual_call(INET_ADDRESS, "getAddress", "()[B", linker)?),
        W::RefCastNullable(ARRAY_HEAP),
    ]);
    field(key, MK_INTERF, 0, code);
    code.extend([
        W::Call(virtual_call(NETWORK_INTERFACE, "getIndex", "()I", linker)?),
        W::Call(linker.import(Import::DatagramEndpoint)),
        W::Drop,
        W::End,
    ]);
    Ok(Vec::new())
}

fn emit_key_block<R: Read + Seek>(
    block: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SET: u32 = 2;
    let key = linker
        .classes
        .load_builtin(builtin(Kind::NativeMembershipKey));
    field(key, MK_SOURCE, 0, code);
    code.extend([W::RefIsNull, W::I32Eqz]);
    fail_if(Builtin::IllegalStateException, linker, code);
    nonnull(1, linker, code);
    if block {
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(
                INET_ADDRESS,
                "isMulticastAddress",
                "()Z",
                linker,
            )?),
        ]);
        fail_if(Builtin::IllegalArgumentException, linker, code);
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                builtin(Kind::MembershipKey),
                "isValid",
                "()Z",
                linker,
            )?),
            W::I32Eqz,
        ]);
        fail_if(Builtin::IllegalStateException, linker, code);
        field(key, MK_BLOCKED, 0, code);
        code.extend([W::LocalTee(SET), W::RefIsNull, W::If(BlockType::Empty)]);
        let (hs, init) = collections::constructor(
            key,
            Builtin::Collections(collections::Class::HashSet),
            "()V",
            linker,
        )?;
        code.extend([
            W::StructNewDefault(hs),
            W::LocalTee(SET),
            W::Call(init),
            W::LocalGet(0),
            cast(key),
            W::LocalGet(SET),
            W::StructSet {
                struct_type_index: key,
                field_index: MK_BLOCKED,
            },
            W::End,
            W::LocalGet(SET),
            W::LocalGet(1),
            W::Call(virtual_call(
                Builtin::Collections(collections::Class::Set),
                "add",
                "(Ljava/lang/Object;)Z",
                linker,
            )?),
            W::Drop,
            W::LocalGet(0),
        ]);
    } else {
        field(key, MK_BLOCKED, 0, code);
        code.extend([W::LocalTee(SET), W::RefIsNull]);
        fail_if(Builtin::IllegalStateException, linker, code);
        code.extend([
            W::LocalGet(SET),
            W::LocalGet(1),
            W::Call(virtual_call(
                Builtin::Collections(collections::Class::Set),
                "remove",
                "(Ljava/lang/Object;)Z",
                linker,
            )?),
            W::I32Eqz,
        ]);
        fail_if(Builtin::IllegalStateException, linker, code);
        code.push(W::LocalGet(0));
    }
    Ok(vec![PAYLOAD])
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    if owner == Kind::Multicast.name() {
        return matches!(
            (name, descriptor),
            ("close", "()V") | ("join", JOIN_TWO | JOIN_THREE)
        )
        .then_some(&["java/io/IOException"]);
    }
    if owner == Kind::MembershipKey.name() {
        return (name == "block" && descriptor == BLOCK_KEY).then_some(&["java/io/IOException"]);
    }
    if owner == Kind::Datagram.name() {
        return matches!(
            (name, descriptor),
            ("open", DATAGRAM_RESULT | OPEN_FAMILY)
                | ("bind", DATAGRAM_BIND | NETWORK_ARG)
                | ("setOption", DATAGRAM_OPTION | NETWORK_OPTION)
                | ("connect", DATAGRAM_BIND)
                | ("disconnect", DATAGRAM_RESULT)
                | ("getRemoteAddress" | "getLocalAddress", ADDRESS)
                | ("receive", RECEIVE)
                | ("send", SEND)
                | ("read" | "write", BYTES | VECTOR | FULL_VECTOR)
        )
        .then_some(&["java/io/IOException"]);
    }
    None
}
