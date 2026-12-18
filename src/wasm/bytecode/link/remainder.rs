//! Checked integer remainder and exact reduction of binary significands for frem/drem.
use super::{BlockType, Body, Signature, ValType, Value, W};

pub(super) fn emit(kind: Value) -> (Signature, Body) {
    let (p, infinity, sign) = match kind {
        Value::Float => (23, 0x7f80_0000, 1i64 << 31),
        Value::Double => (52, 0x7ff0_0000_0000_0000, i64::MIN),
        _ => unreachable!(),
    };
    let (x, y, ex, ey, shift) = (2, 3, 4, 5, 6);
    let mut code = Vec::new();
    let bits = |code: &mut Vec<W<'static>>| {
        if kind == Value::Float {
            code.extend([W::I32ReinterpretF32, W::I64ExtendI32U]);
        } else {
            code.push(W::I64ReinterpretF64);
        }
    };
    for (arg, magnitude) in [(0, x), (1, y)] {
        code.push(W::LocalGet(arg));
        bits(&mut code);
        code.extend([W::I64Const(!sign), W::I64And, W::LocalSet(magnitude)]);
    }
    // Invalid operands produce NaN. A finite dividend smaller in magnitude
    // than the divisor (including infinity) is already the result.
    code.extend([
        W::LocalGet(x),
        W::I64Const(infinity),
        W::I64GeU,
        W::LocalGet(y),
        W::I64Const(infinity),
        W::I64GtU,
        W::I32Or,
        W::LocalGet(y),
        W::I64Eqz,
        W::I32Or,
        W::If(BlockType::Empty),
        if kind == Value::Float {
            W::F32Const(f32::NAN.into())
        } else {
            W::F64Const(f64::NAN.into())
        },
        W::Return,
        W::End,
        W::LocalGet(x),
        W::LocalGet(y),
        W::I64LtU,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    // Store biased exponent minus one. Subnormals use the smallest
    // normal's scale but have no implicit leading bit.
    for (m, e) in [(x, ex), (y, ey)] {
        code.extend([
            W::LocalGet(m),
            W::I64Const(p),
            W::I64ShrU,
            W::LocalTee(e),
            W::I64Eqz,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(e),
            W::I64Const(1),
            W::I64Sub,
            W::LocalSet(e),
            W::LocalGet(m),
            W::I64Const((1 << p) - 1),
            W::I64And,
            W::I64Const(1 << p),
            W::I64Or,
            W::LocalSet(m),
            W::End,
        ]);
    }
    // Compute (x * 2^(ex-ey)) mod y. If the shifted dividend fits
    // in one word, a single integer remainder suffices.
    code.extend([
        W::LocalGet(ex),
        W::LocalGet(ey),
        W::I64Sub,
        W::LocalTee(ex),
        W::I64Const(63 - p),
        W::I64GtU,
        W::If(BlockType::Empty),
        // Move factors of two from the divisor to its exponent. The
        // remaining distance can't become negative, even for subnormals.
        W::LocalGet(y),
        W::I64Ctz,
        W::LocalTee(shift),
        W::LocalGet(ex),
        W::LocalGet(shift),
        W::LocalGet(ex),
        W::I64LtU,
        W::Select,
        W::LocalSet(shift),
        W::LocalGet(ex),
        W::LocalGet(shift),
        W::I64Sub,
        W::LocalSet(ex),
        W::LocalGet(ey),
        W::LocalGet(shift),
        W::I64Add,
        W::LocalSet(ey),
        W::LocalGet(y),
        W::LocalGet(shift),
        W::I64ShrU,
        W::LocalTee(y),
        W::I64Clz,
        W::LocalSet(shift),
        // After each reduction x < y, so clz(y) bits always fit.
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(x),
        W::LocalGet(y),
        W::I64RemU,
        W::LocalTee(x),
        W::I64Eqz,
        W::BrIf(1),
        W::LocalGet(ex),
        W::LocalGet(shift),
        W::I64LeU,
        W::BrIf(1),
        W::LocalGet(x),
        W::LocalGet(shift),
        W::I64Shl,
        W::LocalSet(x),
        W::LocalGet(ex),
        W::LocalGet(shift),
        W::I64Sub,
        W::LocalSet(ex),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::LocalGet(x),
        W::LocalGet(ex),
        W::I64Shl,
        W::LocalGet(y),
        W::I64RemU,
        W::LocalTee(x),
        W::I64Eqz,
        W::I32Eqz,
        W::If(BlockType::Empty),
        // Normalize as far as the exponent allows. Adding the leading
        // bit to ey restores the normal exponent, or leaves a subnormal.
        W::LocalGet(x),
        W::I64Clz,
        W::I64Const(63 - p),
        W::I64Sub,
        W::LocalSet(shift),
        W::LocalGet(shift),
        W::LocalGet(ey),
        W::LocalGet(shift),
        W::LocalGet(ey),
        W::I64LtU,
        W::Select,
        W::LocalSet(shift),
        W::LocalGet(x),
        W::LocalGet(shift),
        W::I64Shl,
        W::LocalGet(ey),
        W::LocalGet(shift),
        W::I64Sub,
        W::I64Const(p),
        W::I64Shl,
        W::I64Add,
        W::LocalSet(x),
        W::End,
        W::LocalGet(0),
    ]);
    bits(&mut code);
    code.extend([W::I64Const(sign), W::I64And, W::LocalGet(x), W::I64Or]);
    if kind == Value::Float {
        code.extend([W::I32WrapI64, W::F32ReinterpretI32]);
    } else {
        code.push(W::F64ReinterpretI64);
    }
    code.push(W::End);
    (
        Signature {
            params: vec![kind, kind],
            result: Some(kind),
        },
        Body::new([ValType::I64; 5], code),
    )
}

// Evaluate both operands exactly once. Wasm traps on a zero divisor,
// whereas Java code can catch the arithmetic exception.
pub(super) fn checked_long(error: u32) -> (Signature, Body) {
    let mut code = vec![W::LocalGet(1), W::I64Eqz, W::If(BlockType::Empty)];
    code.extend(super::exceptions::throw_new(error));
    code.extend([W::End, W::LocalGet(0), W::LocalGet(1), W::I64RemS, W::End]);
    (
        Signature {
            params: vec![Value::Long, Value::Long],
            result: Some(Value::Long),
        },
        Body::new([], code),
    )
}
