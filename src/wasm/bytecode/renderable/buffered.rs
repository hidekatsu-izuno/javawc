//! Collect source regions in a private PixelGrabber, without starting a
//! producer. The operation runs once for each complete input frame.
use super::*;
use crate::wasm::bytecode::{concat, documents::throw, exceptions};
use W::*;
use wasm_encoder::HeapType;
const CLIENT: u32 = 0;
const OP: u32 = 1;
const FRAME: u32 = 2;
const ANNOUNCED: u32 = 3;
const IMAGE: Builtin = Builtin::Desktop(Desktop::BufferedImage);
const MODEL: Builtin = Builtin::Desktop(Desktop::ColorModel);
const INDEXED: Builtin = Builtin::Desktop(Desktop::IndexColorModel);
const DIRECT: Builtin = Builtin::Desktop(Desktop::DirectColorModel);
const APPLY: &str =
    "(Ljava/awt/image/BufferedImage;Ljava/awt/image/BufferedImage;)Ljava/awt/image/BufferedImage;";

pub(super) fn emit<T: Read + Seek>(
    Method(_, name, desc): Method,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match name {
        "<init>" => {
            c.extend([LocalGet(1), RefIsNull, If(EMPTY)]);
            let msg = Call(concat::word("Operation cannot be null", l));
            exceptions::throw_new_with_message(l.exception(Builtin::NullPointerException), msg, c);
            c.push(End);
            assign(class, OP, 1, c);
        }
        "getBufferedImageOp" => field(class, OP, 0, c),
        "setDimensions" => {
            c.extend([
                LocalGet(1),
                I32Const(0),
                I32LeS,
                LocalGet(2),
                I32Const(0),
                I32LeS,
                I32Or,
                If(EMPTY),
                LocalGet(0),
                I32Const(3),
                call(B(BufferedFilter), "imageComplete", "(I)V", l)?,
                Return,
                End,
            ]);
            let grab = l.builtin_instance(B(Grabber));
            // Leave the representation undecided until the first setPixels.
            field(class, FRAME, 0, c);
            c.extend([LocalTee(3), RefIsNull, I32Eqz, If(EMPTY)]);
            field(grab, grabber::WIDTH, 3, c);
            c.push(LocalGet(1));
            c.push(I32Eq);
            field(grab, grabber::HEIGHT, 3, c);
            c.extend([
                LocalGet(2),
                I32Eq,
                I32And,
                If(EMPTY),
                Return,
                End,
                End,
                StructNewDefault(grab),
                LocalTee(3),
                cast(grab),
                LocalGet(1),
                set(grab, grabber::WIDTH),
                LocalGet(3),
                cast(grab),
                LocalGet(2),
                set(grab, grabber::HEIGHT),
            ]);
            assign(class, FRAME, 3, c);
            return Ok(vec![R]);
        }
        "setColorModel" => assign(class, ANNOUNCED, 1, c),
        "setPixels" => {
            c.extend([
                LocalGet(3),
                LocalGet(4),
                I32Or,
                I32Const(0),
                I32LtS,
                If(EMPTY),
            ]);
            throw(Builtin::IllegalArgumentException, l, c);
            c.extend([
                End,
                LocalGet(3),
                I32Eqz,
                LocalGet(4),
                I32Eqz,
                I32Or,
                If(EMPTY),
                Return,
                End,
            ]);
            field(class, FRAME, 0, c);
            c.extend([RefIsNull, If(EMPTY), Return, End]);
            field(class, FRAME, 0, c);
            c.extend((1..=8).map(LocalGet));
            c.push(call(B(Grabber), name, desc, l)?);
        }
        "imageComplete" => {
            c.extend([
                LocalGet(1),
                I32Const(1),
                I32Eq,
                LocalGet(1),
                I32Const(4),
                I32Eq,
                I32Or,
                If(EMPTY),
            ]);
            for slot in [FRAME, ANNOUNCED] {
                c.extend([LocalGet(0), cast(class), NIL, set(class, slot)])
            }
            c.extend([
                Else,
                LocalGet(1),
                I32Const(2),
                I32Sub,
                I32Const(2),
                I32LtU,
                If(EMPTY),
                Block(EMPTY),
            ]);
            apply(class, l, c)?;
            c.extend([End, End, End]);
            field(class, CLIENT, 0, c);
            c.extend([LocalGet(1), call(B(Consumer), name, desc, l)?]);
            return Ok(vec![R, R, R, R, I, I, I, I, I]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

const INPUT: u32 = 2;
const COLOR: u32 = 3;
const DATA: u32 = 4;
const RESULT: u32 = 5;
const WIDTH: u32 = 6;
const HEIGHT: u32 = 7;
const KIND: u32 = 8;
const INDEX: u32 = 9;
const LENGTH: u32 = 10;

fn apply<T: Read + Seek>(class: u32, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    let grab = l.builtin_instance(B(Grabber));
    let image = l.builtin_instance(IMAGE);
    let direct = l.classes.load_builtin(DIRECT);
    let indexed = l.classes.load_builtin(INDEXED);
    let ints = l.classes.load("[I")?;
    let bytes = l.classes.load("[B")?;
    field(class, FRAME, 0, c);
    c.extend([LocalTee(INPUT), RefIsNull, BrIf(0)]);
    for (slot, local) in [
        (grabber::WIDTH, WIDTH),
        (grabber::HEIGHT, HEIGHT),
        (grabber::MODEL, COLOR),
        (grabber::PIXELS, DATA),
    ] {
        field(grab, slot, INPUT, c);
        c.push(LocalSet(local));
    }
    c.extend([
        LocalGet(WIDTH),
        LocalGet(HEIGHT),
        I32Mul,
        LocalSet(LENGTH),
        LocalGet(DATA),
        RefIsNull,
        If(EMPTY),
    ]);
    field(class, ANNOUNCED, 0, c);
    c.extend([
        LocalTee(COLOR),
        RefTestNonNull(HeapType::Concrete(direct)),
        LocalGet(COLOR),
        RefTestNonNull(HeapType::Concrete(indexed)),
        I32Or,
        BrIf(1),
        End,
        LocalGet(COLOR),
        RefTestNonNull(HeapType::Concrete(direct)),
        If(EMPTY),
        LocalGet(DATA),
        RefTestNonNull(HeapType::Concrete(ints)),
        I32Eqz,
        BrIf(1),
    ]);
    // Direct samples already have the packed layout used by BufferedImage.
    field(l.builtin_instance(MODEL), 0, COLOR, c);
    c.extend([
        LocalSet(KIND),
        Else,
        LocalGet(COLOR),
        RefTestNonNull(HeapType::Concrete(indexed)),
        If(EMPTY),
        LocalGet(DATA),
        RefTestNonNull(HeapType::Concrete(bytes)),
        I32Eqz,
        BrIf(2),
        I32Const(13),
        LocalSet(KIND),
        Else,
        I32Const(2),
        LocalSet(KIND),
        End,
    ]);
    // Indexed rasters use one Wasm i32 per sample, even for byte transfers.
    c.extend([
        LocalGet(LENGTH),
        ArrayNewDefault(ints),
        LocalSet(RESULT),
        LocalGet(DATA),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        I32Const(0),
        LocalSet(INDEX),
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(INDEX),
        LocalGet(LENGTH),
        I32GeU,
        BrIf(1),
        LocalGet(RESULT),
        cast(ints),
        LocalGet(INDEX),
        LocalGet(KIND),
        I32Const(13),
        I32Eq,
        If(BlockType::Result(I)),
        LocalGet(DATA),
        cast(bytes),
        LocalGet(INDEX),
        ArrayGetU(bytes),
        Else,
        LocalGet(COLOR),
        LocalGet(DATA),
        RefTestNonNull(HeapType::Concrete(bytes)),
        If(BlockType::Result(I)),
        LocalGet(DATA),
        cast(bytes),
        LocalGet(INDEX),
        ArrayGetU(bytes),
        Else,
        LocalGet(DATA),
        cast(ints),
        LocalGet(INDEX),
        ArrayGet(ints),
        End,
        call(MODEL, "getRGB", "(I)I", l)?,
        End,
        ArraySet(ints),
    ]);
    next(INDEX, c);
    c.extend([
        End,
        LocalGet(RESULT),
        LocalSet(DATA),
        LocalGet(KIND),
        I32Const(2),
        I32Eq,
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
        End,
    ]);
    field(class, OP, 0, c);
    c.extend([
        F32Const(0.5.into()),
        LocalGet(WIDTH),
        LocalGet(HEIGHT),
        LocalGet(KIND),
        LocalGet(DATA),
        LocalGet(WIDTH),
        I32Const(0),
        NIL,
        LocalGet(COLOR),
        NIL,
        NIL,
        I32Const(0),
        StructNew(image),
        NIL,
        call(
            Builtin::Desktop(Desktop::BufferedImageOp),
            "filter",
            APPLY,
            l,
        )?,
        LocalSet(RESULT),
    ]);
    nonnull(RESULT, l, c);
    for (method, slot) in [("getWidth", WIDTH), ("getHeight", HEIGHT)] {
        c.extend([
            LocalGet(RESULT),
            call(IMAGE, method, "()I", l)?,
            LocalSet(slot),
        ]);
    }
    c.extend([
        LocalGet(RESULT),
        call(IMAGE, "getColorModel", "()Ljava/awt/image/ColorModel;", l)?,
        LocalSet(COLOR),
    ]);
    field(class, CLIENT, 0, c);
    c.extend([
        LocalGet(WIDTH),
        LocalGet(HEIGHT),
        call(B(Consumer), "setDimensions", "(II)V", l)?,
    ]);
    field(class, CLIENT, 0, c);
    c.extend([
        LocalGet(COLOR),
        call(
            B(Consumer),
            "setColorModel",
            "(Ljava/awt/image/ColorModel;)V",
            l,
        )?,
    ]);
    for (ty, desc) in [
        (direct, "(IIIILjava/awt/image/ColorModel;[III)V"),
        (indexed, "(IIIILjava/awt/image/ColorModel;[BII)V"),
    ] {
        c.extend([
            LocalGet(COLOR),
            RefTestNonNull(HeapType::Concrete(ty)),
            If(EMPTY),
            // The JDK casts the result's data buffer to DataBufferInt
            // or DataBufferByte before publishing the samples.
            LocalGet(COLOR),
            call(MODEL, "getTransferType", "()I", l)?,
            I32Const(if ty == direct { 3 } else { 0 }),
            I32Ne,
            If(EMPTY),
        ]);
        throw(Builtin::ClassCastException, l, c);
        c.push(End);
        field(class, CLIENT, 0, c);
        c.extend([
            I32Const(0),
            I32Const(0),
            LocalGet(WIDTH),
            LocalGet(HEIGHT),
            LocalGet(COLOR),
        ]);
        if ty == direct {
            field(image, 3, RESULT, c);
        } else {
            c.extend([
                LocalGet(RESULT),
                call(IMAGE, "getRaster", "()Ljava/awt/image/WritableRaster;", l)?,
                I32Const(0),
                I32Const(0),
                LocalGet(WIDTH),
                LocalGet(HEIGHT),
                NIL,
                call(
                    Builtin::Desktop(Desktop::Raster),
                    "getDataElements",
                    "(IIIILjava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?,
            ]);
        }
        c.extend([
            I32Const(0),
            LocalGet(WIDTH),
            call(B(Consumer), "setPixels", desc, l)?,
            Br(1),
            End,
        ]);
    }
    throw(Builtin::InternalError, l, c);
    Ok(())
}
