//! Address value equality and hash, independent of host names and IPv6 scopes.

use super::*;

pub(super) fn compare(
    family: Class,
    class: u32,
    bytes: u32,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    if family == InetAddress {
        code.push(W::I32Const(0));
        return Vec::new();
    }
    let length = if family == Inet4Address { 4 } else { 16 };
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    for (receiver, address) in [(0, 2), (1, 3)] {
        code.extend(get(class, layout::INET_ADDRESS_BYTES, receiver));
        code.push(W::LocalSet(address));
    }
    for index in 0..length {
        for array in [2, 3] {
            byte(bytes, array, index, false, code);
        }
        code.push(W::I32Eq);
        if index != 0 {
            code.push(W::I32And);
        }
    }
    vec![PAYLOAD, PAYLOAD]
}

pub(super) fn hash(
    family: Class,
    class: u32,
    bytes: u32,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    if family == InetAddress {
        code.push(W::I32Const(-1));
        return Vec::new();
    }
    code.extend(get(class, layout::INET_ADDRESS_BYTES, 0));
    code.push(W::LocalSet(1));
    if family == Inet4Address {
        word(bytes, 1, 0, false, code);
    } else {
        for offset in [0, 4, 8, 12] {
            word(bytes, 1, offset, true, code);
            if offset != 0 {
                code.push(W::I32Add);
            }
        }
    }
    vec![PAYLOAD]
}

pub(super) fn ipv4_word(bytes: u32, code: &mut Vec<W<'static>>) {
    word(bytes, 1, 0, false, code);
}

fn word(bytes: u32, array: u32, offset: i32, signed: bool, code: &mut Vec<W<'static>>) {
    byte(bytes, array, offset, signed, code);
    for index in offset + 1..offset + 4 {
        code.extend([W::I32Const(8), W::I32Shl]);
        byte(bytes, array, index, signed, code);
        code.push(W::I32Add);
    }
}

fn byte(bytes: u32, array: u32, index: i32, signed: bool, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(array),
        cast(bytes),
        W::I32Const(index),
        if signed {
            W::ArrayGetS(bytes)
        } else {
            W::ArrayGetU(bytes)
        },
    ]);
}
