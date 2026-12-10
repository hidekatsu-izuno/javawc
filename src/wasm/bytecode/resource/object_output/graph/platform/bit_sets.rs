//! Write the serial-persistent BitSet word array.

use super::*;
use crate::wasm::bytecode::collections::bit_set::wire;

pub(super) fn write<R: Read + Seek>(
    stream: u32,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (capacity, used, replacement) = (2, 3, 4);
    wire::trim_capacity(1, capacity, used, replacement, linker, code)?;
    let mut words = Vec::new();
    field(class, wire::BITS, 1, &mut words);
    write_member(words, linker, code);
    tag(stream, TC_ENDBLOCKDATA, linker, code)?;
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD])
}
