//! Accumulate area in integer units of 1/(source * destination) on each
//! axis. A partially covered output row survives across producer callbacks.
use super::*;
const ACCUM: u32 = 9;
const SAVED_Y: u32 = 10;
const SAVED_REMAIN: u32 = 11;
const CM: Builtin = Builtin::Desktop(Desktop::ColorModel);
const SUM: u32 = 10;
const SY_LEFT: u32 = 11;
const DY_LEFT: u32 = 12;
const DY: u32 = 13;
const WY: u32 = 14;
const SX: u32 = 15;
const DX: u32 = 16;
const SX_LEFT: u32 = 17;
const DX_LEFT: u32 = 18;
const WX: u32 = 19;
const RGB: u32 = 20;
const IDX: u32 = 21;
const CHANNEL: u32 = 22;
const WEIGHT: u32 = 26;
const DIVISOR: u32 = 27;

fn minimum(a: u32, b: u32, dst: u32, c: &mut Code) {
    c.extend([
        LocalGet(a),
        LocalGet(b),
        LocalGet(a),
        LocalGet(b),
        I32LtS,
        Select,
        LocalSet(dst),
    ]);
}
fn consume(left: u32, amount: u32, c: &mut Code) {
    c.extend([
        LocalGet(left),
        LocalGet(amount),
        I32Sub,
        LocalTee(left),
        I32Eqz,
        If(EMPTY),
    ]);
}
fn cell(ty: u32, channel: u32, c: &mut Code) {
    c.extend([
        LocalGet(SUM),
        cast(ty),
        LocalGet(DX),
        I32Const(4),
        I32Mul,
        I32Const(channel as i32),
        I32Add,
    ]);
}

pub(super) fn emit<T: Read + Seek>(
    class: u32,
    src: u32,
    ints: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    let floats = l.classes.load("[F")?;
    buffer(class, ints, c);
    field(class, ACCUM, 0, c);
    c.extend([LocalTee(SUM), RefIsNull, If(EMPTY)]);
    field(class, DW, 0, c);
    c.extend([I32Const(4), I32Mul, ArrayNewDefault(floats), LocalSet(SUM)]);
    assign(class, ACCUM, SUM, c);
    c.extend([End, LocalGet(2), If(EMPTY)]);
    field(class, SAVED_Y, 0, c);
    c.push(LocalSet(DY));
    field(class, SAVED_REMAIN, 0, c);
    c.extend([LocalSet(DY_LEFT), End]);
    field(class, DH, 0, c);
    c.extend([
        LocalSet(SY_LEFT),
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(4),
        I32Const(0),
        I32LeS,
        BrIf(1),
        LocalGet(DY_LEFT),
        I32Eqz,
        If(EMPTY),
        LocalGet(SUM),
        cast(floats),
        I32Const(0),
        F32Const(0.0.into()),
        LocalGet(SUM),
        cast(floats),
        ArrayLen,
        ArrayFill(floats),
    ]);
    field(class, SH, 0, c);
    c.extend([LocalSet(DY_LEFT), End]);
    minimum(SY_LEFT, DY_LEFT, WY, c);
    field(class, SW, 0, c);
    c.extend([
        LocalSet(DX_LEFT),
        I32Const(0),
        LocalSet(DX),
        I32Const(0),
        LocalSet(SX),
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(SX),
        LocalGet(3),
        I32GeS,
        BrIf(1),
        LocalGet(DX),
    ]);
    field(class, DW, 0, c);
    c.extend([I32GeU, If(EMPTY)]);
    throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
    c.extend([End, LocalGet(SX_LEFT), I32Eqz, If(EMPTY)]);
    field(class, DW, 0, c);
    c.extend([
        LocalSet(SX_LEFT),
        LocalGet(7),
        LocalGet(SX),
        I32Add,
        LocalSet(IDX),
        LocalGet(5),
    ]);
    sample(src, src != ints, IDX, l, c);
    c.extend([call(CM, "getRGB", "(I)I", l)?, LocalSet(RGB)]);
    for i in 0..4 {
        c.extend([
            LocalGet(RGB),
            I32Const(24 - 8 * i as i32),
            I32ShrU,
            I32Const(255),
            I32And,
            F32ConvertI32U,
        ]);
        if i > 0 {
            c.extend([LocalGet(CHANNEL), F32Const(255.0.into()), F32Div, F32Mul])
        }
        c.push(LocalSet(CHANNEL + i));
    }
    c.push(End);
    minimum(SX_LEFT, DX_LEFT, WX, c);
    c.extend([
        LocalGet(WX),
        F32ConvertI32S,
        LocalGet(WY),
        F32ConvertI32S,
        F32Mul,
        LocalSet(WEIGHT),
    ]);
    for i in 0..4 {
        cell(floats, i, c);
        cell(floats, i, c);
        c.extend([
            ArrayGet(floats),
            LocalGet(WEIGHT),
            LocalGet(CHANNEL + i),
            F32Mul,
            F32Add,
            ArraySet(floats),
        ]);
    }
    consume(SX_LEFT, WX, c);
    c.extend([LocalGet(SX), I32Const(1), I32Add, LocalSet(SX), End]);
    consume(DX_LEFT, WX, c);
    field(class, SW, 0, c);
    c.extend([
        LocalSet(DX_LEFT),
        LocalGet(DX),
        I32Const(1),
        I32Add,
        LocalSet(DX),
        End,
        Br(0),
        End,
        End,
    ]);
    consume(DY_LEFT, WY, c);
    row(class, floats, ints, l, c)?;
    c.push(End);
    consume(SY_LEFT, WY, c);
    field(class, DH, 0, c);
    c.extend([
        LocalSet(SY_LEFT),
        LocalGet(4),
        I32Const(1),
        I32Sub,
        LocalSet(4),
        LocalGet(7),
        LocalGet(8),
        I32Add,
        LocalSet(7),
        End,
        Br(0),
        End,
        End,
    ]);
    assign(class, SAVED_Y, DY, c);
    assign(class, SAVED_REMAIN, DY_LEFT, c);
    Ok(())
}

fn row<T: Read + Seek>(
    class: u32,
    floats: u32,
    ints: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        I32Const(0),
        LocalSet(DX),
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(DX),
    ]);
    field(class, DW, 0, c);
    c.extend([I32GeU, BrIf(1)]);
    field(class, SW, 0, c);
    c.push(F32ConvertI32S);
    field(class, SH, 0, c);
    c.extend([
        F32ConvertI32S,
        F32Mul,
        LocalSet(DIVISOR),
        I32Const(0),
        LocalSet(RGB),
    ]);
    for i in 0..4 {
        cell(floats, i, c);
        // Java round(float) uses the exact half-way boundary.
        c.extend([
            ArrayGet(floats),
            LocalGet(DIVISOR),
            F32Div,
            F64PromoteF32,
            F64Const(0.5.into()),
            F64Add,
            I32TruncSatF64U,
            LocalTee(IDX),
            I32Const(255),
            LocalGet(IDX),
            I32Const(255),
            I32LtU,
            Select,
            LocalSet(IDX),
        ]);
        if i == 0 {
            c.extend([
                LocalGet(IDX),
                I32Const(1),
                I32Sub,
                I32Const(254),
                I32LtU,
                If(EMPTY),
            ]);
            cell(floats, 0, c);
            c.extend([
                ArrayGet(floats),
                F32Const(255.0.into()),
                F32Div,
                LocalSet(DIVISOR),
                End,
            ]);
        }
        c.extend([
            LocalGet(RGB),
            I32Const(8),
            I32Shl,
            LocalGet(IDX),
            I32Or,
            LocalSet(RGB),
        ]);
    }
    c.extend([
        LocalGet(OUT),
        cast(ints),
        LocalGet(DX),
        LocalGet(RGB),
        ArraySet(ints),
    ]);
    next(DX, c);
    field(class, CLIENT, 0, c);
    c.extend([I32Const(0), LocalGet(DY)]);
    field(class, DW, 0, c);
    c.extend([
        I32Const(1),
        Call(static_call(
            class,
            CM,
            "getRGBdefault",
            "()Ljava/awt/image/ColorModel;",
            l,
        )?),
        LocalGet(OUT),
        I32Const(0),
    ]);
    field(class, DW, 0, c);
    c.extend([
        call(
            B(Consumer),
            "setPixels",
            "(IIIILjava/awt/image/ColorModel;[III)V",
            l,
        )?,
        LocalGet(DY),
        I32Const(1),
        I32Add,
        LocalSet(DY),
    ]);
    Ok(())
}
