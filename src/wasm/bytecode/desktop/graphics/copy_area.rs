//! Copy in device coordinates. Walk backwards along each positive displacement
//! so even overlapping rectangles need no temporary image.
use super::*;
use crate::wasm::bytecode::documents::field;
use W::*;

const TARGET_IMAGE: u32 = 7;
const MATRIX: u32 = 8;
const FIRST_X: u32 = 9;
const X_STEP: u32 = 10;
const Y_STEP: u32 = 11;
const SCALED: u32 = 12;
const A: u32 = 13;
const B: u32 = 14;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let src = Builtin::Desktop(BufferedImage);
    let image = l.classes.load_builtin(src);
    let matrix = l.classes.load_builtin(Builtin::Desktop(AffineTransform));
    let read = virtual_call(src, "getRGB", "(II)I", l)?;
    let draw = static_call(
        class,
        image::GRAPHICS_OPERATIONS,
        image::DRAW_RECTANGLE,
        image::RECTANGLE_ARGS,
        l,
    )?;
    get(class, TARGET, c);
    c.extend([
        LocalTee(TARGET_IMAGE),
        RefIsNull,
        LocalGet(3),
        I32Const(0),
        I32LeS,
        I32Or,
        LocalGet(4),
        I32Const(0),
        I32LeS,
        I32Or,
        If(BlockType::Empty),
        Return,
        End,
    ]);
    // Only translation and positive axis-aligned scaling are supported by
    // SunGraphics2D. A reflection or half turn also has zero off-diagonals.
    let kind = virtual_call(Builtin::Desktop(AffineTransform), "getType", "()I", l)?;
    get(class, TRANSFORM, c);
    c.extend([
        LocalTee(MATRIX),
        Call(kind),
        I32Const(!1),
        I32And,
        LocalTee(SCALED),
        I32Const(!6),
        I32And,
        If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::InternalError),
        literal("transformed copyArea not implemented yet", l),
        c,
    );
    c.push(End);
    axis(1, image, matrix, c);
    axis(2, image, matrix, c);
    c.extend([
        LocalGet(1),
        LocalSet(FIRST_X),
        Loop(BlockType::Empty),
        LocalGet(FIRST_X),
        LocalSet(1),
        Loop(BlockType::Empty),
        LocalGet(TARGET_IMAGE),
        LocalGet(1),
        LocalGet(5),
        I32Add,
        LocalGet(2),
        LocalGet(6),
        I32Add,
        I32Const(1),
        I32Const(1),
        LocalGet(TARGET_IMAGE),
        LocalGet(1),
        LocalGet(2),
        Call(read),
    ]);
    composite::span_mode(class, None, true, c);
    get(class, CLIP, c);
    c.push(Call(draw));
    for (pos, step) in [(1, X_STEP), (2, Y_STEP)] {
        c.extend([
            LocalGet(pos),
            LocalGet(step),
            I32Add,
            LocalTee(pos),
            LocalGet(pos + 2),
            I32Ne,
            BrIf(0),
            End,
        ]);
    }
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::F64,
        ValType::F64,
    ])
}

// Replace the position and size parameters with a start and exclusive stop.
// Only destination pixels are subject to the user clip.
fn axis(pos: u32, image: u32, matrix: u32, c: &mut Vec<W<'static>>) {
    let idx = pos - 1;
    let end = pos + 2;
    let delta = pos + 4;
    let step = X_STEP + idx;
    // Snap all three points independently. Pure translations round half up,
    // scaled device coordinates use ceil(v - 0.5).
    for offset in [None, Some(delta), Some(end)] {
        c.push(LocalGet(pos));
        if let Some(v) = offset {
            c.extend([LocalGet(v), I32Add]);
        }
        c.push(F64ConvertI32S);
        field(matrix, idx * 3, MATRIX, c);
        c.push(F64Mul);
        field(matrix, idx + 4, MATRIX, c);
        let tmp = if offset.is_none() { A } else { B };
        c.extend([
            F64Add,
            LocalSet(tmp),
            LocalGet(SCALED),
            If(BlockType::Result(ValType::F64)),
            LocalGet(tmp),
            F64Const(0.5.into()),
            F64Sub,
            F64Ceil,
            Else,
            LocalGet(tmp),
            F64Const(0.5.into()),
            F64Add,
            F64Floor,
            End,
        ]);
        if offset == Some(delta) {
            c.extend([LocalGet(A), F64Sub, I32TruncSatF64S, LocalSet(delta)]);
        } else {
            c.push(LocalSet(tmp));
        }
    }
    // Intersect both source and destination with the surface before iteration.
    c.extend([
        LocalGet(A),
        LocalGet(B),
        F64Min,
        F64Const(0.0.into()),
        F64Max,
        LocalGet(delta),
        F64ConvertI32S,
        F64Neg,
        F64Max,
        I32TruncSatF64S,
        LocalSet(pos),
        LocalGet(A),
        LocalGet(B),
        F64Max,
    ]);
    field(image, idx, TARGET_IMAGE, c);
    c.extend([F64ConvertI32S, F64Min]);
    field(image, idx, TARGET_IMAGE, c);
    c.extend([
        F64ConvertI32S,
        LocalGet(delta),
        F64ConvertI32S,
        F64Sub,
        F64Min,
        I32TruncSatF64S,
        LocalTee(end),
        LocalGet(pos),
        I32LeS,
        If(BlockType::Empty),
        Return,
        End,
        LocalGet(delta),
        I32Const(0),
        I32GtS,
        If(BlockType::Result(ValType::I32)),
        LocalGet(end),
        I32Const(1),
        I32Sub,
        LocalGet(pos),
        I32Const(1),
        I32Sub,
        LocalSet(end),
        LocalSet(pos),
        I32Const(-1),
        Else,
        I32Const(1),
        End,
        LocalSet(step),
    ]);
}
