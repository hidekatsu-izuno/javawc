//! Object stream access to an enum map's ordinal-indexed entries.

use super::*;

pub(in crate::wasm::bytecode) const KEY_TYPE: u32 = KEY_CLASS;
pub(in crate::wasm::bytecode) const ENTRY_COUNT: u32 = SIZE;

pub(in crate::wasm::bytecode) fn initialize<R: Read + Seek>(
    owner: u32,
    key_type: u32,
    universe: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    Layout::new(linker)?.initialize(owner, key_type, universe, linker, code)
}

pub(in crate::wasm::bytecode) fn write_entries<R: Read + Seek>(
    size: u32,
    mut write_value: impl FnMut(Vec<W<'static>>, &mut Linker<R>, &mut Vec<W<'static>>),
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let layout = Layout::new(linker)?;
    let (index, value) = (3, 4);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(size),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(index),
    ]);
    layout.length(1, code);
    code.extend([W::I32GeU, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ArrayIndexOutOfBoundsException),
    ));
    code.push(W::End);
    layout.element(1, VALUES, index, code);
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    let mut key = Vec::new();
    layout.element(1, UNIVERSE, index, &mut key);
    write_value(key, linker, code);
    layout.element(1, VALUES, index, code);
    code.push(W::LocalSet(value));
    let mut mapping = Vec::new();
    unmask(value, linker, &mut mapping);
    write_value(mapping, linker, code);
    code.extend([
        W::LocalGet(size),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(size),
        W::End,
    ]);
    advance(index, code);
    code.extend([W::Br(0), W::End, W::End]);
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD])
}
