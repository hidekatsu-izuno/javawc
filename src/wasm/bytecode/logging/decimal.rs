//! Decimal level values use Java's signed 32-bit and Unicode digit rules.

use super::*;

pub(super) const INVALID: i64 = 1_i64 << 31;

// BMP decimal digit ranges accepted by Integer.parseInt in the supported JDKs.
const DIGITS: &[i32] = &[
    0x0030, 0x0660, 0x06f0, 0x07c0, 0x0966, 0x09e6, 0x0a66, 0x0ae6, 0x0b66, 0x0be6, 0x0c66, 0x0ce6,
    0x0d66, 0x0e50, 0x0ed0, 0x0f20, 0x1040, 0x1090, 0x17e0, 0x1810, 0x1946, 0x19d0, 0x1a80, 0x1a90,
    0x1b50, 0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0, 0xaa50, 0xabf0, 0xff10,
];

pub(super) fn parse<R: Read + Seek>(
    text: u32,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<[ValType; 8]> {
    let (data, length, index, unit, negative, digit, magnitude) = (
        result + 1,
        result + 2,
        result + 3,
        result + 4,
        result + 5,
        result + 6,
        result + 7,
    );
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let cast = W::RefCastNonNull(HeapType::Concrete(chars));
    code.extend([
        W::I64Const(INVALID),
        W::LocalSet(result),
        W::Block(BlockType::Empty),
    ]);
    code.extend(super::super::standard::text(text, string, chars));
    code.extend([
        W::LocalTee(data),
        cast.clone(),
        W::ArrayLen,
        W::LocalTee(length),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(data),
        cast.clone(),
        W::I32Const(0),
        W::ArrayGetU(chars),
        W::LocalTee(unit),
        W::I32Const(i32::from(b'-')),
        W::I32Eq,
        W::LocalTee(negative),
        W::LocalGet(unit),
        W::I32Const(i32::from(b'+')),
        W::I32Eq,
        W::I32Or,
        W::LocalTee(index),
        W::LocalGet(length),
        W::I32Eq,
        W::BrIf(0),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(data),
        cast,
        W::LocalGet(index),
        W::ArrayGetU(chars),
        W::LocalSet(unit),
        W::Block(BlockType::Empty),
    ]);
    let added = (linker.classes.target_release() >= 11).then_some([0x0de6, 0xa9f0]);
    for zero in DIGITS.iter().copied().chain(added.into_iter().flatten()) {
        code.extend([
            W::LocalGet(unit),
            W::I32Const(zero),
            W::I32Sub,
            W::LocalTee(digit),
            W::I32Const(10),
            W::I32LtU,
            W::BrIf(0),
        ]);
    }
    code.extend([
        W::Br(3),
        W::End,
        W::LocalGet(magnitude),
        W::I64Const(10),
        W::I64Mul,
        W::LocalGet(digit),
        W::I64ExtendI32U,
        W::I64Add,
        W::LocalTee(magnitude),
        W::I64Const(i64::from(i32::MAX)),
        W::LocalGet(negative),
        W::I64ExtendI32U,
        W::I64Add,
        W::I64GtU,
        W::BrIf(2),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::I64Const(0),
        W::LocalGet(magnitude),
        W::I64Sub,
        W::LocalGet(magnitude),
        W::LocalGet(negative),
        W::Select,
        W::LocalSet(result),
        W::End,
    ]);
    Ok([
        ValType::I64,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I64,
    ])
}
