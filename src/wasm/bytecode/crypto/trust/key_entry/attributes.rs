//! Materialize native PKCS #12 entry attributes as an immutable Java set.

use super::*;

const ATTRIBUTE: Builtin = Builtin::Crypto(Pkcs12Attribute);
const HASH_SET: Builtin = Builtin::Collections(Collection::HashSet);
const COLLECTIONS: Builtin = Builtin::Collections(Collection::Collections);
pub(super) const LOCALS: [ValType; 4] = [PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD];

pub(super) fn load<R: Read + Seek>(
    caller: u32,
    first_local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let entries = first_local;
    let index = first_local + 1;
    let set = first_local + 2;
    let item = first_local + 3;
    let bytes = linker.classes.load("[B")?;
    let array = linker.classes.load("[[B")?;
    let (storage, init_set) = collections::constructor(caller, HASH_SET, "()V", linker)?;
    let (attribute, init_attribute) = collections::constructor(caller, ATTRIBUTE, "([B)V", linker)?;
    let add = virtual_call(HASH_SET, "add", "(Ljava/lang/Object;)Z", linker)?;
    let readonly = static_call(
        caller,
        COLLECTIONS,
        "unmodifiableSet",
        "(Ljava/util/Set;)Ljava/util/Set;",
        linker,
    )?;

    native(caller, code);
    text(1, linker, code)?;
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(bytes),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::Call(linker.import(Import::KeyStoreReadAttributes)),
        W::LocalTee(entries),
        cast(array),
        W::ArrayLen,
        W::I32Eqz,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    values::empty_set(caller, linker, code)?;
    code.extend([
        W::Else,
        W::StructNewDefault(storage),
        W::LocalTee(set),
        W::Call(init_set),
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(entries),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::StructNewDefault(attribute),
        W::LocalTee(item),
        W::LocalGet(entries),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::Call(init_attribute),
        W::LocalGet(set),
        W::LocalGet(item),
        W::Call(add),
        W::Drop,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(set),
        W::Call(readonly),
        W::End,
    ]);
    Ok(())
}
