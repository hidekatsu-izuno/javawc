//! Shape queries and the convenience methods shared by Graphics and Graphics2D.
use super::*;
use crate::wasm::bytecode::documents::{field, nonnull};
use W::*;

const G2: Builtin = Builtin::Desktop(Graphics2D);

pub(super) fn hit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    // The test rectangle is already in device coordinates. Stroke in user
    // space first, and do not restrict the query to the clip or image bounds.
    c.extend([LocalGet(3), If(BlockType::Empty)]);
    get(class, STROKE, c);
    c.extend([
        LocalGet(2),
        Call(virtual_call(
            Builtin::Desktop(Stroke),
            "createStrokedShape",
            "(Ljava/awt/Shape;)Ljava/awt/Shape;",
            l,
        )?),
        LocalSet(2),
        End,
    ]);
    nonnull(2, l, c);
    c.push(LocalGet(2));
    transform::copy(class, false, l, c);
    c.extend([
        Call(virtual_call(
            Builtin::Desktop(Shape),
            "getPathIterator",
            "(Ljava/awt/geom/AffineTransform;)Ljava/awt/geom/PathIterator;",
            l,
        )?),
        LocalGet(1),
        Call(static_call(
            class,
            Builtin::Desktop(Path2D),
            "intersects",
            "(Ljava/awt/geom/PathIterator;Ljava/awt/geom/Rectangle2D;)Z",
            l,
        )?),
    ]);
    Ok(())
}

pub(super) fn polygon<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, l, c);
    let ty = l.classes.load_builtin(Builtin::Desktop(Polygon));
    c.push(LocalGet(0));
    for slot in [1, 2, 0] {
        field(ty, slot, 1, c);
    }
    c.push(Call(virtual_call(GRAPHICS, name, "([I[II)V", l)?));
    Ok(())
}

pub(super) fn bevel<R: Read + Seek>(
    class: u32,
    fill: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PAINT: u32 = 6;
    const BASE: u32 = 7;
    const LIGHT: u32 = 8;
    const DARK: u32 = 9;
    let two_d = class == l.classes.load_builtin(G2);
    let set_color = virtual_call(GRAPHICS, "setColor", SET_COLOR, l)?;
    let fill_rect = virtual_call(GRAPHICS, "fillRect", "(IIII)V", l)?;
    if two_d {
        c.extend([
            LocalGet(0),
            Call(virtual_call(G2, "getPaint", "()Ljava/awt/Paint;", l)?),
            LocalSet(PAINT),
        ]);
    }
    c.extend([
        LocalGet(0),
        Call(virtual_call(GRAPHICS, "getColor", COLOR, l)?),
        LocalSet(BASE),
    ]);
    for (name, slot) in [("brighter", LIGHT), ("darker", DARK)] {
        c.extend([
            LocalGet(BASE),
            Call(virtual_call(color::CLASS, name, COLOR, l)?),
            LocalSet(slot),
        ]);
    }
    let shade = |raised, lowered, c: &mut Vec<W<'static>>| {
        c.extend([
            LocalGet(0),
            LocalGet(raised),
            LocalGet(lowered),
            LocalGet(5),
            TypedSelect(PAYLOAD),
            Call(set_color),
        ]);
    };
    if fill {
        shade(BASE, DARK, c);
        c.extend([
            LocalGet(0),
            LocalGet(1),
            I32Const(1),
            I32Add,
            LocalGet(2),
            I32Const(1),
            I32Add,
            LocalGet(3),
            I32Const(2),
            I32Sub,
            LocalGet(4),
            I32Const(2),
            I32Sub,
            Call(fill_rect),
        ]);
    }
    // Right and bottom edges are inclusive for draw3DRect and inside the
    // rectangle for fill3DRect. Graphics2D ignores the current stroke.
    let inset = i32::from(fill);
    let edge = if two_d {
        fill_rect
    } else {
        virtual_call(GRAPHICS, "drawLine", "(IIII)V", l)?
    };
    let x = || vec![LocalGet(1)];
    let y = || vec![LocalGet(2)];
    let next_x = || vec![LocalGet(1), I32Const(1), I32Add];
    let right = |trim| {
        vec![
            LocalGet(1),
            LocalGet(3),
            I32Add,
            I32Const(inset + trim),
            I32Sub,
        ]
    };
    let bottom = |trim| {
        vec![
            LocalGet(2),
            LocalGet(4),
            I32Add,
            I32Const(inset + trim),
            I32Sub,
        ]
    };
    let width = |trim| vec![LocalGet(3), I32Const(inset + trim), I32Sub];
    let height = |trim| vec![LocalGet(4), I32Const(inset + trim), I32Sub];
    let one = || vec![I32Const(1)];
    let sides = if two_d {
        [
            [x(), y(), one(), height(-1)],
            [next_x(), y(), width(1), one()],
            [next_x(), bottom(0), width(0), one()],
            [right(0), y(), one(), height(0)],
        ]
    } else {
        [
            [x(), y(), x(), bottom(0)],
            [next_x(), y(), right(1), y()],
            [next_x(), bottom(0), right(0), bottom(0)],
            [right(0), y(), right(0), bottom(1)],
        ]
    };
    for (i, args) in sides.into_iter().enumerate() {
        match i {
            0 => shade(LIGHT, DARK, c),
            2 => shade(DARK, LIGHT, c),
            _ => {}
        }
        c.push(LocalGet(0));
        c.extend(args.into_iter().flatten());
        c.push(Call(edge));
    }
    if two_d {
        c.extend([
            LocalGet(0),
            LocalGet(PAINT),
            Call(virtual_call(G2, "setPaint", "(Ljava/awt/Paint;)V", l)?),
        ]);
    } else {
        c.extend([LocalGet(0), LocalGet(BASE), Call(set_color)]);
    }
    Ok(vec![PAYLOAD; 4])
}
