//! Read the GIF interlace hint from IIOImage metadata without changing the
//! caller's write parameter. The tree and its nodes stay in the guest.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, exceptions};

const NATIVE: &str = "javax_imageio_gif_image_1.0";
const STANDARD: &str = "javax_imageio_1.0";
const STRING: &str = "()Ljava/lang/String;";
const NODE: &str = "()Lorg/w3c/dom/Node;";

// Locals of CodecWriter.write. Slot 5 is reserved for TIFF tables.
const META: u32 = 4;
pub(super) const MODE: u32 = 6;
const ITEM: u32 = 7;
const FORMAT: u32 = 8;
const INDEX: u32 = 9;

pub(super) fn hint<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<()> {
    let meta = Builtin::by_name("javax/imageio/metadata/IIOMetadata").unwrap();
    let node = Builtin::by_name("org/w3c/dom/Node").unwrap();

    let strings = l.classes.load("[Ljava/lang/String;")?;
    let name = virtual_call(node, "getNodeName", STRING, l)?;
    let first = virtual_call(node, "getFirstChild", NODE, l)?;
    let next = virtual_call(node, "getNextSibling", NODE, l)?;
    b.extend([
        W::I32Const(3),
        W::LocalSet(MODE),
        W::Block(BlockType::Empty),
    ]);
    field(class, 8, 0, b);
    b.extend([
        literal("gif", l),
        W::Call(l.string_equals()),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    // GIF writes one palette index. Only the identity selection is valid.
    field(
        l.classes.load_builtin(Builtin::Desktop(ImageWriteParam)),
        5,
        3,
        b,
    );
    let ints = l.classes.load("[I")?;
    b.extend([
        W::LocalTee(ITEM),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ITEM),
        cast(ints),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(ITEM),
        cast(ints),
        W::I32Const(0),
        W::ArrayGet(ints),
        W::Else,
        W::I32Const(1),
        W::End,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        literal("Cannot sub-band image!", l),
        b,
    );
    b.extend([
        W::End,
        W::End,
        W::End,
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::ImageSpi(Spi::IIOImage),
            "getMetadata",
            "()Ljavax/imageio/metadata/IIOMetadata;",
            l,
        )?),
        W::LocalTee(META),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(3),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(
            WRITER,
            "getDefaultWriteParam",
            "()Ljavax/imageio/ImageWriteParam;",
            l,
        )?),
        W::LocalSet(3),
        W::End,
        // GIFWritableImageMetadata starts with interlacing disabled.
        W::I32Const(0),
        W::LocalSet(MODE),
        literal(NATIVE, l),
        W::LocalSet(FORMAT),
        W::Block(BlockType::Empty),
        W::LocalGet(FORMAT),
        W::LocalGet(META),
        W::Call(virtual_call(
            meta,
            "getNativeMetadataFormatName",
            STRING,
            l,
        )?),
        W::Call(l.string_equals()),
        W::BrIf(0),
        W::LocalGet(META),
        W::Call(virtual_call(
            meta,
            "getExtraMetadataFormatNames",
            "()[Ljava/lang/String;",
            l,
        )?),
        W::LocalTee(ITEM),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(ITEM),
        cast(strings),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(FORMAT),
        W::LocalGet(ITEM),
        cast(strings),
        W::LocalGet(INDEX),
        W::ArrayGet(strings),
        W::Call(l.string_equals()),
        W::BrIf(3),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::LocalGet(META),
        W::Call(virtual_call(
            meta,
            "isStandardMetadataFormatSupported",
            "()Z",
            l,
        )?),
        W::I32Eqz,
        W::BrIf(1),
        literal(STANDARD, l),
        W::LocalSet(FORMAT),
        W::End,
        W::LocalGet(META),
        W::LocalGet(FORMAT),
        W::Call(virtual_call(
            meta,
            "getAsTree",
            "(Ljava/lang/String;)Lorg/w3c/dom/Node;",
            l,
        )?),
        W::LocalTee(ITEM),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(FORMAT),
        W::LocalGet(ITEM),
        W::Call(name),
        W::Call(l.string_equals()),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(FORMAT),
        literal(NATIVE, l),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
    ]);
    for (path, attr) in [
        (&["ImageDescriptor"][..], "interlaceFlag"),
        (&["Compression", "NumProgressiveScans"][..], "value"),
    ] {
        for tag in path {
            b.extend([
                W::LocalGet(ITEM),
                W::Call(first),
                W::LocalSet(ITEM),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(ITEM),
                W::RefIsNull,
                W::BrIf(3),
                literal(tag, l),
                W::LocalGet(ITEM),
                W::Call(name),
                W::Call(l.string_equals()),
                W::BrIf(1),
                W::LocalGet(ITEM),
                W::Call(next),
                W::LocalSet(ITEM),
                W::Br(0),
                W::End,
                W::End,
            ]);
        }
        b.extend([
            W::LocalGet(ITEM),
            W::Call(virtual_call(
                node,
                "getAttributes",
                "()Lorg/w3c/dom/NamedNodeMap;",
                l,
            )?),
            W::LocalSet(ITEM),
        ]);
        if attr == "interlaceFlag" {
            // The native merger reads the four required fields before the flag.
            for (key, min) in [
                ("imageLeftPosition", 0),
                ("imageTopPosition", 0),
                ("imageWidth", 1),
                ("imageHeight", 1),
            ] {
                attribute(key, l, b)?;
                b.extend([W::LocalGet(FORMAT), W::RefIsNull, W::BrIf(1)]);
                number(class, l, b)?;
                b.extend([
                    W::LocalGet(INDEX),
                    W::I32Const(min),
                    W::I32Sub,
                    W::I32Const(65535 - min),
                    W::I32GtU,
                    W::BrIf(1),
                ]);
            }
            attribute(attr, l, b)?;
            b.extend([
                literal("TRUE", l),
                W::LocalGet(FORMAT),
                W::Call(l.string_equals()),
                literal("true", l),
                W::LocalGet(FORMAT),
                W::Call(l.string_equals()),
                W::I32Or,
                W::LocalSet(MODE),
                W::Else,
            ]);
        } else {
            attribute(attr, l, b)?;
            // An absent or empty value defaults to four scans.
            b.extend([
                W::LocalGet(FORMAT),
                W::RefIsNull,
                literal("", l),
                W::LocalGet(FORMAT),
                W::Call(l.string_equals()),
                W::I32Or,
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::LocalSet(MODE),
                W::Br(2),
                W::End,
            ]);
            number(class, l, b)?;
            b.extend([
                W::LocalGet(INDEX),
                W::I32Const(1),
                W::I32GtS,
                W::LocalSet(MODE),
                W::End,
            ]);
        }
    }
    b.push(W::End);
    Ok(())
}

// Once the format is selected, reuse its local for the current attribute value.
fn attribute<R: Read + Seek>(key: &str, l: &mut Linker<R>, b: &mut Vec<W<'static>>) -> Result<()> {
    let map = Builtin::by_name("org/w3c/dom/NamedNodeMap").unwrap();
    let node = Builtin::by_name("org/w3c/dom/Node").unwrap();
    b.extend([
        W::LocalGet(ITEM),
        literal(key, l),
        W::Call(virtual_call(
            map,
            "getNamedItem",
            "(Ljava/lang/String;)Lorg/w3c/dom/Node;",
            l,
        )?),
        W::LocalTee(FORMAT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FORMAT),
        W::Call(virtual_call(node, "getNodeValue", STRING, l)?),
        W::LocalSet(FORMAT),
        W::End,
    ]);
    Ok(())
}

// A malformed integer stops the metadata merge. It must not abort the write.
fn number<R: Read + Seek>(class: u32, l: &mut Linker<R>, b: &mut Vec<W<'static>>) -> Result<()> {
    b.push(W::Block(BlockType::Empty));
    exceptions::open_catch(b);
    b.extend([
        W::LocalGet(FORMAT),
        W::Call(static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "parseInt",
            "(Ljava/lang/String;)I",
            l,
        )?),
        W::LocalSet(INDEX),
        W::Br(2),
    ]);
    exceptions::close_catch(b);
    b.push(W::LocalTee(FORMAT));
    let invalid = l.classes.load_builtin(Builtin::NumberFormatException);
    l.type_test(invalid, b);
    b.extend([
        W::BrIf(2),
        W::LocalGet(FORMAT),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(())
}

const HEADER: i32 = 1;
const CONTROL: i32 = 2;
const DESCRIPTOR: i32 = 3;

// Only the GIF header, extension and descriptor have section-specific
// exceptions. Payload failures propagate the stream's original exception.
pub(in crate::wasm::bytecode::desktop::image_io) fn write_stream<R: Read + Seek>(
    output: Builtin,
    bytes: u32,
    offset: u32,
    section: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = l.classes.load("[B")?;
    let write = virtual_call(output, "write", "([BII)V", l)?;
    b.extend([
        W::I32Const(0),
        W::LocalSet(section),
        W::LocalGet(1),
        literal("gif", l),
        W::Call(virtual_call(
            Builtin::String,
            "equalsIgnoreCase",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
        // Single frame with a global palette of 2 << (packed & 7) entries.
        W::I32Const(13),
        W::I32Const(6),
        W::LocalGet(bytes),
        cast(array),
        W::I32Const(10),
        W::ArrayGetU(array),
        W::I32Const(7),
        W::I32And,
        W::I32Shl,
        W::I32Add,
        W::LocalSet(offset),
        W::I32Const(HEADER),
        W::LocalSet(section),
        W::LocalGet(2),
        W::LocalGet(bytes),
        W::I32Const(0),
        W::LocalGet(offset),
        W::Call(write),
        W::LocalGet(bytes),
        cast(array),
        W::LocalGet(offset),
        W::ArrayGetU(array),
        W::I32Const(0x21),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    for (part, len) in [(CONTROL, 8), (DESCRIPTOR, 10)] {
        b.extend([
            W::I32Const(part),
            W::LocalSet(section),
            W::LocalGet(2),
            W::LocalGet(bytes),
            W::LocalGet(offset),
            W::I32Const(len),
            W::Call(write),
            W::LocalGet(offset),
            W::I32Const(len),
            W::I32Add,
            W::LocalSet(offset),
        ]);
        if part == CONTROL {
            b.push(W::End);
        }
    }
    b.extend([
        W::I32Const(0),
        W::LocalSet(section),
        W::LocalGet(2),
        W::LocalGet(bytes),
        W::LocalGet(offset),
        W::LocalGet(bytes),
        cast(array),
        W::ArrayLen,
        W::LocalGet(offset),
        W::I32Sub,
        W::Call(write),
        W::Else,
        W::LocalGet(2),
        W::LocalGet(bytes),
        W::Call(virtual_call(output, "write", "([B)V", l)?),
        W::End,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode::desktop::image_io) fn wrap_failure<R: Read + Seek>(
    section: u32,
    cause: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) {
    for (part, message) in [
        (HEADER, "I/O error writing header!"),
        (CONTROL, "I/O error writing Graphic Control Extension!"),
        (DESCRIPTOR, "I/O error writing Image Descriptor!"),
    ] {
        b.extend([
            W::LocalGet(section),
            W::I32Const(part),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        b.extend(exceptions::new_throwable(
            l.exception(IO_ERROR),
            W::LocalGet(cause),
            literal(message, l),
            true,
        ));
        b.extend([W::Throw(exceptions::TAG), W::End]);
    }
}
