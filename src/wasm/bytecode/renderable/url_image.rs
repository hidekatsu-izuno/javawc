//! URL images retain their connection until the first pixel request.
use super::*;
use crate::wasm::bytecode::{concat, exceptions, imagestream};
use wasm_encoder::HeapType;

const BUFFER: Builtin = Builtin::Desktop(Desktop::BufferedImage);
pub(in crate::wasm::bytecode) const DECODE: &str = "()Ljava/awt/image/BufferedImage;";
const CONNECTION: u32 = 0;
const PIXELS: u32 = 1;
const CONSUMERS: u32 = 2;
const ATTEMPTED: u32 = 3;

// ToolkitImage retains the producer's property table independently of pixels.
pub(super) const PROPERTIES: u32 = 7;

// The stack contains Image.accelerationPriority followed by the producer.
// Keep all allocation paths in sync with ToolkitImage's private fields.
pub(in crate::wasm::bytecode) fn toolkit_image<T: Read + Seek>(l: &mut Linker<T>, c: &mut Code) {
    c.extend([
        NIL,
        NIL,
        W::I32Const(0),
        NIL,
        W::I32Const(-1),
        W::I32Const(-1),
        NIL,
        W::StructNew(l.builtin_instance(B(ToolkitImage))),
    ]);
}

pub(in crate::wasm::bytecode) fn source<Rd: Read + Seek>(
    class: u32,
    input: u32,
    temp: u32,
    l: &mut Linker<Rd>,
    c: &mut Code,
) -> Result<()> {
    vector(class, temp, l, c)?;
    c.extend([W::LocalGet(input), NIL]);
    c.extend([
        W::LocalGet(temp),
        W::I32Const(0),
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
        observer::WATCH => observer::watch(class, l, c),
        observer::UPDATE => observer::update(class, l, c),
        "flush" => scale::flush(class, l, c),
        "decode" if owner == ToolkitImage => scale::decode(class, l, c),
        "decode" => decode(class, l, c),
        "getProperty" => property(class, l, c),
        "getGraphics" => {
            let msg = W::Call(concat::word(
                "getGraphics() not valid for images created with createImage(producer)",
                l,
            ));
            exceptions::throw_new_with_message(
                l.exception(Builtin::UnsupportedOperationException),
                msg,
                c,
            );
            Ok(vec![])
        }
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

// ToolkitImage.flush drops the producer cache too. A content handler's
// original URLConnection is single-use, so reopen its URL on the next read.
pub(super) fn invalidate<T: Read + Seek>(
    image: u32,
    temp: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    use W::*;
    let source = l.classes.load_builtin(B(UrlSource));
    field(image, 0, 0, c);
    c.extend([
        LocalTee(temp),
        RefTestNonNull(HeapType::Concrete(source)),
        If(EMPTY),
    ]);
    field(source, ATTEMPTED, temp, c);
    c.push(If(EMPTY));
    field(source, CONNECTION, temp, c);
    c.extend([
        RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::UrlConnection),
        )),
        If(EMPTY),
        LocalGet(temp),
        cast(source),
    ]);
    field(source, CONNECTION, temp, c);
    c.extend([
        call(Builtin::UrlConnection, "getURL", "()Ljava/net/URL;", l)?,
        set(source, CONNECTION),
        End,
        LocalGet(temp),
        cast(source),
        NIL,
        set(source, PIXELS),
        LocalGet(temp),
        cast(source),
        I32Const(0),
        set(source, ATTEMPTED),
        End,
        End,
    ]);
    Ok(())
}

fn decode<Rd: Read + Seek>(class: u32, l: &mut Linker<Rd>, c: &mut Code) -> Result<Vec<ValType>> {
    let (cache, init) = collections::constructor(
        class,
        Builtin::ImageStream(imagestream::Class::MemoryCacheImageInputStream),
        "(Ljava/io/InputStream;)V",
        l,
    )?;
    // Cache a failed attempt as well as a successful one. Set the flag
    // before opening so a recursive read cannot reopen the same stream.
    field(class, ATTEMPTED, 0, c);
    c.push(W::If(EMPTY));
    field(class, PIXELS, 0, c);
    c.extend([W::Return, W::End]);
    field(class, CONNECTION, 0, c);
    c.extend([
        W::LocalSet(1),
        W::LocalGet(0),
        cast(class),
        W::I32Const(1),
        set(class, ATTEMPTED),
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
        // Toolkit.createImage(byte[], off, len) marks the slice start.
        W::LocalGet(1),
        call(Builtin::InputStream, "reset", "()V", l)?,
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

fn property<T: Read + Seek>(class: u32, l: &mut Linker<T>, c: &mut Code) -> Result<Vec<ValType>> {
    use W::*;
    c.extend([LocalGet(1), RefIsNull, If(EMPTY)]);
    let msg = Call(concat::word("null property name is not allowed", l));
    exceptions::throw_new_with_message(l.exception(Builtin::NullPointerException), msg, c);
    c.push(End);

    // No table can mean either pending production or a completed image
    // without metadata. Only the former should start a load.
    field(class, PROPERTIES, 0, c);
    c.push(RefIsNull);
    field(class, scale::STATUS, 0, c);
    c.extend([I32Const(4), I32And, I32Eqz, I32And, If(EMPTY)]);
    observer::register(0, 2, l, c)?;
    c.extend([
        LocalGet(0),
        call(B(ToolkitImage), "decode", DECODE, l)?,
        Drop,
        End,
    ]);

    field(class, PROPERTIES, 0, c);
    c.extend([LocalTee(3), RefIsNull, If(EMPTY)]);
    field(class, scale::STATUS, 0, c);
    c.extend([
        I32Const(4),
        I32And,
        I32Eqz,
        If(EMPTY),
        NIL,
        Return,
        End,
        Else,
        LocalGet(3),
        LocalGet(1),
        call(
            Builtin::Collections(collections::Class::Hashtable),
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?,
        LocalTee(3),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        LocalGet(3),
        Return,
        End,
        End,
    ]);
    let image = Builtin::Desktop(Desktop::Image);
    let ty = l.classes.load_builtin(image);
    c.extend([
        Call(l.initialize(ty)),
        GlobalGet(l.object_constant(image, "UndefinedProperty").index),
    ]);
    Ok(vec![R])
}

fn dimension<Rd: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<Rd>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    field(class, PIXELS, 0, c);
    c.extend([W::RefIsNull, W::If(EMPTY)]);
    field(class, scale::STATUS, 0, c);
    c.extend([W::I32Const(3), W::I32And, W::If(EMPTY)]);
    field(
        class,
        if name == "getWidth" {
            scale::LAST_WIDTH
        } else {
            scale::LAST_HEIGHT
        },
        0,
        c,
    );
    c.extend([
        W::Return,
        W::End,
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(0),
        W::LocalGet(1),
        call(B(ToolkitImage), observer::WATCH, observer::WATCH_DESC, l)?,
        W::LocalGet(0),
        call(B(ToolkitImage), "decode", DECODE, l)?,
        W::Drop,
        W::End,
        W::I32Const(-1),
        W::Return,
        W::End,
    ]);
    field(class, PIXELS, 0, c);
    c.push(call(BUFFER, name, "()I", l)?);
    Ok(vec![])
}

// The decoder produces a whole raster synchronously. Publish it before
// callbacks so an observer can read dimensions or draw without reopening it.
// Locals 2, 4, 5 and 6 belong to ToolkitImage.decode.
pub(super) fn publish<T: Read + Seek>(class: u32, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    use W::*;
    let update = virtual_call(B(ToolkitImage), observer::UPDATE, observer::UPDATE_DESC, l)?;
    let status = |bits| {
        [
            LocalGet(0),
            cast(class),
            I32Const(bits),
            set(class, scale::STATUS),
        ]
    };
    c.extend([LocalGet(2), RefIsNull, If(EMPTY)]);
    field(class, scale::STATUS, 0, c);
    c.extend([I32Const(64), I32And, I32Eqz, I32Eqz, LocalSet(6)]);
    c.extend([LocalGet(0), cast(class)]);
    field(class, scale::STATUS, 0, c);
    c.extend([I32Const(64), I32Or, set(class, scale::STATUS)]);
    c.extend([
        LocalGet(0),
        I32Const(192),
        I32Const(64),
        LocalGet(6),
        Select,
        I32Const(0),
        LocalGet(6),
        I32Sub,
        I32Const(0),
        LocalGet(6),
        I32Sub,
        I32Const(-1),
        I32Const(-1),
        Call(update),
        NIL,
        Return,
        End,
    ]);
    field(class, observer::WATCHERS, 0, c);
    c.extend([
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        LocalGet(2),
        call(BUFFER, "getWidth", "()I", l)?,
        LocalSet(4),
        LocalGet(2),
        call(BUFFER, "getHeight", "()I", l)?,
        LocalSet(5),
    ]);
    c.extend(status(3));
    c.extend([
        LocalGet(0),
        I32Const(3),
        I32Const(0),
        I32Const(0),
        LocalGet(4),
        LocalGet(5),
        Call(update),
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(6),
        LocalGet(5),
        I32GeU,
        BrIf(1),
    ]);
    field(class, PIXELS, 0, c);
    c.extend([
        LocalGet(2),
        RefEq,
        I32Eqz,
        If(EMPTY),
        NIL,
        Return,
        End,
        LocalGet(0),
        I32Const(8),
        I32Const(0),
        LocalGet(6),
        LocalGet(4),
        I32Const(1),
        Call(update),
    ]);
    next(6, c);
    field(class, PIXELS, 0, c);
    c.extend([LocalGet(2), RefEq, I32Eqz, If(EMPTY), NIL, Return, End]);
    c.extend(status(35));
    c.extend([
        LocalGet(0),
        I32Const(32),
        I32Const(0),
        I32Const(0),
        LocalGet(4),
        LocalGet(5),
        Call(update),
        End,
    ]);
    field(class, PIXELS, 0, c);
    c.extend([LocalGet(2), RefEq, I32Eqz, If(EMPTY), NIL, Return, End]);
    c.extend(status(39));
    Ok(())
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
