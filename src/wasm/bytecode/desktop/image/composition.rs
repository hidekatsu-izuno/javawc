//! Eight-bit source-over composition for RGB and ARGB image surfaces.

use super::*;

pub(super) const METHOD: &str = "sourceOver";
pub(super) const DESCRIPTOR: &str = "(IIZ)I";

pub(super) fn source_over(code: &mut Vec<W<'static>>) -> Vec<ValType> {
    const SOURCE: u32 = 0;
    const DESTINATION: u32 = 1;
    const PREMULTIPLIED: u32 = 2;
    const SOURCE_ALPHA: u32 = 3;
    const DESTINATION_FACTOR: u32 = 4;
    const RESULT_ALPHA: u32 = 5;
    const DIVISOR: u32 = 6;
    const COMPONENT: u32 = 7;

    channel(SOURCE, 24, code);
    code.extend([
        W::LocalTee(SOURCE_ALPHA),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(DESTINATION),
        W::Return,
        W::End,
        W::I32Const(255),
        W::LocalGet(SOURCE_ALPHA),
        W::I32Sub,
        W::LocalSet(DESTINATION_FACTOR),
        W::LocalGet(DESTINATION_FACTOR),
    ]);
    channel(DESTINATION, 24, code);
    multiply(code);
    code.extend([
        W::LocalTee(RESULT_ALPHA),
        W::LocalGet(DESTINATION_FACTOR),
        W::LocalGet(PREMULTIPLIED),
        W::I32Eqz,
        W::Select,
        W::LocalSet(DESTINATION_FACTOR),
        W::LocalGet(RESULT_ALPHA),
        W::LocalGet(SOURCE_ALPHA),
        W::I32Add,
        W::LocalTee(RESULT_ALPHA),
        W::I32Const(24),
        W::I32Shl,
        W::LocalGet(PREMULTIPLIED),
        W::I32Eqz,
        W::LocalGet(RESULT_ALPHA),
        W::I32Const(255),
        W::I32LtU,
        W::I32And,
        W::If(BlockType::Empty),
        W::I32Const(0xff00_0000u32 as i32),
        W::LocalGet(RESULT_ALPHA),
        W::I32Const(1),
        W::I32ShrU,
        W::I32Add,
        W::LocalGet(RESULT_ALPHA),
        W::I32DivU,
        W::LocalSet(DIVISOR),
        W::End,
    ]);
    for shift in [16, 8, 0] {
        channel(SOURCE, shift, code);
        code.push(W::LocalGet(SOURCE_ALPHA));
        multiply(code);
        channel(DESTINATION, shift, code);
        code.push(W::LocalGet(DESTINATION_FACTOR));
        multiply(code);
        code.extend([
            W::I32Add,
            W::LocalSet(COMPONENT),
            W::LocalGet(DIVISOR),
            W::I32Eqz,
            W::If(BlockType::Result(ValType::I32)),
            W::LocalGet(COMPONENT),
            W::Else,
            W::I32Const(255),
            W::LocalGet(COMPONENT),
            W::LocalGet(DIVISOR),
            W::I32Mul,
            W::I32Const(1 << 23),
            W::I32Add,
            W::I32Const(24),
            W::I32ShrU,
            W::LocalGet(COMPONENT),
            W::LocalGet(RESULT_ALPHA),
            W::I32GeU,
            W::Select,
            W::End,
            W::I32Const(shift),
            W::I32Shl,
            W::I32Or,
        ]);
    }
    vec![ValType::I32; 5]
}

fn multiply(code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Mul,
        W::I32Const(0x010101),
        W::I32Mul,
        W::I32Const(1 << 23),
        W::I32Add,
        W::I32Const(24),
        W::I32ShrU,
    ]);
}
