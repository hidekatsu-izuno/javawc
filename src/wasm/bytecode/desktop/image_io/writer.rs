pub(super) mod gif;
pub(super) mod rendered;
use super::super::image_params::GIF_CODEC;
use super::*;
use crate::wasm::bytecode::{collections, documents::field, imagespi::Class as Spi};
const WRITER: Builtin = Builtin::Desktop(CodecWriter);

pub(super) const ENCODE: &str = "(Ljava/awt/image/RenderedImage;Ljava/lang/String;Ljavax/imageio/stream/ImageOutputStream;Ljavax/imageio/ImageWriteParam;[BI)Z";
pub(super) const LOOKUP: &str = "(Ljava/lang/String;)Ljava/util/Iterator;";
pub(super) const WRITE: &str = "(Ljavax/imageio/metadata/IIOMetadata;Ljavax/imageio/IIOImage;Ljavax/imageio/ImageWriteParam;)V";

pub(super) fn params<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    for (name, kind) in [
        ("tiff", TiffWriteParam),
        ("jpeg", JPEGImageWriteParam),
        ("bmp", BMPImageWriteParam),
        ("png", ImageWriteParam),
        ("gif", ImageWriteParam),
        ("", ImageWriteParam),
    ] {
        if name == "tiff" && l.classes.target_release() < 9 {
            continue;
        }
        if !name.is_empty() {
            field(class, 8, 0, b);
            b.extend([
                literal(name, l),
                W::Call(l.string_equals()),
                W::If(BlockType::Empty),
            ]);
        }
        let (ty, init) = collections::constructor(
            class,
            Builtin::Desktop(kind),
            if matches!(kind, JPEGImageWriteParam | ImageWriteParam) {
                "(Ljava/util/Locale;)V"
            } else {
                "()V"
            },
            l,
        )?;
        b.extend([W::StructNewDefault(ty), W::LocalTee(1)]);
        if matches!(kind, JPEGImageWriteParam | ImageWriteParam) {
            field(class, 3, 0, b);
        }
        b.push(W::Call(init));
        if matches!(name, "png" | "gif") {
            use crate::wasm::bytecode::threads::store;
            let common = l.classes.load_builtin(Builtin::Desktop(ImageWriteParam));
            store(
                common,
                1,
                9,
                W::I32Const(if name == "gif" { GIF_CODEC } else { 4 }),
                b,
            );
            store(common, 1, 11, W::I32Const(3), b);
            store(
                common,
                1,
                12,
                W::I32Const(if name == "gif" { 3 } else { 1 }),
                b,
            );
        }
        b.push(W::LocalGet(1));
        if !name.is_empty() {
            b.extend([W::Return, W::End]);
        }
    }
    Ok(vec![PAYLOAD])
}

pub(super) fn write<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, 1, 0, b);
    b.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    throw(Builtin::IllegalStateException, l, b);
    b.push(W::End);
    require(2, "image == null!", l, b);
    b.extend([
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::ImageSpi(Spi::IIOImage),
            "getRenderedImage",
            "()Ljava/awt/image/RenderedImage;",
            l,
        )?),
    ]);
    field(class, 8, 0, b);
    field(class, 1, 0, b);
    gif::hint(class, l, b)?;
    b.push(W::LocalGet(3));
    // Tag 347 is optional. An empty byte array requests encoder defaults,
    // whereas null keeps each JPEG strip or tile self-contained.
    if l.classes.target_release() >= 9 {
        let meta = l.classes.load_builtin(Builtin::Desktop(TiffMetadata));
        field(class, 8, 0, b);
        b.extend([
            literal("tiff", l),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::Call(virtual_call(
                Builtin::ImageSpi(Spi::IIOImage),
                "getMetadata",
                "()Ljavax/imageio/metadata/IIOMetadata;",
                l,
            )?),
            W::LocalTee(4),
            W::RefTestNonNull(HeapType::Concrete(meta)),
            W::If(BlockType::Empty),
        ]);
        field(meta, 7, 4, b);
        b.extend([
            W::I32Const(347),
            W::Call(virtual_call(
                Builtin::Desktop(TiffDirectory),
                "getTIFFField",
                "(I)Ljavax/imageio/plugins/tiff/TIFFField;",
                l,
            )?),
            W::LocalTee(4),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(4),
            W::Call(virtual_call(
                Builtin::Desktop(TiffField),
                "getAsBytes",
                "()[B",
                l,
            )?),
            W::LocalSet(5),
            W::End,
            W::End,
            W::End,
        ]);
    }
    b.extend([
        W::LocalGet(5),
        W::LocalGet(gif::MODE),
        W::Call(static_call(class, WRITER, "encode", ENCODE, l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(IO_ERROR, l, b);
    b.push(W::End);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

// Pass primitive options across the existing image-encode boundary. Neither
// the guest image nor the parameter object is retained by the host.
pub(super) fn options<R: Read + Seek>(
    scratch: u32,
    count: u32,
    temp: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = l.classes.load("[I")?;
    let common = l.classes.load_builtin(Builtin::Desktop(ImageWriteParam));
    let rectangle = l.classes.load_builtin(Builtin::Desktop(Rectangle));
    let param = l.classes.load_builtin(Builtin::Desktop(TiffWriteParam));
    // Keep the no-parameter path allocation-free. The option vector is
    // consumed immediately by ImageEncode and contains only numeric fields.
    b.extend([
        W::LocalGet(3),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::Ref(RefType {
            nullable: true,
            heap_type: HeapType::Concrete(array),
        }))),
        W::RefNull(HeapType::Concrete(array)),
        W::Else,
    ]);
    let explicit = |slot: u32, b: &mut Vec<W<'static>>| {
        b.extend([
            W::LocalGet(3),
            W::RefTestNonNull(HeapType::Concrete(param)),
            W::If(BlockType::Result(ValType::I32)),
        ]);
        field(param, slot, 3, b);
        b.extend([
            W::I32Const(2),
            W::I32Eq,
            W::Else,
            W::I32Const(0),
            W::End,
            W::If(BlockType::Result(ValType::I32)),
        ]);
    };
    explicit(12, b);
    field(param, 13, 3, b);
    b.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    throw(Builtin::IllegalStateException, l, b);
    b.push(W::End);
    let modes = [
        ("CCITT RLE", 2),
        ("CCITT T.4", 3),
        ("CCITT T.6", 4),
        ("LZW", 5),
        ("JPEG", 7),
        ("ZLib", 8),
        ("Deflate", 32946),
        ("PackBits", 32773),
    ];
    for (name, mode) in modes {
        field(param, 13, 3, b);
        b.extend([
            literal(name, l),
            W::Call(l.string_equals()),
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(mode),
            W::Else,
        ]);
    }
    throw(IO_ERROR, l, b);
    for _ in modes {
        b.push(W::End);
    }
    b.extend([W::Else, W::I32Const(1), W::End]);
    for name in ["getTileWidth", "getTileHeight"] {
        explicit(16, b);
        b.extend([
            W::LocalGet(3),
            W::Call(virtual_call(
                Builtin::Desktop(ImageWriteParam),
                name,
                "()I",
                l,
            )?),
            W::Else,
            W::I32Const(0),
            W::End,
        ]);
    }
    for i in 0..4 {
        field(common, 0, 3, b);
        b.extend([
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(if i < 2 { 0 } else { i32::MAX }),
            W::Else,
        ]);
        field(common, 0, 3, b);
        b.extend([
            cast(rectangle),
            W::StructGet {
                struct_type_index: rectangle,
                field_index: i,
            },
            W::End,
        ]);
    }
    for i in 1..=4 {
        field(common, i, 3, b);
    }
    field(common, 12, 3, b);
    b.extend([
        W::I32Const(2),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    field(common, 14, 3, b);
    // PNG selects one of ten Deflate levels. Round once, directly
    // from the Java float, to avoid shifting quality thresholds.
    b.extend([W::F32Const(9.0.into()), W::F32Const(100.0.into())]);
    field(common, 9, 3, b);
    b.extend([
        W::I32Const(4),
        W::I32Eq,
        W::Select,
        W::F32Mul,
        W::F32Const(0.5.into()),
        W::F32Add,
        W::I32TruncSatF32S,
        W::Else,
        W::I32Const(75),
        W::End,
    ]);
    let bmp = l.classes.load_builtin(Builtin::Desktop(BMPImageWriteParam));
    b.extend([
        W::LocalGet(3),
        W::RefTestNonNull(HeapType::Concrete(bmp)),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    field(bmp, 15, 3, b);
    b.extend([W::Else, W::I32Const(0), W::End]);
    // With no metadata GIF defaults to interlacing, JPEG and PNG to sequential.
    // Preserve the GIF copy mode separately from an explicit MODE_DEFAULT.
    field(common, 9, 3, b);
    b.extend([
        W::I32Const(GIF_CODEC),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    // Slot 5 carries the GIF metadata hint, or 3 for absent metadata.
    b.push(W::LocalGet(5));
    field(common, 11, 3, b);
    field(common, 11, 3, b);
    b.extend([W::I32Const(3), W::I32Eq, W::Select, W::Else]);
    field(common, 11, 3, b);
    b.extend([W::I32Const(1), W::I32Eq, W::End]);
    field(common, 15, 3, b);
    b.extend([W::LocalGet(4), W::RefIsNull, W::I32Eqz]);
    field(common, 12, 3, b);
    b.push(W::ArrayNewFixed {
        array_type_index: array,
        array_size: 17,
    });
    b.push(W::LocalSet(scratch));
    write_bands(scratch, count, temp, l, b)?;
    b.push(W::LocalGet(scratch));
    jpeg_options(true, scratch, l, b)?;
    b.push(W::End);
    Ok(())
}

// Only explicit PNG, JPEG and TIFF writes with source bands need the extended options.
// Keep the first 17 entries compatible with the regular writer. Append
// the count and up to four raster band indices for the codec to validate.
fn write_bands<R: Read + Seek>(
    out: u32,
    count: u32,
    scratch: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = l.classes.load("[I")?;
    let param = l.classes.load_builtin(Builtin::Desktop(ImageWriteParam));
    let copy = || W::ArrayCopy {
        array_type_index_dst: array,
        array_type_index_src: array,
    };
    field(param, 5, 3, b);
    b.extend([
        W::LocalTee(scratch),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        literal("png", l),
        W::Call(l.string_equals()),
        W::LocalGet(1),
        literal("jpeg", l),
        W::Call(l.string_equals()),
        W::I32Or,
        W::LocalGet(1),
        literal("tiff", l),
        W::Call(l.string_equals()),
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(scratch),
        cast(array),
        W::ArrayLen,
        W::LocalTee(count),
        W::I32Const(4),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    b.extend([
        W::LocalGet(1),
        literal("jpeg", l),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
    ]);
    throw(IO_ERROR, l, b);
    b.push(W::End);
    // For PNG zero and more than four bands fail identically. Let the codec
    // choose the exception for the image type without copying a huge list.
    b.extend([
        W::I32Const(0),
        W::LocalSet(count),
        W::End,
        W::I32Const(18),
        W::LocalGet(count),
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalTee(scratch),
        cast(array),
        W::I32Const(0),
        W::LocalGet(out),
        cast(array),
        W::I32Const(0),
        W::I32Const(17),
        copy(),
        W::LocalGet(scratch),
        cast(array),
        W::I32Const(17),
        W::LocalGet(count),
        W::ArraySet(array),
        W::LocalGet(scratch),
        cast(array),
        W::I32Const(18),
    ]);
    field(param, 5, 3, b);
    b.extend([
        cast(array),
        W::I32Const(0),
        W::LocalGet(count),
        copy(),
        W::LocalGet(scratch),
        W::LocalSet(out),
        W::I32Const(1),
        W::LocalSet(count),
        W::End,
        W::End,
    ]);
    Ok(())
}
