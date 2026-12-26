//! Element-wise copies between memory segments. Offsets are in bytes, while
//! the count is in elements of either layout.
use super::*;

const COPY: &str = concat!(
    "(Ljava/lang/foreign/MemorySegment;Ljava/lang/foreign/ValueLayout;J",
    "Ljava/lang/foreign/MemorySegment;Ljava/lang/foreign/ValueLayout;JJ)V",
);

pub(super) fn emit<R: Read + Seek>(
    allocate: bool,
    class: u32,
    heap: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let size = virtual_call(Builtin::Foreign(Layout), "byteSize", "()J", l)?;
    let align = virtual_call(Builtin::Foreign(Layout), "byteAlignment", "()J", l)?;
    if allocate {
        for arg in [2, 3, 1] {
            nonnull(arg, l, c);
        }
        // Validate both layouts before reserving any storage.
        c.extend([
            W::LocalGet(1),
            W::Call(size),
            W::LocalTee(7),
            W::LocalGet(3),
            W::Call(size),
            W::I64Ne,
            W::LocalGet(5),
            W::I64Const(i64::MAX),
            W::LocalGet(7),
            W::I64DivU,
            W::I64GtU,
            W::I32Or,
        ]);
        reject(Builtin::IllegalArgumentException, l, c);
        let alloc = virtual_call(
            Builtin::Foreign(Allocator),
            "allocate",
            "(JJ)Ljava/lang/foreign/MemorySegment;",
            l,
        )?;
        let copy = static_call(class, Builtin::Foreign(Segment), "copy", COPY, l)?;
        c.extend([
            W::LocalGet(0),
            W::LocalGet(7),
            W::LocalGet(5),
            W::I64Mul,
            W::LocalGet(1),
            W::Call(align),
            W::Call(alloc),
            W::LocalSet(6),
            W::LocalGet(2),
            W::LocalGet(3),
            W::LocalGet(4),
            W::LocalGet(6),
            W::LocalGet(1),
            W::I64Const(0),
            W::LocalGet(5),
            W::Call(copy),
            W::LocalGet(6),
        ]);
        return Ok(vec![PAYLOAD, ValType::I64]);
    }

    const SRC: u32 = 0;
    const DST: u32 = 3;
    const COUNT: u32 = 6;
    const WIDTH: u32 = 7;
    const SRC_ALIGN: u32 = 8;
    const DST_ALIGN: u32 = 9;
    const BYTES: u32 = 10;
    const DATA: u32 = 11;
    const START: u32 = 12;
    const END: u32 = 13;
    const LEFT: u32 = 14;
    const RIGHT: u32 = 15;
    const TEMP: u32 = 16;

    for arg in [SRC, SRC + 1, DST, DST + 1] {
        nonnull(arg, l, c);
    }
    c.extend([W::LocalGet(COUNT), W::I64Const(0), W::I64LtS]);
    reject(Builtin::IndexOutOfBoundsException, l, c);
    c.extend([
        W::LocalGet(SRC + 1),
        W::Call(size),
        W::LocalTee(WIDTH),
        W::LocalGet(DST + 1),
        W::Call(size),
        W::I64Ne,
    ]);
    reject(Builtin::IllegalArgumentException, l, c);
    for (segment, alignment) in [(SRC, SRC_ALIGN), (DST, DST_ALIGN)] {
        c.extend([
            W::LocalGet(segment + 1),
            W::Call(align),
            W::LocalTee(alignment),
            W::LocalGet(WIDTH),
            W::I64GtU,
        ]);
        reject(Builtin::IllegalArgumentException, l, c);
    }
    for (segment, alignment) in [(SRC, SRC_ALIGN), (DST, DST_ALIGN)] {
        address(heap, segment, c);
        c.extend([W::LocalGet(segment + 2), W::I64Add]);
        storage::limit_alignment(segment, l, c)?;
        c.extend([
            W::LocalGet(alignment),
            W::I64Const(1),
            W::I64Sub,
            W::I64And,
            W::I64Eqz,
            W::I32Eqz,
        ]);
        reject(Builtin::IllegalArgumentException, l, c);
    }
    c.extend([
        W::LocalGet(COUNT),
        W::I64Const(i64::MAX),
        W::LocalGet(WIDTH),
        W::I64DivU,
        W::I64GtU,
    ]);
    reject(Builtin::IndexOutOfBoundsException, l, c);
    c.extend([
        W::LocalGet(COUNT),
        W::LocalGet(WIDTH),
        W::I64Mul,
        W::LocalSet(BYTES),
    ]);
    range(heap, SRC, SRC + 2, Some(BYTES), l, c);
    field(heap, READ_ONLY, DST, c);
    reject(Builtin::IllegalArgumentException, l, c);
    range(heap, DST, DST + 2, Some(BYTES), l, c);
    check_segment(heap, SRC, l, c)?;
    check_segment(heap, DST, l, c)?;

    // array.copy has memmove semantics. Swap the bytes in-place only after
    // moving the entire range, so partial overlap needs no scratch array.
    for segment in [DST, SRC] {
        field(heap, 0, segment, c);
        if segment == DST {
            c.push(W::LocalTee(DATA));
        }
        field(heap, OFFSET, segment, c);
        c.extend([W::LocalGet(segment + 2), W::I32WrapI64, W::I32Add]);
        if segment == DST {
            c.push(W::LocalTee(START));
        }
    }
    let order = virtual_call(
        Builtin::Foreign(Value),
        "order",
        "()Ljava/nio/ByteOrder;",
        l,
    )?;
    c.extend([
        W::LocalGet(BYTES),
        W::I32WrapI64,
        storage::copy(l)?,
        W::LocalGet(WIDTH),
        W::I64Const(1),
        W::I64Eq,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(SRC + 1),
        W::Call(order),
        W::LocalGet(DST + 1),
        W::Call(order),
        W::RefEq,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(START),
        W::LocalGet(BYTES),
        W::I32WrapI64,
        W::I32Add,
        W::LocalSet(END),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(START),
        W::LocalGet(END),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(START),
        W::LocalTee(LEFT),
        W::LocalGet(WIDTH),
        W::I32WrapI64,
        W::I32Add,
        W::LocalTee(START),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(RIGHT),
        W::Loop(BlockType::Empty),
        W::LocalGet(DATA),
        W::LocalGet(LEFT),
        storage::read(l)?,
        W::LocalSet(TEMP),
        W::LocalGet(DATA),
        W::LocalGet(LEFT),
        W::LocalGet(DATA),
        W::LocalGet(RIGHT),
        storage::read(l)?,
        storage::write(l)?,
        W::LocalGet(DATA),
        W::LocalGet(RIGHT),
        W::LocalGet(TEMP),
        storage::write(l)?,
        W::LocalGet(LEFT),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(LEFT),
        W::LocalGet(RIGHT),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(RIGHT),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    let mut locals = vec![ValType::I64; 4];
    locals.push(PAYLOAD);
    locals.extend([ValType::I32; 5]);
    Ok(locals)
}
