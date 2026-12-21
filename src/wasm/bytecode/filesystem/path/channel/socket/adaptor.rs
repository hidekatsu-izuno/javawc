//! Classic socket views over the same TCP channels and descriptors.

pub(super) mod stream;

use super::{
    ADDRESS, BLOCKING, BOUND, CLOSED, CONNECTED, FLAGS, INPUT_SHUT, Kind, LOCAL_ADDRESS,
    OUTPUT_SHUT, REMOTE_ADDRESS, STATE, builtin, endpoint_from_host, fail_if, field, store,
    virtual_call,
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{Import, nio_socket as options},
        bytecode::{
            Body, crypto,
            documents::cast,
            exceptions::{Builtin, PAYLOAD},
            filesystem::path::{Class, channel::Kind as ChannelKind},
            link::{Linker, NULL_REF},
        },
        datagram_address::OPTION_FAILED,
    },
};

use super::Kind::{ClientAdaptor, ListenerAdaptor, Native, NativeServer, Server, Socket};

const CLASSIC: &str = "()Ljava/net/Socket;";
const CLASSIC_SERVER: &str = "()Ljava/net/ServerSocket;";
const BYTE_CHANNEL: &str = "()Ljava/nio/channels/SocketChannel;";
const LISTENER_CHANNEL: &str = "()Ljava/nio/channels/ServerSocketChannel;";
const INET: &str = "()Ljava/net/InetAddress;";
const BIND: &str = "(Ljava/net/SocketAddress;)V";
const BIND_LIMIT: &str = "(Ljava/net/SocketAddress;I)V";
const SERVER_BIND: &str = "(Ljava/net/SocketAddress;I)Ljava/nio/channels/ServerSocketChannel;";
const BLOCK_CONNECT: &str = "(Ljava/net/SocketAddress;J)V";
const BLOCK_ACCEPT: &str = "(J)Ljava/nio/channels/SocketChannel;";
const IN: &str = "()Ljava/io/InputStream;";
const OUT: &str = "()Ljava/io/OutputStream;";
const CLIENT_OWNER: u32 = 3;
const SERVER_OWNER: u32 = 1;
const CLIENT_VIEW: u32 = 10;
const SERVER_VIEW: u32 = 8;
const SERVER_LOCAL: u32 = 7;
const SERVER_FLAGS: u32 = 6;
const INPUT_CACHE: u32 = 1;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Status {
    Open,
    Bound,
    Connected,
    InputShut,
    OutputShut,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Address {
    Socket,
    Inet,
    Port,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    View(bool),
    Channel(bool),
    Status(bool, Status),
    Endpoint {
        listener: bool,
        local: bool,
        value: Address,
    },
    Close(bool),
    Bind(bool, bool),
    Connect(bool),
    Accept,
    Timeout(bool, bool),
    SocketOption(bool, i32, bool),
    HalfClose(bool),
    OpenStream(bool),
    Stream(stream::Method),
}

impl Method {
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| stream::Method::operation(class, name, descriptor).map(Self::Stream))
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class).chain(stream::Method::operation_signatures(class))
    }

    runtime_methods! {
        class, name, descriptor => Self;
        (Class::Channel(ChannelKind::Socket(Socket)), "socket", CLASSIC) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Server)), "socket", CLASSIC_SERVER) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Native)), "socket", CLASSIC) => Self::View(false),
        (Class::Channel(ChannelKind::Socket(NativeServer)), "socket", CLASSIC_SERVER) => Self::View(true),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "getChannel", BYTE_CHANNEL) => Self::Channel(false),
        (Class::Channel(ChannelKind::Socket(ListenerAdaptor)), "getChannel", LISTENER_CHANNEL) => Self::Channel(true),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "isClosed", "()Z") => Self::Status(false, Status::Open),
        (Class::Channel(ChannelKind::Socket(ListenerAdaptor)), "isClosed", "()Z") => Self::Status(true, Status::Open),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "isBound", "()Z") => Self::Status(false, Status::Bound),
        (Class::Channel(ChannelKind::Socket(ListenerAdaptor)), "isBound", "()Z") => Self::Status(true, Status::Bound),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "isConnected", "()Z") => Self::Status(false, Status::Connected),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "isInputShutdown", "()Z") => Self::Status(false, Status::InputShut),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "isOutputShutdown", "()Z") => Self::Status(false, Status::OutputShut),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "getInetAddress" | "getLocalAddress", INET) => Self::Endpoint { listener: false, local: name == "getLocalAddress", value: Address::Inet },
        (Class::Channel(ChannelKind::Socket(ListenerAdaptor)), "getInetAddress", INET) => Self::Endpoint { listener: true, local: true, value: Address::Inet },
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "getRemoteSocketAddress" | "getLocalSocketAddress", ADDRESS) => Self::Endpoint { listener: false, local: name == "getLocalSocketAddress", value: Address::Socket },
        (Class::Channel(ChannelKind::Socket(ListenerAdaptor)), "getLocalSocketAddress", ADDRESS) => Self::Endpoint { listener: true, local: true, value: Address::Socket },
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "getPort" | "getLocalPort", "()I") => Self::Endpoint { listener: false, local: name == "getLocalPort", value: Address::Port },
        (Class::Channel(ChannelKind::Socket(ListenerAdaptor)), "getLocalPort", "()I") => Self::Endpoint { listener: true, local: true, value: Address::Port },
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "close", "()V") => Self::Close(false),
        (Class::Channel(ChannelKind::Socket(ListenerAdaptor)), "close", "()V") => Self::Close(true),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "bind", BIND) => Self::Bind(false, false),
        (Class::Channel(ChannelKind::Socket(ListenerAdaptor)), "bind", BIND | BIND_LIMIT) => Self::Bind(true, descriptor == BIND_LIMIT),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "connect", BIND | BIND_LIMIT) => Self::Connect(descriptor == BIND_LIMIT),
        (Class::Channel(ChannelKind::Socket(ListenerAdaptor)), "accept", CLASSIC) => Self::Accept,
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "getSoTimeout", "()I") => Self::Timeout(false, false),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "setSoTimeout", "(I)V") => Self::Timeout(false, true),
        (Class::Channel(ChannelKind::Socket(ListenerAdaptor)), "getSoTimeout", "()I") => Self::Timeout(true, false),
        (Class::Channel(ChannelKind::Socket(ListenerAdaptor)), "setSoTimeout", "(I)V") => Self::Timeout(true, true),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor | ListenerAdaptor)), "getReceiveBufferSize", "()I") => Self::SocketOption(class == Class::Channel(ChannelKind::Socket(ListenerAdaptor)), options::RECEIVE_BUFFER, false),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor | ListenerAdaptor)), "setReceiveBufferSize", "(I)V") => Self::SocketOption(class == Class::Channel(ChannelKind::Socket(ListenerAdaptor)), options::RECEIVE_BUFFER, true),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "getSendBufferSize", "()I") => Self::SocketOption(false, options::SEND_BUFFER, false),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "setSendBufferSize", "(I)V") => Self::SocketOption(false, options::SEND_BUFFER, true),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "getKeepAlive", "()Z") => Self::SocketOption(false, options::KEEP_ALIVE, false),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "setKeepAlive", "(Z)V") => Self::SocketOption(false, options::KEEP_ALIVE, true),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "shutdownInput" | "shutdownOutput", "()V") => Self::HalfClose(name == "shutdownInput"),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "getInputStream", IN) => Self::OpenStream(true),
        (Class::Channel(ChannelKind::Socket(ClientAdaptor)), "getOutputStream", OUT) => Self::OpenStream(false),
    }

    pub(super) fn access(self) -> u16 {
        use crate::java::classfile::{ABSTRACT, PUBLIC};
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Stream(method) => method.access(),
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        if let Self::Stream(method) = self {
            return method.emit(linker, code);
        }
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                vec![]
            }
            Self::View(server) => view(server, linker, &mut code)?,
            Self::Channel(server) => {
                channel(server, linker, &mut code);
                vec![]
            }
            Self::Status(server, status) => {
                state(server, status, linker, &mut code);
                vec![]
            }
            Self::Endpoint {
                listener,
                local,
                value,
            } => endpoint(listener, local, value, linker, &mut code)?,
            Self::Close(server) => {
                channel(server, linker, &mut code);
                code.push(W::Call(close_method(linker)?));
                vec![]
            }
            Self::Bind(server, backlog) => bind(server, backlog, linker, &mut code)?,
            Self::Connect(timeout) => connect(timeout, linker, &mut code)?,
            Self::Accept => accept(linker, &mut code)?,
            Self::Timeout(server, set) => {
                let class = adaptor(server, linker);
                let timeout = owner(server) + 1;
                if linker.classes.target_release() >= 17 {
                    state(server, Status::Open, linker, &mut code);
                    socket_error("Socket is closed", linker, &mut code);
                }
                if set {
                    code.extend([W::LocalGet(1), W::I32Const(0), W::I32LtS]);
                    fail_if(Builtin::IllegalArgumentException, linker, &mut code);
                    store(class, timeout, W::LocalGet(1), &mut code);
                } else {
                    field(class, timeout, 0, &mut code);
                }
                vec![]
            }
            Self::SocketOption(server, key, set) => {
                let status = if set { 2 } else { 1 };
                if set && key != options::KEEP_ALIVE {
                    code.extend([W::LocalGet(1), W::I32Const(0), W::I32LeS]);
                    fail_if(Builtin::IllegalArgumentException, linker, &mut code);
                }
                check_live(server, linker, &mut code);
                get_from_channel(server, super::FD, linker, &mut code);
                code.extend([
                    W::I32Const(key),
                    W::I32Const(i32::from(set)),
                    if set { W::LocalGet(1) } else { W::I32Const(0) },
                    W::Call(linker.import(Import::NioSocketOption)),
                    W::LocalTee(status),
                    W::I64Const(OPTION_FAILED),
                    W::I64Eq,
                ]);
                socket_error("Socket option unavailable", linker, &mut code);
                if !set {
                    code.extend([W::LocalGet(status), W::I32WrapI64]);
                }
                vec![ValType::I64]
            }
            Self::HalfClose(read) => {
                check_live(false, linker, &mut code);
                state(false, Status::Connected, linker, &mut code);
                code.push(W::I32Eqz);
                socket_error("Socket is not connected", linker, &mut code);
                state(
                    false,
                    if read {
                        Status::InputShut
                    } else {
                        Status::OutputShut
                    },
                    linker,
                    &mut code,
                );
                socket_error(
                    if read {
                        "Socket input is already shutdown"
                    } else {
                        "Socket output is already shutdown"
                    },
                    linker,
                    &mut code,
                );
                channel(false, linker, &mut code);
                code.extend([
                    W::Call(virtual_call(
                        builtin(Socket),
                        if read {
                            "shutdownInput"
                        } else {
                            "shutdownOutput"
                        },
                        BYTE_CHANNEL,
                        linker,
                    )?),
                    W::Drop,
                ]);
                vec![]
            }
            Self::OpenStream(input) => open_stream(input, linker, &mut code)?,
            Self::Stream(_) => unreachable!("socket streams are emitted separately"),
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn adaptor<R: Read + Seek>(server: bool, linker: &mut Linker<R>) -> u32 {
    linker.classes.load_builtin(builtin(if server {
        ListenerAdaptor
    } else {
        ClientAdaptor
    }))
}

fn native<R: Read + Seek>(server: bool, linker: &mut Linker<R>) -> u32 {
    linker
        .classes
        .load_builtin(builtin(if server { NativeServer } else { Native }))
}

fn owner(server: bool) -> u32 {
    if server { SERVER_OWNER } else { CLIENT_OWNER }
}

pub(super) fn channel<R: Read + Seek>(
    server: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(adaptor(server, linker), owner(server), 0, code);
}

fn view<R: Read + Seek>(
    server: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let native = native(server, linker);
    let class = adaptor(server, linker);
    let index = if server { SERVER_VIEW } else { CLIENT_VIEW };
    field(native, index, 0, code);
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
    ]);
    linker.reflect_allocate(class)?;
    code.push(W::RefNull(RefType::EXTERNREF.heap_type));
    if !server {
        code.extend([W::RefNull(NULL_REF), W::RefNull(NULL_REF)]);
    }
    code.extend([
        W::LocalGet(0),
        W::I32Const(0),
        W::StructNew(class),
        W::LocalSet(1),
    ]);
    store(native, index, W::LocalGet(1), code);
    code.push(W::LocalGet(1));
    Ok(vec![PAYLOAD])
}

pub(super) fn close_method<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(
        super::super::builtin(ChannelKind::AbstractInterruptible),
        "close",
        "()V",
        linker,
    )
}

fn get_from_channel<R: Read + Seek>(
    server: bool,
    slot: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let channel_class = native(server, linker);
    channel(server, linker, code);
    code.extend([
        cast(channel_class),
        W::StructGet {
            struct_type_index: channel_class,
            field_index: slot,
        },
    ]);
}

fn state<R: Read + Seek>(
    server: bool,
    status: Status,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    match status {
        Status::Open => get_from_channel(server, CLOSED, linker, code),
        Status::Bound => {
            get_from_channel(
                server,
                if server { SERVER_FLAGS } else { FLAGS },
                linker,
                code,
            );
            code.extend([W::I32Const(BOUND), W::I32And]);
            if !server {
                get_from_channel(false, STATE, linker, code);
                code.extend([W::I32Const(CONNECTED), W::I32Eq, W::I32Or]);
            }
            get_from_channel(
                server,
                if server { SERVER_LOCAL } else { LOCAL_ADDRESS },
                linker,
                code,
            );
            code.extend([W::RefIsNull, W::I32Eqz, W::I32Or]);
        }
        Status::Connected => {
            get_from_channel(false, STATE, linker, code);
            code.extend([W::I32Const(CONNECTED), W::I32Eq]);
        }
        Status::InputShut | Status::OutputShut => {
            get_from_channel(false, FLAGS, linker, code);
            code.extend([
                W::I32Const(if matches!(status, Status::InputShut) {
                    INPUT_SHUT
                } else {
                    OUTPUT_SHUT
                }),
                W::I32And,
                W::I32Eqz,
                W::I32Eqz,
            ]);
        }
    }
}

fn check_live<R: Read + Seek>(server: bool, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    state(server, Status::Open, linker, code);
    socket_error("Socket is closed", linker, code);
}

pub(super) fn socket_error<R: Read + Seek>(
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    super::output::throw_message(
        Builtin::Crypto(crypto::Class::SocketException),
        message,
        linker,
        code,
    );
    code.push(W::End);
}

fn endpoint<R: Read + Seek>(
    server: bool,
    local: bool,
    value: Address,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let channel_type = builtin(if server { Server } else { Socket });
    let index = if server {
        SERVER_LOCAL
    } else if local {
        LOCAL_ADDRESS
    } else {
        REMOTE_ADDRESS
    };
    if !server && !local && linker.classes.target_release() <= 11 {
        state(false, Status::Connected, linker, code);
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        missing_endpoint(false, false, value, linker, code)?;
        code.extend([W::Return, W::End]);
    }
    if local && !server && matches!(value, Address::Inet) {
        state(false, Status::Open, linker, code);
        code.extend([W::If(BlockType::Empty)]);
        missing_endpoint(false, true, value, linker, code)?;
        code.extend([W::Return, W::End]);
    }
    if local {
        state(server, Status::Open, linker, code);
        code.push(W::If(BlockType::Result(PAYLOAD)));
        get_from_channel(server, index, linker, code);
        code.push(W::Else);
        channel(server, linker, code);
        code.extend([
            W::Call(virtual_call(
                channel_type,
                "getLocalAddress",
                ADDRESS,
                linker,
            )?),
            W::End,
        ]);
    } else {
        get_from_channel(false, index, linker, code);
    }
    if matches!(value, Address::Socket) {
        return Ok(vec![]);
    }
    code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
    missing_endpoint(server, local, value, linker, code)?;
    code.extend([W::Return, W::End]);
    let address_class = linker
        .classes
        .load_builtin(Builtin::Crypto(crypto::Class::InetSocketAddress));
    field(
        address_class,
        if matches!(value, Address::Port) { 1 } else { 2 },
        1,
        code,
    );
    Ok(vec![PAYLOAD])
}

fn missing_endpoint<R: Read + Seek>(
    server: bool,
    local: bool,
    value: Address,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    match value {
        Address::Port => code.push(W::I32Const(if local { -1 } else { 0 })),
        Address::Inet if local && !server => {
            let bytes = linker.classes.load("[B")?;
            let factory = MethodRef {
                class: "java/net/InetAddress".into(),
                name: "getByAddress".into(),
                descriptor: "([B)Ljava/net/InetAddress;".into(),
            };
            code.extend([
                W::I32Const(4),
                W::ArrayNewDefault(bytes),
                W::Call(linker.call(0, &factory, false)?),
            ]);
        }
        _ => code.push(W::RefNull(NULL_REF)),
    }
    Ok(())
}

pub(super) fn cache_on_close<R: Read + Seek>(
    class: u32,
    server: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let local = if server { SERVER_LOCAL } else { LOCAL_ADDRESS };
    field(class, local, 0, code);
    code.push(W::RefIsNull);
    field(class, if server { SERVER_FLAGS } else { FLAGS }, 0, code);
    code.extend([W::I32Const(BOUND), W::I32And]);
    if !server {
        field(class, STATE, 0, code);
        code.extend([W::I32Const(CONNECTED), W::I32Eq, W::I32Or]);
    }
    code.extend([W::I32And, W::If(BlockType::Empty)]);
    field(class, super::FD, 0, code);
    code.push(W::LocalSet(4));
    endpoint_from_host(
        class,
        W::LocalGet(4),
        Import::NioSocketEndpoint,
        [1, 2, 3],
        linker,
        code,
    )?;
    store(class, local, W::LocalGet(3), code);
    code.push(W::End);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, ValType::I32])
}

fn bind<R: Read + Seek>(
    server: bool,
    backlog: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check_live(server, linker, code);
    state(server, Status::Bound, linker, code);
    socket_error("Already bound", linker, code);
    channel(server, linker, code);
    code.push(W::LocalGet(1));
    let target = if server {
        code.push(if backlog {
            W::LocalGet(2)
        } else {
            W::I32Const(50)
        });
        virtual_call(builtin(Server), "bind", SERVER_BIND, linker)?
    } else {
        virtual_call(builtin(Socket), "bind", super::SOCKET_ARG, linker)?
    };
    code.extend([W::Call(target), W::Drop]);
    Ok(vec![])
}

fn connect<R: Read + Seek>(
    timed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([W::LocalGet(1), W::RefIsNull]);
    fail_if(Builtin::IllegalArgumentException, linker, code);
    if timed {
        code.extend([W::LocalGet(2), W::I32Const(0), W::I32LtS]);
        fail_if(Builtin::IllegalArgumentException, linker, code);
    }
    check_live(false, linker, code);
    state(false, Status::Connected, linker, code);
    socket_error("Already connected", linker, code);
    let class = linker
        .classes
        .load_builtin(Builtin::Crypto(crypto::Class::InetSocketAddress));
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(super::cast_heap(class)),
        W::I32Eqz,
    ]);
    fail_if(Builtin::IllegalArgumentException, linker, code);
    field(class, 2, 1, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    channel(false, linker, code);
    code.push(W::Call(close_method(linker)?));
    super::super::throw(
        Builtin::Crypto(crypto::Class::UnknownHostException),
        linker,
        code,
    );
    code.push(W::End);
    channel(false, linker, code);
    code.push(W::LocalGet(1));
    if timed {
        code.extend([
            W::LocalGet(2),
            W::I64ExtendI32S,
            W::I64Const(1_000_000),
            W::I64Mul,
        ]);
    } else {
        code.push(W::I64Const(0));
    }
    code.push(W::Call(internal(
        false,
        "blockingConnect",
        BLOCK_CONNECT,
        linker,
    )?));
    Ok(vec![])
}

fn accept<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check_live(true, linker, code);
    state(true, Status::Bound, linker, code);
    code.push(W::I32Eqz);
    if linker.classes.target_release() == 8 {
        fail_if(builtin(Kind::IllegalBlocking), linker, code);
    } else {
        socket_error("Socket is not bound yet", linker, code);
    }
    field(adaptor(true, linker), SERVER_OWNER + 1, 0, code);
    code.extend([W::LocalTee(1), W::If(BlockType::Result(PAYLOAD))]);
    channel(true, linker, code);
    code.extend([
        W::LocalGet(1),
        W::I64ExtendI32S,
        W::I64Const(1_000_000),
        W::I64Mul,
        W::Call(internal(true, "blockingAccept", BLOCK_ACCEPT, linker)?),
        W::Else,
    ]);
    channel(true, linker, code);
    code.extend([
        W::Call(virtual_call(
            builtin(Server),
            "accept",
            BYTE_CHANNEL,
            linker,
        )?),
        W::End,
        W::LocalTee(2),
        W::RefIsNull,
    ]);
    fail_if(builtin(Kind::IllegalBlocking), linker, code);
    code.extend([
        W::LocalGet(2),
        W::Call(virtual_call(builtin(Socket), "socket", CLASSIC, linker)?),
    ]);
    Ok(vec![ValType::I32, PAYLOAD])
}

pub(super) fn internal<R: Read + Seek>(
    server: bool,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let owner = adaptor(server, linker);
    let reference = MethodRef {
        class: builtin(if server { NativeServer } else { Native })
            .name()
            .into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(owner, &reference, false)?.0)
}

fn open_stream<R: Read + Seek>(
    input: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check_live(false, linker, code);
    state(false, Status::Connected, linker, code);
    code.push(W::I32Eqz);
    socket_error("Socket is not connected", linker, code);
    state(
        false,
        if input {
            Status::InputShut
        } else {
            Status::OutputShut
        },
        linker,
        code,
    );
    socket_error(
        if input {
            "Socket input is shutdown"
        } else {
            "Socket output is shutdown"
        },
        linker,
        code,
    );
    let adaptor = adaptor(false, linker);
    let legacy_cache = input && linker.classes.target_release() <= 11;
    if legacy_cache {
        field(adaptor, INPUT_CACHE, 0, code);
        code.extend([
            W::LocalTee(1),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Return,
            W::End,
        ]);
    }
    let stream = linker.builtin_instance(builtin(if input {
        Kind::AdaptorInput
    } else {
        Kind::AdaptorOutput
    }));
    code.extend([W::LocalGet(0), W::StructNew(stream)]);
    if legacy_cache {
        code.push(W::LocalSet(1));
        store(adaptor, INPUT_CACHE, W::LocalGet(1), code);
        code.push(W::LocalGet(1));
    }
    Ok(if legacy_cache { vec![PAYLOAD] } else { vec![] })
}

pub(super) fn require_blocking<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, BLOCKING, 0, code);
    code.push(W::I32Eqz);
    fail_if(builtin(Kind::IllegalBlocking), linker, code);
}

pub(super) fn deadline<R: Read + Seek>(
    nanos: u32,
    dest: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(nanos),
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::Else,
        W::I32Const(1),
        W::Call(linker.import(Import::SystemTime)),
        W::LocalGet(nanos),
        W::I64Add,
        W::LocalSet(dest),
        W::End,
    ]);
}

pub(super) fn expired<R: Read + Seek>(
    deadline: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(deadline),
        W::I64Eqz,
        W::I32Eqz,
        W::LocalGet(deadline),
        W::I32Const(1),
        W::Call(linker.import(Import::SystemTime)),
        W::I64LeS,
        W::I32And,
    ]);
}

pub(super) fn timeout_error<R: Read + Seek>(
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    super::output::throw_message(
        Builtin::Crypto(crypto::Class::SocketTimeout),
        message,
        linker,
        code,
    );
}

pub(super) fn stream_owner<R: Read + Seek>(
    class: u32,
    timeout: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalGet(0));
    let adaptor = adaptor(false, linker);
    code.extend([
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index: 0,
        },
        cast(adaptor),
        W::StructGet {
            struct_type_index: adaptor,
            field_index: CLIENT_OWNER + u32::from(timeout),
        },
    ]);
}
