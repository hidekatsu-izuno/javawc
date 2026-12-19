//! Pack unnormalized sample components for ImageConsumer scanlines.
use super::*;
const KIND_LOCAL: u32 = 3;
const INDEX: u32 = 4;
const LENGTH: u32 = 5;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    owner: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if owner == ColorModel {
        exceptions::throw_new_with_message(
            l.exception(Builtin::UnsupportedOperationException),
            literal("This method is not supported by this color model.", l),
            c,
        );
        return Ok(vec![]);
    }
    let array = l.classes.load("[I")?;
    read(class, FORMAT, c);
    c.push(W::LocalSet(KIND_LOCAL));
    if owner == ComponentColorModel {
        for (kind, count) in [(5, 3), (7, 4)] {
            c.extend([
                W::LocalGet(KIND_LOCAL),
                W::I32Const(kind),
                W::I32LeU,
                W::If(BlockType::Empty),
            ]);
            let detail = format!("This model returns {count} elements in the pixel array.");
            exceptions::throw_new_with_message(
                l.exception(Builtin::IllegalArgumentException),
                literal(&detail, l),
                c,
            );
            c.push(W::End)
        }
    }
    c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::NullPointerException),
    ));
    c.extend([
        W::End,
        W::LocalGet(1),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::ArrayLen,
        W::LocalSet(LENGTH),
    ]);
    let mut sample = vec![
        W::LocalTee(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::If(BlockType::Empty),
    ];
    throw_array_index(INDEX, LENGTH, l, &mut sample)?;
    sample.extend([
        W::End,
        W::LocalGet(1),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
    ]);
    match owner {
        DirectColorModel => raster::by_kind(
            KIND_LOCAL,
            BlockType::Result(ValType::I32),
            FORMATS.map(|f| f.masks),
            c,
            |masks, c| {
                c.push(W::I32Const(0));
                for (i, mask) in masks.into_iter().enumerate().filter(|(_, m)| *m != 0) {
                    c.extend([W::LocalGet(2), W::I32Const(i as i32), W::I32Add]);
                    c.extend(sample.iter().cloned());
                    c.extend([
                        W::I32Const(mask.trailing_zeros() as i32),
                        W::I32Shl,
                        W::I32Const(mask),
                        W::I32And,
                        W::I32Or,
                    ])
                }
            },
        ),
        ComponentColorModel => {
            c.push(W::LocalGet(2));
            c.extend(sample)
        }
        IndexColorModel => {
            c.extend([
                W::LocalGet(0),
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Desktop(ColorModel),
                    "hasAlpha",
                    "()Z",
                    l,
                )?),
                W::If(BlockType::Result(ValType::I32)),
                W::LocalGet(2),
                W::I32Const(3),
                W::I32Add,
            ]);
            c.extend(sample.iter().cloned());
            c.extend([
                W::I32Const(24),
                W::I32Shl,
                W::Else,
                W::I32Const(-16777216),
                W::End,
            ]);
            for i in 0..3 {
                c.extend([W::LocalGet(2), W::I32Const(i), W::I32Add]);
                c.extend(sample.iter().cloned());
                c.extend([W::I32Const(16 - 8 * i), W::I32Shl, W::I32Or])
            }
            let bytes = l.classes.load("[B")?;
            c.extend([
                W::RefNull(crate::wasm::bytecode::link::NULL_REF),
                W::Call(virtual_call(
                    Builtin::Desktop(IndexColorModel),
                    "getDataElements",
                    "(ILjava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?),
                W::RefCastNonNull(HeapType::Concrete(bytes)),
                W::I32Const(0),
                W::ArrayGetU(bytes),
            ]);
        }
        _ => unreachable!(),
    }
    Ok(vec![ValType::I32; 3])
}
