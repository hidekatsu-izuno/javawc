//! Java 25 memory segment ranges.
use super::*;

pub(super) fn mismatch<R: Read + Seek>(
    heap: u32,
    linker: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // The JDK checks both references before checking either range.
    nonnull(0, linker, c);
    nonnull(3, linker, c);
    const INDEX: u32 = 6;
    const LIMIT: u32 = 7;
    const LEFT: u32 = 8;
    const RIGHT: u32 = 9;
    const LEFT_BASE: u32 = 10;
    const RIGHT_BASE: u32 = 11;
    for (segment, data, base) in [(0, LEFT, LEFT_BASE), (3, RIGHT, RIGHT_BASE)] {
        let start = segment + 1;
        let end = segment + 2;
        // Reuse the 'to' argument for the length. The unsigned range check
        // rejects reversed and overflowing ranges before narrowing to i32.
        c.extend([
            W::LocalGet(end),
            W::LocalGet(start),
            W::I64Sub,
            W::LocalSet(end),
        ]);
        range(heap, segment, start, Some(end), linker, c);
        field(heap, 0, segment, c);
        c.extend([W::LocalSet(data)]);
        field(heap, OFFSET, segment, c);
        c.extend([
            W::LocalGet(start),
            W::I32WrapI64,
            W::I32Add,
            W::LocalSet(base),
        ]);
    }

    check_segment(heap, 0, linker, c)?;
    check_segment(heap, 3, linker, c)?;
    c.extend([
        W::LocalGet(2),
        W::LocalGet(5),
        W::LocalGet(2),
        W::LocalGet(5),
        W::I64LtU,
        W::Select,
        W::I32WrapI64,
        W::LocalSet(LIMIT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LIMIT),
        W::I32Eq,
        W::BrIf(1),
    ]);
    for (data, base) in [(LEFT, LEFT_BASE), (RIGHT, RIGHT_BASE)] {
        c.extend([
            W::LocalGet(data),
            W::LocalGet(base),
            W::LocalGet(INDEX),
            W::I32Add,
            storage::read(linker)?,
        ]);
    }
    c.extend([
        W::I32Ne,
        W::BrIf(1),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        // Only equal ranges of equal length have no mismatch.
        W::I64Const(-1),
        W::LocalGet(INDEX),
        W::I64ExtendI32U,
        W::LocalGet(INDEX),
        W::LocalGet(LIMIT),
        W::I32Eq,
        W::LocalGet(2),
        W::LocalGet(5),
        W::I64Eq,
        W::I32And,
        W::Select,
    ]);
    let bytes = PAYLOAD;
    Ok(vec![
        ValType::I32,
        ValType::I32,
        bytes,
        bytes,
        ValType::I32,
        ValType::I32,
    ])
}

pub(super) fn slice<R: Read + Seek>(
    heap: u32,
    linker: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Even an invalid alignment must not hide a range violation.
    range(heap, 0, 1, Some(2), linker, c);
    c.extend([
        W::LocalGet(3),
        W::I64Const(0),
        W::I64LeS,
        W::LocalGet(3),
        W::I64Popcnt,
        W::I64Const(1),
        W::I64Ne,
        W::I32Or,
    ]);
    reject(Builtin::IllegalArgumentException, linker, c);
    address(heap, 0, c);
    c.extend([W::LocalGet(1), W::I64Add]);
    storage::limit_alignment(0, linker, c)?;
    c.extend([
        W::LocalGet(3),
        W::I64Const(1),
        W::I64Sub,
        W::I64And,
        W::I64Eqz,
        W::I32Eqz,
    ]);
    reject(Builtin::IllegalArgumentException, linker, c);
    field(heap, 0, 0, c);
    field(heap, OFFSET, 0, c);
    c.extend([
        W::LocalGet(1),
        W::I32WrapI64,
        W::I32Add,
        W::LocalGet(2),
        W::I32WrapI64,
    ]);
    field(heap, READ_ONLY, 0, c);
    field(heap, SCOPE, 0, c);
    field(heap, BASE, 0, c);
    c.push(W::StructNew(heap));
    Ok(vec![])
}
