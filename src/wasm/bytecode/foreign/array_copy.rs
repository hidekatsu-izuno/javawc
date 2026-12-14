//! MemorySegment.copy overloads with a Java primitive array at one end.
use super::*;
use Primitive::*;
use wasm_encoder::HeapType;

// Each overload takes six parameters (a Java long occupies one Wasm local).
const COUNT: u32 = 5;
const POS: u32 = 6;
const BYTES: u32 = 7;
const STEP: u32 = 8;
const VALUE: u32 = 9;

#[derive(Clone, Copy)]
struct Args {
    segment: u32,
    layout: u32,
    offset: u32,
    array: u32,
    index: u32,
}
const TO_ARRAY: Args = Args {
    segment: 0,
    layout: 1,
    offset: 2,
    array: 3,
    index: 4,
};
const TO_SEGMENT: Args = Args {
    segment: 2,
    layout: 3,
    offset: 4,
    array: 0,
    index: 1,
};

pub(super) fn emit<R: Read + Seek>(
    to_array: bool,
    heap: u32,
    array: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let a = if to_array { TO_ARRAY } else { TO_SEGMENT };
    nonnull(0, l, c);
    nonnull(if to_array { a.array } else { a.segment }, l, c);
    nonnull(a.layout, l, c);
    // In the segment-to-array overload the JDK validates the count before
    // checking the array carrier. The reverse overload checks the array first.
    if to_array {
        c.extend([W::LocalGet(COUNT), W::I32Const(0), W::I32LtS]);
        reject(Builtin::IndexOutOfBoundsException, l, c);
    }

    // boolean[] is not a supported bulk carrier on Java 25, even though
    // individual boolean elements are accessible via JAVA_BOOLEAN.
    for (p, width) in [
        (Byte, 1),
        (Char, 2),
        (Short, 2),
        (Int, 4),
        (Float, 4),
        (Long, 8),
        (Double, 8),
    ] {
        let ty = l.classes.load(&format!("[{}", p.descriptor()))?;
        let layout = l.builtin_instance(Builtin::Foreign(Impl(p)));
        c.extend([
            W::LocalGet(a.layout),
            W::RefTestNonNull(HeapType::Concrete(layout)),
            W::If(BlockType::Empty),
            W::LocalGet(a.array),
            W::RefTestNonNull(HeapType::Concrete(ty)),
            W::I32Eqz,
        ]);
        reject(Builtin::IllegalArgumentException, l, c);

        if !to_array {
            array_range(a, ty, l, c);
        }
        // A bulk operation checks element alignment even for an empty range.
        field(layout, 0, a.layout, c);
        c.extend([W::I64Const(width), W::I64GtU]);
        reject(Builtin::IllegalArgumentException, l, c);
        address(heap, a.segment, c);
        c.extend([W::LocalGet(a.offset), W::I64Add]);
        storage::limit_alignment(a.segment, l, c)?;

        field(layout, 0, a.layout, c);
        c.extend([W::I64Const(1), W::I64Sub, W::I64And, W::I64Eqz, W::I32Eqz]);
        reject(Builtin::IllegalArgumentException, l, c);
        if !to_array {
            field(heap, READ_ONLY, a.segment, c);
            reject(Builtin::IllegalArgumentException, l, c);
        }
        c.extend([
            W::LocalGet(COUNT),
            W::I64ExtendI32U,
            W::I64Const(width),
            W::I64Mul,
            W::LocalSet(BYTES),
        ]);
        range(heap, a.segment, a.offset, Some(BYTES), l, c);
        if to_array {
            array_range(a, ty, l, c);
        }
        check_segment(heap, a.segment, l, c)?;

        field(heap, OFFSET, a.segment, c);
        c.extend([
            W::LocalGet(a.offset),
            W::I32WrapI64,
            W::I32Add,
            W::LocalSet(POS),
        ]);
        if p == Byte {
            // The Java array may be the segment's own backing. Wasm array.copy
            // preserves memmove semantics for both directions of overlap.
            for java_array in [to_array, !to_array] {
                if java_array {
                    c.extend([W::LocalGet(a.array), cast(ty), W::LocalGet(a.index)]);
                } else {
                    field(heap, 0, a.segment, c);
                    c.extend([W::LocalGet(POS)]);
                }
            }
            c.extend([W::LocalGet(COUNT), storage::copy(l)?]);
        } else {
            // Source and destination can now be two views of the same
            // primitive array. Consume each value before overwriting it.
            field(heap, 0, a.segment, c);
            c.extend([
                W::LocalGet(a.array),
                W::RefEq,
                W::LocalGet(a.index),
                W::I32Const(width as i32),
                W::I32Mul,
                W::LocalGet(POS),
                if to_array { W::I32GtU } else { W::I32LtU },
                W::I32And,
                W::If(BlockType::Result(ValType::I32)),
                W::LocalGet(a.index),
                W::LocalGet(COUNT),
                W::I32Add,
                W::I32Const(1),
                W::I32Sub,
                W::LocalSet(a.index),
                W::LocalGet(POS),
                W::LocalGet(BYTES),
                W::I32WrapI64,
                W::I32Add,
                W::I32Const(width as i32),
                W::I32Sub,
                W::LocalSet(POS),
                W::I32Const(-1),
                W::Else,
                W::I32Const(1),
                W::End,
                W::LocalSet(STEP),
            ]);
            let value = match p {
                Long => VALUE + 1,
                Float => VALUE + 2,
                Double => VALUE + 3,
                _ => VALUE,
            };
            c.extend([
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(COUNT),
                W::I32Eqz,
                W::BrIf(1),
                W::LocalGet(a.array),
                cast(ty),
                W::LocalGet(a.index),
            ]);
            if !to_array {
                c.extend([
                    if matches!(p, Char | Short) {
                        W::ArrayGetU(ty)
                    } else {
                        W::ArrayGet(ty)
                    },
                    W::LocalSet(value),
                ]);
            }
            layouts::transfer_at(
                p,
                !to_array,
                heap,
                layout,
                array,
                POS,
                (a.segment, a.layout, value),
                l,
                c,
            )?;
            if to_array {
                c.push(W::ArraySet(ty));
            }
            c.extend([
                W::LocalGet(POS),
                W::I32Const(width as i32),
                W::LocalGet(STEP),
                W::I32Mul,
                W::I32Add,
                W::LocalSet(POS),
                W::LocalGet(a.index),
                W::LocalGet(STEP),
                W::I32Add,
                W::LocalSet(a.index),
                W::LocalGet(COUNT),
                W::I32Const(1),
                W::I32Sub,
                W::LocalSet(COUNT),
                W::Br(0),
                W::End,
                W::End,
            ]);
        }
        c.extend([W::Return, W::End]);
    }
    throw(Builtin::IllegalArgumentException, l, c);
    let mut locals = vec![ValType::I32, ValType::I64, ValType::I32];
    if !to_array {
        locals.extend([ValType::I32, ValType::I64, ValType::F32, ValType::F64]);
    }
    Ok(locals)
}

fn array_range<R: Read + Seek>(a: Args, ty: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    // Widen before adding, so negative and overflowing ranges all fail
    // without ever reaching array.get, array.set, or array.copy.
    c.extend([
        W::LocalGet(a.index),
        W::I64ExtendI32U,
        W::LocalGet(COUNT),
        W::I64ExtendI32U,
        W::I64Add,
        W::LocalGet(a.array),
        cast(ty),
        W::ArrayLen,
        W::I64ExtendI32U,
        W::I64GtU,
    ]);
    reject(Builtin::IndexOutOfBoundsException, l, c);
}
