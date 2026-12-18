//! Datagram sockets keep address snapshots after close, with live I/O in Datagrams.
mod custom;
use super::{
    Class,
    Class::{DatagramSocket, MulticastSocket},
    datagram_packet as packet,
    emit::{assign, cast, get, nonnull},
};
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        arrays::ARRAY_HEAP,
        collections,
        crypto::Class as Net,
        documents::{self, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        instant::static_call,
        link::{Linker, NULL_REF},
    },
    datagram_address as abi,
};
use ValType::I32;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};
const FD: u32 = 0;
const LOCAL: u32 = 1;
const PORT: u32 = 2;
const PEER: u32 = 3;
const REMOTE: u32 = 4;
const TIMEOUT: u32 = 5;
const INTERFACE: u32 = 6;
const INTERFACE_ADDRESS: u32 = 7;
const NETWORK: Builtin = Builtin::Http(Class::NetworkInterface);
pub(super) const FIELDS: &[ValType] = &[
    I32, PAYLOAD, I32, PAYLOAD, I32, I32, PAYLOAD, PAYLOAD, PAYLOAD, I32, I32,
];
const SOCKET: Builtin = Builtin::Http(DatagramSocket);
const INET: Builtin = Builtin::Http(Class::InetAddress);
const ISA: Builtin = Builtin::Crypto(Net::InetSocketAddress);
const ERROR: Builtin = Builtin::Crypto(Net::SocketException);
const ARG: Builtin = Builtin::IllegalArgumentException;
const BIND: &str = "(Ljava/net/SocketAddress;)V";
const GROUP: &str = "(Ljava/net/SocketAddress;Ljava/net/NetworkInterface;)V";
const ADDRESS: &str = "()Ljava/net/InetAddress;";
const SEND: &str = "(Ljava/net/DatagramPacket;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Direct,
    Factory,
    Init(bool, u32),
    Endpoint(bool, bool),
    Disconnect,
    Close,
    Closed,
    Connected,
    Bound,
    Address(bool),
    Port(bool),
    Socket(bool),
    Channel,
    Transfer(bool),
    SendWithTtl,
    Option(i32, i32, bool),
    Group(bool, bool, bool),
    Timeout(bool),
    Options(Option<bool>),
    Interface(bool, bool),
}
impl Method {
    runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Self;
    (DatagramSocket,"<init>","(Ljava/net/DatagramSocketImpl;)V")=>Self::Direct,
    (DatagramSocket,"setDatagramSocketImplFactory","(Ljava/net/DatagramSocketImplFactory;)V")=>Self::Factory,
    (DatagramSocket|MulticastSocket,"<init>","()V")=>Self::Init(class==MulticastSocket,0),
    (DatagramSocket|MulticastSocket,"<init>","(I)V")=>Self::Init(class==MulticastSocket,1),
    (DatagramSocket,"<init>","(ILjava/net/InetAddress;)V")=>Self::Init(false,2),
    (DatagramSocket|MulticastSocket,"<init>",BIND)=>Self::Init(class==MulticastSocket,3),
    (DatagramSocket,"bind"|"connect",BIND)=>Self::Endpoint(name=="connect",false),
    (DatagramSocket,"connect","(Ljava/net/InetAddress;I)V")=>Self::Endpoint(true,true),
    (DatagramSocket,"disconnect","()V")=>Self::Disconnect,
    (DatagramSocket,"close","()V")=>Self::Close,
    (DatagramSocket,"isClosed","()Z")=>Self::Closed,
    (DatagramSocket,"isConnected","()Z")=>Self::Connected,
    (DatagramSocket,"isBound","()Z")=>Self::Bound,
    (DatagramSocket,"getInetAddress"|"getLocalAddress",ADDRESS)=>Self::Address(name=="getLocalAddress"),
    (DatagramSocket,"getPort"|"getLocalPort","()I")=>Self::Port(name=="getLocalPort"),
    (DatagramSocket,"getLocalSocketAddress"|"getRemoteSocketAddress","()Ljava/net/SocketAddress;")=>Self::Socket(name=="getLocalSocketAddress"),
    (DatagramSocket,"getChannel","()Ljava/nio/channels/DatagramChannel;")=>Self::Channel,
    (DatagramSocket,"send"|"receive",SEND)=>Self::Transfer(name=="receive"),
    (DatagramSocket,"getOption","(Ljava/net/SocketOption;)Ljava/lang/Object;")=>Self::Options(Some(false)),
    (DatagramSocket,"setOption","(Ljava/net/SocketOption;Ljava/lang/Object;)Ljava/net/DatagramSocket;")=>Self::Options(Some(true)),
    (DatagramSocket,"supportedOptions","()Ljava/util/Set;")=>Self::Options(None),
    (DatagramSocket,"setSoTimeout","(I)V")=>Self::Timeout(true),
    (DatagramSocket,"getSoTimeout","()I")=>Self::Timeout(false),
    (DatagramSocket,"setBroadcast"|"setReuseAddress","(Z)V")=>Self::Option(1,if name=="setBroadcast"{6}else{2},true),
    (DatagramSocket,"getBroadcast"|"getReuseAddress","()Z")=>Self::Option(1,if name=="getBroadcast"{6}else{2},false),
    (DatagramSocket,"setReceiveBufferSize"|"setSendBufferSize","(I)V")=>Self::Option(1,if name=="setReceiveBufferSize"{8}else{7},true),
    (DatagramSocket,"getReceiveBufferSize"|"getSendBufferSize","()I")=>Self::Option(1,if name=="getReceiveBufferSize"{8}else{7},false),
    (DatagramSocket,"setTrafficClass","(I)V")=>Self::Option(0,1,true),
    (DatagramSocket,"getTrafficClass","()I")=>Self::Option(0,1,false),
    (MulticastSocket,"setNetworkInterface","(Ljava/net/NetworkInterface;)V")=>Self::Interface(true,false),
    (MulticastSocket,"setInterface","(Ljava/net/InetAddress;)V")=>Self::Interface(true,true),
    (MulticastSocket,"getNetworkInterface","()Ljava/net/NetworkInterface;")=>Self::Interface(false,false),
    (MulticastSocket,"getInterface",ADDRESS)=>Self::Interface(false,true),
    (MulticastSocket,"send","(Ljava/net/DatagramPacket;B)V")=>Self::SendWithTtl,
    (MulticastSocket,"setTimeToLive","(I)V")=>Self::Option(0,33,true),
    (MulticastSocket,"getTimeToLive","()I")=>Self::Option(0,33,false),
    (MulticastSocket,"setTTL","(B)V")=>Self::Option(0,-33,true),
    (MulticastSocket,"getTTL","()B")=>Self::Option(0,-33,false),
    (MulticastSocket,"setLoopbackMode","(Z)V")=>Self::Option(0,34,true),
    (MulticastSocket,"getLoopbackMode","()Z")=>Self::Option(0,34,false),
    (MulticastSocket,"joinGroup"|"leaveGroup","(Ljava/net/InetAddress;)V")=>Self::Group(name=="joinGroup",true,false),
    (DatagramSocket|MulticastSocket,"joinGroup"|"leaveGroup",GROUP)=>Self::Group(name=="joinGroup",false,class==DatagramSocket),
    }
    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Options(_)) {
            9
        } else if matches!(self, Self::Group(_, _, true)) {
            17
        } else {
            8
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let ty = l.classes.load_builtin(SOCKET);
        let mut locals = vec![];
        custom::before(self, ty, l, c)?;
        match self {
            Self::Factory => custom::register(l, c),
            Self::Direct => {
                nonnull(1, l, c);
                assign(ty, custom::SLOT, W::LocalGet(1), c);
                assign(ty, REMOTE, W::I32Const(-1), c);
            }
            Self::Init(multi, kind) => {
                let tmp = match kind {
                    0 => 1,
                    2 => 3,
                    _ => 2,
                };
                locals.extend([I32, PAYLOAD]);
                if matches!(kind, 1 | 2) {
                    c.extend([W::LocalGet(1), W::I32Const(65535), W::I32GtU]);
                    reject(ARG, l, c);
                }
                if kind == 3 {
                    check_socket(1, true, l, c)?;
                }
                custom::init(ty, multi, kind, tmp, l, c)?;
                c.extend([
                    W::I32Const(multi as i32),
                    W::Call(l.import(Import::DatagramOpen)),
                    W::LocalTee(tmp),
                    W::I32Const(0),
                    W::I32LtS,
                ]);
                reject(ERROR, l, c);
                assign(ty, FD, W::LocalGet(tmp), c);
                assign(ty, REMOTE, W::I32Const(-1), c);
                if kind == 3 {
                    c.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                }
                c.push(W::LocalGet(tmp));
                c.push(W::I32Const(0));
                if kind == 3 {
                    socket_pair(1, l, c)?;
                } else {
                    if kind == 2 {
                        raw(2, l, c)?;
                    } else {
                        c.push(W::RefNull(ARRAY_HEAP));
                    }
                    c.push(if kind == 0 {
                        W::I32Const(0)
                    } else {
                        W::LocalGet(1)
                    });
                }
                c.extend([
                    W::Call(l.import(Import::DatagramEndpoint)),
                    W::If(BlockType::Empty),
                ]);
                control(ty, -1, 0, W::I32Const(0), l, c);
                c.push(W::Drop);
                documents::throw(Builtin::Crypto(Net::BindException), l, c);
                c.push(W::End);
                refresh(class, ty, tmp, l, c)?;
                if kind == 3 {
                    c.push(W::End);
                }
            }
            Self::Closed => closed(ty, c),
            Self::Connected => {
                c.extend(get(ty, PEER, 0));
                c.extend([W::RefIsNull, W::I32Eqz]);
            }
            Self::Bound => {
                c.extend(get(ty, PORT, 0));
                c.extend([W::I32Eqz, W::I32Eqz]);
            }
            Self::Address(local) | Self::Port(local) | Self::Socket(local) => {
                let (addr, port) = if local { (LOCAL, PORT) } else { (PEER, REMOTE) };
                if local {
                    closed(ty, c);
                    c.extend([
                        W::If(BlockType::Empty),
                        if matches!(self, Self::Port(_)) {
                            W::I32Const(-1)
                        } else {
                            W::RefNull(NULL_REF)
                        },
                        W::Return,
                        W::End,
                    ]);
                }
                if matches!(self, Self::Address(_)) {
                    if local {
                        locals.push(PAYLOAD);
                    }
                    c.extend(get(ty, addr, 0));
                } else if matches!(self, Self::Port(_)) {
                    c.extend(get(ty, port, 0));
                } else {
                    let (a, init) =
                        collections::constructor(class, ISA, "(Ljava/net/InetAddress;I)V", l)?;
                    c.extend(get(ty, addr, 0));
                    c.extend([
                        W::RefIsNull,
                        W::If(BlockType::Result(PAYLOAD)),
                        W::RefNull(NULL_REF),
                        W::Else,
                        W::StructNewDefault(a),
                        W::LocalTee(1),
                    ]);
                    if local {
                        c.extend([
                            W::LocalGet(0),
                            W::Call(virtual_call(SOCKET, "getLocalAddress", ADDRESS, l)?),
                            W::LocalGet(0),
                            W::Call(virtual_call(SOCKET, "getLocalPort", "()I", l)?),
                        ]);
                    } else {
                        c.extend(get(ty, addr, 0));
                        c.extend(get(ty, port, 0));
                    }
                    c.extend([W::Call(init), W::LocalGet(1), W::End]);
                    locals.push(PAYLOAD);
                }
            }
            Self::Channel => c.push(W::RefNull(NULL_REF)),
            Self::Close | Self::Disconnect => {
                closed(ty, c);
                c.extend([W::If(BlockType::Empty), W::Return, W::End]);
                if matches!(self, Self::Close) {
                    control(ty, -1, 0, W::I32Const(0), l, c);
                    c.push(W::Drop);
                    assign(ty, FD, W::I32Const(-1), c);
                } else {
                    c.extend(get(ty, PEER, 0));
                    c.extend([W::RefIsNull, W::If(BlockType::Empty), W::Return, W::End]);
                    control(ty, -2, 0, W::I32Const(0), l, c);
                    c.push(W::Drop);
                    assign(ty, PEER, W::RefNull(NULL_REF), c);
                    assign(ty, REMOTE, W::I32Const(-1), c);
                    refresh(class, ty, 1, l, c)?;
                    locals.extend([I32, PAYLOAD]);
                }
            }
            Self::Options(set) => return options(class, ty, set, l, c),
            Self::Timeout(set) => {
                closed(ty, c);
                reject(ERROR, l, c);
                if set {
                    c.extend([W::LocalGet(1), W::I32Const(0), W::I32LtS]);
                    reject(ARG, l, c);
                    assign(ty, TIMEOUT, W::LocalGet(1), c);
                } else {
                    c.extend(get(ty, TIMEOUT, 0));
                }
            }
            Self::Option(level, key, set) => {
                closed(ty, c);
                reject(ERROR, l, c);
                if set {
                    if matches!((level, key), (0, 1 | 33)) {
                        c.extend([W::LocalGet(1), W::I32Const(255), W::I32GtU]);
                        reject(ARG, l, c);
                    }
                    if matches!(key, 7 | 8) {
                        c.extend([W::LocalGet(1), W::I32Const(0), W::I32LeS]);
                        reject(ARG, l, c);
                    }
                    if key == 34 {
                        c.extend([W::LocalGet(1), W::I32Eqz, W::LocalSet(1)]);
                    }
                    if key < 0 {
                        c.extend([W::LocalGet(1), W::I32Const(255), W::I32And, W::LocalSet(1)]);
                    }
                }
                control(
                    ty,
                    level,
                    key.abs(),
                    if set { W::LocalGet(1) } else { W::I32Const(-1) },
                    l,
                    c,
                );
                if !set {
                    c.push(W::LocalTee(1));
                    locals.push(I32);
                }
                c.extend([W::I32Const(0), W::I32LtS]);
                reject(ERROR, l, c);
                if !set {
                    c.push(W::LocalGet(1));
                    if key == 34 {
                        c.push(W::I32Eqz);
                    }
                    if key < 0 {
                        c.push(W::I32Extend8S);
                    }
                }
            }
            Self::Endpoint(connect, pair) => {
                closed(ty, c);
                reject(ERROR, l, c);
                if !connect {
                    c.extend(get(ty, PORT, 0));
                    reject(ERROR, l, c);
                }
                let tmp = if pair { 3 } else { 2 };
                locals.extend([I32, PAYLOAD]);
                if pair {
                    nonnull(1, l, c);
                    c.extend([W::LocalGet(2), W::I32Const(65535), W::I32GtU]);
                    reject(ARG, l, c);
                    c.extend([
                        W::LocalGet(1),
                        W::LocalSet(tmp + 1),
                        W::LocalGet(2),
                        W::LocalSet(tmp),
                    ]);
                } else {
                    check_socket(1, !connect, l, c)?;
                    c.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    for (name, desc, dest) in
                        [("getAddress", ADDRESS, tmp + 1), ("getPort", "()I", tmp)]
                    {
                        c.extend([
                            W::LocalGet(1),
                            W::Call(virtual_call(ISA, name, desc, l)?),
                            W::LocalSet(dest),
                        ]);
                    }
                    c.push(W::End);
                }
                if !connect {
                    locals.push(PAYLOAD);
                }
                custom::endpoint(ty, connect, tmp, l, c)?;
                c.extend(get(ty, FD, 0));
                c.push(W::I32Const(connect as i32));
                raw(tmp + 1, l, c)?;
                c.extend([
                    W::LocalGet(tmp),
                    W::Call(l.import(Import::DatagramEndpoint)),
                ]);
                reject(
                    if connect {
                        ERROR
                    } else {
                        Builtin::Crypto(Net::BindException)
                    },
                    l,
                    c,
                );
                if connect {
                    assign(ty, PEER, W::LocalGet(tmp + 1), c);
                    assign(ty, REMOTE, W::LocalGet(tmp), c);
                }
                refresh(class, ty, tmp, l, c)?;
            }
            Self::Interface(set, address) => {
                closed(ty, c);
                reject(ERROR, l, c);
                if set {
                    nonnull(1, l, c);
                    if address {
                        c.extend([
                            W::LocalGet(1),
                            W::Call(static_call(
                                class,
                                NETWORK,
                                "getByInetAddress",
                                "(Ljava/net/InetAddress;)Ljava/net/NetworkInterface;",
                                l,
                            )?),
                            W::LocalTee(2),
                            W::RefIsNull,
                        ]);
                        reject(ERROR, l, c);
                    } else {
                        c.extend([W::LocalGet(1), W::LocalSet(2)]);
                    }
                    set_interface(ty, address, l, c)?;
                    locals.extend([PAYLOAD, I32]);
                } else {
                    if address {
                        c.extend(get(ty, INTERFACE_ADDRESS, 0));
                        c.extend([
                            W::LocalTee(1),
                            W::RefIsNull,
                            W::I32Eqz,
                            W::If(BlockType::Empty),
                            W::LocalGet(1),
                            W::Return,
                            W::End,
                        ]);
                    }
                    c.extend(get(ty, INTERFACE, 0));
                    c.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
                    default_interface(class, false, l, c)?;
                    c.extend([W::LocalSet(1), W::End]);
                    if address {
                        let interface = l.builtin_instance(NETWORK);
                        let addresses = l.classes.load("[Ljava/net/InetAddress;")?;
                        c.extend(get(
                            interface,
                            crate::wasm::archive_runtime::network_interface::ADDRESSES,
                            1,
                        ));
                        c.extend([cast(addresses), W::I32Const(0), W::ArrayGet(addresses)]);
                    } else {
                        c.push(W::LocalGet(1));
                    }
                    locals.push(PAYLOAD);
                }
            }
            Self::SendWithTtl => {
                closed(ty, c);
                reject(ERROR, l, c);
                let multi = Builtin::Http(MulticastSocket);
                locals.extend([I32, PAYLOAD]);
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(multi, "getTimeToLive", "()I", l)?),
                    W::LocalSet(3),
                ]);
                exceptions::open_catch(c);
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(2),
                    W::Call(virtual_call(multi, "setTTL", "(B)V", l)?),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(SOCKET, "send", SEND, l)?),
                    W::RefNull(NULL_REF),
                    W::Br(1),
                ]);
                exceptions::close_catch(c);
                c.extend([
                    W::LocalSet(4),
                    W::LocalGet(0),
                    W::LocalGet(3),
                    W::Call(virtual_call(multi, "setTimeToLive", "(I)V", l)?),
                    W::LocalGet(4),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(4),
                    W::Throw(exceptions::TAG),
                    W::End,
                ]);
            }
            Self::Transfer(receive) => return transfer(class, ty, receive, l, c),
            Self::Group(join, legacy, _) => {
                closed(ty, c);
                reject(ERROR, l, c);
                if !legacy {
                    check_socket(1, false, l, c)?;
                    c.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(ISA, "getAddress", ADDRESS, l)?),
                        W::LocalSet(1),
                    ]);
                }
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(INET, "isMulticastAddress", "()Z", l)?),
                    W::I32Eqz,
                ]);
                reject(ERROR, l, c);
                c.extend(get(ty, FD, 0));
                c.push(W::I32Const(if join { 2 } else { 3 }));
                raw(1, l, c)?;
                if legacy {
                    c.extend(get(ty, INTERFACE, 0));
                    c.extend([
                        W::RefIsNull,
                        W::If(BlockType::Result(I32)),
                        W::I32Const(0),
                        W::Else,
                    ]);
                    c.extend(get(ty, INTERFACE, 0));
                    c.extend([
                        W::Call(virtual_call(NETWORK, "getIndex", "()I", l)?),
                        W::End,
                    ]);
                } else {
                    c.extend([
                        W::LocalGet(2),
                        W::RefIsNull,
                        W::If(BlockType::Result(I32)),
                        W::I32Const(0),
                        W::Else,
                        W::LocalGet(2),
                        W::Call(virtual_call(
                            Builtin::Http(Class::NetworkInterface),
                            "getIndex",
                            "()I",
                            l,
                        )?),
                        W::End,
                    ]);
                }
                c.push(W::Call(l.import(Import::DatagramEndpoint)));
                reject(ERROR, l, c);
            }
        }
        Ok(locals)
    }
}
fn reject<R: Read + Seek>(ex: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    documents::throw(ex, l, c);
    c.push(W::End);
}
fn closed(ty: u32, c: &mut Vec<W<'static>>) {
    c.extend(get(ty, FD, 0));
    c.extend([W::I32Const(0), W::I32LtS]);
}
// Java 11's typed getter exposes the native placeholder. The legacy
// getter wraps the wildcard address in a named interface with index 0.
fn default_interface<R: Read + Seek>(
    class: u32,
    typed: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let interface = l.builtin_instance(NETWORK);
    let addresses = l.classes.load("[Ljava/net/InetAddress;")?;
    let bindings = l.classes.load("[Ljava/net/InterfaceAddress;")?;
    let children = l.classes.load("[Ljava/net/NetworkInterface;")?;
    let bytes = l.classes.load("[B")?;
    c.extend([
        W::Call(crate::wasm::bytecode::concat::word(
            if typed { "" } else { "0.0.0.0" },
            l,
        )),
        W::RefNull(NULL_REF),
        W::I32Const(if typed { -1 } else { 0 }),
        W::I32Const(4),
        W::ArrayNewDefault(bytes),
        W::Call(static_call(
            class,
            INET,
            "getByAddress",
            "([B)Ljava/net/InetAddress;",
            l,
        )?),
        W::ArrayNewFixed {
            array_type_index: addresses,
            array_size: 1,
        },
        W::I32Const(0),
        W::ArrayNewDefault(bindings),
        W::I32Const(0),
        W::ArrayNewDefault(children),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::StructNew(interface),
    ]);
    Ok(())
}

// Both setter paths put the selected interface in local 2.
fn set_interface<R: Read + Seek>(
    ty: u32,
    address: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(NETWORK, "getIndex", "()I", l)?),
        W::LocalSet(3),
    ]);
    control(ty, -3, 0, W::LocalGet(3), l, c);
    reject(ERROR, l, c);
    assign(ty, INTERFACE, W::LocalGet(2), c);
    assign(
        ty,
        INTERFACE_ADDRESS,
        if address {
            W::LocalGet(1)
        } else {
            W::RefNull(NULL_REF)
        },
        c,
    );
    Ok(())
}

fn control<R: Read + Seek>(
    ty: u32,
    level: i32,
    key: i32,
    value: W<'static>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend(get(ty, FD, 0));
    c.extend([
        W::I32Const(level),
        W::I32Const(key),
        value,
        W::Call(l.import(Import::DatagramControl)),
    ]);
}
fn raw<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(local),
        W::Call(virtual_call(INET, "getAddress", "()[B", l)?),
        W::End,
        W::RefCastNullable(ARRAY_HEAP),
    ]);
    Ok(())
}
fn socket_pair<R: Read + Seek>(
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(local),
        W::Call(virtual_call(ISA, "getAddress", ADDRESS, l)?),
        W::Call(virtual_call(INET, "getAddress", "()[B", l)?),
        W::RefCastNonNull(ARRAY_HEAP),
        W::LocalGet(local),
        W::Call(virtual_call(ISA, "getPort", "()I", l)?),
    ]);
    Ok(())
}
fn check_socket<R: Read + Seek>(
    local: u32,
    nullable: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if nullable {
        c.extend([
            W::LocalGet(local),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
    }
    c.extend([
        W::LocalGet(local),
        W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(ISA))),
        W::I32Eqz,
    ]);
    reject(ARG, l, c);
    c.extend([
        W::LocalGet(local),
        W::Call(virtual_call(ISA, "isUnresolved", "()Z", l)?),
    ]);
    reject(ARG, l, c);
    if nullable {
        c.push(W::End);
    }
    Ok(())
}
fn refresh<R: Read + Seek>(
    class: u32,
    ty: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let bytes = l.classes.load("[B")?;
    c.extend(get(ty, FD, 0));
    c.extend([
        W::I32Const(0),
        W::ArrayNewDefault(bytes),
        W::Call(l.import(Import::DatagramLocal)),
        W::LocalSet(tmp),
        cast(bytes),
        W::Call(static_call(
            class,
            INET,
            "getByAddress",
            "([B)Ljava/net/InetAddress;",
            l,
        )?),
        W::LocalSet(tmp + 1),
    ]);
    assign(ty, LOCAL, W::LocalGet(tmp + 1), c);
    assign(ty, PORT, W::LocalGet(tmp), c);
    Ok(())
}
fn transfer<R: Read + Seek>(
    class: u32,
    ty: u32,
    receive: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let p = l.classes.load_builtin(Builtin::Http(Class::DatagramPacket));
    let bytes = l.classes.load("[B")?;
    let write = |index: u32, value: W<'static>, c: &mut Vec<W<'static>>| {
        c.extend([
            W::LocalGet(1),
            cast(p),
            value,
            W::StructSet {
                struct_type_index: p,
                field_index: index,
            },
        ])
    };
    nonnull(1, l, c);
    closed(ty, c);
    reject(ERROR, l, c);
    c.extend(get(ty, PEER, 0));
    c.push(W::LocalSet(5));
    if !receive {
        c.extend(get(p, packet::ADDRESS, 1));
        c.extend([W::LocalTee(3), W::RefIsNull, W::If(BlockType::Empty)]);
        nonnull(5, l, c);
        write(packet::ADDRESS, W::LocalGet(5), c);
        c.extend(get(ty, REMOTE, 0));
        c.push(W::LocalSet(4));
        write(packet::PORT, W::LocalGet(4), c);
        c.extend([
            W::Else,
            W::LocalGet(5),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(5),
            W::LocalGet(3),
            W::Call(virtual_call(INET, "equals", "(Ljava/lang/Object;)Z", l)?),
            W::I32Eqz,
        ]);
        c.extend(get(ty, REMOTE, 0));
        c.extend(get(p, packet::PORT, 1));
        c.extend([W::I32Ne, W::I32Or]);
        reject(ARG, l, c);
        c.extend([W::End, W::End]);
        c.extend(get(p, packet::ADDRESS, 1));
        c.push(W::LocalSet(5));
    }
    custom::transfer(ty, receive, l, c)?;
    c.extend(get(ty, PORT, 0));
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::RefNull(NULL_REF),
        W::Call(virtual_call(SOCKET, "bind", BIND, l)?),
        W::End,
    ]);
    c.extend(get(ty, FD, 0));
    c.extend(get(p, packet::BYTES, 1));
    c.push(cast(bytes));
    c.extend(get(p, packet::OFFSET, 1));
    c.extend(get(
        p,
        if receive {
            packet::CAPACITY
        } else {
            packet::LENGTH
        },
        1,
    ));
    raw(5, l, c)?;
    c.extend(get(p, packet::PORT, 1));
    if receive {
        c.extend(get(ty, TIMEOUT, 0));
    } else {
        c.push(W::I32Const(-1));
    }
    c.extend([
        W::Call(l.import(Import::DatagramTransfer)),
        W::LocalSet(4),
        W::LocalSet(3),
        W::LocalSet(2),
    ]);
    for (value, err) in [
        (abi::UNAVAILABLE, Net::SocketTimeout),
        (abi::REFUSED, Net::PortUnreachableException),
    ] {
        c.extend([W::LocalGet(2), W::I32Const(value), W::I32Eq]);
        reject(Builtin::Crypto(err), l, c);
    }
    c.extend([W::LocalGet(2), W::I32Const(0), W::I32LtS]);
    reject(ERROR, l, c);
    if receive {
        c.extend([
            W::LocalGet(3),
            cast(bytes),
            W::Call(static_call(
                class,
                INET,
                "getByAddress",
                "([B)Ljava/net/InetAddress;",
                l,
            )?),
            W::LocalSet(5),
        ]);
        write(packet::ADDRESS, W::LocalGet(5), c);
        write(packet::PORT, W::LocalGet(4), c);
        write(packet::LENGTH, W::LocalGet(2), c);
    }
    Ok(vec![I32, PAYLOAD, I32, PAYLOAD])
}

// Resolve only canonical StandardSocketOptions instances. Custom options with
// the same display name must still fail, even when their value type matches.
fn options<R: Read + Seek>(
    class: u32,
    ty: u32,
    set: Option<bool>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::{
        boxing::Primitive, filesystem::path::channel::socket::option::OPTION_OWNER,
    };
    let owner = l.classes.load_builtin(OPTION_OWNER);
    let status = if set == Some(true) { 3 } else { 2 };
    let add = if set.is_none() {
        let (kind, init) = collections::constructor(
            class,
            Builtin::Collections(collections::Class::HashSet),
            "()V",
            l,
        )?;
        c.extend([
            W::Call(l.initialize(kind)),
            W::StructNewDefault(kind),
            W::LocalTee(1),
            W::Call(init),
        ]);
        Some(virtual_call(
            Builtin::Collections(collections::Class::Set),
            "add",
            "(Ljava/lang/Object;)Z",
            l,
        )?)
    } else {
        nonnull(1, l, c);
        None
    };
    c.push(W::Call(l.initialize(owner)));
    // Before the Java 15 datagram implementation change, multicast options
    // were only available on MulticastSocket.
    let legacy = l.classes.target_release() < 15;
    let multi = Builtin::Http(MulticastSocket);
    if legacy {
        let multicast = l.classes.load_builtin(multi);
        c.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(multicast)),
            W::If(BlockType::Empty),
        ]);
    }
    let interface = l.object_constant(OPTION_OWNER, "IP_MULTICAST_IF").index;
    c.extend([W::LocalGet(1), W::GlobalGet(interface)]);
    if let Some(add) = add {
        c.extend([W::Call(add), W::Drop]);
    } else {
        c.extend([W::RefEq, W::If(BlockType::Empty)]);
        closed(ty, c);
        reject(ERROR, l, c);
        if set == Some(true) {
            let network = l.classes.load_builtin(NETWORK);
            c.extend([
                W::LocalGet(2),
                W::RefTestNonNull(HeapType::Concrete(network)),
                W::I32Eqz,
            ]);
            reject(ARG, l, c);
            set_interface(ty, false, l, c)?;
            c.push(W::LocalGet(0));
        } else if legacy {
            c.extend(get(ty, INTERFACE, 0));
            c.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
            default_interface(class, true, l, c)?;
            c.push(W::Else);
            c.extend(get(ty, INTERFACE, 0));
            c.push(W::End);
        } else {
            c.extend(get(ty, INTERFACE, 0));
        }
        c.extend([W::Return, W::End]);
    }
    for (name, level, key, boolean) in [
        ("IP_MULTICAST_TTL", 0, 33, false),
        ("IP_MULTICAST_LOOP", 0, 34, true),
        ("SO_RCVBUF", 1, 8, false),
        ("SO_SNDBUF", 1, 7, false),
        ("SO_REUSEADDR", 1, 2, true),
        ("SO_BROADCAST", 1, 6, true),
        ("IP_TOS", 0, 1, false),
        ("SO_REUSEPORT", 1, 15, true),
    ] {
        if legacy && name == "SO_RCVBUF" {
            c.push(W::End);
        }
        if legacy && name == "SO_BROADCAST" && add.is_some() {
            continue;
        }
        let field = l.object_constant(OPTION_OWNER, name).index;
        c.extend([W::LocalGet(1), W::GlobalGet(field)]);
        if let Some(add) = add {
            c.extend([W::Call(add), W::Drop]);
            continue;
        }
        c.extend([W::RefEq, W::If(BlockType::Empty)]);
        closed(ty, c);
        reject(ERROR, l, c);
        let primitive = if boolean {
            Primitive::Boolean
        } else {
            Primitive::Int
        };
        if set == Some(true) {
            let wrapper = l.classes.load_builtin(Builtin::Wrapper(primitive));
            c.extend([
                W::LocalGet(2),
                W::RefTestNonNull(HeapType::Concrete(wrapper)),
                W::I32Eqz,
            ]);
            reject(ARG, l, c);
            c.extend(get(wrapper, 0, 2));
            if legacy && key == 34 {
                c.push(W::I32Eqz);
            }
            c.push(W::LocalSet(status));
            if !boolean {
                c.push(W::LocalGet(status));
                if level == 0 {
                    c.extend([W::I32Const(255), W::I32GtU]);
                } else {
                    c.extend([W::I32Const(0), W::I32LeS]);
                }
                reject(ARG, l, c);
            }
            control(ty, level, key, W::LocalGet(status), l, c);
        } else {
            control(ty, level, key, W::I32Const(-1), l, c);
        }
        c.extend([W::LocalTee(status), W::I32Const(0), W::I32LtS]);
        reject(ERROR, l, c);
        if set == Some(true) {
            c.push(W::LocalGet(0));
        } else {
            c.push(W::LocalGet(status));
            if legacy && key == 34 {
                c.push(W::I32Eqz);
            }
            c.push(W::Call(l.wrapper_factory(primitive)));
        }
        c.extend([W::Return, W::End]);
    }
    if set.is_none() {
        c.extend([
            W::LocalGet(1),
            W::Call(static_call(
                class,
                Builtin::Collections(collections::Class::Collections),
                "unmodifiableSet",
                "(Ljava/util/Set;)Ljava/util/Set;",
                l,
            )?),
        ]);
        Ok(vec![PAYLOAD])
    } else {
        documents::throw(Builtin::UnsupportedOperationException, l, c);
        Ok(vec![I32])
    }
}
