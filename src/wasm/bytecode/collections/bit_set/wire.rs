//! Object stream access to the BitSet word array.

use super::*;

pub(in crate::wasm::bytecode) const BITS: u32 = WORDS;

pub(in crate::wasm::bytecode) fn trim_capacity<R: Read + Seek>(
    owner: u32,
    capacity: u32,
    used: u32,
    replacement: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    Layout::load(linker)?.trim_capacity(owner, capacity, used, replacement, code);
    Ok(())
}

pub(in crate::wasm::bytecode) fn restore<R: Read + Seek>(
    owner: u32,
    words: u32,
    capacity: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let layout = Layout::load(linker)?;
    code.push(W::LocalGet(words));
    linker.checked_cast(layout.words, words, code);
    code.push(W::LocalSet(words));
    nonnull(words, linker, code);

    layout.set(owner, WORDS, W::LocalGet(words), code);
    layout.receiver(owner, code);
    layout.storage(owner, code);
    code.extend([
        W::ArrayLen,
        W::LocalTee(capacity),
        list::set(layout.class, USED),
        W::LocalGet(owner),
        W::Call(linker.bit_set_helper(Helper::Trim)),
    ]);

    // The serialized array carries the capacity, but the sticky flag itself
    // is transient. A trailing zero word indicates an explicit capacity.
    layout.receiver(owner, code);
    code.extend([
        W::LocalGet(capacity),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    layout.storage(owner, code);
    code.extend([
        W::LocalGet(capacity),
        W::I32Const(1),
        W::I32Sub,
        W::ArrayGet(layout.words),
        W::I64Eqz,
        W::Else,
        W::I32Const(0),
        W::End,
        list::set(layout.class, STICKY),
    ]);
    Ok(())
}
