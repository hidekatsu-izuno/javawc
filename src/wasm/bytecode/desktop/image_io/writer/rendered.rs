//! Adapt a RenderedImage to the encoder's zero-based coordinate system.
//! A Raster's pixel base already includes the parent/subimage displacement.
use super::*;

const RENDERED: Builtin = Builtin::Desktop(RenderedImage);
const RASTER: Builtin = Builtin::Desktop(Raster);

pub(in crate::wasm::bytecode::desktop::image_io) fn view<R: Read + Seek>(
    scratch: u32,
    origin: Option<u32>,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<()> {
    let raster = l.classes.load_builtin(RASTER);
    // A single tile can be larger than the image. Only borrow it directly
    // when it covers exactly the requested bounds. Otherwise getData() is
    // responsible for assembling the visible area of all tiles.
    b.push(W::Block(BlockType::Empty));
    for getter in ["getNumXTiles", "getNumYTiles"] {
        b.extend([
            W::LocalGet(0),
            W::Call(virtual_call(RENDERED, getter, "()I", l)?),
            W::I32Const(1),
            W::I32Ne,
            W::BrIf(0),
        ]);
    }
    b.push(W::LocalGet(0));
    for getter in ["getMinTileX", "getMinTileY"] {
        b.extend([
            W::LocalGet(0),
            W::Call(virtual_call(RENDERED, getter, "()I", l)?),
        ]);
    }
    b.extend([
        W::Call(virtual_call(
            RENDERED,
            "getTile",
            "(II)Ljava/awt/image/Raster;",
            l,
        )?),
        W::LocalTee(scratch),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    for (slot, getter) in [
        (0, "getWidth"),
        (1, "getHeight"),
        (9, "getMinX"),
        (10, "getMinY"),
    ] {
        field(raster, slot, scratch, b);
        b.extend([
            W::LocalGet(0),
            W::Call(virtual_call(RENDERED, getter, "()I", l)?),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::LocalSet(scratch),
            W::Br(1),
            W::End,
        ]);
    }
    b.extend([
        W::End,
        W::LocalGet(scratch),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(
            RENDERED,
            "getData",
            "()Ljava/awt/image/Raster;",
            l,
        )?),
        W::LocalSet(scratch),
        W::End,
    ]);
    require(scratch, "missing raster", l, b);
    if let Some(origin) = origin {
        for i in 0..2 {
            field(raster, 9 + i, scratch, b);
            b.push(W::LocalSet(origin + i));
        }
    }
    // Width, height, storage kind, array, row stride and pixel base are
    // shared by Raster and BufferedImage. Never retain the caller's view.
    b.push(W::F32Const(0.5.into()));
    for slot in 0..6 {
        field(raster, slot, scratch, b);
    }
    b.extend([
        W::RefNull(NULL_REF),
        W::LocalGet(0),
        W::Call(virtual_call(
            RENDERED,
            "getColorModel",
            "()Ljava/awt/image/ColorModel;",
            l,
        )?),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::I32Const(0),
        W::StructNew(l.builtin_instance(IMAGE)),
        W::LocalSet(0),
        W::RefNull(NULL_REF),
        W::LocalSet(scratch),
    ]);
    Ok(())
}

// Translate the private option vector, leaving the application's parameter
// untouched. Intersect the leading edge before applying subsampling offsets.
pub(in crate::wasm::bytecode::desktop::image_io) fn region<R: Read + Seek>(
    options: u32,
    origin: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<()> {
    let param = l.classes.load_builtin(Builtin::Desktop(ImageWriteParam));
    let array = l.classes.load("[I")?;
    b.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(3),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    field(param, 0, 3, b);
    b.extend([W::RefIsNull, W::BrIf(0)]);
    for i in 0..2 {
        let start = 3 + i as i32;
        let size = start + 2;
        let entry = |index| [W::LocalGet(options), cast(array), W::I32Const(index)];
        b.extend(entry(start));
        b.extend([
            W::ArrayGet(array),
            W::I64ExtendI32S,
            W::LocalGet(origin + i),
            W::I64ExtendI32S,
            W::I64Sub,
            W::I64Const(i64::from(i32::MAX)),
            W::I64GtS,
            W::If(BlockType::Empty),
        ]);
        throw(IO_ERROR, l, b);
        b.push(W::End);
        b.extend(entry(start));
        b.extend([
            W::ArrayGet(array),
            W::LocalGet(origin + i),
            W::I32Sub,
            W::LocalTee(origin + i),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        b.extend(entry(size));
        b.extend(entry(size));
        b.extend([
            W::ArrayGet(array),
            W::LocalGet(origin + i),
            W::I32Add,
            W::ArraySet(array),
            W::I32Const(0),
            W::LocalSet(origin + i),
            W::End,
        ]);
        b.extend(entry(start));
        b.extend([W::LocalGet(origin + i), W::ArraySet(array)]);
    }
    b.push(W::End);
    Ok(())
}
