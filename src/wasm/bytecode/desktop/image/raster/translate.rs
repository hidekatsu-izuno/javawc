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

// Child rectangles can select a smaller range without changing the
// scanline stride. The pixel base is relative to this raster's origin.
pub(super) fn child<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::documents::throw;
    const FORMAT: u32 = 8;
    const MODEL_LOCAL: u32 = 9;
    for (at, origin, extent) in [(1, MIN_X, WIDTH), (2, MIN_Y, HEIGHT)] {
        c.extend([
            W::LocalGet(at + 2),
            W::I32Const(0),
            W::I32LeS,
            W::LocalGet(at),
        ]);
        read(class, origin, c);
        c.extend([
            W::I32Sub,
            W::I64ExtendI32U,
            W::LocalGet(at + 2),
            W::I64ExtendI32U,
            W::I64Add,
        ]);
        read(class, extent, c);
        c.extend([
            W::I64ExtendI32U,
            W::I64GtU,
            W::I32Or,
            W::LocalGet(at + 4),
            W::I64ExtendI32S,
            W::LocalGet(at + 2),
            W::I64ExtendI32S,
            W::I64Add,
            W::I64Const(i32::MAX as i64),
            W::I64GtS,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::Desktop(RasterFormatException), l, c);
        c.push(W::End);
    }
    read(class, KIND, c);
    c.push(W::LocalSet(FORMAT));
    c.extend([
        W::LocalGet(7),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    read(class, model::MODEL, c);
    c.extend([
        W::Else,
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Desktop(Raster),
            "getSampleModel",
            GET,
            l,
        )?),
        W::LocalGet(7),
        W::Call(virtual_call(
            Builtin::Desktop(SampleModel),
            "createSubsetSampleModel",
            "([I)Ljava/awt/image/SampleModel;",
            l,
        )?),
        W::End,
        W::LocalSet(MODEL_LOCAL),
    ]);
    allocate(FORMAT, l, c, |c| {
        c.extend([W::LocalGet(3), W::LocalGet(4), W::LocalGet(FORMAT)]);
        for f in [PIXELS, SCANLINE, PIXEL_BASE] {
            read(class, f, c);
        }
        c.push(W::LocalGet(2));
        read(class, MIN_Y, c);
        c.push(W::I32Sub);
        read(class, SCANLINE, c);
        c.extend([W::I32Mul, W::I32Add, W::LocalGet(1)]);
        read(class, MIN_X, c);
        c.extend([W::I32Sub, W::I32Add]);
        for (at, delta) in [(1, TRANSLATE_X), (2, TRANSLATE_Y)] {
            read(class, delta, c);
            c.extend([W::LocalGet(at + 4), W::LocalGet(at), W::I32Sub, W::I32Add]);
        }
        c.extend([W::LocalGet(0), W::LocalGet(5), W::LocalGet(6)]);
        c.push(W::LocalGet(MODEL_LOCAL));
    });
    Ok(vec![ValType::I32, PAYLOAD])
}

pub(super) fn compatible<R: Read + Seek>(
    class: u32,
    arity: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::documents::{nonnull, throw};
    let base = Builtin::Desktop(Raster);
    let method = "createCompatibleWritableRaster";
    match arity {
        0 => {
            banded::explicit(class, c);
            read(class, model::MODEL, c);
            c.extend([
                W::RefNull(crate::wasm::bytecode::link::NULL_REF),
                W::Call(static_call(class, base, factory::CREATE, factory::AUTO, l)?),
                W::Return,
                W::End,
            ]);
            c.push(W::LocalGet(0));
            read(class, WIDTH, c);
            read(class, HEIGHT, c);
            c.push(W::Call(virtual_call(
                base,
                method,
                "(II)Ljava/awt/image/WritableRaster;",
                l,
            )?));
        }
        1 => {
            nonnull(1, l, c);
            let rect = l.builtin_instance(rectangle::OWNER);
            c.push(W::LocalGet(0));
            for field in 0..4 {
                rectangle::get(rect, 1, field, c);
            }
            c.push(W::Call(virtual_call(
                base,
                method,
                "(IIII)Ljava/awt/image/WritableRaster;",
                l,
            )?));
        }
        2 => {
            c.extend([
                W::LocalGet(1),
                W::I32Const(0),
                W::I32LeS,
                W::LocalGet(2),
                W::I32Const(0),
                W::I32LeS,
                W::I32Or,
                W::LocalGet(1),
                W::I64ExtendI32S,
                W::LocalGet(2),
                W::I64ExtendI32S,
                W::I64Mul,
                W::I64Const(i32::MAX as i64),
                W::I64GtS,
                W::I32Or,
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::Desktop(RasterFormatException), l, c);
            c.push(W::End);
            read(class, KIND, c);
            c.push(W::LocalSet(3));
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(base, "getSampleModel", GET, l)?),
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(virtual_call(
                    Builtin::Desktop(SampleModel),
                    "createCompatibleSampleModel",
                    "(II)Ljava/awt/image/SampleModel;",
                    l,
                )?),
                W::LocalSet(4),
            ]);
            banded::explicit(class, c);
            c.extend([
                W::LocalGet(4),
                W::RefNull(crate::wasm::bytecode::link::NULL_REF),
                W::Call(static_call(class, base, factory::CREATE, factory::AUTO, l)?),
                W::Return,
                W::End,
            ]);
            fresh(l, c)?;
            return Ok(vec![ValType::I32, PAYLOAD]);
        }
        4 => {
            c.extend([
                W::LocalGet(0),
                W::LocalGet(3),
                W::LocalGet(4),
                W::Call(virtual_call(
                    base,
                    method,
                    "(II)Ljava/awt/image/WritableRaster;",
                    l,
                )?),
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(virtual_call(
                    Builtin::Desktop(WritableRaster),
                    "createWritableTranslatedChild",
                    "(II)Ljava/awt/image/WritableRaster;",
                    l,
                )?),
            ]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

// Shared by the Raster and ColorModel factories. Locals 1..=4 hold
// width, height, storage kind and the newly created sample model.
pub(in crate::wasm::bytecode::desktop::image) fn fresh<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::link::NULL_REF;
    let ints = l.classes.load("[I")?;
    // Wide rasters expose three or four consecutive ushort samples per
    // pixel. Check the Java element count before sizing the backing array.
    c.extend([
        W::LocalGet(3), W::I32Const(storage::RGB16), W::I32Sub, W::I32Const(2), W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(1), W::LocalGet(2), W::I32Mul,
        W::I32Const(i32::MAX / 3), W::I32Const(i32::MAX / 4),
        W::LocalGet(3), W::I32Const(storage::RGB16), W::I32Eq, W::Select,
        W::I32GtU, W::If(BlockType::Empty),
    ]);
    crate::wasm::bytecode::documents::throw(Builtin::IllegalArgumentException, l, c);
    c.extend([W::End, W::End]);
    allocate(3, l, c, |c| {
        c.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(3),
            W::LocalGet(1),
            W::LocalGet(2),
            W::I32Mul,
            W::LocalGet(3), W::I32Const(storage::RGB16), W::I32Sub, W::I32Const(2), W::I32LtU,
            W::I32Shl,
            W::ArrayNewDefault(ints),
            W::LocalGet(1),
            W::I32Const(0),
            W::I32Const(0),
            W::I32Const(0),
            W::RefNull(NULL_REF),
            W::I32Const(0),
            W::I32Const(0),
            W::LocalGet(4),
        ]);
    });
    Ok(())
}
