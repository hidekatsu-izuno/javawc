//! Streaming scaling filters. The producer owns the input buffer, and
//! each filter instance keeps just its coordinate maps and row workspace.
use super::*;
use crate::wasm::bytecode::documents::throw;
use W::*;
use wasm_encoder::HeapType;
mod average;
const CLIENT: u32 = 0;
const SW: u32 = 1;
const SH: u32 = 2;
const DW: u32 = 3;
const DH: u32 = 4;
const ROWS: u32 = 5;
const COLS: u32 = 6;
const BUFFER: u32 = 7;
const PASSTHROUGH: u32 = 8;
const OUT: u32 = 9;

pub(super) fn emit<T: Read + Seek>(
    Method(owner, name, desc): Method,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match name {
        "<init>" => {
            c.extend([LocalGet(1), I32Eqz, LocalGet(2), I32Eqz, I32Or, If(EMPTY)]);
            throw(Builtin::IllegalArgumentException, l, c);
            c.push(End);
            assign(class, DW, 1, c);
            assign(class, DH, 2, c);
        }
        "setProperties" => return filter::properties(class, owner, l, c),
        "setHints" => {
            c.extend([
                LocalGet(0),
                cast(class),
                LocalGet(1),
                I32Const(6),
                I32And,
                I32Const(6),
                I32Ne,
                set(class, PASSTHROUGH),
            ]);
            field(class, CLIENT, 0, c);
            c.extend([LocalGet(1), call(B(Consumer), name, desc, l)?]);
        }
        "setDimensions" => {
            assign(class, SW, 1, c);
            assign(class, SH, 2, c);
            field(class, DW, 0, c);
            c.extend([I32Const(0), I32LtS, If(EMPTY)]);
            field(class, DH, 0, c);
            c.extend([I32Const(0), I32LtS, If(EMPTY)]);
            assign(class, DW, 1, c);
            assign(class, DH, 2, c);
            c.push(Else);
            proportional(class, DW, DH, 1, 2, l, c);
            c.extend([End, Else]);
            field(class, DH, 0, c);
            c.extend([I32Const(0), I32LtS, If(EMPTY)]);
            proportional(class, DH, DW, 2, 1, l, c);
            c.extend([End, End]);
            for slot in [CLIENT, DW, DH] {
                field(class, slot, 0, c)
            }
            c.push(call(B(Consumer), name, desc, l)?);
        }
        "setPixels" => {
            for slot in [SW, SH, DW, DH] {
                field(class, slot, 0, c);
                c.extend([I32Eqz, If(EMPTY)]);
                throw(Builtin::ArithmeticException, l, c);
                c.push(End);
            }
            let byte = desc.contains("[B");
            let src = l.classes.load(if byte { "[B" } else { "[I" })?;
            let ints = l.classes.load("[I")?;
            if owner == Average {
                field(class, PASSTHROUGH, 0, c);
                c.push(If(EMPTY));
                replicate(class, src, ints, desc, l, c)?;
                c.push(Else);
                average::emit(class, src, ints, l, c)?;
                c.push(End);
                let mut locals = vec![R, R];
                locals.extend([I; 11]);
                locals.extend([ValType::F32; 6]);
                return Ok(locals);
            }
            replicate(class, src, ints, desc, l, c)?;
            return Ok(vec![R, R, I, I, I, I, I, I]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn proportional<T: Read + Seek>(
    class: u32,
    dest: u32,
    other: u32,
    num: u32,
    den: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) {
    c.extend([LocalGet(den), I32Eqz, If(EMPTY)]);
    throw(Builtin::ArithmeticException, l, c);
    c.extend([End, LocalGet(0), cast(class), LocalGet(num)]);
    field(class, other, 0, c);
    c.extend([I32Mul, LocalGet(den), I32DivS, set(class, dest)]);
}

fn buffer(class: u32, ty: u32, c: &mut Code) {
    field(class, BUFFER, 0, c);
    c.extend([
        LocalTee(OUT),
        RefTestNonNull(HeapType::Concrete(ty)),
        I32Eqz,
        If(EMPTY),
    ]);
    field(class, DW, 0, c);
    c.extend([ArrayNewDefault(ty), LocalSet(OUT)]);
    assign(class, BUFFER, OUT, c);
    c.push(End);
}

fn sample<T: Read + Seek>(ty: u32, bytes: bool, index: u32, l: &mut Linker<T>, c: &mut Code) {
    nonnull(6, l, c);
    c.extend([
        LocalGet(index),
        LocalGet(6),
        cast(ty),
        ArrayLen,
        I32GeU,
        If(EMPTY),
    ]);
    throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
    c.extend([
        End,
        LocalGet(6),
        cast(ty),
        LocalGet(index),
        if bytes { ArrayGetU(ty) } else { ArrayGet(ty) },
    ]);
}

fn replicate<T: Read + Seek>(
    class: u32,
    src: u32,
    ints: u32,
    desc: &str,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    const MAP: u32 = 10;
    const FIRST: u32 = 11;
    const Y: u32 = 12;
    const X: u32 = 13;
    const SY: u32 = 14;
    const SX: u32 = 15;
    const IDX: u32 = 16;
    field(class, ROWS, 0, c);
    c.push(RefIsNull);
    field(class, COLS, 0, c);
    c.extend([RefIsNull, I32Or, If(EMPTY)]);
    for (map, from, to) in [(ROWS, SH, DH), (COLS, SW, DW)] {
        field(class, to, 0, c);
        c.extend([I32Const(1), I32Add, ArrayNewDefault(ints), LocalSet(MAP)]);
        assign(class, map, MAP, c);
        c.extend([
            I32Const(0),
            LocalSet(IDX),
            Block(EMPTY),
            Loop(EMPTY),
            LocalGet(IDX),
        ]);
        field(class, to, 0, c);
        c.extend([
            I32GtS,
            BrIf(1),
            LocalGet(MAP),
            cast(ints),
            LocalGet(IDX),
            LocalGet(IDX),
            I64ExtendI32S,
            I64Const(2),
            I64Mul,
            I64Const(1),
            I64Add,
        ]);
        field(class, from, 0, c);
        c.extend([I64ExtendI32S, I64Mul]);
        field(class, to, 0, c);
        c.extend([
            I64ExtendI32S,
            I64Const(2),
            I64Mul,
            I64DivS,
            I32WrapI64,
            ArraySet(ints),
        ]);
        next(IDX, c);
    }
    c.push(End);
    for (pos, from, to, out) in [(1, SW, DW, FIRST), (2, SH, DH, Y)] {
        c.extend([LocalGet(pos), I64ExtendI32S, I64Const(2), I64Mul]);
        field(class, to, 0, c);
        c.extend([I64ExtendI32S, I64Mul]);
        field(class, from, 0, c);
        c.extend([I64ExtendI32S, I64Add, I64Const(1), I64Sub]);
        field(class, from, 0, c);
        c.extend([
            I64ExtendI32S,
            I64Const(2),
            I64Mul,
            I64DivS,
            I32WrapI64,
            LocalSet(out),
        ]);
    }
    buffer(class, src, c);
    for (map, dest, at, from, pos) in [(ROWS, DH, Y, SY, 2), (COLS, DW, X, SX, 1)] {
        if at == X {
            c.extend([LocalGet(FIRST), LocalSet(X)])
        }
        c.extend([Block(EMPTY), Loop(EMPTY), LocalGet(at)]);
        field(class, dest, 0, c);
        c.extend([I32GeU, BrIf(1)]);
        field(class, map, 0, c);
        c.extend([
            cast(ints),
            LocalGet(at),
            ArrayGet(ints),
            LocalTee(from),
            LocalGet(pos),
            LocalGet(pos + 2),
            I32Add,
            I32GeS,
            BrIf(1),
        ]);
    }
    c.extend([
        LocalGet(7),
        LocalGet(SY),
        LocalGet(2),
        I32Sub,
        LocalGet(8),
        I32Mul,
        I32Add,
        LocalGet(SX),
        LocalGet(1),
        I32Sub,
        I32Add,
        LocalSet(IDX),
        LocalGet(OUT),
        cast(src),
        LocalGet(X),
    ]);
    sample(src, src != ints, IDX, l, c);
    c.push(ArraySet(src));
    next(X, c);
    c.extend([LocalGet(X), LocalGet(FIRST), I32GtS, If(EMPTY)]);
    field(class, CLIENT, 0, c);
    c.extend([
        LocalGet(FIRST),
        LocalGet(Y),
        LocalGet(X),
        LocalGet(FIRST),
        I32Sub,
        I32Const(1),
        LocalGet(5),
        LocalGet(OUT),
        LocalGet(FIRST),
    ]);
    field(class, DW, 0, c);
    c.extend([call(B(Consumer), "setPixels", desc, l)?, End]);
    next(Y, c);
    Ok(())
}

// Keep construction lazy. Reading getSource() must see changes to the
// input made after getScaledInstance(), without needing a windowing toolkit.
pub(in crate::wasm::bytecode) fn instance<T: Read + Seek>(
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    const SMOOTH_OR_AREA: i32 = 4 | 16;
    c.extend([LocalGet(3), I32Const(SMOOTH_OR_AREA), I32And, If(EMPTY)]);
    for kind in [Average, Replicate] {
        if kind == Replicate {
            c.push(Else)
        }
        let (ty, init) = collections::constructor(class, B(kind), "(II)V", l)?;
        c.extend([
            StructNewDefault(ty),
            LocalTee(4),
            LocalGet(1),
            LocalGet(2),
            Call(init),
        ]);
    }
    let (producer, init) = collections::constructor(
        class,
        B(Filtered),
        "(Ljava/awt/image/ImageProducer;Ljava/awt/image/ImageFilter;)V",
        l,
    )?;
    c.extend([
        End,
        StructNewDefault(producer),
        LocalTee(5),
        LocalGet(0),
        call(
            Builtin::Desktop(Desktop::Image),
            "getSource",
            "()Ljava/awt/image/ImageProducer;",
            l,
        )?,
        LocalGet(4),
        Call(init),
        F32Const(0.5.into()),
        LocalGet(5),
    ]);
    url_image::toolkit_image(l, c);
    Ok(vec![R, R])
}

const SURFACE: u32 = 1;
pub(super) const READER: u32 = 2;
// FRAMEBITS remains set when the last frame is followed by ALLBITS.
pub(in crate::wasm::bytecode) const STATUS: u32 = 3;
pub(super) const LAST_WIDTH: u32 = 5;
pub(super) const LAST_HEIGHT: u32 = 6;

pub(in crate::wasm::bytecode) fn streaming<T: Read + Seek>(
    class: u32,
    image: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) {
    let grab = l.classes.load_builtin(B(Grabber));
    field(class, READER, image, c);
    c.extend([RefIsNull, If(BlockType::Result(I)), I32Const(0), Else]);
    field(class, READER, image, c);
    c.extend([
        cast(grab),
        StructGet {
            struct_type_index: grab,
            field_index: grabber::STREAM,
        },
        End,
    ]);
}

pub(super) fn flush<T: Read + Seek>(
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    url_image::invalidate(class, 1, l, c)?;
    // WIDTH, HEIGHT and PROPERTIES survive flush, including when the
    // subsequent load fails. Keep only dimensions, not the old raster.
    field(class, SURFACE, 0, c);
    c.extend([LocalTee(1), RefIsNull, I32Eqz, If(EMPTY)]);
    for (slot, name) in [(LAST_WIDTH, "getWidth"), (LAST_HEIGHT, "getHeight")] {
        c.extend([
            LocalGet(0),
            cast(class),
            LocalGet(1),
            call(Builtin::Desktop(Desktop::BufferedImage), name, "()I", l)?,
            set(class, slot),
        ]);
    }
    c.extend([End, LocalGet(0), cast(class)]);
    field(class, STATUS, 0, c);
    c.extend([I32Const(7), I32And, set(class, STATUS)]);
    field(class, READER, 0, c);
    c.push(LocalSet(1));
    for slot in [READER, SURFACE] {
        c.extend([LocalGet(0), cast(class), NIL, set(class, slot)]);
    }
    c.extend([
        LocalGet(1),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        LocalGet(1),
        call(B(Grabber), "abortGrabbing", "()V", l)?,
        Else,
        LocalGet(0),
        I32Const(128),
        I32Const(-1),
        I32Const(-1),
        I32Const(-1),
        I32Const(-1),
        call(B(ToolkitImage), observer::UPDATE, observer::UPDATE_DESC, l)?,
        End,
    ]);
    Ok(vec![R])
}

// Keep a single consumer across animated frames. Coalesce partial row
// updates until the next draw, reusing the same ARGB surface.
pub(super) fn decode<T: Read + Seek>(
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let url = l.classes.load_builtin(B(UrlSource));
    let (grab, init) = collections::constructor(
        class,
        B(Grabber),
        "(Ljava/awt/image/ImageProducer;IIII[III)V",
        l,
    )?;
    let image = Builtin::Desktop(Desktop::BufferedImage);
    let (buf, new_image) = collections::constructor(class, image, "(III)V", l)?;
    // A callback may draw the image while startProduction is running.
    // Share the current reader without starting another production cycle.
    field(class, READER, 0, c);
    c.extend([LocalTee(3), RefIsNull, If(EMPTY)]);
    field(class, SURFACE, 0, c);
    c.extend([
        LocalTee(2),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        LocalGet(2),
        Return,
        End,
    ]);
    field(class, 0, 0, c);
    c.extend([
        LocalTee(1),
        RefTestNonNull(HeapType::Concrete(url)),
        If(EMPTY),
        LocalGet(1),
        call(B(UrlSource), "decode", url_image::DECODE, l)?,
        LocalSet(2),
    ]);
    assign(class, SURFACE, 2, c);
    url_image::publish(class, l, c)?;
    c.extend([LocalGet(2), Return, End]);
    c.extend([
        StructNewDefault(grab),
        LocalTee(3),
        LocalGet(1),
        I32Const(0),
        I32Const(0),
        I32Const(-1),
        I32Const(-1),
        NIL,
        I32Const(0),
        I32Const(0),
        Call(init),
        LocalGet(3),
        cast(grab),
        I32Const(1),
        set(grab, grabber::STREAM),
        LocalGet(3),
        cast(grab),
        LocalGet(0),
        set(grab, grabber::OWNER),
    ]);
    assign(class, READER, 3, c);
    c.extend([LocalGet(3), call(B(Grabber), "grabPixels", "()Z", l)?]);
    // A nested draw can finish the same image, or a callback can flush it.
    // In either case do not write the previous reader's pixels back.
    field(class, READER, 0, c);
    c.extend([LocalGet(3), RefEq, I32Eqz, If(EMPTY)]);
    field(class, SURFACE, 0, c);
    c.extend([
        Return,
        End,
        I32Eqz,
        If(EMPTY),
        LocalGet(0),
        cast(class),
        NIL,
        set(class, READER),
        NIL,
        Return,
        End,
        End,
    ]);
    field(class, SURFACE, 0, c);
    c.push(LocalSet(2));
    field(grab, grabber::STREAM, 3, c);
    c.extend([
        I32Eqz,
        If(EMPTY),
        LocalGet(0),
        cast(class),
        NIL,
        set(class, READER),
        End,
    ]);
    // Java2D exposes the first raster at FRAMEBITS or ALLBITS. A draw
    // during the initial SOMEBITS callbacks leaves the destination alone.
    field(class, STATUS, 0, c);
    c.extend([
        I32Const(16 | 32),
        I32And,
        I32Eqz,
        If(EMPTY),
        NIL,
        Return,
        End,
    ]);
    field(grab, grabber::DIRTY, 3, c);
    c.extend([I32Eqz, If(EMPTY), LocalGet(2), Return, End]);
    field(grab, grabber::WIDTH, 3, c);
    c.push(LocalSet(4));
    field(grab, grabber::HEIGHT, 3, c);
    c.extend([
        LocalSet(5),
        LocalGet(2),
        RefIsNull,
        If(EMPTY),
        StructNewDefault(buf),
        LocalTee(2),
        LocalGet(4),
        LocalGet(5),
        I32Const(2),
        Call(new_image),
    ]);
    assign(class, SURFACE, 2, c);
    c.push(End);
    c.extend([
        LocalGet(3),
        cast(grab),
        I32Const(0),
        set(grab, grabber::DIRTY),
        LocalGet(2),
        I32Const(0),
        I32Const(0),
        LocalGet(4),
        LocalGet(5),
        LocalGet(3),
        call(B(Grabber), "getPixels", OBJ, l)?,
        I32Const(0),
        LocalGet(4),
        call(image, "setRGB", "(IIII[III)V", l)?,
    ]);
    c.push(LocalGet(2));
    Ok(vec![R, R, R, I, I, I])
}
