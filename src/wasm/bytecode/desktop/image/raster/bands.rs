//! An optional private int[] maps logical bands to the original storage.
//! Compose it when a child is created so nested views need only one lookup.
use super::*;
use crate::wasm::bytecode::documents::{cast, nonnull, throw};
use crate::wasm::bytecode::link::NULL_REF;

pub(super) const MAP: u32 = 4;
const SM: Builtin = Builtin::Desktop(SampleModel);
const INT: ValType = ValType::I32;

pub(super) fn mapping<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let raster = l.classes.load_builtin(Builtin::Desktop(Raster));
    if class == raster || class == l.classes.load_builtin(Builtin::Desktop(WritableRaster)) {
        read(class, model::MODEL, c);
        c.extend([
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
        ]);
        read(class, model::MODEL, c);
        let sm = l.classes.load_builtin(SM);
        c.extend([
            cast(sm),
            W::StructGet {
                struct_type_index: sm,
                field_index: MAP,
            },
            W::End,
        ]);
    } else {
        read(class, MAP, c);
    }
}

pub(super) fn count<R: Read + Seek>(
    class: u32,
    kind: u32,
    elements: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    mapping(class, l, c);
    c.push(W::RefIsNull);
    if elements {
        // Packed data elements always transfer the entire storage cell.
        by_kind(
            kind,
            BlockType::Result(INT),
            FORMATS.map(|f| i32::from(model::model_type(f) != PixelInterleavedSampleModel)),
            c,
            emit_number,
        );
        c.push(W::I32Or);
    }
    c.push(W::If(BlockType::Result(INT)));
    by_kind(
        kind,
        BlockType::Result(INT),
        FORMATS.map(|f| if elements { f.elements } else { band_count(f) }),
        c,
        emit_number,
    );
    c.push(W::Else);
    mapping(class, l, c);
    c.extend([
        W::RefCastNonNull(wasm_encoder::RefType::ARRAYREF.heap_type),
        W::ArrayLen,
        W::End,
    ]);
}

pub(super) fn remap<R: Read + Seek>(
    class: u32,
    band: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let ints = l.classes.load("[I")?;
    mapping(class, l, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    mapping(class, l, c);
    c.extend([
        cast(ints),
        W::LocalGet(band),
        W::ArrayGet(ints),
        W::LocalSet(band),
        W::End,
    ]);
    Ok(())
}

// Project a freshly allocated metadata array (sizes, masks or offsets).
pub(super) fn project(class: u32, ints: u32, c: &mut Vec<W<'static>>) -> Vec<ValType> {
    read(class, MAP, c);
    c.extend([W::RefIsNull, W::BrIf(0), W::LocalSet(2)]);
    read(class, MAP, c);
    c.extend([
        cast(ints),
        W::ArrayLen,
        W::ArrayNewDefault(ints),
        W::LocalSet(3),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        cast(ints),
        W::LocalGet(4),
        W::LocalGet(2),
        cast(ints),
    ]);
    read(class, MAP, c);
    c.extend([
        cast(ints),
        W::LocalGet(4),
        W::ArrayGet(ints),
        W::ArrayGet(ints),
        W::ArraySet(ints),
        W::LocalGet(4),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(4),
        W::LocalGet(3),
        cast(ints),
        W::ArrayLen,
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::LocalGet(3),
        W::End,
    ]);
    vec![INT, PAYLOAD, PAYLOAD, INT]
}

pub(super) fn subset<R: Read + Seek>(
    owner: Class,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let extra = if matches!(owner, ComponentSampleModel | PixelInterleavedSampleModel) {
        banded::derive(owner, class, true, l.classes.load("[I")?, l, c)?
    } else {
        packed::derive(owner, class, true, l, c)?;
        vec![]
    };
    let ints = l.classes.load("[I")?;
    let sm = l.classes.load_builtin(SM);
    const LEN: u32 = 2;
    const COUNT: u32 = 3;
    const INDEX: u32 = 4;
    const BAND: u32 = 5;
    const OUT: u32 = 6;
    if owner == MultiPixelPackedSampleModel {
        c.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            cast(ints),
            W::ArrayLen,
            W::I32Const(1),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::Desktop(RasterFormatException), l, c);
        c.extend([W::End, W::End]);
    } else {
        nonnull(1, l, c);
        c.extend([
            W::LocalGet(1),
            cast(ints),
            W::ArrayLen,
            W::LocalTee(LEN),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IllegalArgumentException, l, c);
        c.extend([
            W::End,
            W::LocalGet(0),
            W::Call(virtual_call(SM, "getNumBands", "()I", l)?),
            W::LocalSet(COUNT),
        ]);
        if owner != PixelInterleavedSampleModel {
            c.extend([
                W::LocalGet(LEN),
                W::LocalGet(COUNT),
                W::I32GtU,
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::Desktop(RasterFormatException), l, c);
            c.push(W::End);
        }
        c.extend([
            W::LocalGet(LEN),
            W::ArrayNewDefault(ints),
            W::LocalSet(OUT),
            W::Loop(BlockType::Empty),
            W::LocalGet(1),
            cast(ints),
            W::LocalGet(INDEX),
            W::ArrayGet(ints),
            W::LocalTee(BAND),
            W::LocalGet(COUNT),
            W::I32GeU,
            W::If(BlockType::Empty),
        ]);
        throw_array_index(BAND, COUNT, l, c)?;
        c.push(W::End);
        remap(class, BAND, l, c)?;
        c.extend([
            W::LocalGet(OUT),
            cast(ints),
            W::LocalGet(INDEX),
            W::LocalGet(BAND),
            W::ArraySet(ints),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalTee(INDEX),
            W::LocalGet(LEN),
            W::I32LtU,
            W::BrIf(0),
            W::End,
        ]);
    }
    for field in [WIDTH, HEIGHT, KIND, model::CUSTOM] {
        read(sm, field, c);
    }
    c.push(W::LocalGet(OUT));
    model::construct(owner, l, c);
    Ok(vec![INT, INT, INT, INT, PAYLOAD]
        .into_iter()
        .chain(extra)
        .collect())
}

// For a compatible BGR/ABGR model the lowest byte offset becomes zero.
// Storage indices run in reverse order, so move the highest index to the end.
pub(super) fn compatible<R: Read + Seek>(
    owner: Class,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let extra = if matches!(owner, ComponentSampleModel | PixelInterleavedSampleModel) {
        banded::derive(owner, class, false, l.classes.load("[I")?, l, c)?
    } else {
        packed::derive(owner, class, false, l, c)?;
        vec![]
    };
    const OUT: u32 = 3;
    const INDEX: u32 = 4;
    const MAX: u32 = 5;
    const SHIFT: u32 = 6;
    let ints = l.classes.load("[I")?;
    c.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::I32LeS,
        W::LocalGet(2),
        W::I32Const(0),
        W::I32LeS,
        W::I32Or,
        W::LocalGet(1),
        W::I64ExtendI32S,
        W::LocalGet(2),
        W::I64ExtendI32S,
        W::I64Mul,
        W::I64Const(i32::MAX as i64),
        W::I64GeS,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(W::End);
    read(class, MAP, c);
    c.push(W::LocalSet(OUT));
    if owner == PixelInterleavedSampleModel {
        c.extend([
            W::Block(BlockType::Empty),
            W::LocalGet(OUT),
            W::RefIsNull,
            W::BrIf(0),
        ]);
        read(class, KIND, c);
        c.extend([
            W::I32Const(BYTE_BGR),
            W::I32Sub,
            W::I32Const(BYTE_ABGR_PRE - BYTE_BGR),
            W::I32GtU,
            W::BrIf(0),
        ]);
        read(class, model::CUSTOM, c);
        c.push(W::BrIf(0));
        for copy in [false, true] {
            if copy {
                read(class, KIND, c);
                c.extend([
                    W::I32Const(BYTE_BGR),
                    W::I32Ne,
                    W::I32Const(2),
                    W::I32Add,
                    W::LocalGet(MAX),
                    W::I32Sub,
                    W::LocalTee(SHIFT),
                    W::I32Eqz,
                    W::BrIf(0),
                    W::LocalGet(OUT),
                    cast(ints),
                    W::ArrayLen,
                    W::ArrayNewDefault(ints),
                    W::LocalSet(OUT),
                    W::I32Const(0),
                    W::LocalSet(INDEX),
                ]);
            }
            c.push(W::Loop(BlockType::Empty));
            if copy {
                c.extend([W::LocalGet(OUT), cast(ints), W::LocalGet(INDEX)]);
            }
            read(class, MAP, c);
            c.extend([cast(ints), W::LocalGet(INDEX), W::ArrayGet(ints)]);
            if copy {
                c.extend([W::LocalGet(SHIFT), W::I32Add, W::ArraySet(ints)]);
            } else {
                c.extend([
                    W::LocalTee(SHIFT),
                    W::LocalGet(MAX),
                    W::I32GtU,
                    W::If(BlockType::Empty),
                    W::LocalGet(SHIFT),
                    W::LocalSet(MAX),
                    W::End,
                ]);
            }
            c.extend([
                W::LocalGet(INDEX),
                W::I32Const(1),
                W::I32Add,
                W::LocalTee(INDEX),
                W::LocalGet(OUT),
                cast(ints),
                W::ArrayLen,
                W::I32LtU,
                W::BrIf(0),
                W::End,
            ]);
        }
        c.push(W::End);
    }
    c.extend([W::LocalGet(1), W::LocalGet(2)]);
    read(class, KIND, c);
    read(class, model::CUSTOM, c);
    c.push(W::LocalGet(OUT));
    model::construct(owner, l, c);
    Ok(vec![PAYLOAD, INT, INT, INT]
        .into_iter()
        .chain(extra)
        .collect())
}
