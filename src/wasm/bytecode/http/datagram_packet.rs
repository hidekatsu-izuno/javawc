//! Mutable datagram windows preserve the original Java byte array.
use super::{
    Class,
    Class::DatagramPacket,
    emit::{assign, cast, get, nonnull},
};
use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    concat, crypto,
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
    standard::string_ranges::throw_index_message,
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

pub(super) const BYTES: u32 = 0;
pub(super) const OFFSET: u32 = 1;
pub(super) const LENGTH: u32 = 2;
pub(super) const CAPACITY: u32 = 3;
pub(super) const ADDRESS: u32 = 4;
pub(super) const PORT: u32 = 5;
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    ValType::I32,
];
const SOCKET: Builtin = Builtin::Crypto(crypto::Class::InetSocketAddress);
const PACKET: Builtin = Builtin::Http(DatagramPacket);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool, u32),
    Field(u32),
    SetAddress,
    SetPort,
    SetSocket,
    Socket,
    SetData(bool),
    SetLength,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (DatagramPacket, "<init>", "([BI)V" | "([BII)V") => Self::Init(descriptor.starts_with("([BII"),0),
        (DatagramPacket, "<init>", "([BILjava/net/InetAddress;I)V" | "([BIILjava/net/InetAddress;I)V") => Self::Init(descriptor.starts_with("([BII"),2),
        (DatagramPacket, "<init>", "([BILjava/net/SocketAddress;)V" | "([BIILjava/net/SocketAddress;)V") => Self::Init(descriptor.starts_with("([BII"),1),
        (DatagramPacket, "getData", "()[B") => Self::Field(BYTES),
        (DatagramPacket, "getOffset", "()I") => Self::Field(OFFSET),
        (DatagramPacket, "getLength", "()I") => Self::Field(LENGTH),
        (DatagramPacket, "getPort", "()I") => Self::Field(PORT),
        (DatagramPacket, "getAddress", "()Ljava/net/InetAddress;") => Self::Field(ADDRESS),
        (DatagramPacket, "getSocketAddress", "()Ljava/net/SocketAddress;") => Self::Socket,
        (DatagramPacket, "setAddress", "(Ljava/net/InetAddress;)V") => Self::SetAddress,
        (DatagramPacket, "setPort", "(I)V") => Self::SetPort,
        (DatagramPacket, "setSocketAddress", "(Ljava/net/SocketAddress;)V") => Self::SetSocket,
        (DatagramPacket, "setLength", "(I)V") => Self::SetLength,
        (DatagramPacket, "setData", "([B)V" | "([BII)V") => Self::SetData(descriptor=="([BII)V"),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(offset, arguments) => {
                let len = if offset { 3 } else { 2 };
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    if offset {
                        W::LocalGet(2)
                    } else {
                        W::I32Const(0)
                    },
                    W::LocalGet(len),
                    W::Call(virtual_call(PACKET, "setData", "([BII)V", linker)?),
                ]);
                if arguments == 1 {
                    code.extend([
                        W::LocalGet(0),
                        W::LocalGet(len + 1),
                        W::Call(virtual_call(
                            PACKET,
                            "setSocketAddress",
                            "(Ljava/net/SocketAddress;)V",
                            linker,
                        )?),
                    ]);
                } else if arguments == 2 {
                    assign(class, ADDRESS, W::LocalGet(len + 1), code);
                    code.extend([
                        W::LocalGet(0),
                        W::LocalGet(len + 2),
                        W::Call(virtual_call(PACKET, "setPort", "(I)V", linker)?),
                    ]);
                }
            }
            Self::Field(index) => code.extend(get(class, index, 0)),
            Self::SetAddress => assign(class, ADDRESS, W::LocalGet(1), code),
            Self::SetPort => {
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(65535),
                    W::I32GtU,
                    W::If(BlockType::Empty),
                ]);
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                throw_index_message(
                    Builtin::IllegalArgumentException,
                    [string, chars],
                    &[("Port out of range:", 1)],
                    linker,
                    code,
                );
                code.push(W::End);
                assign(class, PORT, W::LocalGet(1), code);
            }
            Self::SetSocket => {
                let socket = linker.classes.load_builtin(SOCKET);
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(socket)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                bad("unsupported address type", linker, code);
                code.extend([
                    W::End,
                    W::LocalGet(1),
                    W::Call(virtual_call(SOCKET, "isUnresolved", "()Z", linker)?),
                    W::If(BlockType::Empty),
                ]);
                bad("unresolved address", linker, code);
                code.push(W::End);
                for (id, name, desc) in [
                    (ADDRESS, "getAddress", "()Ljava/net/InetAddress;"),
                    (PORT, "getPort", "()I"),
                ] {
                    code.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(1),
                        W::Call(virtual_call(SOCKET, name, desc, linker)?),
                        W::StructSet {
                            struct_type_index: class,
                            field_index: id,
                        },
                    ]);
                }
            }
            Self::Socket => {
                let socket = linker.builtin_instance(SOCKET);
                let init = MethodRef {
                    class: SOCKET.name().into(),
                    name: "<init>".into(),
                    descriptor: "(Ljava/net/InetAddress;I)V".into(),
                };
                let ctor = linker
                    .construct(class, &init, socket, socket)?
                    .expect("InetSocketAddress constructor");
                code.extend([W::StructNewDefault(socket), W::LocalTee(1)]);
                code.extend(get(class, ADDRESS, 0));
                code.extend(get(class, PORT, 0));
                code.extend([W::Call(ctor), W::LocalGet(1)]);
                return Ok(vec![PAYLOAD]);
            }
            Self::SetData(false) => {
                code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                let text = concat::word("null packet buffer", linker);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::NullPointerException),
                    W::Call(text),
                    code,
                );
                code.extend([
                    W::End,
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(linker.classes.load("[B")?),
                    W::ArrayLen,
                    W::Call(virtual_call(PACKET, "setData", "([BII)V", linker)?),
                ]);
            }
            Self::SetData(true) | Self::SetLength => {
                let data = matches!(self, Self::SetData(true));
                let len = if data { 3 } else { 1 };
                let size = len + 1;
                let offset = if data { 2 } else { 3 };
                if data {
                    nonnull(1, linker, code);
                    code.push(W::LocalGet(1));
                } else {
                    code.extend(get(class, OFFSET, 0));
                    code.push(W::LocalSet(offset));
                    code.extend(get(class, BYTES, 0));
                }
                // Unsigned comparisons reject negative and overflowing ranges before mutation.
                code.extend([
                    cast(linker.classes.load("[B")?),
                    W::ArrayLen,
                    W::LocalSet(size),
                    W::LocalGet(offset),
                    W::LocalGet(size),
                    W::I32GtU,
                    W::LocalGet(len),
                    W::LocalGet(size),
                    W::LocalGet(offset),
                    W::I32Sub,
                    W::I32GtU,
                    W::I32Or,
                    W::If(BlockType::Empty),
                ]);
                bad("illegal length or offset", linker, code);
                code.push(W::End);
                if data {
                    assign(class, BYTES, W::LocalGet(1), code);
                    assign(class, OFFSET, W::LocalGet(offset), code);
                }
                assign(class, LENGTH, W::LocalGet(len), code);
                assign(class, CAPACITY, W::LocalGet(len), code);
                return Ok(vec![ValType::I32; if data { 1 } else { 2 }]);
            }
        }
        Ok(Vec::new())
    }
}
fn bad<R: Read + Seek>(msg: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let text = concat::word(msg, linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(text),
        code,
    );
}
