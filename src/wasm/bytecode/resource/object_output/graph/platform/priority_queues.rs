//! Write the PriorityQueue default fields and its heap-order element data.

use super::*;
use crate::wasm::bytecode::collections::priority_queue::wire;

pub(super) fn write<R: Read + Seek>(
    stream: u32,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut size = Vec::new();
    field(class, wire::WIRE_SIZE, 1, &mut size);
    primitive(stream, b'I', size, linker, code)?;
    let mut ordering = Vec::new();
    field(class, wire::WIRE_ORDERING, 1, &mut ordering);
    write_member(ordering, linker, code);

    let capacity = 2;
    field(class, wire::WIRE_SIZE, 1, code);
    code.extend([
        W::I32Const(1),
        W::I32GtS,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    field(class, wire::WIRE_SIZE, 1, code);
    code.extend([W::I32Const(1), W::I32Add, W::Else, W::I32Const(2), W::End]);
    code.push(W::LocalSet(capacity));
    lists::block_size(stream, capacity, linker, code)?;
    let locals = wire::write_entries(write_member, linker, code)?;
    tag(stream, TC_ENDBLOCKDATA, linker, code)?;
    Ok(locals)
}
