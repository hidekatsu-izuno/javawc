//! ByteBuffer alignment uses the same logical addresses as foreign memory.
use super::*;
use crate::wasm::bytecode::{concat, documents::virtual_call};

pub(super) fn offset<R: Read + Seek>(
    layout: Layout,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let heap_limit = if l.classes.target_release() >= 25 {
        1
    } else {
        8
    };
    let mut reject =
        |value: u32, prefix: &str, exception: Builtin, c: &mut Vec<W<'static>>| -> Result<()> {
            let chars = l.classes.load("[C")?;
            c.extend([
                W::If(BlockType::Empty),
                W::Call(concat::word(prefix, l)),
                W::LocalGet(value),
                W::I64ExtendI32S,
                W::Call(l.integral_chars()),
                cast(chars),
                W::StructNew(l.runtime_string()),
                W::Call(l.concatenate_strings(2)),
                W::LocalSet(3),
            ]);
            exceptions::throw_new_with_message(l.exception(exception), W::LocalGet(3), c);
            c.push(W::End);
            Ok(())
        };
    c.extend([W::LocalGet(1), W::I32Const(0), W::I32LtS]);
    reject(
        1,
        "Index less than zero: ",
        Builtin::IllegalArgumentException,
        c,
    )?;
    c.extend([
        W::LocalGet(2),
        W::I32Const(1),
        W::I32LtS,
        W::LocalGet(2),
        W::I32Popcnt,
        W::I32Const(1),
        W::I32Ne,
        W::I32Or,
    ]);
    reject(
        2,
        "Unit size not a power of two: ",
        Builtin::IllegalArgumentException,
        c,
    )?;
    layout.flag(0, DIRECT, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::I32Const(heap_limit),
        W::I32GtS,
    ]);
    reject(
        2,
        "Unit size unsupported for non-direct buffers: ",
        Builtin::UnsupportedOperationException,
        c,
    )?;
    c.push(W::End);
    // Direct allocations start at a multiple of 2^32. Attached foreign
    // segments can have their own base in addition to the view's byte offset.
    layout.address(0, 1, c);
    if l.classes.target_release() >= 22 {
        let direct = l.classes.load_builtin(Builtin::Nio(DirectByteBuffer));
        c.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(direct)),
            W::If(BlockType::Result(ValType::I32)),
        ]);
        crate::wasm::bytecode::documents::field(direct, DIRECT_BASE, 0, c);
        c.extend([W::I32WrapI64, W::Else, W::I32Const(0), W::End, W::I32Add]);
    }
    c.extend([W::LocalGet(2), W::I32Const(1), W::I32Sub, W::I32And]);
    Ok(vec![PAYLOAD])
}

pub(super) fn slice<R: Read + Seek>(
    layout: Layout,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let offset = virtual_call(Builtin::Nio(ByteBuffer), "alignmentOffset", "(II)I", l)?;
    // Reuse the indexed view constructor with start and length in slots 1 and 2.
    // Compute the end first so the unit argument remains available.
    layout.get(0, LIMIT, c);
    c.push(W::LocalGet(0));
    layout.get(0, LIMIT, c);
    c.extend([W::LocalGet(1), W::Call(offset), W::I32Sub, W::LocalSet(2)]);
    layout.get(0, POSITION, c);
    c.extend([W::I32Const(0), W::LocalGet(0)]);
    layout.get(0, POSITION, c);
    c.extend([
        W::LocalGet(1),
        W::Call(offset),
        W::I32Sub,
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Sub,
        W::I32And,
        W::I32Add,
        W::LocalSet(1),
    ]);
    // If the aligned range falls outside the original bounds, anchor
    // the empty slice at the original position, as ByteBuffer does.
    c.push(W::LocalGet(1));
    layout.get(0, LIMIT, c);
    c.extend([W::I32GtU, W::LocalGet(2)]);
    layout.get(0, POSITION, c);
    c.extend([W::I32LtS, W::I32Or, W::If(BlockType::Empty)]);
    layout.get(0, POSITION, c);
    c.extend([
        W::LocalSet(1),
        W::I32Const(0),
        W::LocalSet(2),
        W::Else,
        W::LocalGet(2),
        W::LocalGet(1),
        W::I32Sub,
        W::LocalSet(2),
        W::End,
    ]);
    let mut locals = vec![ValType::I32];
    locals.extend(layout.view(View::IndexedSlice, l, c));
    Ok(locals)
}
