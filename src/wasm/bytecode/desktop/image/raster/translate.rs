//! Raster children with independent coordinate origins and shared storage.

use super::*;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const KIND_LOCAL: u32 = 3;
    let invalid = linker.exception(Builtin::Desktop(RasterFormatException));
    for (origin, size, message) in [
        (1, WIDTH, "overflow condition for X coordinates of Raster"),
        (2, HEIGHT, "overflow condition for Y coordinates of Raster"),
    ] {
        code.extend([W::LocalGet(origin), W::I64ExtendI32S]);
        read(class, size, code);
        code.extend([
            W::I64ExtendI32S,
            W::I64Add,
            W::I64Const(i64::from(i32::MAX)),
            W::I64GtS,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(invalid, literal(message, linker), code);
        code.push(W::End);
    }
    read(class, KIND, code);
    code.push(W::LocalSet(KIND_LOCAL));
    allocate(KIND_LOCAL, linker, code, |code| {
        for field in [WIDTH, HEIGHT, KIND, PIXELS, SCANLINE, PIXEL_BASE] {
            read(class, field, code);
        }
        for (destination, position, translation) in
            [(1, MIN_X, TRANSLATE_X), (2, MIN_Y, TRANSLATE_Y)]
        {
            read(class, translation, code);
            code.push(W::LocalGet(destination));
            read(class, position, code);
            code.extend([W::I32Sub, W::I32Add]);
        }
        code.extend([W::LocalGet(0), W::LocalGet(1), W::LocalGet(2)]);
        read(class, model::MODEL, code);
    });
    vec![ValType::I32]
}
