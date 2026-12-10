//! Write a deque's size and encounter order using its standard stream format.

use super::*;
use crate::wasm::bytecode::collections::deque::wire;

pub(super) fn write<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let size = 2;
    let measure = virtual_call(
        Builtin::Collections(Collection::ArrayDeque),
        "size",
        "()I",
        linker,
    )?;
    code.extend([W::LocalGet(1), W::Call(measure), W::LocalSet(size)]);
    lists::block_size(stream, size, linker, code)?;
    let locals = wire::write_entries(write_member, linker, code)?;
    tag(stream, TC_ENDBLOCKDATA, linker, code)?;
    Ok(locals)
}
