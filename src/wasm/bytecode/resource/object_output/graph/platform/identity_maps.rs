//! Write the IdentityHashMap default size and legacy custom entries.

use super::*;
use crate::wasm::bytecode::collections::map::{identity::wire, wire::WIRE_SIZE};

pub(super) fn write<R: Read + Seek>(
    stream: u32,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut size = Vec::new();
    field(class, WIRE_SIZE, 1, &mut size);
    primitive(stream, b'I', size.clone(), linker, code)?;
    tag(stream, 0x77, linker, code)?;
    tag(stream, 4, linker, code)?;
    primitive(stream, b'I', size, linker, code)?;
    let locals = wire::write_entries(class, 1, write_member, linker, code)?;
    tag(stream, TC_ENDBLOCKDATA, linker, code)?;
    Ok(locals)
}
