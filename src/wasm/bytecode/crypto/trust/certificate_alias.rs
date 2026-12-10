//! Find an alias using Java certificate equality.

use super::*;
use crate::wasm::bytecode::{collections, documents::virtual_call};

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CERTIFICATE: u32 = 1;
    const ALIASES: u32 = 2;
    const ALIAS: u32 = 3;
    const CANDIDATE: u32 = 4;

    check_store(class, linker, code);
    code.extend([
        W::LocalGet(CERTIFICATE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        NULL.clone(),
        W::Return,
        W::End,
    ]);

    let store = Builtin::Crypto(KeyStore);
    let enumeration = Builtin::Collections(collections::Class::Enumeration);
    let aliases = virtual_call(store, "aliases", "()Ljava/util/Enumeration;", linker)?;
    let has_next = virtual_call(enumeration, "hasMoreElements", "()Z", linker)?;
    let next = virtual_call(enumeration, "nextElement", "()Ljava/lang/Object;", linker)?;
    let certificate = virtual_call(store, "getCertificate", CERT, linker)?;
    let equal = virtual_call(
        Builtin::Crypto(Certificate),
        "equals",
        "(Ljava/lang/Object;)Z",
        linker,
    )?;

    code.extend([
        W::LocalGet(0),
        W::Call(aliases),
        W::LocalSet(ALIASES),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ALIASES),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ALIASES),
        W::Call(next),
        W::LocalSet(ALIAS),
        W::LocalGet(0),
        W::LocalGet(ALIAS),
        W::Call(certificate),
        W::LocalTee(CANDIDATE),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(CANDIDATE),
        W::LocalGet(CERTIFICATE),
        W::Call(equal),
        W::I32Eqz,
        W::BrIf(0),
    ]);

    native(class, code);
    text(ALIAS, linker, code)?;
    array_template("[C", linker, code)?;
    code.extend([
        W::Call(linker.import(Import::KeyStoreUnqualifyAlias)),
        W::LocalTee(CANDIDATE),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(ALIAS),
        W::Else,
        W::LocalGet(CANDIDATE),
        W::StructNew(linker.runtime_string()),
        W::End,
        W::Return,
        W::End,
        W::End,
        NULL.clone(),
    ]);
    Ok(vec![PAYLOAD; 3])
}
