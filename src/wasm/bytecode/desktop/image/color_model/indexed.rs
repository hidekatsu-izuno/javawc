//! Indexed images carry the original samples in the raster. Only a custom
//! IndexColorModel needs a separate table. Standard palettes stay implicit.
use super::*;
use crate::wasm::archive_runtime::image_storage::{
    PALETTE_GRAY, PALETTE_START, PALETTE_TRANSPARENCY, PALETTE_TRANSPARENT,
};

const TABLE: u32 = 1;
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
        W::LocalGet(table),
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
        W::BrIf(2),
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
