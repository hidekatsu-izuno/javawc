//! Route ImageIO convenience calls through registered providers only in
//! applications that can install them. Explicit streams belong to the caller
//! until a reader is selected. Output streams are flushed after writing.
use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as Coll},
    documents::field,
    imagespi::Class as Spi,
};
const IO: Builtin = Builtin::Desktop(ImageIo);
const READER: Builtin = Builtin::ImageSpi(Spi::ImageReader);
const WRITER: Builtin = Builtin::ImageSpi(Spi::ImageWriter);
const ITER: Builtin = Builtin::Collections(Coll::Iterator);
const TYPE: Builtin = Builtin::Desktop(ImageTypeSpecifier);
const INPUT: Builtin =
    Builtin::ImageStream(crate::wasm::bytecode::imagestream::Class::ImageInputStream);
const OUTPUT: Builtin =
    Builtin::ImageStream(crate::wasm::bytecode::imagestream::Class::ImageOutputStream);
const MODEL: Builtin = Builtin::Desktop(ColorModel);
pub(super) const FROM_IMAGE: &str =
    "(Ljava/awt/image/RenderedImage;)Ljavax/imageio/ImageTypeSpecifier;";
pub(super) const WRITERS: &str =
    "(Ljavax/imageio/ImageTypeSpecifier;Ljava/lang/String;)Ljava/util/Iterator;";
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Spec {
    From,
    Init,
    FromKind,
    Kind,
    Model,
    Bands,
    Components,
    Bits,
    Create,
}

pub(super) fn spec<R: Read + Seek>(
    op: Spec,
    class: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use Spec::*;
    match op {
        From | Init => {
            let i = u32::from(matches!(op, Init));
            require(i, "image == null!", l, b);
            let rendered = Builtin::Desktop(RenderedImage);
            let model = l.classes.load_builtin(Builtin::Desktop(SampleModel));
            let tmp = i + 1;
            if i == 1 {
                b.extend([W::LocalGet(0), cast(class)]);
            }
            // An arbitrary RenderedImage can describe its storage without
            // decoding pixels. Preserve BufferedImage overrides of getType().
            b.extend([
                W::LocalGet(i),
                W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(IMAGE))),
                W::If(BlockType::Result(ValType::I32)),
                W::LocalGet(i),
                W::Call(virtual_call(IMAGE, "getType", "()I", l)?),
                W::Else,
                W::LocalGet(i),
                W::Call(virtual_call(
                    rendered,
                    "getSampleModel",
                    "()Ljava/awt/image/SampleModel;",
                    l,
                )?),
                W::LocalSet(tmp),
            ]);
            require(tmp, "sampleModel == null!", l, b);
            image::raster::model::buffered_type(model, tmp, b);
            b.push(W::End);
            if i == 1 {
                b.extend([
                    W::StructSet {
                        struct_type_index: class,
                        field_index: 0,
                    },
                    W::LocalGet(0),
                    cast(class),
                ]);
            }
            b.extend([
                W::LocalGet(i),
                W::Call(virtual_call(
                    rendered,
                    "getColorModel",
                    "()Ljava/awt/image/ColorModel;",
                    l,
                )?),
                W::LocalSet(tmp),
            ]);
            require(tmp, "colorModel == null!", l, b);
            b.push(W::LocalGet(tmp));
            if i == 0 {
                b.push(W::StructNew(l.builtin_instance(TYPE)));
            } else {
                b.push(W::StructSet {
                    struct_type_index: class,
                    field_index: 1,
                });
            }
            return Ok(vec![PAYLOAD]);
        }
        Kind => field(class, 0, 0, b),
        Model => field(class, 1, 0, b),
        Components | Bands | Bits => {
            if matches!(op, Bands | Bits) {
                field(class, 0, 0, b);
                b.extend([W::I32Const(12), W::I32GeS, W::If(BlockType::Empty)]);
                if matches!(op, Bits) {
                    b.extend([W::LocalGet(1), W::If(BlockType::Empty)]);
                    throw(Builtin::IllegalArgumentException, l, b);
                    b.push(W::End);
                    field(class, 0, 0, b);
                    b.extend([
                        W::I32Const(12),
                        W::I32Eq,
                        W::If(BlockType::Result(ValType::I32)),
                        W::I32Const(1),
                        W::Else,
                        W::I32Const(8),
                        W::End,
                    ]);
                } else {
                    b.push(W::I32Const(1));
                }
                b.extend([W::Return, W::End]);
            }
            field(class, 1, 0, b);
            if matches!(op, Bits) {
                b.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(MODEL, "getComponentSize", "(I)I", l)?),
                ]);
            } else {
                b.push(W::Call(virtual_call(MODEL, "getNumComponents", "()I", l)?));
            }
        }
        FromKind | Create => {
            let make = matches!(op, Create);
            let tmp = if make { 3 } else { 1 };
            let (ty, ctor) = collections::constructor(class, IMAGE, "(III)V", l)?;
            b.extend([W::StructNewDefault(ty), W::LocalTee(tmp)]);
            if make {
                b.extend([W::LocalGet(1), W::LocalGet(2)]);
                field(class, 0, 0, b);
            } else {
                b.extend([W::I32Const(1), W::I32Const(1), W::LocalGet(0)]);
            }
            b.extend([W::Call(ctor), W::LocalGet(tmp)]);
            if !make {
                b.push(W::Call(static_call(
                    class,
                    TYPE,
                    "createFromRenderedImage",
                    FROM_IMAGE,
                    l,
                )?));
            }
            return Ok(vec![PAYLOAD]);
        }
    }
    Ok(vec![])
}

pub(super) fn read<R: Read + Seek>(
    class: u32,
    stream: bool,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if !stream {
        b.extend([
            W::LocalGet(0),
            W::Call(static_call(
                class,
                IO,
                "createImageInputStream",
                "(Ljava/lang/Object;)Ljavax/imageio/stream/ImageInputStream;",
                l,
            )?),
            W::LocalTee(0),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        throw(IO_ERROR, l, b);
        b.push(W::End);
    }
    let close = virtual_call(INPUT, "close", "()V", l)?;
    let dispose = virtual_call(READER, "dispose", "()V", l)?;
    b.extend([
        W::LocalGet(0),
        W::Call(static_call(
            class,
            IO,
            "getImageReaders",
            "(Ljava/lang/Object;)Ljava/util/Iterator;",
            l,
        )?),
        W::LocalTee(1),
        W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    if !stream {
        b.extend([W::LocalGet(0), W::Call(close)]);
    }
    b.extend([
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
        W::LocalTee(1),
        W::Call(virtual_call(
            READER,
            "getDefaultReadParam",
            "()Ljavax/imageio/ImageReadParam;",
            l,
        )?),
        W::LocalSet(2),
        W::LocalGet(1),
        W::LocalGet(0),
        W::I32Const(1),
        W::I32Const(1),
        W::Call(virtual_call(
            READER,
            "setInput",
            "(Ljava/lang/Object;ZZ)V",
            l,
        )?),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(b);
    b.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::LocalGet(2),
        W::Call(virtual_call(
            READER,
            "read",
            "(ILjavax/imageio/ImageReadParam;)Ljava/awt/image/BufferedImage;",
            l,
        )?),
        W::LocalSet(2),
        W::Br(2),
    ]);
    exceptions::close_catch(b);
    b.extend([
        W::LocalGet(0),
        W::Call(close),
        W::LocalGet(1),
        W::Call(dispose),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(0),
        W::Call(close),
        W::LocalGet(1),
        W::Call(dispose),
        W::LocalGet(2),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

pub(super) fn write<R: Read + Seek>(
    class: u32,
    stream: bool,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    b.extend([
        W::LocalGet(0),
        W::Call(static_call(
            class,
            TYPE,
            "createFromRenderedImage",
            FROM_IMAGE,
            l,
        )?),
        W::LocalGet(1),
        W::Call(static_call(class, IO, "getImageWriters", WRITERS, l)?),
        W::LocalTee(3),
        W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(3),
        W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
        W::LocalSet(3),
    ]);
    if !stream {
        b.extend([
            W::LocalGet(2),
            W::Call(static_call(
                class,
                IO,
                "createImageOutputStream",
                "(Ljava/lang/Object;)Ljavax/imageio/stream/ImageOutputStream;",
                l,
            )?),
            W::LocalTee(2),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        throw(IO_ERROR, l, b);
        b.push(W::End);
    }
    let dispose = virtual_call(WRITER, "dispose", "()V", l)?;
    let finish = virtual_call(OUTPUT, if stream { "flush" } else { "close" }, "()V", l)?;
    b.extend([
        W::LocalGet(3),
        W::LocalGet(2),
        W::Call(virtual_call(
            WRITER,
            "setOutput",
            "(Ljava/lang/Object;)V",
            l,
        )?),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(b);
    b.extend([
        W::LocalGet(3),
        W::LocalGet(0),
        W::Call(virtual_call(
            WRITER,
            "write",
            "(Ljava/awt/image/RenderedImage;)V",
            l,
        )?),
        W::Br(2),
    ]);
    exceptions::close_catch(b);
    b.extend([
        W::LocalGet(3),
        W::Call(dispose),
        W::LocalGet(2),
        W::Call(finish),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(3),
        W::Call(dispose),
        W::LocalGet(2),
        W::Call(finish),
        W::I32Const(1),
    ]);
    Ok(vec![PAYLOAD])
}
