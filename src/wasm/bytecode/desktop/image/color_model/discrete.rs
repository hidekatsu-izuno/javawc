//! Expand a palette one scanline at a time, respecting translated raster origins.
use super::*;
use crate::wasm::bytecode::{
    collections,
    desktop::image_op::{begin, end},
    documents::{cast, nonnull},
};
use W::*;

pub(super) fn convert<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const WIDTH: u32 = 5;
    const HEIGHT: u32 = 6;
    const Y: u32 = 7;
    const X: u32 = 8;
    const RESULT: u32 = 9;
    const ROW: u32 = 10;
    const DST: u32 = 11;
    let model = Builtin::Desktop(IndexColorModel);
    let image = Builtin::Desktop(BufferedImage);
    let raster = Builtin::Desktop(Raster);
    let ints = l.classes.load("[I")?;
    nonnull(1, l, c);
    c.extend([
        LocalGet(0),
        LocalGet(1),
        Call(virtual_call(
            model,
            "isCompatibleRaster",
            "(Ljava/awt/image/Raster;)Z",
            l,
        )?),
        I32Eqz,
        If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        literal("This raster is not compatiblewith this IndexColorModel.", l),
        c,
    );
    c.push(End);
    for (slot, name) in [
        (3, "getMinX"),
        (4, "getMinY"),
        (WIDTH, "getWidth"),
        (HEIGHT, "getHeight"),
    ] {
        c.extend([
            LocalGet(1),
            Call(virtual_call(raster, name, "()I", l)?),
            LocalSet(slot),
        ]);
    }
    let (ty, ctor) = collections::constructor(class, image, "(III)V", l)?;
    // TYPE_INT_RGB (1) or TYPE_INT_ARGB (2), including bitmask palettes.
    c.extend([
        StructNewDefault(ty),
        LocalTee(RESULT),
        LocalGet(WIDTH),
        LocalGet(HEIGHT),
        LocalGet(2),
        LocalGet(0),
        Call(virtual_call(
            Builtin::Desktop(ColorModel),
            "hasAlpha",
            "()Z",
            l,
        )?),
        I32Or,
        I32Const(1),
        I32Add,
        Call(ctor),
        LocalGet(RESULT),
        Call(virtual_call(
            image,
            "getRaster",
            "()Ljava/awt/image/WritableRaster;",
            l,
        )?),
        LocalSet(DST),
    ]);
    begin(Y, HEIGHT, c);
    c.extend([
        LocalGet(1),
        LocalGet(3),
        LocalGet(4),
        LocalGet(Y),
        I32Add,
        LocalGet(WIDTH),
        I32Const(1),
        I32Const(0),
        LocalGet(ROW),
        Call(virtual_call(raster, "getSamples", "(IIIII[I)[I", l)?),
        LocalSet(ROW),
    ]);
    begin(X, WIDTH, c);
    c.extend([
        LocalGet(ROW),
        cast(ints),
        LocalGet(X),
        LocalGet(0),
        LocalGet(ROW),
        cast(ints),
        LocalGet(X),
        ArrayGet(ints),
        Call(virtual_call(model, "getRGB", "(I)I", l)?),
        ArraySet(ints),
    ]);
    end(X, c);
    c.extend([
        LocalGet(DST),
        I32Const(0),
        LocalGet(Y),
        LocalGet(WIDTH),
        I32Const(1),
        LocalGet(ROW),
        Call(virtual_call(
            Builtin::Desktop(WritableRaster),
            "setDataElements",
            "(IIIILjava/lang/Object;)V",
            l,
        )?),
    ]);
    end(Y, c);
    c.push(LocalGet(RESULT));
    let mut locals = vec![ValType::I32; 6];
    locals.extend([PAYLOAD; 3]);
    Ok(locals)
}
