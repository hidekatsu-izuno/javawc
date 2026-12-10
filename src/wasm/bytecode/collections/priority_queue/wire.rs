//! Serialization access to the PriorityQueue heap and default fields.

use super::*;

pub(in crate::wasm::bytecode) const WIRE_SIZE: u32 = SIZE;
pub(in crate::wasm::bytecode) const WIRE_ORDERING: u32 = ORDERING;

pub(in crate::wasm::bytecode) fn restore<R: Read + Seek>(
    owner: u32,
    size: u32,
    heap: u32,
    index: u32,
    read_value: [W<'static>; 2],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let layout = Layout::load(linker)?;
    let legacy = linker.classes.target_release() == 8;
    let sift_down = layout.internal(linker, "siftDown", SIFT)?;
    let ordering = linker.classes.load_builtin(Builtin::Sam(COMPARATOR));
    read(layout.queue, ORDERING, owner, code);
    linker.checked_cast(ordering, heap, code);
    code.push(W::Drop);

    receiver(layout.queue, owner, code);
    code.push(W::LocalGet(size));
    if !legacy {
        code.extend([
            W::I32Eqz,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
            W::LocalGet(size),
            W::End,
        ]);
    }
    code.extend([
        W::ArrayNewDefault(layout.object_array),
        W::LocalTee(heap),
        set(layout.queue, ELEMENTS),
    ]);

    begin(index, code);
    visit_size(layout, owner, size, legacy, code);
    heap_array(layout, owner, heap, legacy, code);
    code.push(W::LocalGet(index));
    code.extend(read_value);
    code.push(W::ArraySet(layout.array));
    end(index, code);

    read(layout.queue, SIZE, owner, code);
    code.push(W::LocalSet(size));
    read(layout.queue, ELEMENTS, owner, code);
    code.push(W::LocalSet(heap));
    heapify(layout, owner, heap, size, index, sift_down, code);
    Ok(())
}

pub(in crate::wasm::bytecode) fn write_entries<R: Read + Seek>(
    mut write: impl FnMut(Vec<W<'static>>, &mut Linker<R>, &mut Vec<W<'static>>),
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let layout = Layout::load(linker)?;
    let legacy = linker.classes.target_release() == 8;
    let (size, heap, index) = (2, 3, 4);

    if !legacy {
        read(layout.queue, SIZE, 1, code);
        code.push(W::LocalSet(size));
        read(layout.queue, ELEMENTS, 1, code);
        code.push(W::LocalSet(heap));
    }
    begin(index, code);
    visit_size(layout, 1, size, legacy, code);
    let mut value = Vec::new();
    heap_array(layout, 1, heap, legacy, &mut value);
    value.extend([W::LocalGet(index), W::ArrayGet(layout.array)]);
    write(value, linker, code);
    end(index, code);
    Ok(vec![ValType::I32, PAYLOAD, ValType::I32])
}

fn begin(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
    ]);
}

fn visit_size(layout: Layout, owner: u32, size: u32, legacy: bool, code: &mut Vec<W<'static>>) {
    if legacy {
        read(layout.queue, SIZE, owner, code);
    } else {
        code.push(W::LocalGet(size));
    }
    code.extend([W::I32GeS, W::BrIf(1)]);
}

fn heap_array(layout: Layout, owner: u32, heap: u32, legacy: bool, code: &mut Vec<W<'static>>) {
    if legacy {
        layout.heap(owner, code);
    } else {
        code.extend([W::LocalGet(heap), cast(layout.array)]);
    }
}

fn end(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
}
