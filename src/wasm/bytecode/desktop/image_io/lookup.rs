use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as Coll},
    documents::field,
    imagespi::Class as Spi,
};
const LIST: Builtin = Builtin::Collections(Coll::ArrayList);
pub(super) fn lookup<R: Read + Seek>(
    class: u32,
    by: &str,
    read: bool,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let typed = by == "canEncodeImage";
    if typed {
        require(0, "type == null!", l, b);
        b.extend([
            W::LocalGet(0),
            W::LocalSet(8),
            W::LocalGet(1),
            W::LocalSet(0),
        ]);
    }
    require(
        0,
        match by {
            "canDecodeInput" => "input == null!",
            "getMIMETypes" => "MIMEType == null!",
            "getFileSuffixes" => "fileSuffix == null!",
            _ => "formatName == null!",
        },
        l,
        b,
    );
    let (list, init) = collections::constructor(class, LIST, "()V", l)?;
    let codec = l.builtin_instance(Builtin::Desktop(if read {
        CodecReader
    } else {
        CodecWriter
    }));
    let same = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        l,
    )?;
    let add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?;
    b.extend([W::StructNewDefault(list), W::LocalTee(1), W::Call(init)]);
    let sniff = by == "canDecodeInput";
    if sniff {
        detect(l, b)?;
    }
    let custom = crate::wasm::bytecode::imagespi::codecs(class, by, read, l, b)?;
    let mut extra = Vec::new();
    if !custom {
        for (id, info) in crate::wasm::bytecode::imagespi::FORMATS.iter().enumerate() {
            let format = info.key;
            if format == "tiff" && l.classes.target_release() < 9 {
                continue;
            }
            if sniff {
                b.extend([W::LocalGet(6), W::I32Const(id as i32 + 1), W::I32Eq]);
            } else {
                b.push(W::I32Const(0));
                let aliases = match by {
                    "getMIMETypes" => info.mime,
                    "canEncodeImage" => info.names,
                    // All built-in format names are case variants of the suffixes.
                    _ => info.suffixes,
                };
                for alias in aliases {
                    let compare = if typed { l.string_equals() } else { same };
                    b.extend([
                        W::LocalGet(0),
                        literal(alias, l),
                        W::Call(compare),
                        W::I32Or,
                    ]);
                }
            }
            if typed {
                extra.extend(can_encode(format, 8, l, b)?);
            }
            b.extend([
                W::If(BlockType::Empty),
                W::StructNewDefault(codec),
                W::LocalTee(2),
                cast(codec),
                literal(format, l),
                W::StructSet {
                    struct_type_index: codec,
                    field_index: if read { 12 } else { 8 },
                },
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(add),
                W::Drop,
                W::End,
            ]);
        }
    }
    b.extend([
        W::LocalGet(1),
        W::Call(virtual_call(LIST, "iterator", "()Ljava/util/Iterator;", l)?),
    ]);
    if custom {
        b.push(W::StructNew(l.builtin_instance(Builtin::Desktop(
            if read { ReaderIterator } else { WriterIterator },
        ))));
    }
    if typed {
        let mut locals = vec![
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            PAYLOAD,
        ];
        locals.extend(extra);
        Ok(locals)
    } else if sniff || custom {
        let mut locals = vec![
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            ValType::I32,
        ];
        if sniff && custom {
            locals.push(ValType::I32);
        }
        Ok(locals)
    } else {
        Ok(vec![PAYLOAD, PAYLOAD])
    }
}

// Read at most a signature and two WBMP dimensions. Restore both byte and
// bit position before the first registered provider sees the stream.
fn detect<R: Read + Seek>(l: &mut Linker<R>, b: &mut Vec<W<'static>>) -> Result<()> {
    let input = Builtin::ImageStream(crate::wasm::bytecode::imagestream::Class::ImageInputStream);
    let ty = l.classes.load_builtin(input);
    b.extend([
        W::Call(l.class_mirror(ty).1),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Class,
            "isInstance",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
    ]);
    sniff(input, [3, 6, 7], l, b)?;
    b.push(W::End);
    Ok(())
}

pub(in crate::wasm::bytecode) fn sniff<R: Read + Seek>(
    input: Builtin,
    [buffer, format, count]: [u32; 3],
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<()> {
    let bytes = l.classes.load("[B")?;
    let reset = virtual_call(input, "reset", "()V", l)?;
    // ImageIO treats an IOException from probing or resetting as a
    // negative result. Preserve other exceptions after restoring the mark.
    b.push(W::Block(BlockType::Empty));
    exceptions::open_catch(b);
    b.extend([
        W::LocalGet(0),
        W::Call(virtual_call(input, "mark", "()V", l)?),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(b);
    b.extend([
        W::I32Const(12),
        W::ArrayNewDefault(bytes),
        W::LocalSet(buffer),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(format),
        W::I32Const(12),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(buffer),
        W::LocalGet(format),
        W::I32Const(12),
        W::LocalGet(format),
        W::I32Sub,
        W::Call(virtual_call(input, "read", "([BII)I", l)?),
        W::LocalTee(count),
        W::I32Const(0),
        W::I32LeS,
        W::BrIf(1),
        W::LocalGet(format),
        W::LocalGet(count),
        W::I32Add,
        W::LocalSet(format),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(buffer),
        cast(bytes),
        W::LocalGet(format),
        W::Call(l.import(Import::ImageSniff)),
        W::LocalSet(format),
        W::Br(2),
    ]);
    exceptions::close_catch(b);
    b.extend([
        W::LocalGet(0),
        W::Call(reset),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(0),
        W::Call(reset),
        W::Br(2),
    ]);
    exceptions::close_catch(b);
    b.extend([
        W::LocalTee(buffer),
        W::RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::IOException),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(buffer),
        W::Throw(exceptions::TAG),
        W::End,
        W::I32Const(0),
        W::LocalSet(format),
        W::End,
    ]);
    Ok(())
}

pub(super) fn iter<R: Read + Seek>(
    class: u32,
    next: bool,
    read: bool,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let iter = Builtin::Collections(Coll::Iterator);
    let factory = Builtin::ImageSpi(if read {
        Spi::ImageReaderSpi
    } else {
        Spi::ImageWriterSpi
    });
    field(class, 0, 0, b);
    if !next {
        b.push(W::Call(virtual_call(iter, "hasNext", "()Z", l)?));
        return Ok(vec![]);
    }
    b.extend([
        W::Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
        W::LocalTee(1),
        W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(factory))),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(1),
        W::Call(virtual_call(
            factory,
            if read {
                "createReaderInstance"
            } else {
                "createWriterInstance"
            },
            if read {
                "()Ljavax/imageio/ImageReader;"
            } else {
                "()Ljavax/imageio/ImageWriter;"
            },
            l,
        )?),
        W::Else,
        W::LocalGet(1),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

// Combine the format match already on the stack with the writer's type check.
pub(in crate::wasm::bytecode) fn can_encode<R: Read + Seek>(
    format: &str,
    candidate: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let ty = l.classes.load_builtin(Builtin::Desktop(ImageTypeSpecifier));
    if matches!(format, "jpeg" | "bmp") {
        // TYPE_CUSTOM covers both ordinary 8-bit layouts and unsigned
        // 16-bit RGB. Check the sample size, not the packed pixel size.
        b.push(W::If(BlockType::Result(ValType::I32)));
        field(ty, 2, candidate, b);
        b.extend([
            W::I32Const(0),
            W::Call(virtual_call(Builtin::Desktop(SampleModel), "getSampleSize", "(I)I", l)?),
            W::I32Const(8), W::I32LeU,
            W::Else, W::I32Const(0), W::End,
        ]);
    }
    match format {
        "png" => return png_candidate(candidate, l, b),
        "wbmp" => {
            field(ty, 0, candidate, b);
            b.extend([W::I32Const(12), W::I32Eq, W::I32And]);
        }
        "bmp" | "jpeg" if format == "bmp" || l.classes.target_release() > 8 => {
            field(ty, 1, candidate, b);
            b.extend([
                W::Call(virtual_call(
                    Builtin::Desktop(ColorModel),
                    "hasAlpha",
                    "()Z",
                    l,
                )?),
                W::I32Eqz,
                W::I32And,
            ]);
        }
        _ => {}
    }
    Ok(vec![])
}

// The candidate is the last occupied local in both the built-in SPI and
// the fast ImageIO lookup. Only run these checks for a matching format.
fn png_candidate<R: Read + Seek>(
    candidate: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::archive_runtime::image_storage::{GRAY_AUX8, GRAY_AUX16};
    let sample = candidate + 1;
    let color = sample + 1;
    let sizes = color + 1;
    let position = sizes + 1;
    let depth = position + 1;
    let bands = depth + 1;
    let array = l.classes.load("[I")?;
    let model = l.classes.load_builtin(Builtin::Desktop(ColorModel));
    let result = BlockType::Result(ValType::I32);
    b.push(W::If(result));
    let spec = Builtin::Desktop(ImageTypeSpecifier);
    b.extend([
        W::LocalGet(candidate),
        W::Call(virtual_call(spec, "getSampleModel", "()Ljava/awt/image/SampleModel;", l)?),
        W::LocalSet(sample),
        W::LocalGet(candidate),
        W::Call(virtual_call(spec, "getColorModel", "()Ljava/awt/image/ColorModel;", l)?),
        W::LocalSet(color),
        W::LocalGet(sample),
        W::Call(virtual_call(Builtin::Desktop(SampleModel), "getSampleSize", "()[I", l)?),
        W::LocalTee(sizes), cast(array), W::ArrayLen, W::LocalSet(position),
        W::I32Const(0), W::LocalSet(depth),
        W::Block(BlockType::Empty), W::Loop(BlockType::Empty),
        W::LocalGet(position), W::I32Eqz, W::BrIf(1),
        W::LocalGet(sizes), cast(array),
        W::LocalGet(position), W::I32Const(1), W::I32Sub, W::LocalTee(position),
        W::ArrayGet(array), W::LocalTee(bands), W::LocalGet(depth), W::I32GtS,
        W::If(BlockType::Empty), W::LocalGet(bands), W::LocalSet(depth), W::End,
        W::Br(0), W::End, W::End,
        W::LocalGet(depth), W::I32Const(1), W::I32Sub, W::I32Const(16), W::I32LtU,
    ]);
    b.push(W::LocalGet(sample));
    b.extend([
        W::Call(virtual_call(Builtin::Desktop(SampleModel), "getNumBands", "()I", l)?),
        W::LocalTee(bands), W::I32Const(1), W::I32Sub, W::I32Const(4), W::I32LtU,
        W::I32And, W::If(result),
    ]);
    // Indexed transparency lives in the palette. A TIFF auxiliary channel
    // is treated as alpha for PNG output even though the source is opaque.
    b.push(W::LocalGet(color));
    let indexed = l.classes.load_builtin(Builtin::Desktop(IndexColorModel));
    l.type_test(indexed, b);
    b.push(W::LocalGet(color));
    b.extend([
        cast(model), W::StructGet { struct_type_index: model, field_index: 0 },
        W::LocalTee(position), W::I32Const(GRAY_AUX8), W::I32Eq,
        W::LocalGet(position), W::I32Const(GRAY_AUX16), W::I32Eq, W::I32Or,
        W::LocalGet(bands), W::I32Const(2), W::I32Eq, W::I32And, W::I32Or,
    ]);
    b.push(W::LocalGet(color));
    b.extend([
        W::Call(virtual_call(Builtin::Desktop(ColorModel), "hasAlpha", "()Z", l)?),
        W::LocalGet(bands), W::I32Const(1), W::I32And, W::I32Ne, W::I32Or,
        W::Else, W::I32Const(0), W::End,
        W::Else, W::I32Const(0), W::End,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32, ValType::I32])
}
