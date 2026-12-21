//! Call the application filter once per palette entry when possible. Other
//! inputs are decoded one row at a time into a reusable ARGB array.
use super::*;
use crate::wasm::bytecode::documents::throw;
use W::*;
const RGB: Builtin = B(RgbFilter);
const MODEL: Builtin = Builtin::Desktop(Desktop::ColorModel);
const INDEXED: Builtin = Builtin::Desktop(Desktop::IndexColorModel);
const CLIENT: u32 = 0;
const OLD: u32 = 1;
const NEW: u32 = 2;
const PALETTE: u32 = 3;
const SUB: &str = "(Ljava/awt/image/ColorModel;Ljava/awt/image/ColorModel;)V";
const FILTER_PALETTE: &str = "(Ljava/awt/image/IndexColorModel;)Ljava/awt/image/IndexColorModel;";
const ROW: &str = "(IIII[III)V";

fn default_rgb<T: Read + Seek>(class: u32, l: &mut Linker<T>) -> Result<W<'static>> {
    Ok(Call(static_call(
        class,
        MODEL,
        "getRGBdefault",
        "()Ljava/awt/image/ColorModel;",
        l,
    )?))
}

pub(super) fn emit<T: Read + Seek>(
    Method(_, name, desc): Method,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match name {
        "<init>" => {}
        "filterRGB" => throw(Builtin::AbstractMethodError, l, c),
        "substituteColorModel" => {
            assign(class, OLD, 1, c);
            assign(class, NEW, 2, c)
        }
        "setColorModel" => {
            let ty = l.classes.load_builtin(INDEXED);
            field(class, PALETTE, 0, c);
            c.push(LocalGet(1));
            l.type_test(ty, c);
            c.extend([
                I32And,
                If(EMPTY),
                LocalGet(0),
                LocalGet(1),
                call(RGB, "filterIndexColorModel", FILTER_PALETTE, l)?,
                LocalSet(2),
                LocalGet(0),
                LocalGet(1),
                LocalGet(2),
                call(RGB, "substituteColorModel", SUB, l)?,
                Else,
                default_rgb(class, l)?,
                LocalSet(2),
                End,
            ]);
            field(class, CLIENT, 0, c);
            c.extend([LocalGet(2), call(B(Consumer), name, desc, l)?]);
            return Ok(vec![R]);
        }
        "filterIndexColorModel" => return palette(class, l, c),
        "setPixels" | "filterRGBPixels" => return pixels(class, desc, l, c),
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn begin(i: u32, len: u32, c: &mut Code) {
    c.extend([
        I32Const(0),
        LocalSet(i),
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(i),
        LocalGet(len),
        I32GeS,
        BrIf(1),
    ]);
}

fn palette<T: Read + Seek>(class: u32, l: &mut Linker<T>, c: &mut Code) -> Result<Vec<ValType>> {
    const SIZE: u32 = 2;
    const TRANS: u32 = 3;
    const ALPHA: u32 = 4;
    const COLOR: u32 = 5;
    const ENTRY: u32 = 6;
    const RESULT: u32 = 11;
    let bytes = l.classes.load("[B")?;
    nonnull(1, l, c);
    c.extend([
        LocalGet(1),
        call(INDEXED, "getMapSize", "()I", l)?,
        LocalSet(SIZE),
        LocalGet(1),
        call(INDEXED, "getTransparentPixel", "()I", l)?,
        LocalSet(TRANS),
    ]);
    for plane in 7..=10 {
        c.extend([LocalGet(SIZE), ArrayNewDefault(bytes), LocalSet(plane)])
    }
    begin(ENTRY, SIZE, c);
    c.extend([
        LocalGet(0),
        I32Const(-1),
        I32Const(-1),
        LocalGet(1),
        LocalGet(ENTRY),
        call(INDEXED, "getRGB", "(I)I", l)?,
        call(RGB, "filterRGB", "(III)I", l)?,
        LocalTee(COLOR),
        I32Const(24),
        I32ShrU,
        I32Const(255),
        I32Ne,
        LocalGet(ENTRY),
        LocalGet(TRANS),
        I32Ne,
        I32And,
        LocalGet(ALPHA),
        I32Or,
        LocalSet(ALPHA),
    ]);
    for (plane, shift) in [(7, 16), (8, 8), (9, 0), (10, 24)] {
        c.extend([
            LocalGet(plane),
            cast(bytes),
            LocalGet(ENTRY),
            LocalGet(COLOR),
            I32Const(shift),
            I32ShrU,
            ArraySet(bytes),
        ]);
    }
    next(ENTRY, c);
    c.extend([LocalGet(ALPHA), If(EMPTY)]);
    for (desc, last) in [("(II[B[B[B[B)V", 10), ("(II[B[B[BI)V", TRANS)] {
        if last == TRANS {
            c.push(Else)
        }
        let (ty, init) = collections::constructor(class, INDEXED, desc, l)?;
        c.extend([
            StructNewDefault(ty),
            LocalTee(RESULT),
            LocalGet(1),
            call(MODEL, "getPixelSize", "()I", l)?,
            LocalGet(SIZE),
            LocalGet(7),
            LocalGet(8),
            LocalGet(9),
            LocalGet(last),
            Call(init),
        ]);
    }
    c.extend([End, LocalGet(RESULT)]);
    Ok(vec![I, I, I, I, I, R, R, R, R, R])
}

fn pixels<T: Read + Seek>(
    class: u32,
    desc: &str,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let direct = desc == ROW;
    let byte = desc.contains("[B");
    let ints = l.classes.load("[I")?;
    let ty = if byte { l.classes.load("[B")? } else { ints };
    let (data, off, stride) = if direct { (5, 6, 7) } else { (6, 7, 8) };
    let x = stride + 1;
    let y = x + 1;
    let row = y + 1;
    let index = row + 1;
    if !direct {
        field(class, OLD, 0, c);
        c.extend([LocalGet(5), RefEq, If(EMPTY)]);
        field(class, CLIENT, 0, c);
        c.extend((1..=4).map(LocalGet));
        field(class, NEW, 0, c);
        c.extend([
            LocalGet(data),
            LocalGet(off),
            LocalGet(stride),
            call(B(Consumer), "setPixels", desc, l)?,
            Return,
            End,
            LocalGet(3),
            I32Const(0),
            I32LtS,
            If(EMPTY),
        ]);
        throw(Builtin::NegativeArraySizeException, l, c);
        c.extend([End, LocalGet(3), ArrayNewDefault(ints), LocalSet(row)]);
    }
    begin(y, 4, c);
    begin(x, 3, c);
    nonnull(data, l, c);
    c.extend([
        LocalGet(off),
        LocalGet(y),
        LocalGet(stride),
        I32Mul,
        I32Add,
        LocalGet(x),
        I32Add,
        LocalTee(index),
        LocalGet(data),
        cast(ty),
        ArrayLen,
        I32GeU,
        If(EMPTY),
    ]);
    throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
    c.push(End);
    if direct {
        c.extend([
            LocalGet(data),
            cast(ints),
            LocalGet(index),
            LocalGet(0),
            LocalGet(1),
            LocalGet(x),
            I32Add,
            LocalGet(2),
            LocalGet(y),
            I32Add,
        ]);
    } else {
        c.extend([LocalGet(row), cast(ints), LocalGet(x), LocalGet(5)]);
    }
    c.extend([
        LocalGet(data),
        cast(ty),
        LocalGet(index),
        if byte { ArrayGetU(ty) } else { ArrayGet(ty) },
        if direct {
            call(RGB, "filterRGB", "(III)I", l)?
        } else {
            call(MODEL, "getRGB", "(I)I", l)?
        },
        ArraySet(ints),
    ]);
    next(x, c);
    if !direct {
        c.extend([
            LocalGet(0),
            LocalGet(1),
            LocalGet(2),
            LocalGet(y),
            I32Add,
            LocalGet(3),
            I32Const(1),
            LocalGet(row),
            I32Const(0),
            LocalGet(3),
            call(RGB, "filterRGBPixels", ROW, l)?,
        ]);
    }
    next(y, c);
    if direct {
        field(class, CLIENT, 0, c);
        c.extend((1..=4).map(LocalGet));
        c.extend([
            default_rgb(class, l)?,
            LocalGet(data),
            LocalGet(off),
            LocalGet(stride),
            call(
                B(Consumer),
                "setPixels",
                "(IIIILjava/awt/image/ColorModel;[III)V",
                l,
            )?,
        ]);
    }
    Ok(vec![I, I, R, I])
}
