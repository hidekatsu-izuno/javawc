//! LookupOp works on samples, without a round-trip through sRGB.
use super::*;

const OP: Builtin = Builtin::Desktop(LookupOp);
const TABLE: Builtin = Builtin::Desktop(LookupTable);
pub(super) fn create_image<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    c.extend([
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(IMAGE, "getColorModel", GET_MODEL, l)?),
        W::LocalSet(2),
    ]);
    if l.classes.builtin(class) == Some(OP) {
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(IMAGE, "getType", "()I", l)?),
            W::LocalSet(3),
        ]);
        // Component gray destinations follow the table's sample width. A
        // caller-provided model always takes precedence over this conversion.
        for (table, from, to) in [(ShortLookupTable, 10, 11), (ByteLookupTable, 11, 10)] {
            rectangle::get(class, 0, 0, c);
            c.extend([
                W::RefTestNonNull(HeapType::Concrete(
                    l.classes.load_builtin(Builtin::Desktop(table)),
                )),
                W::LocalGet(3),
                W::I32Const(from),
                W::I32Eq,
                W::I32And,
                W::If(BlockType::Empty),
                W::I32Const(to),
            ]);
            image::color_model::base::defaults(c);
            c.extend([
                W::I32Const(0),
                W::StructNew(l.builtin_instance(Builtin::Desktop(ComponentColorModel))),
                W::LocalSet(2),
                W::End,
            ]);
        }
        rectangle::get(class, 0, 0, c);
        c.extend([
            W::RefTestNonNull(HeapType::Concrete(
                l.classes.load_builtin(Builtin::Desktop(ShortLookupTable)),
            )),
            W::LocalGet(3),
            W::I32Const(5),
            W::I32Sub,
            W::I32Const(2),
            W::I32LeU,
            W::I32And,
        ]);
        reject(Builtin::IllegalArgumentException, l, c);
        c.push(W::End);
    } else {
        c.extend([W::I32Const(1), W::LocalSet(3)]);
        if l.classes.builtin(class) == Some(Builtin::Desktop(ConvolveOp)) {
            c.extend([
                W::LocalGet(2),
                W::RefTestNonNull(HeapType::Concrete(
                    l.classes.load_builtin(Builtin::Desktop(IndexColorModel)),
                )),
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::LocalSet(3),
                W::Call(static_call(class, MODEL, "getRGBdefault", GET_MODEL, l)?),
                W::LocalSet(2),
                W::End,
            ]);
        }
        c.push(W::End);
        // Preserve the source layout only for an implicit, unchanged model.
        c.extend([
            W::LocalGet(3),
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Call(virtual_call(IMAGE, "getRaster", GET_RASTER, l)?),
            W::Call(virtual_call(
                RASTER,
                "createCompatibleWritableRaster",
                GET_RASTER,
                l,
            )?),
            W::LocalSet(4),
            W::Else,
        ]);
    }
    c.push(W::LocalGet(2));
    for name in ["getWidth", "getHeight"] {
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(IMAGE, name, "()I", l)?),
        ]);
    }
    c.extend([
        W::Call(virtual_call(
            MODEL,
            "createCompatibleWritableRaster",
            "(II)Ljava/awt/image/WritableRaster;",
            l,
        )?),
        W::LocalSet(4),
    ]);
    if l.classes.builtin(class) != Some(OP) {
        c.push(W::End);
    }
    let raster = l.classes.load_builtin(RASTER);
    c.push(W::F32Const(0.5.into()));
    for field in 0..6 {
        rectangle::get(raster, 4, field, c);
    }
    c.extend([
        W::LocalGet(4),
        W::LocalGet(2),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::I32Const(0),
        W::StructNew(l.builtin_instance(IMAGE)),
    ]);
    Ok(vec![INT, PAYLOAD])
}

const OFFSET: u32 = 20;
const INDEX: u32 = 21;
const BYTE: u32 = 22;
const SHORT: u32 = 23;
const LIMIT: u32 = 24;
const REVERSE: u32 = 25;
const PACKED_BGR: u32 = 26;
const BYTE_LIMIT: u32 = 27;

pub(super) fn filter<R: Read + Seek>(
    class: u32,
    image: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    rectangle::get(class, 0, 0, c);
    c.push(W::LocalSet(LUT));
    for (slot, name) in [(COUNT, "getNumComponents"), (OFFSET, "getOffset")] {
        c.extend([
            W::LocalGet(LUT),
            W::Call(virtual_call(TABLE, name, "()I", l)?),
            W::LocalSet(slot),
        ]);
    }
    for (slot, ty) in [(BYTE, ByteLookupTable), (SHORT, ShortLookupTable)] {
        c.extend([
            W::LocalGet(LUT),
            W::RefTestNonNull(HeapType::Concrete(
                l.classes.load_builtin(Builtin::Desktop(ty)),
            )),
            W::LocalSet(slot),
        ]);
    }
    prepare(OP, image, l, c)?;
    c.extend([W::LocalGet(BANDS), W::LocalSet(LIMIT)]);
    if image {
        // A byte table with one or three rows preserves source alpha on
        // four-component images. RasterOp has no implicit alpha channel.
        c.extend([
            W::LocalGet(BANDS),
            W::I32Const(4),
            W::I32Eq,
            W::LocalGet(COUNT),
            W::I32Const(4),
            W::I32Ne,
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(BYTE),
            W::LocalGet(OFFSET),
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
            W::I32Const(3),
            W::LocalSet(LIMIT),
            W::Else,
            W::LocalGet(COUNT),
            W::I32Const(1),
            W::I32Ne,
        ]);
        reject(Builtin::IllegalArgumentException, l, c);
        c.extend([W::I32Const(2), W::LocalSet(LIMIT), W::End, W::End]);
        // The compatible component model uses increasing band offsets,
        // while BGR/ABGR sources have their samples in the opposite order.
        let kind = virtual_call(IMAGE, "getType", "()I", l)?;
        c.extend([
            W::LocalGet(1),
            W::Call(kind),
            W::I32Const(5),
            W::I32Sub,
            W::I32Const(2),
            W::I32LeU,
            W::LocalGet(2),
            W::Call(kind),
            W::I32Eqz,
            W::I32And,
            W::LocalGet(BYTE),
            W::I32And,
            W::LocalGet(OFFSET),
            W::I32Eqz,
            W::I32And,
            W::LocalSet(REVERSE),
        ]);
    }
    c.extend([
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Ne,
        W::LocalGet(COUNT),
        W::LocalGet(LIMIT),
        W::I32Ne,
        W::I32And,
    ]);
    reject(Builtin::IllegalArgumentException, l, c);
    c.extend([W::LocalGet(BYTE), W::If(BlockType::Empty)]);
    let bytes = l.classes.load("[B")?;
    let byte_table = l.classes.load("[[B")?;
    rectangle::get(
        l.classes.load_builtin(Builtin::Desktop(ByteLookupTable)),
        LUT,
        2,
        c,
    );
    c.extend([
        cast(byte_table),
        W::I32Const(0),
        W::ArrayGet(byte_table),
        W::LocalSet(ROW),
    ]);
    nonnull(ROW, l, c);
    c.extend([
        W::LocalGet(ROW),
        cast(bytes),
        W::ArrayLen,
        W::LocalSet(BYTE_LIMIT),
    ]);
    if !image {
        // On little-endian hosts OpenJDK's zero-offset raster fast path
        // indexes packed INT_RGB/ARGB tables in physical B,G,R,A order.
        rectangle::get(l.classes.load_builtin(RASTER), SRC, 2, c);
        c.extend([
            W::I32Const(1),
            W::I32Sub,
            W::I32Const(2),
            W::I32LeU,
            W::LocalGet(OFFSET),
            W::I32Eqz,
            W::I32And,
            W::LocalGet(COUNT),
            W::I32Const(3),
            W::I32GeU,
            W::I32And,
            W::LocalSet(PACKED_BGR),
        ]);
    }
    c.push(W::End);
    let ints = l.classes.load("[I")?;
    c.extend([
        W::LocalGet(BANDS),
        W::ArrayNewDefault(ints),
        W::LocalSet(OUTPUT),
    ]);
    begin(Y, HEIGHT, c);
    begin(X, WIDTH, c);
    pixel_coords(SRC, SX, SY, X, Y, c);
    c.extend([
        W::LocalGet(INPUT),
        W::Call(virtual_call(RASTER, "getPixel", "(II[I)[I", l)?),
        W::LocalSet(INPUT),
        W::LocalGet(BYTE),
        W::LocalGet(SHORT),
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    begin(BAND, BANDS, c);
    c.extend([
        W::LocalGet(OUTPUT),
        cast(ints),
        W::LocalGet(BANDS),
        W::I32Const(1),
        W::I32Sub,
        W::LocalGet(BAND),
        W::I32Sub,
        W::LocalGet(BAND),
        W::LocalGet(REVERSE),
        W::Select,
        W::LocalGet(BAND),
        W::LocalGet(LIMIT),
        W::I32LtU,
        W::If(BlockType::Result(INT)),
        W::LocalGet(INPUT),
        cast(ints),
        W::LocalGet(BAND),
        W::ArrayGet(ints),
        W::LocalGet(OFFSET),
        W::I32Sub,
        W::LocalSet(INDEX),
        W::LocalGet(BYTE),
        W::If(BlockType::Result(INT)),
    ]);
    sample(false, l, c)?;
    c.push(W::Else);
    sample(true, l, c)?;
    c.extend([
        W::End,
        W::Else,
        W::LocalGet(LIMIT),
        W::I32Const(3),
        W::I32Eq,
        W::If(BlockType::Result(INT)),
        W::LocalGet(INPUT),
        cast(ints),
        W::LocalGet(BAND),
        W::ArrayGet(ints),
        W::Else,
        W::I32Const(0),
        W::End,
        W::End,
        W::ArraySet(ints),
    ]);
    end(BAND, c);
    c.extend([
        W::Else,
        W::LocalGet(LUT),
        W::LocalGet(INPUT),
        W::LocalGet(INPUT),
        W::Call(virtual_call(TABLE, "lookupPixel", "([I[I)[I", l)?),
        W::Drop,
        W::LocalGet(INPUT),
        W::LocalSet(OUTPUT),
        W::End,
    ]);
    pixel_coords(DST, DX, DY, X, Y, c);
    c.extend([
        W::LocalGet(OUTPUT),
        W::Call(virtual_call(WRITABLE, "setPixel", "(II[I)V", l)?),
    ]);
    end(X, c);
    end(Y, c);
    c.push(W::LocalGet(2));
    let mut locals = vec![PAYLOAD; 6];
    locals.extend([INT; 19]);
    Ok(locals)
}

fn sample<R: Read + Seek>(short: bool, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let (owner, row, table) = if short {
        (ShortLookupTable, "[S", "[[S")
    } else {
        (ByteLookupTable, "[B", "[[B")
    };
    let owner = l.classes.load_builtin(Builtin::Desktop(owner));
    let row = l.classes.load(row)?;
    let table = l.classes.load(table)?;
    rectangle::get(owner, LUT, 2, c);
    c.extend([
        cast(table),
        W::I32Const(0),
        W::I32Const(2),
        W::LocalGet(BAND),
        W::I32Sub,
        W::LocalGet(BAND),
        W::LocalGet(PACKED_BGR),
        W::LocalGet(BAND),
        W::I32Const(3),
        W::I32LtU,
        W::I32And,
        W::Select,
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Eq,
        W::Select,
        W::ArrayGet(table),
        W::LocalSet(ROW),
    ]);
    nonnull(ROW, l, c);
    c.extend([
        W::LocalGet(INDEX),
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(INDEX),
    ]);
    if short {
        c.push(W::I32Const(65535));
    } else {
        c.push(W::LocalGet(BYTE_LIMIT));
    }
    c.extend([W::I32GtS, W::I32Or]);
    reject(Builtin::IllegalArgumentException, l, c);
    c.extend([
        W::LocalGet(INDEX),
        W::LocalGet(ROW),
        cast(row),
        W::ArrayLen,
        W::I32GeU,
    ]);
    reject(Builtin::ArrayIndexOutOfBoundsException, l, c);
    c.extend([
        W::LocalGet(ROW),
        cast(row),
        W::LocalGet(INDEX),
        W::ArrayGetS(row),
    ]);
    Ok(())
}
