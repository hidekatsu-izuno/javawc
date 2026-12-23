//! Keep Java font and paint references in WasmGC. The shaping backend
//! receives logical UTF-16 run limits and resolves visual order once.
use super::*;
const EMPTY: BlockType = BlockType::Empty;
const ITER: Builtin = Builtin::Text(TextClass::AttributedIterator);
const STRING: Builtin = Builtin::Text(TextClass::AttributedString);
const GRAPHIC: Builtin = Builtin::Desktop(GraphicAttribute);
// Font, paint, replacement, replacement measurements and layout options.
const STRIDE: i32 = 5;
pub(super) const FOREGROUND: u32 = 13;
const OBJECTS: &str = "[Ljava/lang/Object;";

// TextLayout takes glyph shaping from an explicit FONT. Font.getFont(Map)
// merges secondary attributes, so pass it a private copy without the run's
// kerning and ligature overrides. Leave paint and decoration keys intact.
pub(super) fn select_font<R: Read + Seek>(
    class: u32,
    map: u32,
    tmp: u32,
    font: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let owner = Builtin::Collections(collections::Class::Map);
    let attr = Builtin::Text(TextClass::TextAttribute);
    let get = virtual_call(owner, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?;
    let contains = virtual_call(owner, "containsKey", "(Ljava/lang/Object;)Z", l)?;
    let remove = virtual_call(owner, "remove", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?;
    let (hash, init) = collections::constructor(
        class, Builtin::Collections(collections::Class::HashMap), "(Ljava/util/Map;)V", l,
    )?;
    let options = ["KERNING", "LIGATURES"];
    c.extend([
        LocalGet(map), LocalSet(tmp), Block(EMPTY),
        LocalGet(map), GlobalGet(l.object_constant(attr, "FONT").index), Call(get), RefIsNull, BrIf(0),
    ]);
    for key in options {
        c.extend([LocalGet(map), GlobalGet(l.object_constant(attr, key).index), Call(contains)]);
    }
    c.extend([I32Or, I32Eqz, BrIf(0), StructNewDefault(hash), LocalTee(tmp), LocalGet(map), Call(init)]);
    for key in options {
        c.extend([LocalGet(tmp), GlobalGet(l.object_constant(attr, key).index), Call(remove), Drop]);
    }
    c.extend([End, LocalGet(tmp), Call(font)]);
    Ok(())
}

pub(super) fn collect<R: Read + Seek>(
    class: u32,
    font: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
    locals: &mut Vec<ValType>,
) -> Result<()> {
    // Locals 3 and 4 hold the iterator origin and paragraph length.
    let (map, offset, limit, count, attrs, ends) = (5, 6, 8, 9, 10, 11);
    let (run_font, graphic, bounds) = (12, 13, 14);
    locals.extend([I, I, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD]);
    let objects = l.classes.load(OBJECTS)?;
    let ints = l.classes.load("[I")?;
    let seek = virtual_call(
        Builtin::Text(TextClass::CharacterIterator),
        "setIndex",
        "(I)C",
        l,
    )?;
    let next = virtual_call(ITER, "getRunLimit", "()I", l)?;
    let attributes = virtual_call(ITER, "getAttributes", "()Ljava/util/Map;", l)?;
    let get = virtual_call(
        Builtin::Collections(collections::Class::Map),
        "get",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    let replacement = l
        .object_constant(Builtin::Text(TextClass::TextAttribute), "CHAR_REPLACEMENT")
        .index;
    use crate::wasm::bytecode::boxing::Primitive;
    let options = [
        ("RUN_DIRECTION", Primitive::Boolean, -2),
        ("BIDI_EMBEDDING", Primitive::Int, 0),
        ("JUSTIFICATION", Primitive::Float, 1f32.to_bits() as i32),
    ];
    // A single font run already has a complete layout from the plain constructor.
    c.extend([
        LocalGet(1),
        Call(next),
        LocalGet(3),
        I32Sub,
        LocalGet(4),
        I32Eq,
        LocalGet(map),
        GlobalGet(replacement),
        Call(get),
        RefIsNull,
        I32And,
    ]);
    for (name, _, _) in options {
        c.extend([
            LocalGet(map),
            GlobalGet(
                l.object_constant(Builtin::Text(TextClass::TextAttribute), name)
                    .index,
            ),
            Call(get),
            RefIsNull,
            I32And,
        ]);
    }
    c.extend([If(EMPTY), Return, End]);
    for fill in [false, true] {
        if fill {
            c.extend([
                LocalGet(count),
                ArrayNewDefault(ints),
                LocalSet(ends),
                LocalGet(count),
                I32Const(STRIDE),
                I32Mul,
                ArrayNewDefault(objects),
                LocalSet(attrs),
                I32Const(0),
                LocalSet(count),
            ]);
        }
        c.extend([
            LocalGet(3),
            LocalSet(offset),
            Loop(EMPTY),
            LocalGet(1),
            LocalGet(offset),
            Call(seek),
            Drop,
            LocalGet(1),
            Call(next),
            LocalTee(limit),
            LocalGet(offset),
            I32LeS,
            LocalGet(limit),
            LocalGet(3),
            I32Sub,
            LocalGet(4),
            I32GtU,
            I32Or,
        ]);
        fail(l, c);
        if fill {
            c.extend([
                LocalGet(1),
                Call(attributes),
                LocalSet(map),
            ]);
            select_font(class, map, bounds, font, l, c)?;
            c.extend([
                LocalSet(run_font),
                LocalGet(ends),
                cast(ints),
                LocalGet(count),
                LocalGet(limit),
                LocalGet(3),
                I32Sub,
                ArraySet(ints),
                LocalGet(attrs),
                cast(objects),
                LocalGet(count),
                I32Const(STRIDE),
                I32Mul,
                I32Const(4),
                I32Add,
            ]);
            // Only the first run determines paragraph direction and justification.
            // Embedding levels are per run. Preserve the signed override value.
            for (name, primitive, default) in options {
                let ty = l.classes.load_builtin(Builtin::Wrapper(primitive));
                c.extend([
                    LocalGet(map),
                    GlobalGet(
                        l.object_constant(Builtin::Text(TextClass::TextAttribute), name)
                            .index,
                    ),
                    Call(get),
                    LocalTee(bounds),
                    RefTestNonNull(HeapType::Concrete(ty)),
                    If(BlockType::Result(I)),
                ]);
                field(ty, 0, bounds, c);
                if matches!(primitive, Primitive::Float) {
                    c.push(I32ReinterpretF32);
                }
                c.extend([Else, I32Const(default), End]);
            }
            super::super::font::features(run_font, bounds, l, c)?;
            super::super::font::tracking(run_font, bounds, l, c)?;
            c.push(I32ReinterpretF32);
            super::super::font::matrix_fields(run_font, bounds, true, l, c)?;
            c.extend([
                ArrayNewFixed {
                    array_type_index: ints,
                    array_size: options.len() as u32 + 2 + 13,
                },
                ArraySet(objects),
                LocalGet(attrs),
                cast(objects),
                LocalGet(count),
                I32Const(STRIDE),
                I32Mul,
                LocalGet(run_font),
                ArraySet(objects),
                LocalGet(attrs),
                cast(objects),
                LocalGet(count),
                I32Const(STRIDE),
                I32Mul,
                I32Const(1),
                I32Add,
            ]);
            field(l.classes.load_builtin(FONT), 6, run_font, c);
            c.extend([
                ArraySet(objects),
                LocalGet(map),
                GlobalGet(replacement),
                Call(get),
                LocalTee(graphic),
                RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(GRAPHIC))),
                If(EMPTY),
                LocalGet(attrs),
                cast(objects),
                LocalGet(count),
                I32Const(STRIDE),
                I32Mul,
                I32Const(2),
                I32Add,
                LocalGet(graphic),
                ArraySet(objects),
                LocalGet(attrs),
                cast(objects),
                LocalGet(count),
                I32Const(STRIDE),
                I32Mul,
                I32Const(3),
                I32Add,
            ]);
            for name in ["getAdvance", "getAscent", "getDescent"] {
                c.extend([
                    LocalGet(graphic),
                    Call(virtual_call(GRAPHIC, name, "()F", l)?),
                ]);
            }
            c.extend([
                LocalGet(graphic),
                Call(virtual_call(GRAPHIC, "getAlignment", "()I", l)?),
                F32ConvertI32S,
                LocalGet(graphic),
                Call(virtual_call(
                    GRAPHIC,
                    "getBounds",
                    "()Ljava/awt/geom/Rectangle2D;",
                    l,
                )?),
                LocalSet(bounds),
            ]);
            for name in ["getX", "getY", "getWidth", "getHeight"] {
                c.extend([
                    LocalGet(bounds),
                    Call(virtual_call(Builtin::Desktop(Rectangle2D), name, "()D", l)?),
                    F32DemoteF64,
                ]);
            }
            c.extend([
                ArrayNewFixed {
                    array_type_index: l.classes.load("[F")?,
                    array_size: 8,
                },
                ArraySet(objects),
                End,
            ]);
        }
        c.extend([
            LocalGet(count),
            I32Const(1),
            I32Add,
            LocalSet(count),
            LocalGet(limit),
            LocalTee(offset),
            LocalGet(3),
            I32Sub,
            LocalGet(4),
            I32LtU,
            BrIf(0),
            End,
        ]);
    }
    c.extend([
        LocalGet(0),
        cast(class),
        LocalGet(attrs),
        store(class, 6),
        LocalGet(0),
        cast(class),
        LocalGet(ends),
        store(class, 5),
        LocalGet(0),
        cast(class),
    ]);
    field(class, 2, 0, c);
    c.extend([
        Call(virtual_call(Builtin::String, "toCharArray", "()[C", l)?),
        cast(l.classes.load("[C")?),
        LocalGet(attrs),
        cast(objects),
        LocalGet(ends),
        cast(ints),
        LocalGet(2),
        Call(virtual_call(
            Builtin::Desktop(FontRenderContext),
            "usesFractionalMetrics",
            "()Z",
            l,
        )?),
        Call(l.import(Import::TextStyled)),
        store(class, 1),
    ]);
    Ok(())
}

// Resolve the font paints at draw time. A caption inherits the component
// foreground, while TextLayout uses the current Graphics2D paint.
pub(in crate::wasm::bytecode::desktop) fn paints<R: Read + Seek>(
    map: u32,
    tmp: u32,
    fg: u32,
    bg: u32,
    component_color: Option<u32>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let key = Builtin::Text(TextClass::TextAttribute);
    let get = virtual_call(
        Builtin::Collections(collections::Class::Map),
        "get",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    c.extend([
        NIL,
        LocalSet(fg),
        NIL,
        LocalSet(bg),
        LocalGet(map),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
    ]);
    for (name, target) in [
        ("FOREGROUND", fg),
        ("BACKGROUND", bg),
        ("SWAP_COLORS", tmp),
    ] {
        c.extend([
            LocalGet(map),
            GlobalGet(l.object_constant(key, name).index),
            Call(get),
            LocalSet(target),
        ]);
    }
    let boolean = l.classes.load_builtin(Builtin::Wrapper(
        crate::wasm::bytecode::boxing::Primitive::Boolean,
    ));
    c.extend([
        LocalGet(tmp),
        RefTestNonNull(HeapType::Concrete(boolean)),
        If(EMPTY),
    ]);
    field(boolean, 0, tmp, c);
    c.extend([
        If(EMPTY),
        LocalGet(bg),
        LocalSet(tmp),
        LocalGet(fg),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
    ]);
    let color = l.classes.load_builtin(color::CLASS);
    if let Some(source) = component_color {
        c.extend([
            LocalGet(source),
            RefIsNull,
            If(BlockType::Result(PAYLOAD)),
            Call(l.initialize(color)),
            GlobalGet(l.object_constant(color::CLASS, "black").index),
            Else,
            LocalGet(source),
            End,
        ]);
    } else {
        c.extend([
            LocalGet(1),
            Call(virtual_call(
                Builtin::Desktop(Graphics2D),
                "getPaint",
                "()Ljava/awt/Paint;",
                l,
            )?),
        ]);
    }
    c.extend([
        Else,
        LocalGet(fg),
        End,
        LocalSet(bg),
        LocalGet(tmp),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
        Call(l.initialize(color)),
        LocalGet(bg),
        RefTestNonNull(HeapType::Concrete(color)),
        If(BlockType::Result(I)),
    ]);
    for (component, weight) in [("getRed", 33), ("getGreen", 53), ("getBlue", 14)] {
        c.extend([
            LocalGet(bg),
            Call(virtual_call(color::CLASS, component, "()I", l)?),
            I32Const(weight),
            I32Mul,
        ]);
    }
    c.extend([
        I32Add,
        I32Add,
        I32Const(18500),
        I32GtS,
        Else,
        I32Const(0),
        End,
        If(BlockType::Result(PAYLOAD)),
        GlobalGet(l.object_constant(color::CLASS, "black").index),
        Else,
        GlobalGet(l.object_constant(color::CLASS, "white").index),
        End,
        Else,
        LocalGet(tmp),
        End,
        LocalSet(fg),
        End,
        End,
        End,
    ]);
    Ok(())
}

pub(super) fn draw<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
    locals: &mut Vec<ValType>,
) -> Result<()> {
    let (copy, attrs, index, paint) = (4, 5, 6, 7);
    locals.extend([PAYLOAD, I, PAYLOAD]);
    let objects = l.classes.load(OBJECTS)?;
    let graphics = Builtin::Desktop(Graphics);
    // Paint every background before any glyph, including overhanging glyphs
    // from adjacent runs. The logical highlight follows bidi reordering.
    let (start, limit) = (8, 9);
    locals.extend([I, I]);
    let g2 = Builtin::Desktop(Graphics2D);
    let (gc, graphic) = (10, 11);
    locals.extend([
        PAYLOAD,
        PAYLOAD,
        ValType::Ref(wasm_encoder::RefType::EXTERNREF),
    ]);
    let (foregrounds, map, temp) = (14, 15, 16);
    locals.extend([PAYLOAD; 4]);
    field(class, 6, 0, c);
    c.extend([LocalTee(attrs), RefIsNull, If(EMPTY)]);
    field(class, 3, 0, c);
    c.extend([
        cast(l.classes.load_builtin(FONT)),
        StructGet {
            struct_type_index: l.classes.load_builtin(FONT),
            field_index: 6,
        },
        LocalSet(map),
        Else,
    ]);
    field(class, 5, 0, c);
    c.extend([
        cast(l.classes.load("[I")?),
        ArrayLen,
        ArrayNewDefault(objects),
        LocalSet(foregrounds),
        End,
        Loop(EMPTY),
        LocalGet(attrs),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        LocalGet(attrs),
        cast(objects),
        LocalGet(index),
        I32Const(1),
        I32Add,
        ArrayGet(objects),
        LocalSet(map),
        End,
    ]);
    paints(map, temp, FOREGROUND, paint, None, l, c)?;
    let hints = l.classes.load_builtin(font::HINTS);
    c.extend([
        LocalGet(paint),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        LocalGet(1),
        Call(virtual_call(
            graphics,
            "create",
            "()Ljava/awt/Graphics;",
            l,
        )?),
        LocalTee(copy),
        LocalGet(paint),
        Call(virtual_call(g2, "setPaint", "(Ljava/awt/Paint;)V", l)?),
        LocalGet(copy),
    ]);
    field(class, 1, 0, c);
    c.extend([
        RefAsNonNull,
        LocalGet(index),
        I32Const(STRIDE),
        I32DivU,
        // The high bit requests device-pixel alignment for untransformed fills.
        LocalGet(copy),
        Call(virtual_call(g2, "getTransform", "()Ljava/awt/geom/AffineTransform;", l)?),
        Call(virtual_call(Builtin::Desktop(AffineTransform), "isIdentity", "()Z", l)?),
        Call(l.initialize(hints)),
        LocalGet(copy),
        GlobalGet(l.object_constant(font::HINTS, "KEY_ANTIALIASING").index),
        Call(virtual_call(g2, "getRenderingHint", "(Ljava/awt/RenderingHints$Key;)Ljava/lang/Object;", l)?),
        GlobalGet(l.object_constant(font::HINTS, "VALUE_ANTIALIAS_ON").index),
        RefEq,
        I32Eqz,
        I32And,
        I32Const(31),
        I32Shl,
        I32Or,
        LocalGet(2),
        LocalGet(3),
        Call(l.import(Import::TextBackground)),
        StructNew(l.builtin_instance(Builtin::Desktop(PathDouble))),
        Call(virtual_call(g2, "fill", "(Ljava/awt/Shape;)V", l)?),
        LocalGet(copy),
        Call(virtual_call(graphics, "dispose", "()V", l)?),
        NIL,
        LocalSet(copy),
        End,
        LocalGet(attrs),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        LocalGet(foregrounds),
        cast(objects),
        LocalGet(index),
        I32Const(STRIDE),
        I32DivU,
        LocalGet(FOREGROUND),
        ArraySet(objects),
        LocalGet(index),
        I32Const(STRIDE),
        I32Add,
        LocalTee(index),
        LocalGet(attrs),
        cast(objects),
        ArrayLen,
        I32LtU,
        BrIf(1),
        End,
        End,
        I32Const(0),
        LocalSet(index),
        LocalGet(attrs),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        Loop(EMPTY),
        LocalGet(foregrounds),
        cast(objects),
        LocalGet(index),
        I32Const(STRIDE),
        I32DivU,
        ArrayGet(objects),
        LocalTee(paint),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
        LocalGet(1),
        Else,
        LocalGet(1),
        Call(virtual_call(
            graphics,
            "create",
            "()Ljava/awt/Graphics;",
            l,
        )?),
        LocalTee(copy),
        LocalGet(paint),
        Call(virtual_call(g2, "setPaint", "(Ljava/awt/Paint;)V", l)?),
        LocalGet(copy),
        End,
        LocalSet(gc),
    ]);
    replacement(class, attrs, index, start, limit, graphic, Some(gc), l, c)?;
    c.extend([
        LocalGet(graphic),
        RefIsNull,
        If(EMPTY),
        LocalGet(gc),
        LocalGet(attrs),
        cast(objects),
        LocalGet(index),
        ArrayGet(objects),
    ]);
    field(class, 4, 0, c);
    field(class, 1, 0, c);
    c.extend([
        RefAsNonNull,
        LocalGet(index),
        I32Const(STRIDE),
        I32DivU,
        Call(l.import(Import::TextStyleRun)),
        NIL,
        StructNew(l.builtin_instance(Builtin::Desktop(GlyphRun))),
        LocalGet(2),
        LocalGet(3),
        Call(virtual_call(
            Builtin::Desktop(Graphics2D),
            "drawGlyphVector",
            "(Ljava/awt/font/GlyphVector;FF)V",
            l,
        )?),
        End,
    ]);
    decorations(class, gc, Some(index), l, c)?;
    c.extend([
        LocalGet(paint),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        LocalGet(copy),
        Call(virtual_call(graphics, "dispose", "()V", l)?),
        End,
        LocalGet(index),
        I32Const(STRIDE),
        I32Add,
        LocalTee(index),
        LocalGet(attrs),
        cast(objects),
        ArrayLen,
        I32LtU,
        BrIf(0),
        End,
        Return,
        End,
    ]);
    Ok(())
}

// Use the run's graphics context so its paint, clip and transform also
// apply to decoration paths. Local 12 is shared with the plain draw branch.
pub(super) fn decorations<R: Read + Seek>(
    class: u32,
    gc: u32,
    index: Option<u32>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, 1, 0, c);
    c.push(RefAsNonNull);
    if let Some(index) = index {
        c.extend([LocalGet(index), I32Const(STRIDE), I32DivU]);
    } else {
        c.push(I32Const(-1));
    }
    c.extend([
        LocalGet(2),
        LocalGet(3),
        Call(l.import(Import::TextDecoration)),
        LocalTee(12),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        LocalGet(gc),
        LocalGet(12),
        RefAsNonNull,
        StructNew(l.builtin_instance(Builtin::Desktop(PathDouble))),
        Call(virtual_call(
            Builtin::Desktop(Graphics2D),
            "fill",
            "(Ljava/awt/Shape;)V",
            l,
        )?),
        End,
    ]);
    Ok(())
}

// Retain attributes independently of the original iterator for subsequent
// subrange measurement and line breaking, including nonzero begin indices.
pub(super) fn snapshot<R: Read + Seek>(
    class: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, 0, 0, c);
    let tl = l.classes.load_builtin(TL);
    c.extend([
        cast(tl),
        StructGet {
            struct_type_index: tl,
            field_index: 6,
        },
        RefIsNull,
        If(EMPTY),
        LocalGet(0),
        cast(class),
        NIL,
        store(class, 4),
        Else,
    ]);
    let (ty, init) = collections::constructor(
        class,
        STRING,
        "(Ljava/text/AttributedCharacterIterator;)V",
        l,
    )?;
    c.extend([
        StructNewDefault(ty),
        LocalTee(tmp),
        LocalGet(1),
        Call(init),
    ]);
    // Numeric shaping is a paragraph attribute. A new line can start after
    // the strong character that selected its digits, or inside a run with
    // a different shaper. Keep the paragraph's private UTF-16 copy and
    // suppress a second shaping pass on subsequent subrange constructors.
    let numeric = l
        .object_constant(Builtin::Text(TextClass::TextAttribute), "NUMERIC_SHAPING")
        .index;
    c.extend([
        LocalGet(1),
        Call(virtual_call(
            ITER,
            "getAllAttributeKeys",
            "()Ljava/util/Set;",
            l,
        )?),
        GlobalGet(numeric),
        Call(virtual_call(
            Builtin::Collections(collections::Class::Set),
            "contains",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        If(EMPTY),
        LocalGet(tmp),
        cast(ty),
    ]);
    read_layout(class, tl, 2, c);
    c.extend([
        store(ty, 0),
        LocalGet(tmp),
        GlobalGet(numeric),
        NIL,
        Call(virtual_call(
            STRING,
            "addAttribute",
            "(Ljava/text/AttributedCharacterIterator$Attribute;Ljava/lang/Object;)V",
            l,
        )?),
        End,
        LocalGet(0),
        cast(class),
        LocalGet(tmp),
        store(class, 4),
        End,
    ]);
    Ok(())
}

pub(super) fn range<R: Read + Seek>(
    class: u32,
    tl: u32,
    start: u32,
    end: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(class, TL, ATTR, l)?;
    field(class, 4, 0, c);
    c.extend([RefIsNull, If(BlockType::Result(PAYLOAD))]);
    super::plain_range(class, tl, start, end, tmp, l, c)?;
    c.extend([Else, StructNewDefault(ty), LocalTee(tmp)]);
    field(class, 4, 0, c);
    c.push(NIL);
    for i in [start, end] {
        c.push(LocalGet(i));
        field(class, 1, 0, c);
        c.push(I32Sub);
    }
    c.push(Call(virtual_call(STRING,"getIterator","([Ljava/text/AttributedCharacterIterator$Attribute;II)Ljava/text/AttributedCharacterIterator;",l)?));
    read_layout(class, tl, 4, c);
    c.extend([Call(init), LocalGet(tmp), End, LocalSet(tmp)]);
    // Keep the sliced guest attributes, but resolve the line within its paragraph.
    c.extend([LocalGet(tmp), cast(tl)]);
    read_layout(class, tl, 1, c);
    c.push(RefAsNonNull);
    field(tl, 1, tmp, c);
    c.push(RefAsNonNull);
    field(tl, 2, tmp, c);
    c.extend([
        Call(virtual_call(Builtin::String, "toCharArray", "()[C", l)?),
        cast(l.classes.load("[C")?),
        LocalGet(start),
    ]);
    field(class, 1, 0, c);
    c.extend([
        I32Sub,
        Call(l.import(Import::TextLine)),
        store(tl, 1),
        LocalGet(tmp),
    ]);
    Ok(())
}

// Additional locals in outline() for a decorated inline graphic.
const GRAPHIC_PATH: u32 = 8;
const GRAPHIC_LINES: u32 = 9;

// Each graphic replaces one UTF-16 unit. Query the final visual positions
// after shaping and justification, without sending Java objects to the host.
fn replacement<R: Read + Seek>(
    class: u32,
    attrs: u32,
    index: u32,
    start: u32,
    limit: u32,
    graphic: u32,
    gc: Option<u32>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let objects = l.classes.load(OBJECTS)?;
    field(class, 5, 0, c);
    c.extend([
        cast(l.classes.load("[I")?),
        LocalGet(index),
        I32Const(STRIDE),
        I32DivU,
        ArrayGet(l.classes.load("[I")?),
        LocalSet(limit),
        LocalGet(attrs),
        cast(objects),
        LocalGet(index),
        I32Const(2),
        I32Add,
        ArrayGet(objects),
        LocalTee(graphic),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
    ]);
    if gc.is_none() {
        // Keep the ordinary append path for graphics without decoration.
        field(class, 1, 0, c);
        c.extend([
            RefAsNonNull,
            I32Const(-2),
            LocalGet(index),
            I32Const(STRIDE),
            I32DivU,
            I32Sub,
            F32Const(0f32.into()),
            F32Const(0f32.into()),
            Call(l.import(Import::TextDecoration)),
            LocalTee(GRAPHIC_LINES),
            RefIsNull,
            If(BlockType::Result(PAYLOAD)),
            LocalGet(2),
            Else,
            I32Const(1),
            I32Const(1),
            Call(l.import(Import::GraphicsBeginPath)),
            StructNew(l.builtin_instance(Builtin::Desktop(PathDouble))),
            End,
            LocalSet(GRAPHIC_PATH),
        ]);
    }
    c.push(Loop(EMPTY));
    if let Some(gc) = gc {
        c.extend([LocalGet(graphic), LocalGet(gc)]);
    } else {
        c.extend([LocalGet(GRAPHIC_PATH), LocalGet(graphic)]);
    }
    for (op, local) in [(8, start), (9, index)] {
        field(class, 1, 0, c);
        c.extend([RefAsNonNull, I32Const(op), LocalGet(local)]);
        if op == 9 {
            c.extend([I32Const(STRIDE), I32DivU]);
        }
        c.extend([
            F32Const(0f32.into()),
            Call(l.import(Import::TextCaret)),
            F32ReinterpretI32,
        ]);
        if gc.is_some() {
            c.extend([LocalGet(if op == 8 { 2 } else { 3 }), F32Add]);
        } else {
            c.push(F64PromoteF32);
        }
    }
    if gc.is_some() {
        c.push(Call(virtual_call(
            GRAPHIC,
            "draw",
            "(Ljava/awt/Graphics2D;FF)V",
            l,
        )?));
    } else {
        c.extend([
            Call(static_call(
                class,
                Builtin::Desktop(AffineTransform),
                "getTranslateInstance",
                "(DD)Ljava/awt/geom/AffineTransform;",
                l,
            )?),
            Call(virtual_call(
                GRAPHIC,
                "getOutline",
                "(Ljava/awt/geom/AffineTransform;)Ljava/awt/Shape;",
                l,
            )?),
            I32Const(0),
            Call(virtual_call(
                Builtin::Desktop(Path2D),
                "append",
                "(Ljava/awt/Shape;Z)V",
                l,
            )?),
        ]);
    }
    c.extend([
        LocalGet(start),
        I32Const(1),
        I32Add,
        LocalTee(start),
        LocalGet(limit),
        I32LtU,
        BrIf(0),
        End,
    ]);
    if gc.is_none() {
        c.extend([LocalGet(GRAPHIC_LINES), RefIsNull, I32Eqz, If(EMPTY)]);
        let path = l.classes.load_builtin(Builtin::Desktop(PathDouble));
        field(path, 0, GRAPHIC_PATH, c);
        c.extend([
            RefAsNonNull,
            LocalGet(GRAPHIC_LINES),
            I32Const(1), // Area.add
            Call(l.import(Import::AreaOperation)),
            Drop,
            LocalGet(2),
            LocalGet(GRAPHIC_PATH),
            I32Const(0),
            Call(virtual_call(
                Builtin::Desktop(Path2D),
                "append",
                "(Ljava/awt/Shape;Z)V",
                l,
            )?),
            End,
        ]);
    }
    c.extend([End, LocalGet(limit), LocalSet(start)]);
    Ok(())
}

pub(super) fn outline<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
    locals: &mut Vec<ValType>,
) -> Result<()> {
    let (attrs, index, start, limit, graphic) = (3, 4, 5, 6, 7);
    locals.extend([PAYLOAD, I, I, I, PAYLOAD, PAYLOAD]);
    locals.push(ValType::Ref(wasm_encoder::RefType::EXTERNREF));
    field(class, 6, 0, c);
    c.extend([LocalTee(attrs), RefIsNull, I32Eqz, If(EMPTY), Loop(EMPTY)]);
    replacement(class, attrs, index, start, limit, graphic, None, l, c)?;
    c.extend([
        LocalGet(index),
        I32Const(STRIDE),
        I32Add,
        LocalTee(index),
        LocalGet(attrs),
        cast(l.classes.load(OBJECTS)?),
        ArrayLen,
        I32LtU,
        BrIf(0),
        End,
        End,
    ]);
    Ok(())
}
