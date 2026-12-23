//! Decorated runs and graphics can paint only part of their bounds. Measure
//! the painted line on the same ARGB surface as an application canvas.
use super::*;

const E: BlockType = BlockType::Empty;
const IMAGE: Builtin = Builtin::Desktop(BufferedImage);
const G: Builtin = Builtin::Desktop(Graphics);
const MARGIN: i32 = 3;
pub(super) const EXTRA: [ValType; 12] = [I; 12];

pub(super) fn complex_line<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    // The two reference locals are shared with the ordinary font pixel path.
    let (pixels, gc) = (4, 5);
    let (width, height, origin, index, x, y) = (6, 7, 8, 10, 11, 12);
    let (left, top, right, bottom) = (13, 14, 15, 16);
    let cacheable = 17;
    let ints = l.classes.load("[I")?;
    let rect = l.classes.load_builtin(rectangle::OWNER);
    c.push(Block(E));
    field(class, 1, 0, c);
    c.extend([
        RefAsNonNull,
        I32Const(24),
        I32Const(0),
        F32Const(0f32.into()),
        Call(l.import(Import::TextCaret)),
        I32Eqz,
        BrIf(0),
    ]);
    // Cache relative coordinates, never the mutable rectangle returned to Java.
    for axis in 2..=3 {
        c.extend([LocalGet(axis), LocalGet(axis), F32Floor, F32Eq]);
    }
    c.extend([
        I32And,
        If(E),
        LocalGet(1),
        RefIsNull,
        If(BlockType::Result(I)),
        I32Const(1),
        Else,
        LocalGet(1),
    ]);
    field(class, 4, 0, c);
    c.extend([
        Call(virtual_call(
            Builtin::Desktop(FontRenderContext),
            "equals",
            "(Ljava/awt/font/FontRenderContext;)Z",
            l,
        )?),
        End,
        LocalTee(cacheable),
        If(E),
    ]);
    field(class, 8, 0, c);
    c.extend([LocalTee(gc), RefIsNull, I32Eqz, If(E)]);
    translated(rect, gc, l, c);
    c.extend([
        End,
        End,
        End,
        LocalGet(0),
        Call(virtual_call(
            TL,
            "getBounds",
            "()Ljava/awt/geom/Rectangle2D;",
            l,
        )?),
        Call(virtual_call(
            Builtin::Desktop(RectangularShape),
            "getBounds",
            "()Ljava/awt/Rectangle;",
            l,
        )?),
        LocalSet(gc),
    ]);
    for axis in 0..2 {
        field(rect, axis, gc, c);
        c.extend([I32Const(MARGIN), I32Sub, LocalSet(origin + axis)]);
        field(rect, axis + 2, gc, c);
        c.extend([
            I32Const(2 * MARGIN),
            I32Add,
            LocalTee(width + axis),
            I32Const(0),
            I32LeS,
            BrIf(0),
        ]);
    }
    // Keep the geometric fallback for oversized offscreen surfaces.
    c.extend([
        LocalGet(width),
        I64ExtendI32U,
        LocalGet(height),
        I64ExtendI32U,
        I64Mul,
        I64Const(16 * 1024 * 1024),
        I64GtU,
        BrIf(0),
        I32Const(-1),
        LocalGet(width),
        LocalGet(height),
        I32Mul,
        ArrayNew(ints),
        LocalSet(pixels),
    ]);
    let surface = l.builtin_instance(IMAGE);
    image::canvas_surface(l, surface, gc, width, height, pixels, c);
    c.extend([
        Call(virtual_call(
            IMAGE,
            "createGraphics",
            "()Ljava/awt/Graphics2D;",
            l,
        )?),
        LocalTee(gc),
        GlobalGet(l.object_constant(color::CLASS, "black").index),
        Call(virtual_call(G, "setColor", "(Ljava/awt/Color;)V", l)?),
        LocalGet(0),
        LocalGet(gc),
    ]);
    for axis in 0..2 {
        c.extend([
            LocalGet(2 + axis),
            LocalGet(2 + axis),
            F32Floor,
            F32Sub,
            LocalGet(origin + axis),
            F32ConvertI32S,
            F32Sub,
        ]);
    }
    c.extend([
        Call(virtual_call(TL, "draw", "(Ljava/awt/Graphics2D;FF)V", l)?),
        LocalGet(gc),
        Call(virtual_call(G, "dispose", "()V", l)?),
        LocalGet(width),
        LocalSet(left),
        LocalGet(height),
        LocalSet(top),
        I32Const(0),
        LocalSet(index),
        Loop(E),
        Loop(E),
        LocalGet(pixels),
        cast(ints),
        LocalGet(index),
        ArrayGet(ints),
        I32Const(-1),
        I32Ne,
        If(E),
    ]);
    for (pos, lo, hi) in [(x, left, right), (y, top, bottom)] {
        c.extend([
            LocalGet(pos),
            LocalGet(lo),
            I32LtU,
            If(E),
            LocalGet(pos),
            LocalSet(lo),
            End,
            LocalGet(pos),
            LocalGet(hi),
            I32GeU,
            If(E),
            LocalGet(pos),
            I32Const(1),
            I32Add,
            LocalSet(hi),
            End,
        ]);
    }
    c.extend([
        End,
        LocalGet(index),
        I32Const(1),
        I32Add,
        LocalSet(index),
        LocalGet(x),
        I32Const(1),
        I32Add,
        LocalTee(x),
        LocalGet(width),
        I32LtU,
        BrIf(0),
        End,
        I32Const(0),
        LocalSet(x),
        LocalGet(y),
        I32Const(1),
        I32Add,
        LocalTee(y),
        LocalGet(height),
        I32LtU,
        BrIf(0),
        End,
        LocalGet(right),
        I32Eqz,
        If(E),
        LocalGet(width),
        LocalSet(right),
        LocalGet(height),
        LocalSet(bottom),
        End,
    ]);
    for axis in 0..2 {
        c.extend([LocalGet(origin + axis), LocalGet(left + axis), I32Add]);
    }
    c.extend([
        LocalGet(right),
        LocalGet(left),
        I32Sub,
        LocalGet(bottom),
        LocalGet(top),
        I32Sub,
        StructNew(l.builtin_instance(rectangle::OWNER)),
        LocalSet(gc),
        LocalGet(cacheable),
        If(E),
        LocalGet(0),
        cast(class),
        LocalGet(gc),
        StructSet {
            struct_type_index: class,
            field_index: 8,
        },
        End,
    ]);
    translated(rect, gc, l, c);
    c.push(End);
    Ok(())
}

fn translated<R: Read + Seek>(rect: u32, bounds: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    for axis in 0..4 {
        field(rect, axis, bounds, c);
        if axis < 2 {
            c.extend([LocalGet(2 + axis), F32Floor, I32TruncSatF32S, I32Add]);
        }
    }
    c.extend([StructNew(l.builtin_instance(rectangle::OWNER)), Return]);
}
