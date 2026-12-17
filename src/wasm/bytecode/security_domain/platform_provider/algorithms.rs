//! Enumerate the installed providers' algorithm properties.

use super::*;

const SET: Builtin = Builtin::Collections(Collection::HashSet);
const ENUMERATION: Builtin = Builtin::Collections(Collection::Enumeration);
const STRING: Builtin = Builtin::String;
const STRING_BOOL: &str = "(Ljava/lang/String;)Z";

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (set, properties, key) = (1, 2, 3);
    let empty_set = static_call(class, COLLECTIONS, "emptySet", "()Ljava/util/Set;", linker)?;
    let empty_text = virtual_call(STRING, "isEmpty", "()Z", linker)?;
    let ends = virtual_call(STRING, "endsWith", STRING_BOOL, linker)?;
    code.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(0),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(0),
        W::Call(empty_text),
        W::BrIf(0),
        W::LocalGet(0),
        W::Call(word(".", linker)),
        W::Call(ends),
        W::BrIf(0),
    ]);

    let length = virtual_call(STRING, "length", "()I", linker)?;
    code.extend([
        W::LocalGet(0),
        W::Call(length),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(4),
    ]);
    super::super::service::change_case(0, true, linker, code)?;
    code.push(W::LocalSet(0));
    let (set_type, init) = collections::constructor(class, SET, "()V", linker)?;
    let array = linker.classes.load("[Ljava/security/Provider;")?;
    let lookup = static_call(
        class,
        LOOKUP,
        "getProviders",
        "()[Ljava/security/Provider;",
        linker,
    )?;
    let keys = virtual_call(PROVIDER, "keys", "()Ljava/util/Enumeration;", linker)?;
    let more = virtual_call(ENUMERATION, "hasMoreElements", "()Z", linker)?;
    let next = virtual_call(ENUMERATION, "nextElement", "()Ljava/lang/Object;", linker)?;
    let prefix = virtual_call(STRING, "startsWith", STRING_BOOL, linker)?;
    let space = virtual_call(STRING, "indexOf", "(I)I", linker)?;
    let substring = virtual_call(STRING, "substring", "(I)Ljava/lang/String;", linker)?;
    let add = virtual_call(SET, "add", "(Ljava/lang/Object;)Z", linker)?;
    let freeze = static_call(
        class,
        COLLECTIONS,
        "unmodifiableSet",
        "(Ljava/util/Set;)Ljava/util/Set;",
        linker,
    )?;
    code.extend([
        W::StructNewDefault(set_type),
        W::LocalTee(set),
        W::Call(init),
        W::Call(lookup),
        W::LocalSet(5),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(6),
        W::LocalGet(5),
        W::RefCastNonNull(wasm_encoder::HeapType::Concrete(array)),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(5),
        W::RefCastNonNull(wasm_encoder::HeapType::Concrete(array)),
        W::LocalGet(6),
        W::ArrayGet(array),
        W::Call(keys),
        W::LocalSet(properties),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(properties),
        W::Call(more),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(properties),
        W::Call(next),
    ]);
    let string = linker.runtime_string();
    linker.checked_cast(string, key, code);
    code.push(W::LocalSet(key));
    super::super::service::change_case(key, true, linker, code)?;
    code.extend([
        W::LocalTee(key),
        W::LocalGet(0),
        W::Call(prefix),
        W::If(BlockType::Empty),
        W::LocalGet(key),
        W::I32Const(32),
        W::Call(space),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(set),
        W::LocalGet(key),
        W::LocalGet(4),
        W::Call(substring),
        W::Call(add),
        W::Drop,
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(6),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(6),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(set),
        W::Call(freeze),
        W::Return,
        W::End,
        W::Call(empty_set),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ])
}
