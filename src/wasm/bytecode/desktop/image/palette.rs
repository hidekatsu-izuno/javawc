//! Default palettes for binary and indexed headless images.

use super::*;
pub(super) use crate::wasm::archive_runtime::image_storage::{GRAY_INDEXED, GRAY2, GRAY4};

pub(super) const BINARY: i32 = 12;
pub(super) const INDEXED: i32 = 13;
pub(super) const READ: &str = "fromPalette";
pub(super) const STORE: &str = "toPalette";

const CUBE_SIZE: i32 = 216;
const CUBE_STEP: i32 = 51;
const GRAY_STEP: i32 = 6;
const GRAY_FIRST: i32 = 3;
const GRAY_LAST: i32 = 42;
const OPAQUE: i32 = 0xff00_0000u32 as i32;

pub(super) fn luminance(code: &mut Vec<W<'static>>) {
    for (index, (shift, weight)) in [(16, 77), (8, 150), (0, 29)].into_iter().enumerate() {
        channel(0, shift, code);
        code.extend([W::I32Const(weight), W::I32Mul]);
        if index != 0 {
            code.push(W::I32Add);
        }
    }
    code.extend([W::I32Const(128), W::I32Add, W::I32Const(8), W::I32ShrU]);
}

pub(super) fn encode(code: &mut Vec<W<'static>>) {
    const RGB: [u32; 3] = [4, 5, 6];
    const CUBE: [u32; 3] = [7, 8, 9];
    const GRAY: u32 = 10;
    const DISTANCE: u32 = 11;

    // Gray palettes use integer luminance to select the nearest level.
    code.extend([
        W::LocalGet(1),
        W::I32Const(INDEXED),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    luminance(code);
    code.push(W::LocalSet(GRAY));
    for (kind, step) in [(BINARY, 255), (GRAY2, 85), (GRAY4, 17), (GRAY_INDEXED, 1)] {
        code.extend([
            W::LocalGet(1),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(GRAY),
            W::I32Const(step / 2),
            W::I32Add,
            W::I32Const(step),
            W::I32DivU,
            W::Return,
            W::End,
        ]);
    }
    code.push(W::End);

    // Each axis of the 6-by-6-by-6 cube can be rounded independently.
    for ((shift, component), nearest) in [16, 8, 0].into_iter().zip(RGB).zip(CUBE) {
        channel(0, shift, code);
        code.extend([
            W::LocalTee(component),
            W::I32Const(25),
            W::I32Add,
            W::I32Const(CUBE_STEP),
            W::I32DivU,
            W::LocalSet(nearest),
        ]);
    }
    code.extend([
        W::LocalGet(RGB[0]),
        W::LocalGet(RGB[1]),
        W::I32Add,
        W::LocalGet(RGB[2]),
        W::I32Add,
        // Round the mean divided by six, with ties selecting the lower palette entry.
        W::I32Const(8),
        W::I32Add,
        W::I32Const(18),
        W::I32DivU,
        W::LocalTee(GRAY),
        W::I32Const(GRAY_FIRST),
        W::LocalGet(GRAY),
        W::I32Const(GRAY_FIRST),
        W::I32GeU,
        W::Select,
        W::LocalTee(GRAY),
        W::I32Const(GRAY_LAST),
        W::LocalGet(GRAY),
        W::I32Const(GRAY_LAST),
        W::I32LeU,
        W::Select,
        W::LocalSet(GRAY),
    ]);

    for (channels, scale) in [([GRAY; 3], GRAY_STEP), (CUBE, CUBE_STEP)] {
        code.push(W::I32Const(0));
        for (component, sample) in RGB.into_iter().zip(channels) {
            code.extend([
                W::LocalGet(component),
                W::LocalGet(sample),
                W::I32Const(scale),
                W::I32Mul,
                W::I32Sub,
                W::LocalTee(DISTANCE),
                W::LocalGet(DISTANCE),
                W::I32Mul,
                W::I32Add,
            ]);
        }
    }
    // The cube precedes the gray ramp in the palette and wins ties.
    code.extend([
        W::I32LtU,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(GRAY),
        W::I32Const(CUBE_SIZE - GRAY_FIRST),
        W::I32Add,
        W::Else,
        W::LocalGet(CUBE[0]),
        W::I32Const(36),
        W::I32Mul,
        W::LocalGet(CUBE[1]),
        W::I32Const(6),
        W::I32Mul,
        W::I32Add,
        W::LocalGet(CUBE[2]),
        W::I32Add,
        W::End,
    ]);
}

pub(super) fn decode(code: &mut Vec<W<'static>>) {
    for (kind, step) in [(BINARY, 255), (GRAY2, 85), (GRAY4, 17), (GRAY_INDEXED, 1)] {
        code.extend([
            W::LocalGet(1),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::I32Const(step * 0x010101),
            W::I32Mul,
            W::I32Const(OPAQUE),
            W::I32Or,
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::I32Const(CUBE_SIZE),
        W::I32LtU,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(0),
        W::I32Const(36),
        W::I32DivU,
        W::I32Const(CUBE_STEP * 65_536),
        W::I32Mul,
        W::LocalGet(0),
        W::I32Const(6),
        W::I32DivU,
        W::I32Const(6),
        W::I32RemU,
        W::I32Const(CUBE_STEP * 256),
        W::I32Mul,
        W::I32Or,
        W::LocalGet(0),
        W::I32Const(6),
        W::I32RemU,
        W::I32Const(CUBE_STEP),
        W::I32Mul,
        W::I32Or,
        W::Else,
        W::LocalGet(0),
        W::I32Const(CUBE_SIZE - GRAY_FIRST),
        W::I32Sub,
        W::I32Const(GRAY_STEP * 0x0001_0101),
        W::I32Mul,
        W::End,
        W::I32Const(OPAQUE),
        W::I32Or,
    ]);
}

// Raster packing depends on the number of entries, even when the supplied
// color model declares more bits per pixel than the raster will store.
pub(super) fn initialize_indexed<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::{
        collections,
        documents::{nonnull, throw},
    };
    use W::*;
    let image = Builtin::Desktop(BufferedImage);
    let index = Builtin::Desktop(IndexColorModel);
    let (_, init) = collections::constructor(class, image, "(III)V", l)?;
    nonnull(4, l, c);
    c.extend([
        LocalGet(3),
        I32Const(BINARY),
        I32Sub,
        I32Const(1),
        I32GtU,
        If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.extend([
        End,
        LocalGet(3),
        I32Const(BINARY),
        I32Eq,
        If(BlockType::Empty),
        LocalGet(4),
        Call(virtual_call(index, "getMapSize", "()I", l)?),
        LocalTee(5),
        I32Const(16),
        I32GtS,
        If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.extend([
        End,
        End,
        LocalGet(0),
        LocalGet(1),
        LocalGet(2),
        LocalGet(3),
        Call(init),
        LocalGet(5),
        I32Const(2),
        I32GtS,
        If(BlockType::Empty),
    ]);
    write(
        class,
        KIND,
        [
            I32Const(GRAY2),
            I32Const(GRAY4),
            LocalGet(5),
            I32Const(4),
            I32LeS,
            Select,
        ],
        c,
    );
    c.extend([
        End,
        LocalGet(4),
        LocalGet(0),
        Call(virtual_call(
            image,
            "getRaster",
            "()Ljava/awt/image/WritableRaster;",
            l,
        )?),
        Call(virtual_call(
            index,
            "isCompatibleRaster",
            "(Ljava/awt/image/Raster;)Z",
            l,
        )?),
        I32Eqz,
        If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(End);
    write(class, color_model::MODEL, [LocalGet(4)], c);
    Ok(vec![ValType::I32])
}
