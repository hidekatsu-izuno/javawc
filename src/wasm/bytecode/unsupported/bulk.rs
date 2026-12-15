//! Bulk Unsafe operations on checked guest ranges. Offsets and lengths count
//! bytes even for primitive arrays with wider elements.
use super::*;

pub(super) fn emit<R: Read + Seek>(
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
    mut c: Vec<W<'static>>,
) -> Result<Body> {
    // The instance receiver is local 0. Each Java long uses one Wasm local.
    let copy = name == "copyMemory";
    let objects = desc.starts_with("(L");
    let (dst_base, dst_address, length, first_local) = match (copy, objects) {
        (false, false) => (None, 1, 2, 4),
        (false, true) => (Some(1), 2, 3, 5),
        (true, false) => (None, 2, 3, 4),
        (true, true) => (Some(3), 4, 5, 6),
    };
    let dst = first_local;
    let di = dst + 1;
    let count = di + 1;
    let src = count + 1;
    let si = src + 1;
    let step = si + 1;
    let mut locals = vec![PAYLOAD, ValType::I32, ValType::I32];
    c.extend([
        W::LocalGet(length),
        // Also rejects negative lengths before narrowing to byte indexes.
        W::I64Const(i64::from(u32::MAX)),
        W::I64GtU,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, l, &mut c);
    c.extend([
        W::End,
        W::LocalGet(length),
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    if copy {
        locals.extend([PAYLOAD, ValType::I32, ValType::I32]);
        native::resolve(
            objects.then_some(1),
            if objects { 2 } else { 1 },
            length,
            src,
            si,
            l,
            &mut c,
        )?;
    }
    native::resolve(dst_base, dst_address, length, dst, di, l, &mut c)?;
    // Both ranges have been checked at full width before any writes.
    let bytes = l.classes.load("[B")?;
    c.extend([
        W::LocalGet(length),
        W::I32WrapI64,
        W::LocalSet(count),
        W::LocalGet(dst),
        W::RefTestNonNull(HeapType::Concrete(bytes)),
    ]);
    if copy {
        c.extend([
            W::LocalGet(src),
            W::RefTestNonNull(HeapType::Concrete(bytes)),
            W::I32And,
        ]);
    }
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(dst),
        cast(bytes),
        W::LocalGet(di),
    ]);
    if copy {
        c.extend([
            W::LocalGet(src),
            cast(bytes),
            W::LocalGet(si),
            W::LocalGet(count),
            W::ArrayCopy {
                array_type_index_dst: bytes,
                array_type_index_src: bytes,
            },
        ]);
    } else {
        c.extend([
            W::LocalGet(length + 1),
            W::LocalGet(count),
            W::ArrayFill(bytes),
        ]);
    }
    c.extend([W::Return, W::End]);

    // array.copy already handles overlap. For wider elements, walk backward
    // when the destination starts later in the same backing array.
    if copy {
        c.extend([
            W::I32Const(1),
            W::LocalSet(step),
            W::LocalGet(dst),
            W::LocalGet(src),
            W::RefEq,
            W::LocalGet(di),
            W::LocalGet(si),
            W::I32GtU,
            W::I32And,
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::LocalSet(step),
        ]);
        for pos in [di, si] {
            c.extend([
                W::LocalGet(pos),
                W::LocalGet(count),
                W::I32Add,
                W::I32Const(1),
                W::I32Sub,
                W::LocalSet(pos),
            ]);
        }
        c.push(W::End);
    }
    c.extend([W::Loop(BlockType::Empty), W::LocalGet(dst), W::LocalGet(di)]);
    if copy {
        c.extend([
            W::LocalGet(src),
            W::LocalGet(si),
            W::Call(native::byte(false, l)?),
        ]);
    } else {
        c.push(W::LocalGet(length + 1));
    }
    c.push(W::Call(native::byte(true, l)?));
    for pos in [di, si].into_iter().take(if copy { 2 } else { 1 }) {
        c.extend([
            W::LocalGet(pos),
            if copy {
                W::LocalGet(step)
            } else {
                W::I32Const(1)
            },
            W::I32Add,
            W::LocalSet(pos),
        ]);
    }
    c.extend([
        W::LocalGet(count),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(count),
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    Ok(Body::new(locals, c))
}
