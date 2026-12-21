//! BufferedImage publishes its live raster to a single consumer. Unlike URL
//! decoding, this path can preserve indexed and packed samples.
use super::*;
use W::*;
const IMAGE: Builtin = Builtin::Desktop(Desktop::BufferedImage);
const MODEL: Builtin = Builtin::Desktop(Desktop::ColorModel);
const RASTER: Builtin = Builtin::Desktop(Desktop::Raster);
const CLIENT: Builtin = B(Consumer);
const CACHE: u32 = 8;
const BUFFER: u32 = 0;
const PROPS: u32 = 1;
const SINK: u32 = 2;

pub(in crate::wasm::bytecode) fn source<T: Read + Seek>(
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    let (table, init) = collections::constructor(
        class,
        Builtin::Collections(collections::Class::Hashtable),
        "()V",
        l,
    )?;
    field(class, CACHE, 0, c);
    c.extend([
        RefIsNull,
        If(EMPTY),
    ]);
    field(class, 9, 0, c);
    c.extend([
        LocalTee(1),
        RefIsNull,
        If(EMPTY),
        StructNewDefault(table),
        LocalTee(1),
        Call(init),
        End,
        LocalGet(0),
        cast(class),
        LocalGet(0),
        LocalGet(1),
        NIL,
        StructNew(l.builtin_instance(B(Offscreen))),
        set(class, CACHE),
        End,
    ]);
    field(class, CACHE, 0, c);
    Ok(())
}

pub(super) fn emit<T: Read + Seek>(
    Method(_, name, desc): Method,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match name {
        "startProduction" => c.extend([
            LocalGet(0),
            LocalGet(1),
            call(B(Offscreen), "addConsumer", desc, l)?,
        ]),
        "isConsumer" | "removeConsumer" => {
            field(class, SINK, 0, c);
            c.extend([LocalGet(1), RefEq]);
            if name == "removeConsumer" {
                c.extend([
                    If(EMPTY),
                    LocalGet(0),
                    cast(class),
                    NIL,
                    set(class, SINK),
                    End,
                ])
            }
        }
        "requestTopDownLeftRightResend" => {}
        "addConsumer" => return produce(class, l, c),
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn active(class: u32, c: &mut Code) {
    field(class, SINK, 0, c);
    c.extend([
        LocalGet(1),
        RefEq,
        I32Eqz,
        If(EMPTY),
        Return,
        End,
        LocalGet(1),
    ]);
}

fn produce<T: Read + Seek>(class: u32, l: &mut Linker<T>, c: &mut Code) -> Result<Vec<ValType>> {
    const IMG: u32 = 2;
    const COLOR: u32 = 3;
    const DATA: u32 = 4;
    const ROW: u32 = 5;
    const SHORTS: u32 = 6;
    const WIDTH: u32 = 7;
    const HEIGHT: u32 = 8;
    const INDEXED: u32 = 9;
    const DIRECT: u32 = 10;
    const Y: u32 = 11;
    const X: u32 = 12;
    let ints = l.classes.load("[I")?;
    let shorts = l.classes.load("[S")?;
    assign(class, SINK, 1, c);
    nonnull(1, l, c);
    field(class, BUFFER, 0, c);
    c.extend([
        LocalTee(IMG),
        call(IMAGE, "getWidth", "()I", l)?,
        LocalSet(WIDTH),
        LocalGet(IMG),
        call(IMAGE, "getHeight", "()I", l)?,
        LocalSet(HEIGHT),
        LocalGet(1),
        LocalGet(WIDTH),
        LocalGet(HEIGHT),
        call(CLIENT, "setDimensions", "(II)V", l)?,
    ]);
    active(class, c);
    field(class, PROPS, 0, c);
    c.extend([
        call(CLIENT, "setProperties", "(Ljava/util/Hashtable;)V", l)?,
        LocalGet(IMG),
        call(IMAGE, "getColorModel", "()Ljava/awt/image/ColorModel;", l)?,
        LocalSet(COLOR),
        LocalGet(IMG),
        call(IMAGE, "getRaster", "()Ljava/awt/image/WritableRaster;", l)?,
        LocalSet(DATA),
    ]);
    for (kind, slot) in [
        (Desktop::IndexColorModel, INDEXED),
        (Desktop::DirectColorModel, DIRECT),
    ] {
        let ty = l.classes.load_builtin(Builtin::Desktop(kind));
        c.push(LocalGet(COLOR));
        l.type_test(ty, c);
        c.push(LocalSet(slot));
    }
    c.extend([
        LocalGet(INDEXED),
        LocalGet(DIRECT),
        I32Or,
        I32Eqz,
        If(EMPTY),
        Call(static_call(
            class,
            MODEL,
            "getRGBdefault",
            "()Ljava/awt/image/ColorModel;",
            l,
        )?),
        LocalSet(COLOR),
        End,
    ]);
    active(class, c);
    c.extend([
        LocalGet(COLOR),
        call(CLIENT, "setColorModel", "(Ljava/awt/image/ColorModel;)V", l)?,
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(Y),
        LocalGet(HEIGHT),
        I32GeU,
        BrIf(1),
        LocalGet(INDEXED),
        LocalGet(DIRECT),
        I32Or,
        If(EMPTY),
    ]);
    // getDataElements unpacks binary raster samples into a byte per pixel.
    let elements = call(
        RASTER,
        "getDataElements",
        "(IIIILjava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    c.extend([
        LocalGet(DATA),
        call(RASTER, "getTransferType", "()I", l)?,
        I32Const(1),
        I32Eq,
        If(EMPTY),
        LocalGet(DATA),
        I32Const(0),
        LocalGet(Y),
        LocalGet(WIDTH),
        I32Const(1),
        LocalGet(SHORTS),
        elements.clone(),
        LocalSet(SHORTS),
        LocalGet(ROW),
        RefIsNull,
        If(EMPTY),
        LocalGet(WIDTH),
        ArrayNewDefault(ints),
        LocalSet(ROW),
        End,
        I32Const(0),
        LocalSet(X),
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(X),
        LocalGet(WIDTH),
        I32GeU,
        BrIf(1),
        LocalGet(ROW),
        cast(ints),
        LocalGet(X),
        LocalGet(SHORTS),
        cast(shorts),
        LocalGet(X),
        ArrayGetU(shorts),
        ArraySet(ints),
    ]);
    next(X, c);
    c.extend([
        Else,
        LocalGet(DATA),
        I32Const(0),
        LocalGet(Y),
        LocalGet(WIDTH),
        I32Const(1),
        LocalGet(ROW),
        elements,
        LocalSet(ROW),
        End,
        Else,
        LocalGet(IMG),
        I32Const(0),
        LocalGet(Y),
        LocalGet(WIDTH),
        I32Const(1),
        LocalGet(ROW),
        I32Const(0),
        LocalGet(WIDTH),
        call(IMAGE, "getRGB", "(IIII[III)[I", l)?,
        LocalSet(ROW),
        End,
        LocalGet(INDEXED),
        If(EMPTY),
    ]);
    for (i, desc) in [
        "(IIIILjava/awt/image/ColorModel;[BII)V",
        "(IIIILjava/awt/image/ColorModel;[III)V",
    ]
    .iter()
    .enumerate()
    {
        if i == 1 {
            c.push(Else)
        }
        active(class, c);
        c.extend([
            I32Const(0),
            LocalGet(Y),
            LocalGet(WIDTH),
            I32Const(1),
            LocalGet(COLOR),
            LocalGet(ROW),
            I32Const(0),
            LocalGet(WIDTH),
            call(CLIENT, "setPixels", desc, l)?,
        ]);
    }
    c.push(End);
    next(Y, c);
    for status in [2, 3] {
        active(class, c);
        c.extend([I32Const(status), call(CLIENT, "imageComplete", "(I)V", l)?]);
    }
    Ok(vec![R, R, R, R, R, I, I, I, I, I, I])
}
