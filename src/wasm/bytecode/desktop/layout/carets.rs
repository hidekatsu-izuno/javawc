//! A logical offset can have two visual carets at a bidi boundary.
use super::*;

pub(super) fn check_hit<R: Read + Seek>(
    class: u32,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([LocalGet(slot), RefIsNull]);
    invalid("TextHitInfo is null.", l, c);
    c.extend([
        LocalGet(slot),
        Call(virtual_call(HIT, "getInsertionIndex", "()I", l)?),
    ]);
    field(class, 0, 0, c);
    c.push(I32GtU);
    invalid("TextHitInfo is out of range", l, c);
    Ok(())
}

pub(super) fn shapes<R: Read + Seek>(
    class: u32,
    n: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    c.push(LocalGet(1));
    field(class, 0, 0, c);
    c.push(I32GtU);
    invalid("Offset out of bounds in TextLayout.getCaretShapes()", l, c);
    if n >= 2 {
        c.extend([LocalGet(2), RefIsNull]);
        invalid(
            "Null Rectangle2D passed to TextLayout.getCaretShapes()",
            l,
            c,
        );
    }
    if n == 3 {
        c.extend([LocalGet(3), RefIsNull]);
        invalid(
            "Null CaretPolicy passed to TextLayout.getCaretShapes()",
            l,
            c,
        );
    }
    let [after, before, first, second] = [1, 2, 3, 4].map(|i| n + i);
    let ht = l.builtin_instance(HIT);
    let equal = virtual_call(HIT, "equals", "(Ljava/awt/font/TextHitInfo;)Z", l)?;
    let desc = if n >= 2 {
        "(Ljava/awt/font/TextHitInfo;Ljava/awt/geom/Rectangle2D;)Ljava/awt/Shape;"
    } else {
        "(Ljava/awt/font/TextHitInfo;)Ljava/awt/Shape;"
    };
    let shape = virtual_call(TL, "getCaretShape", desc, l)?;
    c.extend([
        LocalGet(1),
        I32Const(1),
        StructNew(ht),
        LocalSet(after),
        LocalGet(1),
        I32Const(1),
        I32Sub,
        I32Const(0),
        StructNew(ht),
        LocalSet(before),
    ]);
    let draw = |hit, target, c: &mut Vec<W<'static>>| {
        c.extend([LocalGet(0), LocalGet(hit)]);
        if n >= 2 {
            c.push(LocalGet(2));
        }
        c.extend([Call(shape), LocalSet(target)]);
    };
    draw(after, first, c);
    // Compare visual neighbors, not x coordinates. Distinct carets
    // can coincide when a glyph has zero advance.
    c.extend([
        LocalGet(0),
        LocalGet(after),
        Call(virtual_call(TL, "getVisualOtherHit", WITH_HIT, l)?),
        LocalGet(before),
        Call(equal),
        I32Eqz,
        If(BlockType::Empty),
    ]);
    draw(before, second, c);
    if n == 3 {
        c.push(LocalGet(3));
    } else {
        c.extend([
            Call(l.initialize(class)),
            GlobalGet(l.object_constant(TL, "DEFAULT_CARET_POLICY").index),
        ]);
    }
    // A custom policy may return a new TextHitInfo equal to either hit.
    let strong = virtual_call(
        Builtin::Desktop(CaretPolicy),
        "getStrongCaret",
        "(Ljava/awt/font/TextHitInfo;Ljava/awt/font/TextHitInfo;Ljava/awt/font/TextLayout;)Ljava/awt/font/TextHitInfo;",
        l,
    )?;
    c.extend([
        LocalGet(after),
        LocalGet(before),
        LocalGet(0),
        Call(strong),
        LocalGet(after),
        Call(equal),
        I32Eqz,
        If(BlockType::Empty),
        LocalGet(first),
        LocalGet(second),
        LocalSet(first),
        LocalSet(second),
        End,
        End,
        LocalGet(first),
        LocalGet(second),
        ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/awt/Shape;")?,
            array_size: 2,
        },
    ]);
    Ok(vec![PAYLOAD; 4])
}
