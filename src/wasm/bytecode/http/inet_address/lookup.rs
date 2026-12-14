//! Constructs a typed Java result for a snapshot of the platform's address list.

use super::*;
use wasm_encoder::RefType;

pub(super) const ALL: &str = "(Ljava/lang/String;)[Ljava/net/InetAddress;";

pub(super) fn emit<R: Read + Seek>(
    bytes: u32,
    resolver: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let offset = if resolver { 2 } else { 0 };
    let host = u32::from(resolver);
    let results: u32 = offset + 1;
    let count: u32 = offset + 2;
    let kind: u32 = offset + 3;
    let name: u32 = offset + 4;
    let array_slot: u32 = offset + 5;
    let index: u32 = offset + 6;
    let address: u32 = offset + 7;
    let scope: u32 = offset + 8;

    let array = linker.classes.load("[Ljava/net/InetAddress;")?;
    if resolver {
        nonnull(host, linker, code);
        nonnull(2, linker, code);
        string_chars(host, linker, code)?;
        let policy = linker
            .classes
            .load_builtin(Builtin::Http(Class::LookupPolicy));
        code.extend(get(policy, 0, 2));
        code.push(W::Call(linker.import(Import::InetResolverLookup)));
    } else {
        nullable_chars(host, linker, code)?;
        code.push(W::Call(linker.import(Import::InetAddressLookupAll)));
    }
    code.extend([
        W::LocalSet(kind),
        W::LocalSet(count),
        W::LocalTee(results),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::Crypto(crypto::Class::UnknownHostException)),
        W::LocalGet(host),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(kind),
        W::I32Const(abi::LOCALHOST),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("localhost", linker)),
        W::Else,
        W::LocalGet(kind),
        W::I32Const(abi::INPUT_NAME),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(host),
        W::Else,
        W::RefNull(NULL_REF),
        W::End,
        W::End,
        W::LocalSet(name),
        W::LocalGet(count),
        W::ArrayNewDefault(array),
        W::LocalSet(array_slot),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(count),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(results),
        W::RefAsNonNull,
        W::LocalGet(index),
        empty_array(bytes),
        W::Call(linker.import(Import::InetAddressLookupEntry)),
        W::LocalSet(scope),
        W::LocalSet(address),
        W::LocalGet(array_slot),
        cast(array),
        W::LocalGet(index),
    ]);
    address_record(address, name, scope, bytes, linker, code);
    code.extend([
        W::ArraySet(array),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(array_slot),
    ]);
    Ok(vec![
        ValType::Ref(RefType::EXTERNREF),
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ])
}
