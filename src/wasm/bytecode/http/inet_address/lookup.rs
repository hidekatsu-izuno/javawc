//! Constructs a typed Java result for a snapshot of the platform's address list.

use super::*;
use wasm_encoder::RefType;

pub(super) const ALL: &str = "(Ljava/lang/String;)[Ljava/net/InetAddress;";

pub(super) fn emit<R: Read + Seek>(
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const RESULTS: u32 = 1;
    const COUNT: u32 = 2;
    const KIND: u32 = 3;
    const NAME: u32 = 4;
    const ARRAY: u32 = 5;
    const INDEX: u32 = 6;
    const ADDRESS: u32 = 7;
    const SCOPE: u32 = 8;

    let array = linker.classes.load("[Ljava/net/InetAddress;")?;
    nullable_chars(0, linker, code)?;
    code.extend([
        W::Call(linker.import(Import::InetAddressLookupAll)),
        W::LocalSet(KIND),
        W::LocalSet(COUNT),
        W::LocalTee(RESULTS),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::Crypto(crypto::Class::UnknownHostException)),
        W::LocalGet(0),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(KIND),
        W::I32Const(abi::LOCALHOST),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("localhost", linker)),
        W::Else,
        W::LocalGet(KIND),
        W::I32Const(abi::INPUT_NAME),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(0),
        W::Else,
        W::RefNull(NULL_REF),
        W::End,
        W::End,
        W::LocalSet(NAME),
        W::LocalGet(COUNT),
        W::ArrayNewDefault(array),
        W::LocalSet(ARRAY),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(RESULTS),
        W::RefAsNonNull,
        W::LocalGet(INDEX),
        empty_array(bytes),
        W::Call(linker.import(Import::InetAddressLookupEntry)),
        W::LocalSet(SCOPE),
        W::LocalSet(ADDRESS),
        W::LocalGet(ARRAY),
        cast(array),
        W::LocalGet(INDEX),
    ]);
    address_record(ADDRESS, NAME, SCOPE, bytes, linker, code);
    code.extend([
        W::ArraySet(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(ARRAY),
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
