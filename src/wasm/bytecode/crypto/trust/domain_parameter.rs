//! The public configuration argument to domain keystore loading and storage.

use super::*;
use crate::wasm::bytecode::{collections, instant::static_call};

pub(super) const CONFIGURATION: u32 = 0;
pub(super) const PROTECTIONS: u32 = 1;

pub(super) fn construct<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let map = Builtin::Collections(collections::Class::HashMap);
    let collections = Builtin::Collections(collections::Class::Collections);
    let (map, initialize) = collections::constructor(class, map, "(Ljava/util/Map;)V", linker)?;
    let unmodifiable = static_call(
        class,
        collections,
        "unmodifiableMap",
        "(Ljava/util/Map;)Ljava/util/Map;",
        linker,
    )?;
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        literal("invalid null input", linker),
        code,
    );
    code.push(W::End);
    set_field(class, CONFIGURATION, [W::LocalGet(1)], code);
    set_field(
        class,
        PROTECTIONS,
        [
            W::StructNewDefault(map),
            W::LocalTee(3),
            W::LocalGet(2),
            W::Call(initialize),
            W::LocalGet(3),
            W::Call(unmodifiable),
        ],
        code,
    );
    Ok(vec![PAYLOAD])
}
