//! Coverage of a one-pixel square-capped stroke at Java2D's quarter-pixel origin.

use super::*;

pub(super) const TRANSLUCENT: u32 = 20;
pub(super) const PIXEL_X: u32 = 21;
pub(super) const PIXEL_Y: u32 = 22;
const SQUARED_LENGTH: u32 = 23;
const HALF_WIDTH: u32 = 24;
const SIGNED_DX: u32 = 25;
const SIGNED_DY: u32 = 26;
const RELATIVE_X: u32 = 27;
const RELATIVE_Y: u32 = 28;

pub(super) const LOCALS: &[ValType] = &[
    ValType::I32,
    ValType::I64,
    ValType::I64,
    ValType::F64,
    ValType::F64,
    ValType::F64,
    ValType::F64,
    ValType::F64,
    ValType::F64,
];

pub(super) fn metric(code: &mut Vec<W<'static>>) {
    for (length, step, signed) in [(DX, STEP_X, SIGNED_DX), (DY, STEP_Y, SIGNED_DY)] {
        code.extend([
            W::LocalGet(length),
            W::LocalGet(step),
            W::I64Mul,
            W::F64ConvertI64S,
            W::LocalSet(signed),
        ]);
    }
    code.extend([
        W::LocalGet(SIGNED_DX),
        W::LocalGet(SIGNED_DX),
        W::F64Mul,
        W::LocalGet(SIGNED_DY),
        W::LocalGet(SIGNED_DY),
        W::F64Mul,
        W::F64Add,
        W::LocalTee(SQUARED_LENGTH),
        W::F64Sqrt,
        W::F64Const(0.5f64.into()),
        W::F64Mul,
        W::LocalSet(HALF_WIDTH),
    ]);
}

pub(super) fn draw(pixel: u32, code: &mut Vec<W<'static>>) {
    for offset in [-1, 0, 1] {
        for (coordinate, original, relative, is_x) in [
            (PIXEL_X, X, RELATIVE_X, true),
            (PIXEL_Y, Y, RELATIVE_Y, false),
        ] {
            adjusted(coordinate, is_x, offset, code);
            code.extend([
                W::LocalGet(original),
                W::I64ExtendI32S,
                W::I64Sub,
                W::F64ConvertI64S,
                W::F64Const(0.25f64.into()),
                W::F64Add,
                W::LocalSet(relative),
            ]);
        }
        code.extend([
            W::LocalGet(RELATIVE_Y),
            W::LocalGet(SIGNED_DX),
            W::F64Mul,
            W::LocalGet(RELATIVE_X),
            W::LocalGet(SIGNED_DY),
            W::F64Mul,
            W::F64Sub,
            W::F64Abs,
            W::LocalGet(HALF_WIDTH),
            W::F64Le,
            W::If(BlockType::Empty),
            W::LocalGet(RELATIVE_X),
            W::LocalGet(SIGNED_DX),
            W::F64Mul,
            W::LocalGet(RELATIVE_Y),
            W::LocalGet(SIGNED_DY),
            W::F64Mul,
            W::F64Add,
            W::LocalTee(RELATIVE_Y),
            W::LocalGet(HALF_WIDTH),
            W::F64Neg,
            W::F64Ge,
            W::LocalGet(RELATIVE_Y),
            W::LocalGet(SQUARED_LENGTH),
            W::LocalGet(HALF_WIDTH),
            W::F64Add,
            W::F64Le,
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(0),
        ]);
        adjusted(PIXEL_X, true, offset, code);
        code.push(W::I32WrapI64);
        adjusted(PIXEL_Y, false, offset, code);
        code.push(W::I32WrapI64);
        paint_pixel(pixel, code);
        code.extend([W::End, W::End]);
    }
}

fn adjusted(coordinate: u32, x: bool, offset: i64, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(coordinate));
    if offset != 0 {
        let (horizontal, vertical) = if x { (0, offset) } else { (offset, 0) };
        code.extend([
            W::I64Const(horizontal),
            W::I64Const(vertical),
            W::LocalGet(HORIZONTAL),
            W::Select,
            W::I64Add,
        ]);
    }
}
