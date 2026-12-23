//! Route ImageIO convenience calls through registered providers only in
//! applications that can install them. Explicit streams belong to the caller
//! until a reader is selected. Output streams are flushed after writing.
use super::*;
pub(super) mod factories;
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
    Models,
    Sample,
    Resize,
    Equals,
    Hash,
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
    const SM: Builtin = Builtin::Desktop(SampleModel);
    const SIZED: &str = "(II)Ljava/awt/image/SampleModel;";
    match op {
        From | Init | Models => {
            let sm = l.classes.load_builtin(SM);
            let (color, sample) = if matches!(op, Models) {
                require(1, "colorModel == null!", l, b);
                require(2, "sampleModel == null!", l, b);
                b.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        MODEL,
                        "isCompatibleSampleModel",
                        "(Ljava/awt/image/SampleModel;)Z",
                        l,
                    )?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::IllegalArgumentException),
                    literal("sampleModel is incompatible with colorModel!", l),
                    b,
                );
                b.push(W::End);
                (1, 2)
            } else {
                let i = u32::from(matches!(op, Init));
                require(i, "image == null!", l, b);
                if matches!(op, From) {
                    // Standard layouts share one specifier per type. Indexed images
                    // must keep their own palette, just like custom images.
                    b.extend([
                        W::LocalGet(0),
                        W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(IMAGE))),
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::Call(virtual_call(IMAGE, "getType", "()I", l)?),
                        W::LocalTee(3),
                        W::I32Const(1),
                        W::I32Sub,
                        W::I32Const(12),
                        W::I32LtU,
                        W::If(BlockType::Empty),
                        W::LocalGet(3),
                        W::Call(static_call(
                            class,
                            TYPE,
                            "createFromBufferedImageType",
                            "(I)Ljavax/imageio/ImageTypeSpecifier;",
                            l,
                        )?),
                        W::Return,
                        W::End,
                        W::End,
                    ]);
                }
                let rendered = Builtin::Desktop(RenderedImage);
                b.extend([
                    W::LocalGet(i),
                    W::Call(virtual_call(
                        rendered,
                        "getColorModel",
                        "()Ljava/awt/image/ColorModel;",
                        l,
                    )?),
                    W::LocalSet(i + 1),
                    W::LocalGet(i),
                    W::Call(virtual_call(
                        rendered,
                        "getSampleModel",
                        "()Ljava/awt/image/SampleModel;",
                        l,
                    )?),
                    W::LocalSet(i + 2),
                ]);
                (i + 1, i + 2)
            };
            if !matches!(op, From) {
                b.extend([W::LocalGet(0), cast(class)]);
            }
            if matches!(op, Models) {
                image::raster::model::buffered_type(sm, sample, b);
            } else {
                let i = color - 1;
                b.extend([
                    W::LocalGet(i),
                    W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(IMAGE))),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                if matches!(op, From) {
                    b.push(W::LocalGet(3));
                } else {
                    b.extend([
                        W::LocalGet(i),
                        W::Call(virtual_call(IMAGE, "getType", "()I", l)?),
                    ]);
                }
                b.extend([
                    W::Else,
                    W::LocalGet(sample),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                ]);
                image::raster::model::buffered_type(sm, sample, b);
                b.extend([W::End, W::End]);
            }
            if matches!(op, From) {
                b.extend([
                    W::LocalGet(color),
                    W::LocalGet(sample),
                    W::StructNew(l.builtin_instance(TYPE)),
                ]);
            } else {
                b.push(W::StructSet {
                    struct_type_index: class,
                    field_index: 0,
                });
                for (field_index, local) in [(1, color), (2, sample)] {
                    b.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(local),
                        W::StructSet {
                            struct_type_index: class,
                            field_index,
                        },
                    ]);
                }
            }
            if matches!(op, From) {
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
            if matches!(op, Init) {
                return Ok(vec![PAYLOAD; 2]);
            }
        }
        Kind => field(class, 0, 0, b),
        Model => field(class, 1, 0, b),
        Sample => field(class, 2, 0, b),
        Components => {
            field(class, 1, 0, b);
            b.push(W::Call(virtual_call(MODEL, "getNumComponents", "()I", l)?));
        }
        Bands => {
            field(class, 2, 0, b);
            b.push(W::Call(virtual_call(SM, "getNumBands", "()I", l)?));
        }
        Bits => {
            // A subclass may expose fewer bands than the backing sample model.
            // Java 8 evaluates both bounds even if the lower bound fails.
            let eager = l.classes.target_release() == 8;
            b.extend([W::LocalGet(1), W::I32Const(0), W::I32LtS]);
            if !eager {
                b.extend([
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(1),
                    W::Else,
                ]);
            }
            b.extend([
                W::LocalGet(1),
                W::LocalGet(0),
                W::Call(virtual_call(TYPE, "getNumBands", "()I", l)?),
                W::I32GeS,
                if eager { W::I32Or } else { W::End },
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_message(
                l.exception(Builtin::IllegalArgumentException),
                literal("band out of range!", l),
                b,
            );
            b.push(W::End);
            field(class, 2, 0, b);
            b.extend([
                W::LocalGet(1),
                W::Call(virtual_call(SM, "getSampleSize", "(I)I", l)?),
            ]);
        }
        Resize => {
            b.extend([
                W::LocalGet(1),
                W::I64ExtendI32S,
                W::LocalGet(2),
                W::I64ExtendI32S,
                W::I64Mul,
                W::I64Const(i32::MAX as i64),
                W::I64GtS,
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_message(
                l.exception(Builtin::IllegalArgumentException),
                literal("width*height > Integer.MAX_VALUE!", l),
                b,
            );
            b.push(W::End);
            field(class, 2, 0, b);
            b.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(virtual_call(SM, "createCompatibleSampleModel", SIZED, l)?),
            ]);
        }
        Equals => {
            b.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(class)),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
            for index in [1, 2] {
                field(class, index, 0, b);
                field(class, index, 1, b);
                b.push(W::Call(virtual_call(
                    Builtin::Object,
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?));
                if index == 1 {
                    b.extend([
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                }
            }
        }
        Hash => {
            for (index, k) in [(1, 9), (2, 14)] {
                field(class, index, 0, b);
                b.extend([
                    W::Call(virtual_call(Builtin::Object, "hashCode", "()I", l)?),
                    W::I32Const(k),
                    W::I32Mul,
                ]);
            }
            b.push(W::I32Add);
        }
        FromKind => {
            b.extend([W::LocalGet(0), W::I32Eqz, W::If(BlockType::Empty)]);
            exceptions::throw_new_with_message(
                l.exception(Builtin::IllegalArgumentException),
                literal("Cannot create from TYPE_CUSTOM!", l),
                b,
            );
            b.extend([
                W::End,
                W::LocalGet(0),
                W::I32Const(13),
                W::I32GtU,
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_message(
                l.exception(Builtin::IllegalArgumentException),
                literal("Invalid BufferedImage type!", l),
                b,
            );
            let array = l.classes.load("[Ljavax/imageio/ImageTypeSpecifier;")?;
            let cache = l.builtin_global(
                "javax/imageio/ImageTypeSpecifier/BISpecifier",
                crate::wasm::bytecode::Value::Ref(array),
            );
            let (ty, ctor) = collections::constructor(class, IMAGE, "(III)V", l)?;
            let (spec, init) =
                collections::constructor(class, TYPE, "(Ljava/awt/image/RenderedImage;)V", l)?;
            b.extend([
                W::End,
                W::GlobalGet(cache),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::I32Const(14),
                W::ArrayNewDefault(array),
                W::GlobalSet(cache),
                W::End,
                W::GlobalGet(cache),
                cast(array),
                W::LocalGet(0),
                W::ArrayGet(array),
                W::LocalTee(2),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::StructNewDefault(ty),
                W::LocalTee(1),
                W::I32Const(1),
                W::I32Const(1),
                W::LocalGet(0),
                W::Call(ctor),
                W::StructNewDefault(spec),
                W::LocalTee(2),
                W::LocalGet(1),
                W::Call(init),
                W::GlobalGet(cache),
                cast(array),
                W::LocalGet(0),
                W::LocalGet(2),
                W::ArraySet(array),
                W::End,
                W::LocalGet(2),
            ]);
            return Ok(vec![PAYLOAD; 2]);
        }
        Create => {
            let (ty, ctor) = collections::constructor(
                class,
                IMAGE,
                "(Ljava/awt/image/ColorModel;Ljava/awt/image/WritableRaster;ZLjava/util/Hashtable;)V",
                l,
            )?;
            b.extend([W::StructNewDefault(ty), W::LocalTee(3)]);
            field(class, 1, 0, b);
            b.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(virtual_call(TYPE, "getSampleModel", SIZED, l)?),
                W::RefNull(NULL_REF),
                W::Call(static_call(
                    class,
                    Builtin::Desktop(Raster),
                    "createWritableRaster",
                    "(Ljava/awt/image/SampleModel;Ljava/awt/Point;)Ljava/awt/image/WritableRaster;",
                    l,
                )?),
            ]);
            field(class, 1, 0, b);
            b.extend([
                W::Call(virtual_call(MODEL, "isAlphaPremultiplied", "()Z", l)?),
                W::RefNull(NULL_REF),
                W::Call(ctor),
                W::LocalGet(3),
            ]);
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
