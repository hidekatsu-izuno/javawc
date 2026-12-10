//! Write the EnumMap key type and ordinal order.

use super::*;
use crate::wasm::bytecode::collections::enum_map::wire;

pub(super) fn write<R: Read + Seek>(
    stream: u32,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut key_type = Vec::new();
    field(class, wire::KEY_TYPE, 1, &mut key_type);
    write_member(key_type, linker, code);

    let size = 2;
    field(class, wire::ENTRY_COUNT, 1, code);
    code.push(W::LocalSet(size));
    lists::block_size(stream, size, linker, code)?;
    let locals = wire::write_entries(size, write_member, linker, code)?;
    tag(stream, TC_ENDBLOCKDATA, linker, code)?;
    Ok(locals)
}
