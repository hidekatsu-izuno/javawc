//! Byte access to live Java primitive arrays, in guest native (little-endian) order.
//! The caller has already checked bounds, scope and write permission.
use super::*;
use wasm_encoder::HeapType;

const BACKING: u32 = 0;
const INDEX: u32 = 1;
const VALUE: u32 = 2;

pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
    write: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use Primitive::*;
    for (kind, log_width) in [
        (Short, 1),
        (Char, 1),
        (Int, 2),
        (Float, 2),
        (Long, 3),
        (Double, 3),
    ] {
        let array = l.classes.load(&format!("[{}", kind.descriptor()))?;
        let wide = log_width == 3;
        let element = || {
            [
                W::LocalGet(BACKING),
                cast(array),
                W::LocalGet(INDEX),
                W::I32Const(log_width),
                W::I32ShrU,
            ]
        };
        let bit_offset = |c: &mut Vec<W<'static>>| {
            c.extend([
                W::LocalGet(INDEX),
                W::I32Const((1 << log_width) - 1),
                W::I32And,
                W::I32Const(3),
                W::I32Shl,
            ]);
            if wide {
                c.push(W::I64ExtendI32U);
            }
        };
        c.extend([
            W::LocalGet(BACKING),
            W::RefTestNonNull(HeapType::Concrete(array)),
            W::If(BlockType::Empty),
        ]);
        if write {
            // Keep the destination array and element index below the loaded bits.
            c.extend(element());
        }
        c.extend(element());
        c.push(if log_width == 1 {
            W::ArrayGetU(array)
        } else {
            W::ArrayGet(array)
        });
        match kind {
            Float => c.push(W::I32ReinterpretF32),
            Double => c.push(W::I64ReinterpretF64),
            _ => {}
        }
        bit_offset(c);
        if write {
            // Rotate the selected byte to the low end, replace it and rotate back.
            // No floating-point arithmetic touches NaN payloads or signed zeros.
            c.extend([
                if wide { W::I64Rotr } else { W::I32Rotr },
                if wide {
                    W::I64Const(!0xff)
                } else {
                    W::I32Const(!0xff)
                },
                if wide { W::I64And } else { W::I32And },
                W::LocalGet(VALUE),
                W::I32Const(0xff),
                W::I32And,
            ]);
            if wide {
                c.extend([W::I64ExtendI32U, W::I64Or]);
            } else {
                c.push(W::I32Or);
            }
            bit_offset(c);
            c.push(if wide { W::I64Rotl } else { W::I32Rotl });
            match kind {
                Float => c.push(W::F32ReinterpretI32),
                Double => c.push(W::F64ReinterpretI64),
                _ => {}
            }
            c.push(W::ArraySet(array));
        } else {
            if wide {
                c.extend([W::I64ShrU, W::I32WrapI64]);
            } else {
                c.push(W::I32ShrU);
            }
            c.extend([W::I32Const(0xff), W::I32And]);
        }
        c.extend([W::Return, W::End]);
    }
    Ok(())
}
