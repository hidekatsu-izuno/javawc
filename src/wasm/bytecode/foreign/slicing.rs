//! Segment-backed allocators return views sharing the source's scope and bytes.
use super::*;

const SEGMENT: u32 = 0;
const CURSOR: u32 = 1;

// Locals shared by both implementations of allocate(long, long).
const BYTES: u32 = 1;
const ALIGN: u32 = 2;

fn check_arguments<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    // Allocation rejects invalid arguments before checking slice bounds.
    c.extend([
        W::LocalGet(BYTES),
        W::I64Const(0),
        W::I64LtS,
        W::LocalGet(ALIGN),
        W::I64Const(0),
        W::I64LeS,
        W::I32Or,
        W::LocalGet(ALIGN),
        W::I64Popcnt,
        W::I64Const(1),
        W::I64Ne,
        W::I32Or,
    ]);
    reject(Builtin::IllegalArgumentException, l, c);
}

// The segment and the starting offset are already on the operand stack.
fn slice<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(BYTES),
        W::LocalGet(ALIGN),
        W::Call(virtual_call(
            Builtin::Foreign(Segment),
            "asSlice",
            "(JJJ)Ljava/lang/foreign/MemorySegment;",
            l,
        )?),
    ]);
    Ok(())
}

pub(super) fn prefix<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check_arguments(l, c);
    c.extend([W::LocalGet(0), W::I64Const(0)]);
    slice(l, c)?;
    Ok(vec![])
}

pub(super) fn emit<R: Read + Seek>(
    factory: Option<bool>,
    heap: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if let Some(slicing) = factory {
        nonnull(0, l, c);
        field(heap, READ_ONLY, 0, c);
        reject(Builtin::IllegalArgumentException, l, c);
        // OpenJDK memory segments implement SegmentAllocator directly.
        // Only a slicing allocator needs a separate object to hold its cursor.
        c.push(W::LocalGet(0));
        if slicing {
            let allocator = l.builtin_instance(Builtin::Foreign(SliceAllocator));
            c.extend([W::I64Const(0), W::StructNew(allocator)]);
        }
        return Ok(vec![]);
    }

    const SOURCE: u32 = 3;
    const START: u32 = 4;
    let allocator = l.builtin_instance(Builtin::Foreign(SliceAllocator));
    check_arguments(l, c);
    field(allocator, SEGMENT, 0, c);
    c.push(W::LocalTee(SOURCE));
    // Align the absolute address, including any offset of the source view.
    // Padding is -(address + cursor) modulo the power-of-two alignment.
    field(allocator, CURSOR, 0, c);
    c.extend([W::LocalTee(START), W::I64Const(0)]);
    address(heap, SOURCE, c);
    c.extend([
        W::LocalGet(START),
        W::I64Add,
        W::I64Sub,
        W::LocalGet(ALIGN),
        W::I64Const(1),
        W::I64Sub,
        W::I64And,
        W::I64Add,
        W::LocalTee(START),
    ]);
    slice(l, c)?;

    // Commit only after asSlice validated the size and alignment. As in
    // OpenJDK, creating a view does not itself access the scoped memory.
    c.extend([
        W::LocalGet(0),
        cast(allocator),
        W::LocalGet(START),
        W::LocalGet(BYTES),
        W::I64Add,
        W::StructSet {
            struct_type_index: allocator,
            field_index: CURSOR,
        },
    ]);
    Ok(vec![PAYLOAD, ValType::I64])
}
