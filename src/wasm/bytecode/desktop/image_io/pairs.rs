//! ImageIO pairing uses the SPI class names supplied by the originating provider.
use super::*;
use crate::wasm::bytecode::{
    NIL, collections::Class as Coll, documents::field, imagespi::Class as Spi, instant::static_call,
};
use W::{Call, LocalGet as Get, LocalSet as Set, LocalTee as Tee};

const REGISTRY: Builtin = Builtin::ImageSpi(Spi::ServiceRegistry);
const ITER: Builtin = Builtin::Collections(Coll::Iterator);
const TRANSCODER: Builtin = Builtin::ImageSpi(Spi::ImageTranscoderSpi);
const READER: Builtin = Builtin::ImageSpi(Spi::ImageReaderSpi);
const WRITER: Builtin = Builtin::ImageSpi(Spi::ImageWriterSpi);
const REG: u32 = 2;
const PROVIDERS: u32 = 3;
const SPI: u32 = 4;

fn origin<R: Read + Seek>(reader: bool, l: &mut Linker<R>) -> Result<u32> {
    let (owner, desc) = if reader {
        (Spi::ImageReader, "()Ljavax/imageio/spi/ImageReaderSpi;")
    } else {
        (Spi::ImageWriter, "()Ljavax/imageio/spi/ImageWriterSpi;")
    };
    virtual_call(Builtin::ImageSpi(owner), "getOriginatingProvider", desc, l)
}

fn registry<R: Read + Seek>(class: u32, l: &mut Linker<R>, b: &mut Vec<W<'static>>) -> Result<()> {
    b.extend([
        Call(static_call(
            class,
            Builtin::ImageSpi(Spi::IIORegistry),
            "getDefaultInstance",
            "()Ljavax/imageio/spi/IIORegistry;",
            l,
        )?),
        Set(REG),
    ]);
    Ok(())
}

fn provider_iterator<R: Read + Seek>(
    category: Builtin,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<()> {
    let ty = l.classes.load_builtin(category);
    b.extend([
        Get(REG),
        Call(l.class_mirror(ty).1),
        W::I32Const(i32::from(category == TRANSCODER)),
        Call(virtual_call(
            REGISTRY,
            "getServiceProviders",
            "(Ljava/lang/Class;Z)Ljava/util/Iterator;",
            l,
        )?),
    ]);
    Ok(())
}

fn providers<R: Read + Seek>(
    category: Builtin,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<()> {
    provider_iterator(category, l, b)?;
    b.push(Set(PROVIDERS));
    provider_loop(l, b)
}

fn provider_loop<R: Read + Seek>(l: &mut Linker<R>, b: &mut Vec<W<'static>>) -> Result<()> {
    b.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        Get(PROVIDERS),
        Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        Get(PROVIDERS),
        Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
        Set(SPI),
    ]);
    Ok(())
}

pub(super) fn pair<R: Read + Seek>(
    class: u32,
    read: bool,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (src, dst, arg, owns, owns_desc, names, create, result) = if read {
        (
            WRITER,
            READER,
            "writer == null!",
            "isOwnWriter",
            "(Ljavax/imageio/ImageWriter;)Z",
            "getImageReaderSpiNames",
            "createReaderInstance",
            "()Ljavax/imageio/ImageReader;",
        )
    } else {
        (
            READER,
            WRITER,
            "reader == null!",
            "isOwnReader",
            "(Ljavax/imageio/ImageReader;)Z",
            "getImageWriterSpiNames",
            "createWriterInstance",
            "()Ljavax/imageio/ImageWriter;",
        )
    };
    require(0, arg, l, b);
    registry(class, l, b)?;
    // A manually constructed codec may have no originating SPI.
    b.extend([
        Get(0),
        Call(origin(!read, l)?),
        Tee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    providers(src, l, b)?;
    b.extend([
        Get(SPI),
        Get(0),
        Call(virtual_call(src, owns, owns_desc, l)?),
        W::I32Eqz,
        W::BrIf(0),
        Get(SPI),
        Set(1),
        W::End,
        W::End,
        Get(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        NIL,
        W::Return,
        W::End,
        W::End,
        Get(1),
        Call(virtual_call(src, names, "()[Ljava/lang/String;", l)?),
        Tee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        NIL,
        W::Return,
        W::End,
    ]);
    let strings = l.classes.load("[Ljava/lang/String;")?;
    b.extend([
        Get(1),
        cast(strings),
        W::ArrayLen,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::ArrayIndexOutOfBoundsException, l, b);
    b.extend([
        W::End,
        Get(1),
        cast(strings),
        W::I32Const(0),
        W::ArrayGet(strings),
        Set(1),
    ]);
    providers(dst, l, b)?;
    b.extend([
        Get(SPI),
        Call(l.object_class_function()),
        Call(virtual_call(
            Builtin::Class,
            "getName",
            "()Ljava/lang/String;",
            l,
        )?),
        Get(1),
        Call(l.string_equals()),
        W::I32Eqz,
        W::BrIf(0),
    ]);
    exceptions::open_catch(b);
    b.extend([
        Get(SPI),
        Call(virtual_call(dst, create, result, l)?),
        W::Return,
    ]);
    exceptions::close_catch(b);
    let ty = l.classes.load_builtin(dst);
    b.extend([
        Tee(1),
        W::RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::IOException),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        Get(1),
        W::Throw(exceptions::TAG),
        W::End,
        Get(REG),
        Get(SPI),
        Call(l.class_mirror(ty).1),
        Call(virtual_call(
            REGISTRY,
            "deregisterServiceProvider",
            "(Ljava/lang/Object;Ljava/lang/Class;)Z",
            l,
        )?),
        W::Drop,
        W::End,
        W::End,
        NIL,
    ]);
    Ok(vec![PAYLOAD; 4])
}

pub(super) fn transcoders<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    require(0, "reader == null!", l, b);
    require(1, "writer == null!", l, b);
    for slot in [0, 1] {
        b.extend([Get(slot), Call(origin(slot == 0, l)?), Set(slot)]);
    }
    for slot in [0, 1] {
        b.extend([Get(slot), W::RefIsNull, W::If(BlockType::Empty)]);
        throw(Builtin::NullPointerException, l, b);
        b.extend([
            W::End,
            Get(slot),
            Call(l.object_class_function()),
            Call(virtual_call(
                Builtin::Class,
                "getName",
                "()Ljava/lang/String;",
                l,
            )?),
            Set(slot),
        ]);
    }
    registry(class, l, b)?;
    let ty = l.builtin_instance(Builtin::Desktop(TranscoderIterator));
    provider_iterator(TRANSCODER, l, b)?;
    b.extend([Get(0), Get(1), NIL, W::StructNew(ty), Set(5)]);
    advance(ty, 5, l, b)?;
    b.push(Get(5));
    Ok(vec![PAYLOAD; 4])
}

// Like ServiceRegistry.FilterIterator, cache one matching SPI. Filtering
// invokes application code, so evaluating the entire registry is observable.
fn advance<R: Read + Seek>(
    ty: u32,
    cursor: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<()> {
    field(ty, 0, cursor, b);
    b.extend([Set(PROVIDERS), NIL, Set(SPI)]);
    provider_loop(l, b)?;
    for (slot, getter) in [
        (1, "getReaderServiceProviderName"),
        (2, "getWriterServiceProviderName"),
    ] {
        b.extend([
            Get(SPI),
            Call(virtual_call(TRANSCODER, getter, "()Ljava/lang/String;", l)?),
        ]);
        field(ty, slot, cursor, b);
        b.push(Call(l.string_equals()));
    }
    b.extend([
        W::I32And,
        W::BrIf(1),
        NIL,
        Set(SPI),
        W::Br(0),
        W::End,
        W::End,
        Get(cursor),
        cast(ty),
        Get(SPI),
        W::StructSet {
            struct_type_index: ty,
            field_index: 3,
        },
    ]);
    Ok(())
}

pub(super) fn iter<R: Read + Seek>(
    class: u32,
    next: bool,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, 3, 0, b);
    if !next {
        b.extend([W::RefIsNull, W::I32Eqz]);
        return Ok(vec![]);
    }
    b.extend([Tee(1), W::RefIsNull, W::If(BlockType::Empty)]);
    throw(Builtin::NoSuchElementException, l, b);
    b.push(W::End);
    advance(class, 0, l, b)?;
    b.extend([
        Get(1),
        Call(virtual_call(
            TRANSCODER,
            "createTranscoderInstance",
            "()Ljavax/imageio/ImageTranscoder;",
            l,
        )?),
    ]);
    Ok(vec![PAYLOAD; 4])
}
