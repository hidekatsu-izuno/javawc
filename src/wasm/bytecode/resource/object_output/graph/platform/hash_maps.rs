//! Serialize the HashMap slot of both hash map families.

use super::*;
use crate::wasm::bytecode::collections::map::wire as table;

pub(super) fn write<R: Read + Seek>(
    stream: u32,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    for (kind, index) in [
        (b'F', table::WIRE_LOAD_FACTOR),
        (b'I', table::WIRE_THRESHOLD),
    ] {
        let mut value = Vec::new();
        field(class, index, 1, &mut value);
        primitive(stream, kind, value, linker, code)?;
    }
    // The two custom integers are written together in one primitive block.
    tag(stream, 0x77, linker, code)?;
    tag(stream, 8, linker, code)?;
    let mut capacity = Vec::new();
    table::capacity(class, 1, linker, &mut capacity)?;
    primitive(stream, b'I', capacity, linker, code)?;
    let mut size = Vec::new();
    field(class, table::WIRE_SIZE, 1, &mut size);
    primitive(stream, b'I', size, linker, code)?;

    let locals = table::write_entries(
        class,
        1,
        |key, value, linker, code| {
            write_member(key, linker, code);
            write_member(value, linker, code);
        },
        linker,
        code,
    )?;
    tag(stream, TC_ENDBLOCKDATA, linker, code)?;
    Ok(locals)
}
