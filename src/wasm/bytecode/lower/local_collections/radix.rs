//! Packed, order-preserving representations for non-escaping keys.
use super::*;

pub(super) fn advance(i: u32, n: u32, out: &mut Instructions) {
    out.extend([
        W::LocalGet(i),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(i),
        W::LocalGet(n),
        W::I32LtU,
        W::BrIf(0),
        W::End,
    ]);
}

pub(super) fn pack(args: u32, sep: u8, fallback: u32, locals: &mut Locals, out: &mut Instructions) {
    let key = locals.params + locals.extra.len() as u32;
    locals.extra.push(ValType::I64);
    let size = locals.fresh_i32();
    let sign = locals.fresh_i32();
    let v = locals.fresh_i32();
    // 0 terminates the string, 2 represents '-', 4..13 represent digits.
    // Consume arguments in reverse order and prepend each character.
    let push = [
        W::I64Const(60),
        W::I64Shl,
        W::LocalGet(key),
        W::I64Const(4),
        W::I64ShrU,
        W::I64Or,
        W::LocalSet(key),
        W::LocalGet(size),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(size),
    ];
    out.extend([
        W::I64Const(0),
        W::LocalSet(key),
        W::I32Const(0),
        W::LocalSet(size),
    ]);
    for arg in 0..args {
        if arg > 0 {
            out.push(W::I64Const(if sep < 45 {
                1
            } else if sep == 45 {
                2
            } else {
                3
            }));
            out.extend(push.clone());
        }
        out.extend([
            W::LocalTee(v),
            W::I32Const(0),
            W::I32LtS,
            W::LocalTee(sign),
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::LocalGet(v),
            W::I32Sub,
            W::LocalSet(v),
            W::End,
            W::Loop(BlockType::Empty),
            W::LocalGet(v),
            W::I32Const(10),
            W::I32RemU,
            W::I32Const(4),
            W::I32Add,
            W::I64ExtendI32U,
        ]);
        out.extend(push.clone());
        out.extend([
            W::LocalGet(v),
            W::I32Const(10),
            W::I32DivU,
            W::LocalTee(v),
            W::BrIf(0),
            W::End,
            W::LocalGet(sign),
            W::If(BlockType::Empty),
            W::I64Const(2),
        ]);
        out.extend(push.clone());
        out.push(W::End);
    }
    out.extend([
        W::LocalGet(size),
        W::I32Const(16),
        W::I32GtU,
        W::BrIf(fallback),
        W::LocalGet(key),
    ]);
}

pub(super) fn sort(
    [ints, longs, keys, i, n]: [u32; 5],
    locals: &mut Locals,
    out: &mut Instructions,
) {
    let temp = locals.fresh_typed_ref(longs);

    let bins = locals.fresh_typed_ref(ints);
    let shift = locals.fresh_i32();
    let bucket = locals.fresh_i32();
    let pos = locals.fresh_i32();
    let total = locals.fresh_i32();
    let limit = locals.fresh_i32();
    let key = locals.params + locals.extra.len() as u32;
    locals.extra.push(ValType::I64);
    let begin = [W::I32Const(0), W::LocalSet(i), W::Loop(BlockType::Empty)];
    let digit = [
        W::LocalGet(keys),
        W::LocalGet(i),
        W::ArrayGet(longs),
        W::LocalTee(key),
        W::LocalGet(shift),
        W::I64ExtendI32U,
        W::I64ShrU,
        W::I32WrapI64,
        W::I32Const(255),
        W::I32And,
        W::LocalSet(bucket),
    ];
    let update = [
        W::LocalGet(bins),
        W::LocalGet(bucket),
        W::LocalGet(bins),
        W::LocalGet(bucket),
        W::ArrayGet(ints),
        W::LocalTee(pos),
        W::I32Const(1),
        W::I32Add,
        W::ArraySet(ints),
    ];
    out.extend([
        W::LocalGet(n),
        W::ArrayNewDefault(longs),
        W::LocalSet(temp),
        W::I32Const(256),
        W::LocalSet(limit),
        W::I32Const(0),
        W::LocalSet(shift),
        W::Loop(BlockType::Empty),
        W::LocalGet(limit),
        W::ArrayNewDefault(ints),
        W::LocalSet(bins),
    ]);
    out.extend(begin.clone());
    out.extend(digit.clone());
    out.extend(update.clone());
    advance(i, n, out);
    out.extend([W::I32Const(0), W::LocalSet(total)]);
    out.extend(begin.clone());
    out.extend([
        W::LocalGet(bins),
        W::LocalGet(i),
        W::ArrayGet(ints),
        W::LocalSet(pos),
        W::LocalGet(bins),
        W::LocalGet(i),
        W::LocalGet(total),
        W::ArraySet(ints),
        W::LocalGet(total),
        W::LocalGet(pos),
        W::I32Add,
        W::LocalSet(total),
    ]);
    advance(i, limit, out);
    out.extend(begin);
    out.extend(digit);
    out.extend(update);
    out.extend([
        W::LocalGet(temp),
        W::LocalGet(pos),
        W::LocalGet(key),
        W::ArraySet(longs),
    ]);
    advance(i, n, out);
    {
        let (a, b) = (keys, temp);
        out.extend([
            W::LocalGet(a),
            W::LocalGet(b),
            W::LocalSet(a),
            W::LocalSet(b),
        ]);
    }
    out.extend([
        W::LocalGet(shift),
        W::I32Const(8),
        W::I32Add,
        W::LocalTee(shift),
        W::I32Const(64),
        W::I32LtU,
        W::BrIf(0),
        W::End,
    ]);
}
