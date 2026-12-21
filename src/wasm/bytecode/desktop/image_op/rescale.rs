//! Rescale samples in their native bands, including packed sub-byte channels.
use super::*;

fn min_length(a: u32, b: u32, ty: u32, c: &mut Vec<W<'static>>) {
    for slot in [a, b, a, b] {
        c.extend([W::LocalGet(slot), cast(ty), W::ArrayLen]);
    }
    c.extend([W::I32LtU, W::Select]);
}

fn copy(src: u32, len: u32, ty: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::I32Const(0),
        W::LocalGet(src),
        cast(ty),
        W::I32Const(0),
        W::LocalGet(len),
        W::ArrayCopy {
            array_type_index_dst: ty,
            array_type_index_src: ty,
        },
    ]);
}

pub(super) fn init<R: Read + Seek>(
    class: u32,
    arrays: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let f = l.classes.load("[F")?;
    if arrays {
        nonnull(1, l, c);
        nonnull(2, l, c);
        min_length(1, 2, f, c);
        c.push(W::LocalSet(4));
    }
    for (field_index, param) in [(0, 1), (2, 2), (RENDERING, 3)] {
        c.extend([W::LocalGet(0), cast(class)]);
        if param == 3 {
            c.push(W::LocalGet(param));
        } else if arrays {
            c.extend([
                W::LocalGet(4),
                W::ArrayNewDefault(f),
                W::LocalTee(5),
                cast(f),
            ]);
            copy(param, 4, f, c);
            c.push(W::LocalGet(5));
        } else {
            c.extend([
                W::LocalGet(param),
                W::ArrayNewFixed {
                    array_type_index: f,
                    array_size: 1,
                },
            ]);
        }
        c.push(W::StructSet {
            struct_type_index: class,
            field_index,
        });
    }
    Ok(if arrays { vec![INT, PAYLOAD] } else { vec![] })
}

pub(super) fn factors<R: Read + Seek>(
    class: u32,
    field: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let f = l.classes.load("[F")?;
    rectangle::get(class, 0, field, c);
    c.extend([
        W::LocalSet(2),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        cast(f),
        W::ArrayLen,
        W::ArrayNewDefault(f),
        W::LocalSet(1),
        W::End,
    ]);
    min_length(1, 2, f, c);
    c.extend([W::LocalSet(3), W::LocalGet(1), cast(f)]);
    copy(2, 3, f, c);
    c.push(W::LocalGet(1));
    Ok(vec![PAYLOAD, INT])
}

pub(super) fn filter<R: Read + Seek>(
    class: u32,
    image: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SCALES: u32 = 5;
    const OFFSETS: u32 = 7;
    const SIZES: u32 = 8;
    const LIMIT: u32 = 20;
    const VALUE: u32 = 21;
    const MAX: u32 = 22;
    const INDEX: u32 = 23;
    let f = l.classes.load("[F")?;
    let ints = l.classes.load("[I")?;
    nonnull(1, l, c);
    for (field, slot) in [(0, SCALES), (2, OFFSETS)] {
        rectangle::get(class, 0, field, c);
        c.push(W::LocalSet(slot));
    }
    c.extend([
        W::LocalGet(SCALES),
        cast(f),
        W::ArrayLen,
        W::LocalSet(COUNT),
    ]);
    prepare(Builtin::Desktop(RescaleOp), image, l, c)?;
    c.extend([
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Ne,
        W::LocalGet(COUNT),
        W::LocalGet(BANDS),
        W::I32Ne,
        W::I32And,
    ]);
    if image {
        c.extend([
            W::LocalGet(COUNT),
            W::LocalGet(1),
            W::Call(virtual_call(IMAGE, "getColorModel", GET_MODEL, l)?),
            W::Call(virtual_call(MODEL, "getNumColorComponents", "()I", l)?),
            W::I32Ne,
            W::I32And,
        ]);
    }
    reject(Builtin::IllegalArgumentException, l, c);
    // A fourth sample is copied unchanged unless explicitly scaled.
    c.extend([
        W::I32Const(3),
        W::LocalGet(BANDS),
        W::LocalGet(BANDS),
        W::I32Const(4),
        W::I32Eq,
        W::LocalGet(COUNT),
        W::I32Const(4),
        W::I32Ne,
        W::I32And,
        W::Select,
        W::LocalSet(LIMIT),
        W::LocalGet(DST),
        W::Call(virtual_call(
            RASTER,
            "getSampleModel",
            "()Ljava/awt/image/SampleModel;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Desktop(SampleModel),
            "getSampleSize",
            "()[I",
            l,
        )?),
        W::LocalSet(SIZES),
    ]);
    begin(Y, HEIGHT, c);
    begin(X, WIDTH, c);
    pixel_coords(SRC, SX, SY, X, Y, c);
    c.extend([
        W::LocalGet(INPUT),
        W::Call(virtual_call(RASTER, "getPixel", "(II[I)[I", l)?),
        W::LocalSet(INPUT),
    ]);
    begin(BAND, LIMIT, c);
    c.extend([
        W::I32Const(0),
        W::LocalGet(BAND),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Eq,
        W::Select,
        W::LocalSet(INDEX),
        W::LocalGet(INPUT),
        cast(ints),
        W::LocalGet(BAND),
        W::ArrayGet(ints),
        W::F32ConvertI32S,
        W::LocalGet(SCALES),
        cast(f),
        W::LocalGet(INDEX),
        W::ArrayGet(f),
        W::F32Mul,
        W::LocalGet(OFFSETS),
        cast(f),
        W::LocalGet(INDEX),
        W::ArrayGet(f),
        W::F32Add,
        W::I32TruncSatF32S,
        W::LocalSet(VALUE),
        W::I32Const(1),
        W::LocalGet(SIZES),
        cast(ints),
        W::LocalGet(BAND),
        W::ArrayGet(ints),
        W::I32Shl,
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(MAX),
        W::LocalGet(INPUT),
        cast(ints),
        W::LocalGet(BAND),
        W::I32Const(0),
        W::LocalGet(MAX),
        W::LocalGet(VALUE),
        W::LocalGet(VALUE),
        W::LocalGet(MAX),
        W::I32GtS,
        W::Select,
        W::LocalGet(VALUE),
        W::I32Const(0),
        W::I32LtS,
        W::Select,
        W::ArraySet(ints),
    ]);
    end(BAND, c);
    pixel_coords(DST, DX, DY, X, Y, c);
    c.extend([
        W::LocalGet(INPUT),
        W::Call(virtual_call(WRITABLE, "setPixel", "(II[I)V", l)?),
    ]);
    end(X, c);
    end(Y, c);
    c.push(W::LocalGet(2));
    let mut locals = vec![PAYLOAD; 6];
    locals.resize((INDEX - 2) as usize, INT);
    Ok(locals)
}
