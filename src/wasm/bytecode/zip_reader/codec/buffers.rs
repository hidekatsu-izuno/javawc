//! ByteBuffer views for codecs, including the live input cursor.

use super::super::super::nio::{Class as Nio, Layout, POSITION as BUFFER_POSITION};
use super::*;

pub(super) const BYTE_BUFFER: Builtin = Builtin::Nio(Nio::ByteBuffer);

pub(super) fn store_input(class: u32, code: &mut Vec<W<'static>>) {
    set(class, 0, INPUT_BUFFER, [W::LocalGet(1)], code);
    set(class, 0, INPUT, [W::RefNull(NULL_REF)], code);
}

pub(super) fn input_remaining<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let input = 1;
    let layout = Layout::load(linker)?;
    field(class, INPUT_BUFFER, 0, code);
    code.extend([
        W::LocalTee(input),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    remaining(class, code);
    code.push(W::Else);
    layout.remaining(input, code);
    code.push(W::End);
    Ok(())
}

pub(super) fn dictionary_range<R: Read + Seek>(
    inflate: bool,
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    layout.contents(1, code);
    if !inflate && linker.classes.target_release() == 11 {
        let direct = virtual_call(BYTE_BUFFER, "isDirect", "()Z", linker)?;
        code.extend([
            W::LocalGet(1),
            W::Call(direct),
            W::If(BlockType::Result(ValType::I32)),
        ]);
        layout.position_address(1, code);
        code.extend([W::Else, W::I32Const(0), W::End]);
    } else {
        layout.position_address(1, code);
    }
    layout.remaining(1, code);
    Ok(())
}

pub(super) fn consume_dictionary(layout: Layout, code: &mut Vec<W<'static>>) {
    use super::super::super::nio::LIMIT;
    layout.set(1, BUFFER_POSITION, code, |code| layout.get(1, LIMIT, code));
}

pub(super) fn position(layout: Layout, object: u32, code: &mut Vec<W<'static>>) {
    layout.get(object, BUFFER_POSITION, code);
}

pub(super) fn advance_from(
    layout: Layout,
    object: u32,
    start: impl FnOnce(&mut Vec<W<'static>>),
    count: u32,
    code: &mut Vec<W<'static>>,
) {
    layout.set(object, BUFFER_POSITION, code, |code| {
        start(code);
        code.extend([W::LocalGet(count), W::I32Add]);
    });
}
