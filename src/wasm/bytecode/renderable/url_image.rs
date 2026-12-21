//! URL images retain their connection until the first pixel request.
use super::*;
use crate::wasm::bytecode::{exceptions, imagestream};
use wasm_encoder::HeapType;

const BUFFER: Builtin = Builtin::Desktop(Desktop::BufferedImage);
const OBSERVER: Builtin = Builtin::Desktop(Desktop::ImageObserver);
pub(in crate::wasm::bytecode) const DECODE: &str = "()Ljava/awt/image/BufferedImage;";
const CONNECTION: u32 = 0;
const PIXELS: u32 = 1;
const CONSUMERS: u32 = 2;

pub(in crate::wasm::bytecode) fn source<Rd: Read + Seek>(
    class: u32,
    temp: u32,
    l: &mut Linker<Rd>,
    c: &mut Code,
) -> Result<()> {
    vector(class, temp, l, c)?;
    c.extend([W::LocalGet(0), NIL]);
    c.extend([
        W::LocalGet(temp),
        W::StructNew(l.builtin_instance(B(UrlSource))),
    ]);
    Ok(())
}

pub(super) fn emit<Rd: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<Rd>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let Method(owner, name, _) = m;
    match name {
        "decode" if owner == ToolkitImage => scale::decode(class, l, c),
        "decode" => decode(class, l, c),
        "getSource" => {
            field(class, 0, 0, c);
            Ok(vec![])
        }
        "getWidth" | "getHeight" => dimension(class, name, l, c),
        "startProduction" => produce(class, l, c),
        _ if owner == UrlSource => producer::emit(m, class, l, c),
        _ => unreachable!(),
    }
}

fn decode<Rd: Read + Seek>(class: u32, l: &mut Linker<Rd>, c: &mut Code) -> Result<Vec<ValType>> {
    let (cache, init) = collections::constructor(
        class,
        Builtin::ImageStream(imagestream::Class::MemoryCacheImageInputStream),
        "(Ljava/io/InputStream;)V",
        l,
    )?;
    field(class, CONNECTION, 0, c);
    c.extend([W::RefIsNull, W::If(EMPTY)]);
    field(class, PIXELS, 0, c);
    c.extend([W::Return, W::End]);
    // Clear the connection even on failure, so callbacks cannot recursively
    // open the same stream. Decode in memory, independent of ImageIO's file cache.
    field(class, CONNECTION, 0, c);
    c.extend([
        W::LocalSet(1),
        W::LocalGet(0),
        cast(class),
        NIL,
        set(class, CONNECTION),
    ]);
    c.push(W::Block(EMPTY));
    exceptions::open_catch(c);
    c.extend([
        // Toolkit defers opening URLs and reading byte-array streams until
        // the same first-pixel request as URLConnection content handlers.
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::InputStream),
        )),
        W::If(BlockType::Result(R)),
        W::LocalGet(1),
        W::Else,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(Builtin::Url))),
        W::If(BlockType::Result(R)),
        W::LocalGet(1),
        call(Builtin::Url, "openStream", "()Ljava/io/InputStream;", l)?,
        W::Else,
        W::LocalGet(1),
        call(
            Builtin::UrlConnection,
            "getInputStream",
            "()Ljava/io/InputStream;",
            l,
        )?,
        W::End,
        W::End,
        W::LocalSet(2),
        W::StructNewDefault(cache),
        W::LocalTee(3),
        W::LocalGet(2),
        W::Call(init),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(3),
        W::Call(static_call(
            class,
            Builtin::Desktop(Desktop::ImageIo),
            "read",
            "(Ljavax/imageio/stream/ImageInputStream;)Ljava/awt/image/BufferedImage;",
            l,
        )?),
        set(class, PIXELS),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalSet(1),
        W::End,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
    ]);
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(2),
        call(Builtin::InputStream, "close", "()V", l)?,
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalSet(1),
        W::End,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(l.exception(Builtin::Error))),
        W::If(EMPTY),
        W::LocalGet(1),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    field(class, PIXELS, 0, c);
    Ok(vec![R; 3])
}

fn dimension<Rd: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<Rd>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    field(class, PIXELS, 0, c);
    c.extend([
        W::RefIsNull,
        W::If(EMPTY),
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(0),
        call(B(ToolkitImage), "decode", DECODE, l)?,
        W::LocalTee(3),
        W::RefIsNull,
        W::If(EMPTY),
        W::LocalGet(1),
        W::LocalGet(0),
        W::I32Const(192),
        W::I32Const(-1),
        W::I32Const(-1),
        W::I32Const(-1),
        W::I32Const(-1),
        call(OBSERVER, "imageUpdate", "(Ljava/awt/Image;IIIII)Z", l)?,
        W::Drop,
        W::Else,
        W::LocalGet(1),
        W::LocalGet(0),
        W::I32Const(35),
        W::I32Const(0),
        W::I32Const(0),
        W::LocalGet(3),
        call(BUFFER, "getWidth", "()I", l)?,
        W::LocalGet(3),
        call(BUFFER, "getHeight", "()I", l)?,
        call(OBSERVER, "imageUpdate", "(Ljava/awt/Image;IIIII)Z", l)?,
        W::Drop,
        W::End,
        W::End,
        W::I32Const(-1),
        W::Return,
        W::End,
    ]);
    field(class, PIXELS, 0, c);
    c.push(call(BUFFER, name, "()I", l)?);
    Ok(vec![R, R])
}

fn produce<Rd: Read + Seek>(class: u32, l: &mut Linker<Rd>, c: &mut Code) -> Result<Vec<ValType>> {
    const CLIENT: Builtin = B(Consumer);
    const MODEL: Builtin = Builtin::Desktop(Desktop::ColorModel);
    const IMAGE: u32 = 2;
    const COLOR: u32 = 3;
    const WIDTH: u32 = 4;
    const HEIGHT: u32 = 5;
    const Y: u32 = 6;
    const ROW: u32 = 7;
    const SINK: u32 = 8;
    c.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        call(
            B(UrlSource),
            "addConsumer",
            "(Ljava/awt/image/ImageConsumer;)V",
            l,
        )?,
        W::LocalGet(0),
        call(B(UrlSource), "decode", DECODE, l)?,
        W::LocalTee(IMAGE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::Call(static_call(
            class,
            MODEL,
            "getRGBdefault",
            "()Ljava/awt/image/ColorModel;",
            l,
        )?),
        W::LocalSet(COLOR),
        W::LocalGet(IMAGE),
        call(BUFFER, "getWidth", "()I", l)?,
        W::LocalSet(WIDTH),
        W::LocalGet(IMAGE),
        call(BUFFER, "getHeight", "()I", l)?,
        W::LocalSet(HEIGHT),
        W::End,
        W::Block(EMPTY),
        W::Loop(EMPTY),
    ]);
    field(class, CONSUMERS, 0, c);
    c.extend([call(V, "size", "()I", l)?, W::I32Eqz, W::BrIf(1)]);
    field(class, CONSUMERS, 0, c);
    c.extend([
        W::I32Const(0),
        call(V, "elementAt", ELEMENT, l)?,
        W::LocalSet(SINK),
        W::LocalGet(IMAGE),
        W::RefIsNull,
        W::If(EMPTY),
        W::LocalGet(SINK),
        W::I32Const(1),
        call(CLIENT, "imageComplete", "(I)V", l)?,
        W::Else,
        W::LocalGet(SINK),
        W::LocalGet(WIDTH),
        W::LocalGet(HEIGHT),
        call(CLIENT, "setDimensions", "(II)V", l)?,
        W::LocalGet(SINK),
        W::LocalGet(COLOR),
        call(CLIENT, "setColorModel", "(Ljava/awt/image/ColorModel;)V", l)?,
        W::LocalGet(SINK),
        W::I32Const(30),
        call(CLIENT, "setHints", "(I)V", l)?,
        W::I32Const(0),
        W::LocalSet(Y),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(Y),
        W::LocalGet(HEIGHT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(IMAGE),
        W::I32Const(0),
        W::LocalGet(Y),
        W::LocalGet(WIDTH),
        W::I32Const(1),
        W::LocalGet(ROW),
        W::I32Const(0),
        W::LocalGet(WIDTH),
        call(BUFFER, "getRGB", "(IIII[III)[I", l)?,
        W::LocalSet(ROW),
        W::LocalGet(SINK),
        W::I32Const(0),
        W::LocalGet(Y),
        W::LocalGet(WIDTH),
        W::I32Const(1),
        W::LocalGet(COLOR),
        W::LocalGet(ROW),
        W::I32Const(0),
        W::LocalGet(WIDTH),
        call(
            CLIENT,
            "setPixels",
            "(IIIILjava/awt/image/ColorModel;[III)V",
            l,
        )?,
    ]);
    next(Y, c);
    c.extend([
        W::LocalGet(SINK),
        W::I32Const(3),
        call(CLIENT, "imageComplete", "(I)V", l)?,
        W::End,
        W::LocalGet(0),
        W::LocalGet(SINK),
        call(
            B(UrlSource),
            "removeConsumer",
            "(Ljava/awt/image/ImageConsumer;)V",
            l,
        )?,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![R, R, I, I, I, R, R])
}
