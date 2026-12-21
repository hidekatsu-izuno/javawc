//! Factory entries belong to a shared non-indexable pool. Their negative
//! indices describe the shape of the entry, not a position in a table.
use super::*;

pub(super) fn instance<R: Read + Seek>(l: &mut Linker<R>) -> [W<'static>; 7] {
    let slot = l.object_constant(Builtin::MemberEntry(TemporaryPool), "INSTANCE").index;
    [
        W::GlobalGet(slot),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNew(TemporaryPool.ty(l)),
        W::GlobalSet(slot),
        W::End,
        W::GlobalGet(slot),
    ]
}

pub(in crate::wasm::bytecode) fn detached<R: Read + Seek>(
    kind: Class,
    l: &mut Linker<R>,
) -> impl Iterator<Item = W<'static>> + use<R> {
    instance(l).into_iter().chain([
        W::I32Const(index(kind)),
        W::StructNew(kind.ty(l)),
    ])
}

fn index(kind: Class) -> i32 {
    match kind {
        PoolUtf8Entry | PoolIntegerEntry | PoolFloatEntry | PoolLongEntry | PoolDoubleEntry => -1,
        PoolClassEntry | PoolStringEntry | ParsedModuleEntry | ParsedPackageEntry => -2,
        ParsedNameAndTypeEntry | ParsedMethodRefEntry | ParsedInterfaceMethodRefEntry
        | ParsedFieldRefEntry => -3,
        _ => unreachable!(),
    }
}

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let kind = match m.name {
        "utf8Entry" => PoolUtf8Entry,
        "intEntry" => PoolIntegerEntry,
        "floatEntry" => PoolFloatEntry,
        "longEntry" => PoolLongEntry,
        "doubleEntry" => PoolDoubleEntry,
        "classEntry" => PoolClassEntry,
        "stringEntry" => PoolStringEntry,
        "moduleEntry" => ParsedModuleEntry,
        "packageEntry" => ParsedPackageEntry,
        "nameAndTypeEntry" => ParsedNameAndTypeEntry,
        "fieldRefEntry" => ParsedFieldRefEntry,
        "methodRefEntry" => ParsedMethodRefEntry,
        "interfaceMethodRefEntry" => ParsedInterfaceMethodRefEntry,
        "canWriteDirect" => {
            nonnull(1, l, c);
            c.push(W::I32Const(0));
            return;
        }
        _ => {
            throw(Builtin::UnsupportedOperationException, l, c);
            return;
        }
    };
    c.push(W::LocalGet(1));
    if index(kind) == -3 {
        c.push(W::LocalGet(2));
    }
    c.extend([W::LocalGet(0), W::I32Const(index(kind)), W::StructNew(kind.ty(l))]);
}
