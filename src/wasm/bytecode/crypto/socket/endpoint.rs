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
        W::I32Const(i32::from(peer)),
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
