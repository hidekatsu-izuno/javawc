//! Read and write the physical ArrayDeque ring in encounter order.

use super::*;

pub(in crate::wasm::bytecode) fn restore<R: Read + Seek>(
    owner: u32,
    size: u32,
    index: u32,
    read_value: [W<'static>; 2],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let layout = Layout::load(linker)?;
    receiver(layout.deque, owner, code);
    ring::initial_length(size, linker.classes.target_release() == 8, code);
    code.extend([
        W::ArrayNewDefault(layout.array),
        set(layout.deque, ELEMENTS),
    ]);
    put(layout.deque, owner, HEAD, W::I32Const(0), code);
    put(layout.deque, owner, TAIL, W::LocalGet(size), code);

    // Elements can refer back to the deque while it is being read. The ring
    // and its final logical size are already visible in that case.
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(size),
        W::I32GeS,
        W::BrIf(1),
    ]);
    read(layout.deque, ELEMENTS, owner, code);
    code.extend([cast(layout.storage), W::LocalGet(index)]);
    code.extend(read_value);
    code.extend([
        W::ArraySet(layout.storage),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn write_entries<R: Read + Seek>(
    mut write: impl FnMut(Vec<W<'static>>, &mut Linker<R>, &mut Vec<W<'static>>),
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Local 2 carries the header count before the ring traversal starts.
    let state = State::at(3);
    let index = 7;
    let layout = Layout::load(linker)?;
    let legacy = linker.classes.target_release() == 8;
    state.read(layout, 1, code);
    code.extend([
        W::LocalGet(state.head),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
    ]);
    if legacy {
        read(layout.deque, TAIL, 1, code);
    } else {
        code.push(W::LocalGet(state.tail));
    }
    code.extend([W::I32Eq, W::BrIf(1)]);

    let mut value = Vec::new();
    if legacy {
        read(layout.deque, ELEMENTS, 1, &mut value);
        value.extend([
            cast(layout.storage),
            W::LocalGet(index),
            W::ArrayGet(layout.storage),
        ]);
    } else {
        state.element(layout, index, &mut value);
    }
    write(value, linker, code);
    step(index, state.length, false, code);
    code.extend([W::LocalSet(index), W::Br(0), W::End, W::End]);

    Ok(std::iter::once(ValType::I32)
        .chain(STATE_LOCALS)
        .chain([ValType::I32])
        .collect())
}
