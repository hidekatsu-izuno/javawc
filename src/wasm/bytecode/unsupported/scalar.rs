//! Native-order access to guest byte arrays, including unaligned addresses.
use super::*;

pub(super) fn emit<R: Read + Seek>(
    kind: u8,
    write: bool,
    address: u32,
    first_local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let width = match kind {
        b'Z' | b'B' => 1,
        b'C' | b'S' => 2,
        b'I' | b'F' => 4,
        b'J' | b'D' => 8,
        _ => unreachable!("non-numeric Unsafe address access"),
    };
    let length = first_local;
    let storage = first_local + 1;
    let index = first_local + 2;
    let base = (address == 2).then_some(1);
    let bytes = l.classes.load("[B")?;
    // Resolve the entire interval before writing any byte. Reuse the length
    // local for raw bits so NaN payloads and the sign of zero survive stores.
    c.extend([W::I64Const(width), W::LocalSet(length)]);
    super::native::resolve(base, address, length, storage, index, l, c)?;
    let bits = length;
    if write {
        c.push(W::LocalGet(address + 1));
        match kind {
            b'D' => c.push(W::I64ReinterpretF64),
            b'F' => c.extend([W::I32ReinterpretF32, W::I64ExtendI32U]),
            b'J' => {}
            _ => c.push(W::I64ExtendI32U),
        }
        c.push(W::LocalSet(bits));
    }
    for i in 0..width {
        c.push(W::LocalGet(storage));
        if base.is_none() {
            c.push(cast(bytes));
        }
        c.push(W::LocalGet(index));
        if i != 0 {
            c.extend([W::I32Const(i as i32), W::I32Add]);
        }
        if write {
            c.push(W::LocalGet(bits));
            if i != 0 {
                c.extend([W::I64Const(i * 8), W::I64ShrU]);
            }
            c.extend([
                W::I32WrapI64,
                if base.is_some() {
                    W::Call(super::native::byte(true, l)?)
                } else {
                    W::ArraySet(bytes)
                },
            ]);
        } else {
            c.extend([
                if base.is_some() {
                    W::Call(super::native::byte(false, l)?)
                } else {
                    W::ArrayGetU(bytes)
                },
                W::I64ExtendI32U,
            ]);
            if i != 0 {
                c.extend([W::I64Const(i * 8), W::I64Shl, W::I64Or]);
            }
        }
    }
    if !write {
        match kind {
            b'D' => c.push(W::F64ReinterpretI64),
            b'F' => c.extend([W::I32WrapI64, W::F32ReinterpretI32]),
            b'J' => {}
            b'S' => c.extend([W::I32WrapI64, W::I32Extend16S]),
            b'B' => c.extend([W::I32WrapI64, W::I32Extend8S]),
            b'Z' => c.extend([W::I64Eqz, W::I32Eqz]),
            _ => c.push(W::I32WrapI64),
        }
    }
    c.push(W::Return);
    Ok(vec![ValType::I64, PAYLOAD, ValType::I32])
}
