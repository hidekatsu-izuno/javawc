//! Snapshot Hashtable under its monitor before serializing objects.

use super::*;
use crate::wasm::bytecode::{
    collections::map::{
        hashtable::wire as table,
        wire::{WIRE_LOAD_FACTOR, WIRE_SIZE, WIRE_THRESHOLD},
    },
    monitor,
};

pub(super) fn write<R: Read + Seek>(
    stream: u32,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let caught = 2 + table::SNAPSHOT_LOCALS.len() as u32;
    let enter = linker.monitor(monitor::Operation::Enter);
    let exit = linker.monitor(monitor::Operation::Exit);
    code.extend([W::LocalGet(1), W::Call(enter), W::Block(BlockType::Empty)]);
    exceptions::open_catch(code);
    for (kind, index) in [(b'F', WIRE_LOAD_FACTOR), (b'I', WIRE_THRESHOLD)] {
        let mut value = Vec::new();
        field(class, index, 1, &mut value);
        primitive(stream, kind, value, linker, code)?;
    }
    tag(stream, 0x77, linker, code)?;
    tag(stream, 8, linker, code)?;
    let mut capacity = Vec::new();
    table::capacity(class, linker, &mut capacity)?;
    primitive(stream, b'I', capacity, linker, code)?;
    let mut size = Vec::new();
    field(class, WIRE_SIZE, 1, &mut size);
    primitive(stream, b'I', size, linker, code)?;
    table::snapshot(class, linker, code)?;
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(caught),
        W::LocalGet(1),
        W::Call(exit),
        W::LocalGet(caught),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(1),
        W::Call(exit),
    ]);
    table::write_pairs(write_member, linker, code);
    tag(stream, TC_ENDBLOCKDATA, linker, code)?;
    Ok(table::SNAPSHOT_LOCALS
        .into_iter()
        .chain([PAYLOAD])
        .collect())
}
