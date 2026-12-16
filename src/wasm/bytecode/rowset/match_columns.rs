//! Joinable retains independent name and index vectors. The reference
//! implementation exposes the unused tail, but returns a defensive copy.
use super::*;

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Method(_, name, desc) = m;
    let getter = name.starts_with("get");
    let names = desc.contains("String");
    let unset = name.starts_with("unset");
    let many = desc.starts_with("([");
    let slot = if names { MATCH_NAMES } else { MATCH };
    let ty = l
        .classes
        .load(if names { "[Ljava/lang/String;" } else { "[I" })?;
    let empty = if names { NIL } else { W::I32Const(-1) };
    let copy = W::ArrayCopy {
        array_type_index_src: ty,
        array_type_index_dst: ty,
    };
    let old = if getter { 1 } else { 2 };
    let len = old + 1;
    let result = old + 2;
    let n = old + 3;
    let i = old + 4;
    let v = old + 5;
    field(class, slot, 0, c);
    c.extend([
        W::LocalTee(old),
        W::RefIsNull,
        W::If(BlockType::Empty),
        empty.clone(),
        W::I32Const(10),
        W::ArrayNew(ty),
        W::LocalSet(old),
        W::End,
        W::LocalGet(old),
        cast(ty),
        W::ArrayLen,
        W::LocalSet(len),
    ]);
    if getter {
        c.extend([W::LocalGet(old), cast(ty), W::I32Const(0), W::ArrayGet(ty)]);
        if names {
            c.push(W::RefIsNull)
        } else {
            c.extend([W::I32Const(-1), W::I32Eq])
        }
        reject(l, c);
        c.extend([
            W::LocalGet(len),
            W::ArrayNewDefault(ty),
            W::LocalTee(result),
            cast(ty),
            W::I32Const(0),
            W::LocalGet(old),
            cast(ty),
            W::I32Const(0),
            W::LocalGet(len),
            copy,
            W::LocalGet(result),
        ]);
        return Ok(vec![PAYLOAD, I, PAYLOAD]);
    }
    if many {
        nonnull(1, l, c);
        c.extend([W::LocalGet(1), cast(ty), W::ArrayLen, W::LocalSet(n)]);
        if unset {
            c.extend([W::LocalGet(n), W::LocalGet(len), W::I32GtU]);
            reject(l, c);
        }
    } else {
        c.extend([W::I32Const(1), W::LocalSet(n)]);
    }
    begin(i, n, c);
    c.push(W::LocalGet(1));
    if many {
        c.extend([cast(ty), W::LocalGet(i), W::ArrayGet(ty)]);
    }
    c.push(W::LocalSet(v));
    if names {
        c.extend([W::LocalGet(v), W::RefIsNull]);
        reject(l, c);
        if !many {
            c.extend([
                W::LocalGet(v),
                W::Call(virtual_call(
                    Builtin::String,
                    "trim",
                    "()Ljava/lang/String;",
                    l,
                )?),
                W::LocalSet(v),
            ]);
        }
        c.extend([
            W::LocalGet(v),
            W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        ]);
    } else {
        c.extend([W::LocalGet(v), W::I32Const(0), W::I32LtS]);
    }
    reject(l, c);
    if unset {
        c.extend([
            W::LocalGet(v),
            W::LocalGet(old),
            cast(ty),
            W::LocalGet(i),
            W::ArrayGet(ty),
        ]);
        if names {
            c.extend([W::Call(l.string_equals()), W::I32Eqz]);
        } else {
            c.push(W::I32Ne);
        }
        reject(l, c);
    }
    end(i, c);
    if unset {
        if !many {
            let other = if names { MATCH } else { MATCH_NAMES };
            let other_ty = l
                .classes
                .load(if names { "[I" } else { "[Ljava/lang/String;" })?;
            field(class, other, 0, c);
            c.extend([
                W::LocalTee(result),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(result),
                cast(other_ty),
                W::I32Const(0),
                W::ArrayGet(other_ty),
            ]);
            if names {
                c.extend([W::I32Const(0), W::I32GtS]);
            } else {
                c.extend([W::RefIsNull, W::I32Eqz]);
            }
            reject(l, c);
            c.push(W::End);
        }
        c.extend([
            W::LocalGet(old),
            cast(ty),
            W::I32Const(0),
            empty,
            W::LocalGet(n),
            W::ArrayFill(ty),
        ]);
    } else if many {
        c.extend([
            W::LocalGet(len),
            W::LocalGet(n),
            W::I32Add,
            W::ArrayNewDefault(ty),
            W::LocalTee(result),
            cast(ty),
            W::I32Const(0),
            W::LocalGet(1),
            cast(ty),
            W::I32Const(0),
            W::LocalGet(n),
            copy.clone(),
            W::LocalGet(result),
            cast(ty),
            W::LocalGet(n),
            W::LocalGet(old),
            cast(ty),
            W::I32Const(0),
            W::LocalGet(len),
            copy,
            W::LocalGet(result),
            W::LocalSet(old),
        ]);
    } else {
        c.extend([
            W::LocalGet(old),
            cast(ty),
            W::I32Const(0),
            W::LocalGet(v),
            W::ArraySet(ty),
        ]);
    }
    threads::store(class, 0, slot, W::LocalGet(old), c);
    Ok(vec![
        PAYLOAD,
        I,
        PAYLOAD,
        I,
        I,
        if names { PAYLOAD } else { I },
    ])
}
