//! Socket address objects from the installed TCP endpoint.

use super::*;
use crate::wasm::bytecode::http::inet_address::address_record;

pub(super) fn address<R: Read + Seek>(
    class: u32,
    peer: bool,
    wrapped: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ADDRESS: u32 = 1;
    const NAME: u32 = 2;
    const PORT: u32 = 3;
    const SCOPE: u32 = 4;
    let bytes = linker.classes.load("[B")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    if peer {
        native(class, code);
        code.extend([
            W::Call(linker.import(Import::SocketPeerAddress)),
            W::LocalTee(NAME),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        if wrapped {
            code.push(NULL);
            native(class, code);
            control(op::PEER_PORT, W::I32Const(0), linker, code);
        }
        code.push(W::LocalGet(NAME));
        if wrapped {
            code.push(W::StructNew(instance(InetSocketAddress, linker)));
        }
        code.extend([W::Return, W::End]);
    }
    native(class, code);
    code.extend([
        W::I32Const(if peer && !wrapped { 2 } else { i32::from(peer) }),
        W::ArrayNewFixed {
            array_type_index: bytes,
            array_size: 0,
        },
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::Call(linker.import(Import::SocketAddressInfo)),
        W::LocalSet(NAME),
        W::LocalSet(SCOPE),
        W::LocalSet(PORT),
        W::LocalTee(ADDRESS),
        W::RefIsNull,
    ]);
    if wrapped {
        code.extend([W::LocalGet(PORT), W::I32Const(0), W::I32LtS, W::I32Or]);
    }
    code.extend([W::If(BlockType::Empty), NULL.clone(), W::Return, W::End]);
    code.extend([
        W::LocalGet(NAME),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(NAME),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(NAME),
        W::End,
    ]);
    if wrapped {
        code.extend([NULL.clone(), W::LocalGet(PORT)]);
    }
    address_record(ADDRESS, NAME, SCOPE, bytes, linker, code);
    if wrapped {
        code.push(W::StructNew(instance(InetSocketAddress, linker)));
    }
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}

// Use the virtual accessors so subclasses and closed sockets retain their
// Java-visible addresses even when the native transport has been released.
pub(super) fn describe<R: Read + Seek>(
    class: u32,
    owner: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::{boxing::Primitive, concat::word, instant::static_call};
    let server = owner == ServerSocket;
    let ty = Builtin::Crypto(owner);
    let state = if server { "isBound" } else { "isConnected" };
    let number = static_call(
        class,
        Builtin::Wrapper(Primitive::Int),
        "toString",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let text = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(ty, state, "()Z", linker)?),
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word(
            if server {
                "ServerSocket[addr="
            } else {
                "Socket[addr="
            },
            linker,
        )),
        W::LocalGet(0),
        W::Call(virtual_call(
            ty,
            "getInetAddress",
            "()Ljava/net/InetAddress;",
            linker,
        )?),
        W::Call(text),
    ]);
    if !server {
        code.extend([
            W::Call(word(",port=", linker)),
            W::LocalGet(0),
            W::Call(virtual_call(ty, "getPort", "()I", linker)?),
            W::Call(number),
        ]);
    }
    code.extend([
        W::Call(word(",localport=", linker)),
        W::LocalGet(0),
        W::Call(virtual_call(ty, "getLocalPort", "()I", linker)?),
        W::Call(number),
        W::Call(word("]", linker)),
        W::Call(linker.concatenate_strings(if server { 5 } else { 7 })),
        W::Else,
        W::Call(word(
            if server {
                "ServerSocket[unbound]"
            } else {
                "Socket[unconnected]"
            },
            linker,
        )),
        W::End,
    ]);
    Ok(())
}

pub(super) fn bind<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::concat::word;
    let socket = linker.exception(Builtin::Crypto(SocketException));
    for (op, message) in [
        (op::IS_CLOSED, "Socket is closed"),
        (op::IS_BOUND, "Already bound"),
    ] {
        native(class, code);
        control(op, W::I32Const(0), linker, code);
        code.push(W::If(BlockType::Empty));
        exceptions::throw_new_with_message(socket, W::Call(word(message, linker)), code);
        code.push(W::End);
    }
    let endpoint = linker
        .classes
        .load_builtin(Builtin::Crypto(InetSocketAddress));
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(endpoint)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(word("Unsupported address type", linker)),
        code,
    );
    code.push(W::End);
    field(endpoint, address::INET_ADDRESS, 1, code);
    code.extend([W::LocalTee(2), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(socket, W::Call(word("Unresolved address", linker)), code);
    code.push(W::End);
    field(endpoint, 1, 1, code);
    code.extend([W::LocalSet(3), W::End]);
    native(class, code);
    let inet = linker.classes.load_builtin(Builtin::Http(
        crate::wasm::bytecode::http::Class::InetAddress,
    ));
    code.extend([
        W::LocalGet(2),
        W::RefCastNullable(HeapType::Concrete(inet)),
        W::LocalGet(3),
        W::Call(linker.import(Import::SocketBindAddress)),
    ]);
    check_status(3, 0, linker, code);
    Ok(vec![PAYLOAD, ValType::I32])
}
