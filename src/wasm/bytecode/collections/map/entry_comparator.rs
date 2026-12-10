//! Comparator factories on Map.Entry.

use super::*;
use crate::wasm::bytecode::{
    documents::{field, nonnull, virtual_call},
    sam::{COMPARABLE, COMPARATOR},
};

const ENTRY: Builtin = Builtin::Collections(MapEntry);
const COMPARATOR_TYPE: Builtin = Builtin::Sam(COMPARATOR);
const ADAPTER: Builtin = Builtin::Collections(EntryComparator);
const BY_KEY: u32 = 0;
const CUSTOM: u32 = 1;
const TEMPORARY: u32 = 3;

pub(super) const NATURAL: &str = "()Ljava/util/Comparator;";
pub(super) const WITH_COMPARATOR: &str = "(Ljava/util/Comparator;)Ljava/util/Comparator;";
pub(super) const COMPARE: &str = "(Ljava/lang/Object;Ljava/lang/Object;)I";

pub(super) fn factory<R: Read + Seek>(
    key: bool,
    custom: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if custom {
        nonnull(0, linker, code);
    }
    code.extend([
        W::I32Const(i32::from(key)),
        if custom {
            W::LocalGet(0)
        } else {
            W::RefNull(NULL_REF)
        },
        W::StructNew(linker.builtin_instance(ADAPTER)),
    ]);
}

pub(super) fn compare<R: Read + Seek>(
    adapter: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(adapter, CUSTOM, 0, code);
    code.extend([
        W::LocalTee(TEMPORARY),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEMPORARY),
    ]);
    projection(adapter, 1, linker, code)?;
    projection(adapter, 2, linker, code)?;
    code.extend([
        W::Call(virtual_call(
            COMPARATOR_TYPE,
            COMPARATOR.method,
            COMPARE,
            linker,
        )?),
        W::Return,
        W::End,
    ]);

    let comparable = Builtin::Sam(COMPARABLE);
    let class = linker.classes.load_builtin(comparable);
    projection(adapter, 1, linker, code)?;
    linker.checked_cast(class, TEMPORARY, code);
    projection(adapter, 2, linker, code)?;
    code.push(W::Call(virtual_call(
        comparable,
        COMPARABLE.method,
        COMPARABLE.descriptor,
        linker,
    )?));
    Ok(vec![PAYLOAD])
}

fn projection<R: Read + Seek>(
    adapter: u32,
    entry: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.classes.load_builtin(ENTRY);
    code.push(W::LocalGet(entry));
    linker.checked_cast(class, TEMPORARY, code);
    code.push(W::LocalSet(TEMPORARY));
    field(adapter, BY_KEY, 0, code);
    code.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(TEMPORARY),
        W::Call(virtual_call(ENTRY, "getKey", NEXT, linker)?),
        W::Else,
        W::LocalGet(TEMPORARY),
        W::Call(virtual_call(ENTRY, "getValue", NEXT, linker)?),
        W::End,
    ]);
    Ok(())
}
