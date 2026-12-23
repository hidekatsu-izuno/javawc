//! TIFF keeps the reader, page index and a snapshot of the sampling parameters.
//! The display extent excludes destination offsets. Only the returned raster
//! includes the leading padding imposed by the destination offset.
use super::*;

const READ: &str = "(ILjavax/imageio/ImageReadParam;)Ljava/awt/image/BufferedImage;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Dimension(u32),
    Count(bool),
    Zero,
    Model(bool),
    All,
    Region,
    Tile,
}

pub(super) fn rendered<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let read = virtual_call(READER, "read", READ, l)?;
    if l.classes.target_release() >= 9 {
        let param = l.builtin_instance(Builtin::Desktop(ImageReadParam));
        let default_param = virtual_call(
            READER,
            "getDefaultReadParam",
            "()Ljavax/imageio/ImageReadParam;",
            l,
        )?;
        field(class, 12, 0, b);
        b.extend([
            literal("tiff", l),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(default_param),
            W::LocalSet(2),
            W::End,
            W::LocalGet(0),
            W::LocalGet(1),
        ]);
        for slot in 0..16 {
            match slot {
                0 | 6 | 8 | 9 | 13 | 15 => b.push(W::RefNull(NULL_REF)),
                11 => b.push(W::I32Const(0)),
                12 => b.push(W::I32Const(i32::MAX)),
                _ => field(param, slot, 2, b),
            }
        }
        b.push(W::StructNew(param));
        for (method, period) in [
            ("getWidth", 1),
            ("getHeight", 2),
            ("getTileWidth", 1),
            ("getTileHeight", 2),
        ] {
            field(param, period, 2, b);
            b.extend([W::I32Const(1), W::I32LtS, W::If(BlockType::Empty)]);
            throw(Builtin::IllegalArgumentException, l, b);
            b.extend([
                W::End,
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(READER, method, "(I)I", l)?),
            ]);
            field(param, period, 2, b);
            b.push(W::I32DivU);
        }
        // Internal pass -1 obtains the native 1x1 model without decoding a tile.
        b.extend([W::LocalGet(0), W::Call(default_param), W::LocalSet(3)]);
        store(param, 3, 11, W::I32Const(-1), b);
        b.extend([
            W::LocalGet(3),
            cast(param),
            W::I32Const(0),
            W::I32Const(0),
            W::I32Const(1),
            W::I32Const(1),
            W::StructNew(l.builtin_instance(Builtin::Desktop(Rectangle))),
            W::StructSet {
                struct_type_index: param,
                field_index: 0,
            },
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(3),
            W::Call(read),
            W::StructNew(l.builtin_instance(Builtin::Desktop(TiffRenderedImage))),
            W::Return,
            W::End,
        ]);
    }
    b.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(read),
    ]);
    Ok(vec![PAYLOAD])
}

pub(in crate::wasm::bytecode::desktop::image_io) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match op {
        Op::Zero => b.push(W::I32Const(0)),
        Op::Dimension(slot) => field(class, slot, 0, b),
        Op::Count(vertical) => {
            let axis = u32::from(vertical);
            field(class, 5 + axis, 0, b);
            b.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            throw(Builtin::ArithmeticException, l, b);
            b.push(W::End);
            field(class, 3 + axis, 0, b);
            field(class, 5 + axis, 0, b);
            b.extend([W::I32Add, W::I32Const(1), W::I32Sub]);
            field(class, 5 + axis, 0, b);
            b.push(W::I32DivU);
        }
        Op::Model(color) => {
            let (name, desc) = if color {
                ("getColorModel", "()Ljava/awt/image/ColorModel;")
            } else {
                ("getSampleModel", "()Ljava/awt/image/SampleModel;")
            };
            field(class, 7, 0, b);
            b.push(W::Call(virtual_call(IMAGE, name, desc, l)?));
        }
        Op::All | Op::Region | Op::Tile => {
            let rect = l.builtin_instance(Builtin::Desktop(Rectangle));
            let param = l.builtin_instance(Builtin::Desktop(ImageReadParam));
            let saved = match op {
                Op::All => 1,
                Op::Region => 2,
                _ => 3,
            };
            if matches!(op, Op::Region) {
                b.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                throw(Builtin::NullPointerException, l, b);
                b.push(W::End);
            }
            field(class, 2, 0, b);
            b.push(W::LocalSet(saved));
            exceptions::open_catch(b);
            field(class, 0, 0, b);
            field(class, 1, 0, b);
            for i in 0..4 {
                let axis = i % 2;
                match op {
                    Op::Region => field(rect, i, 1, b),
                    Op::Tile => {
                        field(class, 5 + axis, 0, b);
                        if i < 2 {
                            b.extend([W::LocalGet(1 + axis), W::I32Mul]);
                        }
                    }
                    _ if i < 2 => b.push(W::I32Const(0)),
                    _ => field(class, 3 + axis, 0, b),
                }
                if i < 2 {
                    b.push(W::LocalTee(saved + 1 + axis));
                }
                field(param, 1 + axis, saved, b);
                b.push(W::I32Mul);
            }
            b.push(W::StructNew(rect));
            for slot in 1..16 {
                field(param, slot, saved, b);
            }
            b.extend([
                W::StructNew(param),
                W::Call(virtual_call(READER, "read", READ, l)?),
                W::Call(virtual_call(
                    IMAGE,
                    "getRaster",
                    "()Ljava/awt/image/WritableRaster;",
                    l,
                )?),
                W::LocalGet(saved + 1),
                W::LocalGet(saved + 2),
                W::Call(virtual_call(
                    Builtin::Desktop(Raster),
                    "createTranslatedChild",
                    "(II)Ljava/awt/image/Raster;",
                    l,
                )?),
            ]);
            b.push(W::Return);
            exceptions::close_catch(b);
            b.push(W::LocalTee(saved));
            let io = l.classes.load_builtin(Builtin::IOException);
            l.type_test(io, b);
            b.push(W::If(BlockType::Empty));
            b.extend(exceptions::new_throwable(
                l.builtin_instance(Builtin::RuntimeException),
                W::LocalGet(saved),
                W::RefNull(NULL_REF),
                true,
            ));
            b.extend([
                W::Throw(exceptions::TAG),
                W::End,
                W::LocalGet(saved),
                W::Throw(exceptions::TAG),
            ]);
            return Ok(vec![PAYLOAD, INT, INT]);
        }
    }
    Ok(vec![])
}

pub(super) fn read_tile<R: Read + Seek>(
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let param = l.builtin_instance(Builtin::Desktop(ImageReadParam));
    for (axis, extent, tile) in [
        (0, "getWidth", "getTileWidth"),
        (1, "getHeight", "getTileHeight"),
    ] {
        b.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(READER, extent, "(I)I", l)?),
            W::LocalSet(6),
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(READER, tile, "(I)I", l)?),
            W::LocalSet(4 + axis),
            W::LocalGet(2 + axis),
            W::LocalGet(6),
            W::I32Const(1),
            W::I32Sub,
            W::LocalGet(4 + axis),
            W::I32DivU,
            W::I32GtU,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IllegalArgumentException, l, b);
        b.extend([
            W::End,
            W::LocalGet(2 + axis),
            W::LocalGet(4 + axis),
            W::I32Mul,
            W::LocalSet(2 + axis),
        ]);
    }
    // The common read path clips the final tile against the image dimensions.
    b.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            READER,
            "getDefaultReadParam",
            "()Ljavax/imageio/ImageReadParam;",
            l,
        )?),
        W::LocalTee(7),
        cast(param),
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(4),
        W::LocalGet(5),
        W::StructNew(l.builtin_instance(Builtin::Desktop(Rectangle))),
        W::StructSet {
            struct_type_index: param,
            field_index: 0,
        },
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(7),
        W::Call(virtual_call(READER, "read", READ, l)?),
    ]);
    Ok(vec![INT, INT, INT, PAYLOAD])
}
