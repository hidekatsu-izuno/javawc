//! sRGB conversion for the headless linear grayscale image models.

use std::sync::OnceLock;

use super::*;
use crate::wasm::archive_runtime::Import;

pub(super) use crate::wasm::archive_runtime::image_storage::{GRAY_ALPHA8, GRAY_ALPHA16};
pub(super) const BYTE_GRAY: i32 = 10;
pub(super) const SHORT_GRAY: i32 = 11;
pub(super) const CONVERSIONS: Builtin = Builtin::Desktop(Class::ImageColors);
pub(super) const CONVERT: &str = "(II)I";
pub(super) const STORE: &str = "toLinearGray";
pub(super) const READ: &str = "fromLinearGray";

pub(super) fn emit<R: Read + Seek>(
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([
        W::LocalGet(1),
        W::I32Const(crate::wasm::archive_runtime::image_storage::CMYK8),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::I32Const(i32::from(set)),
        W::Call(linker.import(Import::ImageCmyk)),
        W::Return,
        W::End,
    ]);
    if set {
        encode(linker, code)
    } else {
        decode(linker, code)
    }
}

fn encode<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    static TABLE: OnceLock<[i32; 256]> = OnceLock::new();
    let values = TABLE.get_or_init(|| {
        std::array::from_fn(|channel| {
            let value = channel as f32 / 255.0;
            let linear = if value <= 0.04045 {
                value / 12.92
            } else {
                f64::from((value + 0.055) / 1.055).powf(2.4) as f32
            };
            (linear * 65_535.0).round() as i32
        })
    });
    let array = lookup("srgbToLinear", values, linker, code)?;
    code.push(W::LocalSet(2));
    for (index, (shift, weight)) in [(16, 0.2125f32), (8, 0.7154), (0, 0.0721)]
        .into_iter()
        .enumerate()
    {
        code.extend([W::LocalGet(2), W::RefCastNonNull(HeapType::Concrete(array))]);
        channel(0, shift, code);
        code.extend([
            W::ArrayGet(array),
            W::F32ConvertI32U,
            W::F32Const(weight.into()),
            W::F32Mul,
        ]);
        if index != 0 {
            code.push(W::F32Add);
        }
    }
    code.extend([
        W::F32Const(65_535.0f32.into()),
        W::F32Div,
        W::F32Const(255.0f32.into()),
        W::F32Const(65_535.0f32.into()),
        W::LocalGet(1),
        W::I32Const(BYTE_GRAY),
        W::I32Eq,
        W::LocalGet(1),
        W::I32Const(GRAY_ALPHA8),
        W::I32Eq,
        W::I32Or,
        W::Select,
        W::F32Mul,
        W::F32Const(0.5f32.into()),
        W::F32Add,
        W::I32TruncF32U,
        W::LocalGet(1),
        W::I32Const(GRAY_ALPHA8),
        W::I32GeU,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(0),
        W::I32Const(24),
        W::I32ShrU,
        W::I32Const(257),
        W::I32Const(1),
        W::LocalGet(1),
        W::I32Const(GRAY_ALPHA16),
        W::I32Eq,
        W::Select,
        W::I32Mul,
        W::I32Const(16),
        W::I32Shl,
        W::Else,
        W::I32Const(0),
        W::End,
        W::I32Or,
    ]);
    Ok(vec![PAYLOAD])
}

fn decode<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TABLE_LOCAL: u32 = 2;
    const LOWER: u32 = 3;
    const UPPER: u32 = 4;
    const MIDDLE: u32 = 5;
    const GRAY: u32 = 6;

    static TABLE: OnceLock<[i32; 256]> = OnceLock::new();
    let values = TABLE.get_or_init(gray_thresholds);
    let array = lookup("linearToSrgbThresholds", values, linker, code)?;
    code.extend([
        W::LocalSet(TABLE_LOCAL),
        W::LocalGet(0),
        W::I32Const(65535),
        W::I32And,
        W::I32Const(257),
        W::I32Const(1),
        W::LocalGet(1),
        W::I32Const(BYTE_GRAY),
        W::I32Eq,
        W::LocalGet(1),
        W::I32Const(GRAY_ALPHA8),
        W::I32Eq,
        W::I32Or,
        W::Select,
        W::I32Mul,
        W::LocalSet(GRAY),
        W::I32Const(0),
        W::LocalSet(LOWER),
        W::I32Const(256),
        W::LocalSet(UPPER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(UPPER),
        W::LocalGet(LOWER),
        W::I32Sub,
        W::I32Const(1),
        W::I32LeU,
        W::BrIf(1),
        W::LocalGet(UPPER),
        W::LocalGet(LOWER),
        W::I32Add,
        W::I32Const(1),
        W::I32ShrU,
        W::LocalSet(MIDDLE),
        W::LocalGet(TABLE_LOCAL),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::LocalGet(MIDDLE),
        W::ArrayGet(array),
        W::LocalGet(GRAY),
        W::I32LeU,
        W::If(BlockType::Empty),
        W::LocalGet(MIDDLE),
        W::LocalSet(LOWER),
        W::Else,
        W::LocalGet(MIDDLE),
        W::LocalSet(UPPER),
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(LOWER),
        W::I32Const(0x0001_0101),
        W::I32Mul,
        W::LocalGet(1),
        W::I32Const(GRAY_ALPHA8),
        W::I32GeU,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(0),
        W::I32Const(16),
        W::I32ShrU,
        W::LocalSet(GRAY),
        W::LocalGet(1),
        W::I32Const(GRAY_ALPHA16),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(GRAY),
        W::I32Const(128),
        W::I32Add,
        W::I32Const(257),
        W::I32DivU,
        W::Else,
        W::LocalGet(GRAY),
        W::End,
        W::I32Const(24),
        W::I32Shl,
        W::Else,
        W::I32Const(0xff00_0000u32 as i32),
        W::End,
        W::I32Or,
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn gray_thresholds() -> [i32; 256] {
    // Keep one threshold per output byte, instead of embedding all 65,536 entries.
    let mut thresholds = [0; 256];
    let mut index = 1;
    for value in 0..=65_535 {
        let input = value as f32 / 65_535.0;
        let nonlinear = if input <= 0.0031308 {
            input * 12.92
        } else {
            1.055 * (f64::from(input).powf(1.0 / 2.4) as f32) - 0.055
        };
        let level = (nonlinear * 255.0).round() as usize;
        while index <= level {
            thresholds[index] = value;
            index += 1;
        }
    }
    thresholds
}

fn lookup<R: Read + Seek>(
    name: &str,
    values: &[i32; 256],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<u32> {
    let array = linker.classes.load("[I")?;
    let cache = linker.object_constant(CONVERSIONS, name).index;
    code.extend([W::GlobalGet(cache), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(values.iter().copied().map(W::I32Const));
    code.extend([
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 256,
        },
        W::GlobalSet(cache),
        W::End,
        W::GlobalGet(cache),
    ]);
    Ok(array)
}
