//! Indexed images carry the original samples in the raster. Only a custom
//! IndexColorModel needs a separate table. Standard palettes stay implicit.
use super::*;
use crate::wasm::archive_runtime::image_storage::{
    PALETTE_GRAY, PALETTE_START, PALETTE_TRANSPARENCY, PALETTE_TRANSPARENT,
};

pub(in crate::wasm::bytecode::desktop::image) const TABLE: u32 = 7;
const MODEL_TYPE: Builtin = Builtin::Desktop(IndexColorModel);
const INT: ValType = ValType::I32;

pub(in crate::wasm::bytecode::desktop) fn from_table<R: Read + Seek>(
    kind: u32,
    table: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        W::LocalGet(table),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::Else,
        W::LocalGet(kind),
    ]);
    base::defaults(c);
    c.extend([
        W::LocalGet(table),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::StructNew(l.builtin_instance(MODEL_TYPE)),
        W::End,
    ]);
}

// Leave an int[] or null on the stack. Called with a BufferedImage in local 0.
pub(in crate::wasm::bytecode::desktop) fn image_table<R: Read + Seek>(
    image: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let indexed = l.builtin_instance(MODEL_TYPE);
    let array = l.classes.load("[I")?;
    read(image, MODEL, c);
    l.type_test(indexed, c);
    c.push(W::If(BlockType::Result(PAYLOAD)));
    read(image, MODEL, c);
    c.extend([
        W::RefCastNonNull(HeapType::Concrete(indexed)),
        W::StructGet {
            struct_type_index: indexed,
            field_index: TABLE,
        },
        W::Else,
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::End,
        W::RefCastNullable(HeapType::Concrete(array)),
    ]);
    Ok(())
}

fn entry(table: u32, array: u32, i: i32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(table),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::I32Const(i),
        W::ArrayGet(array),
    ]);
}

pub(super) fn property<R: Read + Seek>(
    op: Method,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let indexed = l.builtin_instance(MODEL_TYPE);
    let array = l.classes.load("[I")?;
    c.push(W::LocalGet(0));
    l.type_test(indexed, c);
    c.push(W::If(BlockType::Empty));
    read(indexed, TABLE, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    read(indexed, TABLE, c);
    c.extend([
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::I32Const(if matches!(op, Method::TransparentPixel) {
            PALETTE_TRANSPARENT
        } else {
            PALETTE_TRANSPARENCY
        }),
        W::ArrayGet(array),
    ]);
    if !matches!(op, Method::TransparentPixel | Method::Transparency) {
        c.extend([W::I32Const(1), W::I32GtU]);
        match op {
            Method::Alpha => (),
            Method::Components(false) => c.extend([W::I32Const(3), W::I32Add]),
            Method::ComponentSizes(false) => c.extend([
                W::I32Const(3),
                W::I32Add,
                W::LocalSet(1),
                W::I32Const(8),
                W::LocalGet(1),
                W::ArrayNew(array),
            ]),
            Method::ComponentSizes(true) => {
                // Use the same component count for bounds checks and for
                // getComponentSize() on images with a transparent palette.
                const COUNT: u32 = 3; // indexed_value
                c.extend([
                    W::I32Const(3),
                    W::I32Add,
                    W::LocalTee(COUNT),
                    W::LocalGet(1),
                    W::I32LeU,
                    W::If(BlockType::Empty),
                ]);
                throw_array_index(1, COUNT, l, c)?;
                c.extend([W::End, W::I32Const(8)]);
            }
            _ => unreachable!(),
        }
    }
    c.extend([W::Return, W::End, W::End]);
    Ok(())
}

pub(super) fn map_size(class: u32, c: &mut Vec<W<'static>>) {
    read(class, TABLE, c);
    c.extend([W::RefIsNull, W::If(BlockType::Result(INT))]);
}

pub(super) fn end_size(class: u32, c: &mut Vec<W<'static>>) {
    c.push(W::Else);
    read(class, TABLE, c);
    c.extend([
        W::RefCastNonNull(HeapType::Abstract {
            shared: false,
            ty: wasm_encoder::AbstractHeapType::Array,
        }),
        W::ArrayLen,
        W::I32Const(PALETTE_START),
        W::I32Sub,
        W::End,
    ]);
}

// Arguments are the sample or ARGB value, storage kind and color model.
// Return early for a custom model. The existing arithmetic handles the rest.
pub(in crate::wasm::bytecode::desktop::image) fn convert<R: Read + Seek>(
    write: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const COLORS: u32 = 3;
    const LIMIT: u32 = 4;
    const I: u32 = 5;
    const RGB: u32 = 6;
    const DIST: u32 = 7;
    const BEST: u32 = 8;
    const NEAREST: u32 = 9;
    const DELTA: u32 = 10;
    const ALPHA: u32 = 11;
    let array = l.classes.load("[I")?;
    let indexed = l.builtin_instance(MODEL_TYPE);
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(2),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    read_at(indexed, 2, TABLE, c);
    c.extend([
        W::LocalTee(COLORS),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(COLORS),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::ArrayLen,
        W::I32Const(PALETTE_START),
        W::I32Sub,
        W::LocalSet(LIMIT),
    ]);
    if !write {
        c.extend([
            W::LocalGet(0),
            W::LocalGet(LIMIT),
            W::I32GeU,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
            W::LocalGet(COLORS),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::LocalGet(0),
            W::I32Const(PALETTE_START),
            W::I32Add,
            W::ArrayGet(array),
            W::Return,
            W::End,
        ]);
        palette::decode(c);
        return Ok(vec![PAYLOAD, INT]);
    }
    entry(COLORS, array, PALETTE_TRANSPARENCY, c);
    c.extend([W::I32Const(1), W::I32GtU, W::LocalSet(ALPHA)]);
    entry(COLORS, array, PALETTE_TRANSPARENT, c);
    c.extend([
        W::LocalTee(I),
        W::I32Const(0),
        W::I32GeS,
        W::LocalGet(0),
        W::I32Const(24),
        W::I32ShrU,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(I),
        W::Return,
        W::End,
    ]);
    entry(COLORS, array, PALETTE_GRAY, c);
    c.push(W::If(BlockType::Empty));
    palette::luminance(c);
    c.extend([
        W::I32Const(0x010101),
        W::I32Mul,
        W::LocalSet(0),
        W::End,
        W::I32Const(0),
        W::LocalSet(I),
        W::I32Const(i32::MAX),
        W::LocalSet(BEST),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(LIMIT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(COLORS),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::LocalGet(I),
        W::I32Const(PALETTE_START),
        W::I32Add,
        W::ArrayGet(array),
        W::LocalSet(RGB),
        W::Block(BlockType::Empty),
        W::LocalGet(RGB),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(I),
        W::Call(virtual_call(MODEL_TYPE, "isValid", "(I)Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::End,
        W::I32Const(0),
    ]);
    for shift in [16, 8, 0, 24] {
        channel(0, shift, c);
        channel(RGB, shift, c);
        c.extend([W::I32Sub, W::LocalTee(DELTA), W::LocalGet(DELTA), W::I32Mul]);
        if shift == 24 {
            c.extend([W::LocalGet(ALPHA), W::I32Mul]);
        }
        c.push(W::I32Add);
    }
    c.extend([
        W::LocalTee(DIST),
        W::LocalGet(BEST),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(I),
        W::LocalSet(NEAREST),
        W::LocalGet(DIST),
        W::LocalTee(BEST),
        W::I32Eqz,
        W::BrIf(3),
        W::End,
        W::End,
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(I),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(NEAREST),
        W::Return,
        W::End,
    ]);
    palette::encode(c);
    let mut locals = vec![PAYLOAD];
    locals.extend([INT; 8]);
    Ok(locals)
}

// Explicit palette constructors can declare depths between the usual
// packed raster widths. A zero depth inherits the image storage format.
pub(super) use base::{PIXEL_BITS as DEPTH, TRANSFER};
const VALID: u32 = 8;
const BIG: Builtin = Builtin::Crypto(crate::wasm::bytecode::crypto::Class::BigInteger);

#[derive(Clone, Copy, PartialEq)]
pub(in crate::wasm::bytecode) enum Channels {
    Rgb,
    Transparent,
    Alpha,
    Bytes(bool),
    Packed,
    Masked,
}

pub(super) fn depth<R: Read + Seek>(transfer: bool, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    use W::*;
    let indexed = l.builtin_instance(MODEL_TYPE);
    c.push(LocalGet(0));
    l.type_test(indexed, c);
    c.push(If(BlockType::Empty));
    read(indexed, DEPTH, c);
    c.push(If(BlockType::Empty));
    read(indexed, if transfer { TRANSFER } else { DEPTH }, c);
    c.extend([Return, End, End]);
}

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    mode: Channels,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::documents::{cast, nonnull, throw};
    use W::*;
    const E: BlockType = BlockType::Empty;
    const COLORS: u32 = 8;
    const INDEX: u32 = 9;
    const RGB: u32 = 10;
    const ALPHA: u32 = 11;
    const TRANSPARENT: u32 = 12;
    const TRANSPARENCY: u32 = 13;
    const GRAY: u32 = 14;
    const LEN: u32 = 15;
    let ints = l.classes.load("[I")?;
    let bytes = l.classes.load("[B")?;
    c.extend([
        LocalGet(1),
        I32Const(1),
        I32Sub,
        I32Const(16),
        I32GeU,
        LocalGet(2),
        I32Const(0),
        I32LeS,
        I32Or,
        If(E),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(End);
    let planes = matches!(
        mode,
        Channels::Rgb | Channels::Alpha | Channels::Transparent
    );
    let transfer = match mode {
        Channels::Packed => vec![LocalGet(7)],
        Channels::Masked => vec![LocalGet(5)],
        _ => vec![LocalGet(1), I32Const(8), I32GtU],
    };
    c.extend(transfer.clone());
    c.extend([I32Const(1), I32GtU, If(E)]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(End);
    write(class, TRANSFER, transfer, c);
    if planes {
        // Validate before allocating the packed copy. An absent alpha plane
        // means opaque colors, including the explicit null overload.
        for plane in 3..=if mode == Channels::Alpha { 6 } else { 5 } {
            if plane == 6 {
                c.extend([LocalGet(6), RefIsNull, I32Eqz, If(E)])
            } else {
                nonnull(plane, l, c)
            }
            c.extend([
                LocalGet(plane),
                cast(bytes),
                ArrayLen,
                LocalTee(LEN),
                LocalGet(2),
                I32LtU,
                If(E),
            ]);
            throw_array_index(LEN, LEN, l, c)?;
            c.push(End);
            if plane == 6 {
                c.push(End)
            }
        }
    } else if mode != Channels::Masked {
        nonnull(3, l, c);
        let bytes_mode = matches!(mode, Channels::Bytes(_));
        c.extend([
            LocalGet(4),
            I32Const(0),
            I32LtS,
            LocalGet(4),
            I64ExtendI32U,
            LocalGet(2),
            I64ExtendI32U,
        ]);
        if bytes_mode {
            c.extend([LocalGet(5), I32Const(3), I32Add, I64ExtendI32U, I64Mul]);
        }
        c.extend([
            I64Add,
            LocalGet(3),
            cast(if bytes_mode { bytes } else { ints }),
            ArrayLen,
            I64ExtendI32U,
            I64GtU,
            I32Or,
            If(E),
        ]);
        throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
        c.push(End);
    }
    const MASK: u32 = 16;
    if mode == Channels::Masked {
        // Fetch the signed big-endian representation once, instead of
        // crossing into the host to read each individual palette bit.
        c.extend([
            LocalGet(6),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(6),
            Call(virtual_call(BIG, "toByteArray", "()[B", l)?),
            LocalTee(MASK),
            cast(bytes),
            ArrayLen,
            LocalSet(LEN),
            End,
        ]);
    }
    c.extend([
        LocalGet(2),
        I32Const(PALETTE_START),
        I32Add,
        ArrayNewDefault(ints),
        LocalSet(COLORS),
        I32Const(-1),
        LocalSet(TRANSPARENT),
        I32Const(1),
        LocalSet(TRANSPARENCY),
        I32Const(1),
        LocalSet(GRAY),
        Loop(E),
    ]);
    if mode == Channels::Masked {
        // Invalid entries are holes. Do not read a palette word or let
        // the zero-filled entry affect transparency or gray detection.
        c.extend([
            Block(E),
            LocalGet(6),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(INDEX),
            I32Const(3),
            I32ShrU,
            LocalGet(LEN),
            I32GeU,
            If(BlockType::Result(INT)),
            // Extend the sign for indices above the encoded magnitude.
            LocalGet(MASK),
            cast(bytes),
            I32Const(0),
            ArrayGetS(bytes),
            I32Const(0),
            I32LtS,
            Else,
            LocalGet(MASK),
            cast(bytes),
            LocalGet(LEN),
            I32Const(1),
            I32Sub,
            LocalGet(INDEX),
            I32Const(3),
            I32ShrU,
            I32Sub,
            ArrayGetU(bytes),
            I32Const(1),
            LocalGet(INDEX),
            I32Const(7),
            I32And,
            I32Shl,
            I32And,
            End,
            I32Eqz,
            If(E),
        ]);
        write(class, VALID, [LocalGet(6)], c);
        c.extend([Br(2), End, End]);
        nonnull(3, l, c);
        c.extend([
            LocalGet(4),
            LocalGet(3),
            cast(ints),
            ArrayLen,
            I32GeU,
            If(E),
        ]);
        throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
        c.push(End);
    }
    if planes {
        for (plane, shift) in [(3, 16), (4, 8), (5, 0)] {
            c.extend([
                LocalGet(plane),
                cast(bytes),
                LocalGet(INDEX),
                ArrayGetU(bytes),
                I32Const(shift),
                I32Shl,
            ]);
            if plane != 3 {
                c.push(I32Or)
            }
        }
    } else if matches!(mode, Channels::Bytes(_)) {
        for shift in [16, 8, 0] {
            c.extend([
                LocalGet(3),
                cast(bytes),
                LocalGet(4),
                ArrayGetU(bytes),
                I32Const(shift),
                I32Shl,
            ]);
            if shift != 16 {
                c.push(I32Or);
            }
            c.extend([LocalGet(4), I32Const(1), I32Add, LocalSet(4)]);
        }
    } else {
        c.extend([
            LocalGet(3),
            cast(ints),
            LocalGet(4),
            ArrayGet(ints),
            LocalTee(ALPHA),
            I32Const(0xffffff),
            I32And,
        ]);
    }
    c.extend([
        LocalTee(RGB),
        LocalGet(RGB),
        I32Const(255),
        I32And,
        I32Const(0x010101),
        I32Mul,
        I32Eq,
        LocalGet(GRAY),
        I32And,
        LocalSet(GRAY),
    ]);
    match mode {
        Channels::Bytes(_) => c.extend([
            LocalGet(5),
            If(BlockType::Result(INT)),
            LocalGet(3),
            cast(bytes),
            LocalGet(4),
            ArrayGetU(bytes),
            LocalGet(4),
            I32Const(1),
            I32Add,
            LocalSet(4),
            Else,
            I32Const(255),
            End,
        ]),
        Channels::Packed | Channels::Masked => {
            c.extend([LocalGet(ALPHA), I32Const(24), I32ShrU]);
            if mode == Channels::Packed {
                c.extend([I32Const(255), LocalGet(5), Select]);
            }
        }
        Channels::Rgb => c.push(I32Const(255)),
        Channels::Transparent => c.extend([
            I32Const(0),
            I32Const(255),
            LocalGet(INDEX),
            LocalGet(6),
            I32Eq,
            Select,
        ]),
        Channels::Alpha => c.extend([
            LocalGet(6),
            RefIsNull,
            If(BlockType::Result(INT)),
            I32Const(255),
            Else,
            LocalGet(6),
            cast(bytes),
            LocalGet(INDEX),
            ArrayGetU(bytes),
            End,
        ]),
    }
    c.extend([
        LocalTee(ALPHA),
        I32Const(255),
        I32Ne,
        If(E),
        I32Const(0),
        LocalSet(GRAY),
        LocalGet(ALPHA),
        I32Eqz,
        If(E),
        LocalGet(TRANSPARENT),
        I32Const(-1),
        I32Eq,
        If(E),
        LocalGet(INDEX),
        LocalSet(TRANSPARENT),
        End,
        LocalGet(TRANSPARENCY),
        I32Const(1),
        I32Eq,
        If(E),
        I32Const(2),
        LocalSet(TRANSPARENCY),
        End,
        Else,
        I32Const(3),
        LocalSet(TRANSPARENCY),
        End,
        End,
        LocalGet(COLORS),
        cast(ints),
        LocalGet(INDEX),
        I32Const(PALETTE_START),
        I32Add,
        LocalGet(ALPHA),
        I32Const(24),
        I32Shl,
        LocalGet(RGB),
        I32Or,
        ArraySet(ints),
    ]);
    if mode == Channels::Masked {
        c.push(End);
    }
    if matches!(mode, Channels::Masked | Channels::Packed) {
        c.extend([LocalGet(4), I32Const(1), I32Add, LocalSet(4)]);
    }
    c.extend([
        LocalGet(INDEX),
        I32Const(1),
        I32Add,
        LocalTee(INDEX),
        LocalGet(2),
        I32LtU,
        BrIf(0),
        End,
    ]);
    if matches!(mode, Channels::Bytes(true) | Channels::Packed) {
        c.extend([
            LocalGet(6),
            LocalGet(2),
            I32LtU,
            If(E),
            LocalGet(6),
            LocalSet(TRANSPARENT),
            I32Const(0),
            LocalSet(GRAY),
            LocalGet(TRANSPARENCY),
            I32Const(1),
            I32Eq,
            If(E),
            I32Const(2),
            LocalSet(TRANSPARENCY),
            End,
        ]);
        for _ in 0..2 {
            c.extend([
                LocalGet(COLORS),
                cast(ints),
                LocalGet(6),
                I32Const(PALETTE_START),
                I32Add,
            ]);
        }
        c.extend([
            ArrayGet(ints),
            I32Const(0xffffff),
            I32And,
            ArraySet(ints),
            End,
        ]);
    }
    for (index, local) in [
        (PALETTE_TRANSPARENCY, TRANSPARENCY),
        (PALETTE_TRANSPARENT, TRANSPARENT),
        (PALETTE_GRAY, GRAY),
    ] {
        c.extend([
            LocalGet(COLORS),
            cast(ints),
            I32Const(index),
            LocalGet(local),
            ArraySet(ints),
        ]);
    }
    let mut kind = vec![I32Const(palette::INDEXED)];
    for (bits, format) in [
        (1, palette::BINARY),
        (2, palette::GRAY2),
        (4, palette::GRAY4),
    ] {
        kind.extend([I32Const(format), LocalGet(1), I32Const(bits), I32Ne, Select]);
    }
    write(class, FORMAT, kind, c);
    write(class, TABLE, [LocalGet(COLORS)], c);
    write(class, DEPTH, [LocalGet(1)], c);
    let mut locals = vec![
        INT;
        match mode {
            Channels::Rgb | Channels::Bytes(false) => 2,
            Channels::Packed => 0,
            _ => 1,
        }
    ];
    locals.push(PAYLOAD);
    locals.extend([INT; 7]);
    if mode == Channels::Masked {
        locals.push(PAYLOAD);
    }
    Ok(locals)
}

pub(super) fn explicit_rgb<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use W::*;
    // IndexColorModel rounds 3-bit indices to a nibble and 5..7 to a byte.
    read(class, DEPTH, c);
    c.extend([
        LocalTee(2),
        If(BlockType::Empty),
        LocalGet(2),
        I32Const(3),
        I32Eq,
        If(BlockType::Empty),
        I32Const(4),
        LocalSet(2),
        End,
        LocalGet(2),
        I32Const(5),
        I32Sub,
        I32Const(3),
        I32LtU,
        If(BlockType::Empty),
        I32Const(8),
        LocalSet(2),
        End,
        LocalGet(1),
        I32Const(1),
        LocalGet(2),
        I32Shl,
        I32Const(1),
        I32Sub,
        I32And,
    ]);
    read(class, FORMAT, c);
    c.extend([
        LocalGet(0),
        Call(static_call(
            class,
            gray::CONVERSIONS,
            palette::READ,
            PALETTE_CONVERT,
            l,
        )?),
        Return,
        End,
    ]);
    Ok(())
}

pub(super) fn valid<R: Read + Seek>(
    class: u32,
    pixel: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use W::*;
    if pixel {
        c.push(LocalGet(1));
        super::map_size(class, c);
        c.extend([I32GeU, If(BlockType::Empty), I32Const(0), Return, End]);
    }
    read(class, VALID, c);
    c.push(RefIsNull);
    if pixel {
        c.extend([If(BlockType::Result(INT)), I32Const(1), Else]);
        read(class, VALID, c);
        c.extend([
            LocalGet(1),
            Call(virtual_call(BIG, "testBit", "(I)Z", l)?),
            End,
        ]);
    }
    Ok(())
}

pub(super) fn mask<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use W::*;
    read(class, VALID, c);
    c.extend([RefIsNull, If(BlockType::Result(PAYLOAD))]);
    let value = static_call(class, BIG, "valueOf", "(J)Ljava/math/BigInteger;", l)?;
    c.extend([I64Const(1), Call(value)]);
    super::map_size(class, c);
    c.extend([
        Call(virtual_call(
            BIG,
            "shiftLeft",
            "(I)Ljava/math/BigInteger;",
            l,
        )?),
        I64Const(1),
        Call(value),
        Call(virtual_call(
            BIG,
            "subtract",
            "(Ljava/math/BigInteger;)Ljava/math/BigInteger;",
            l,
        )?),
        Else,
    ]);
    read(class, VALID, c);
    c.push(End);
    Ok(())
}
