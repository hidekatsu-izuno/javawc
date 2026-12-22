//! Text snapshots, UTF-16 ranges and visual caret coordinates.
mod runs;
use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        NIL, collections,
        documents::{cast, field, nonnull, throw},
        text::Class as TextClass,
    },
};
use W::*;
const I: ValType = ValType::I32;
pub(super) const FIELDS: &[ValType] = &[
    I,
    ValType::Ref(wasm_encoder::RefType::EXTERNREF),
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD, // UTF-16 run limits (null for one run)
    PAYLOAD, // font, paint attributes, replacement and metrics per logical run
    PAYLOAD, // cached LayoutPath for this layout
];
// Whole-paragraph layout, start index, current position, break iterator, snapshot.
pub(super) const MEASURER: &[ValType] = &[PAYLOAD, I, I, PAYLOAD, PAYLOAD];
const TL: Builtin = Builtin::Desktop(TextLayout);
const FONT: Builtin = Builtin::Desktop(Font);
const HIT: Builtin = Builtin::Desktop(TextHitInfo);
const BI: Builtin = Builtin::Text(TextClass::BreakIterator);
const CTOR: &str = "(Ljava/lang/String;Ljava/awt/Font;Ljava/awt/font/FontRenderContext;)V";
const ATTR: &str = "(Ljava/text/AttributedCharacterIterator;Ljava/awt/font/FontRenderContext;)V";
const LAYOUT: &str = "(II)Ljava/awt/font/TextLayout;";
const NEXT: &str = "(FIZ)Ljava/awt/font/TextLayout;";
const OFFSET: &str = "(FIZ)I";
const WITH_HIT: &str = "(Ljava/awt/font/TextHitInfo;)Ljava/awt/font/TextHitInfo;";
const POLICY: &str = "(ILjava/awt/font/TextLayout$CaretPolicy;)Ljava/awt/font/TextHitInfo;";
const SIMPLE: &str = "(I)Ljava/awt/font/TextHitInfo;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Attributed,
    Map,
    Clone,
    Init(bool),
    Update,
    Position,
    SetPosition,
    Break,
    Range(bool),
    Next(bool, bool),
    Baseline,
    Visible,
    Draw,
    HitTest(bool),
    Justify(bool),
    Geometry(i32),
    Highlight(bool, bool),
    Carets(u32),
    Ranges,
    Description,
    Move(i32, u32),
    Point,
    Info(bool),
    Caret(bool),
    Equal,
}
impl Method {
    runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Self;
    (TextLayout,"<init>",ATTR)=>Self::Attributed,
    (TextLayout,"<init>","(Ljava/lang/String;Ljava/util/Map;Ljava/awt/font/FontRenderContext;)V")=>Self::Map,
    (TextLayout|TextMeasurer,"clone","()Ljava/lang/Object;")=>Self::Clone,
    (TextMeasurer|LineBreakMeasurer,"<init>",ATTR)=>Self::Init(false),
    (LineBreakMeasurer,"<init>","(Ljava/text/AttributedCharacterIterator;Ljava/text/BreakIterator;Ljava/awt/font/FontRenderContext;)V")=>Self::Init(true),
    (TextMeasurer|LineBreakMeasurer,"insertChar"|"deleteChar","(Ljava/text/AttributedCharacterIterator;I)V")=>Self::Update,
    (TextMeasurer,"getLineBreakIndex","(IF)I")=>Self::Break,
    (TextMeasurer,"getAdvanceBetween","(II)F")=>Self::Range(false),
    (TextMeasurer,"getLayout",LAYOUT)=>Self::Range(true),
    (LineBreakMeasurer,"getPosition","()I")=>Self::Position,
    (LineBreakMeasurer,"setPosition","(I)V")=>Self::SetPosition,
    (LineBreakMeasurer,"nextOffset","(F)I"|OFFSET)=>Self::Next(false,descriptor==OFFSET),
    (LineBreakMeasurer,"nextLayout","(F)Ljava/awt/font/TextLayout;"|NEXT)=>Self::Next(true,descriptor==NEXT),
    (TextLayout,"getBaseline","()B")=>Self::Baseline,
    (TextLayout,"getVisibleAdvance","()F")=>Self::Visible,
    (TextLayout,"draw","(Ljava/awt/Graphics2D;FF)V")=>Self::Draw,
    (TextLayout,"hitTestChar","(FF)Ljava/awt/font/TextHitInfo;"|"(FFLjava/awt/geom/Rectangle2D;)Ljava/awt/font/TextHitInfo;")=>Self::HitTest(descriptor.contains("Rectangle")),
    (TextLayout,"getJustifiedLayout","(F)Ljava/awt/font/TextLayout;")=>Self::Justify(true),
    (TextLayout,"handleJustify","(F)V")=>Self::Justify(false),
    (TextLayout,"getOutline","(Ljava/awt/geom/AffineTransform;)Ljava/awt/Shape;")=>Self::Geometry(0),
    (TextLayout,"getBlackBoxBounds","(II)Ljava/awt/Shape;")=>Self::Geometry(1),
    (TextLayout,"getBounds","()Ljava/awt/geom/Rectangle2D;")=>Self::Geometry(2),
    (TextLayout,"getPixelBounds","(Ljava/awt/font/FontRenderContext;FF)Ljava/awt/Rectangle;")=>Self::Geometry(3),
    (TextLayout,"getLogicalHighlightShape","(II)Ljava/awt/Shape;"|"(IILjava/awt/geom/Rectangle2D;)Ljava/awt/Shape;")=>Self::Highlight(false,descriptor.contains("Rectangle")),
    (TextLayout,"getVisualHighlightShape","(Ljava/awt/font/TextHitInfo;Ljava/awt/font/TextHitInfo;)Ljava/awt/Shape;"|"(Ljava/awt/font/TextHitInfo;Ljava/awt/font/TextHitInfo;Ljava/awt/geom/Rectangle2D;)Ljava/awt/Shape;")=>Self::Highlight(true,descriptor.contains("Rectangle")),
    (TextLayout,"getLogicalRangesForVisualSelection","(Ljava/awt/font/TextHitInfo;Ljava/awt/font/TextHitInfo;)[I")=>Self::Ranges,
    (TextLayout,"getCaretShapes","(I)[Ljava/awt/Shape;")=>Self::Carets(1),
    (TextLayout,"getCaretShapes","(ILjava/awt/geom/Rectangle2D;)[Ljava/awt/Shape;")=>Self::Carets(2),
    (TextLayout,"getCaretShapes","(ILjava/awt/geom/Rectangle2D;Ljava/awt/font/TextLayout$CaretPolicy;)[Ljava/awt/Shape;")=>Self::Carets(3),
    (TextLayout,"toString","()Ljava/lang/String;")=>Self::Description,
    (TextLayout,"getNextLeftHit"|"getNextRightHit",WITH_HIT|POLICY|SIMPLE)=>Self::Move(if name=="getNextLeftHit"{3}else{4},if descriptor==WITH_HIT{0}else if descriptor==POLICY{2}else{1}),
    (TextLayout,"getVisualOtherHit",WITH_HIT)=>Self::Move(5,0),
    (TextLayout,"hitToPoint","(Ljava/awt/font/TextHitInfo;Ljava/awt/geom/Point2D;)V")=>Self::Point,
    (TextLayout,"getCaretInfo","(Ljava/awt/font/TextHitInfo;)[F"|"(Ljava/awt/font/TextHitInfo;Ljava/awt/geom/Rectangle2D;)[F")=>Self::Info(descriptor.contains("Rectangle")),
    (TextLayout,"getCaretShape","(Ljava/awt/font/TextHitInfo;)Ljava/awt/Shape;"|"(Ljava/awt/font/TextHitInfo;Ljava/awt/geom/Rectangle2D;)Ljava/awt/Shape;")=>Self::Caret(descriptor.contains("Rectangle")),
    (TextLayout,"equals","(Ljava/awt/font/TextLayout;)Z")=>Self::Equal,
    }
    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Clone | Self::Justify(false)) {
            PROTECTED
        } else {
            PUBLIC
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        owner: Class,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = vec![];
        let tl = l.classes.load_builtin(TL);
        let hit = l.classes.load_builtin(HIT);
        let bi = owner == LineBreakMeasurer;
        match self {
            Self::Clone => {
                for i in 0..owner.fields().len() {
                    field(class, i as u32, 0, c)
                }
                c.push(StructNew(class));
            }
            Self::Map => {
                // Use the same shaping and replacement path for uniform maps.
                let string = Builtin::Text(TextClass::AttributedString);
                let (ty, new) = collections::constructor(
                    class,
                    string,
                    "(Ljava/lang/String;Ljava/util/Map;)V",
                    l,
                )?;
                let (_, init) = collections::constructor(class, TL, ATTR, l)?;
                locals.push(PAYLOAD);
                c.extend([
                    StructNewDefault(ty),
                    LocalTee(4),
                    LocalGet(1),
                    LocalGet(2),
                    Call(new),
                    LocalGet(0),
                    LocalGet(4),
                    Call(virtual_call(
                        string,
                        "getIterator",
                        "()Ljava/text/AttributedCharacterIterator;",
                        l,
                    )?),
                    LocalGet(3),
                    Call(init),
                ]);
            }
            Self::Attributed => {
                let (_, init) = collections::constructor(class, TL, CTOR, l)?;
                let font = static_call(
                    class,
                    FONT,
                    "getFont",
                    "(Ljava/util/Map;)Ljava/awt/Font;",
                    l,
                )?;
                c.push(LocalGet(0));
                {
                    nonnull(1, l, c);
                    let it = Builtin::Text(TextClass::CharacterIterator);
                    let chars = l.classes.load("[C")?;
                    locals.extend([I, I, PAYLOAD, I, PAYLOAD]);
                    let shaper = Builtin::Desktop(NumericShaper);
                    let key = Builtin::Text(TextClass::TextAttribute);
                    let key_ty = l.classes.load_builtin(key);
                    c.extend([
                        LocalGet(1),
                        Call(virtual_call(it, "getBeginIndex", "()I", l)?),
                        LocalSet(3),
                        LocalGet(1),
                        Call(virtual_call(it, "getEndIndex", "()I", l)?),
                        LocalGet(3),
                        I32Sub,
                        LocalTee(4),
                        I32Eqz,
                    ]);
                    fail(l, c);
                    c.extend([
                        LocalGet(4),
                        ArrayNewDefault(chars),
                        LocalSet(5),
                        Loop(BlockType::Empty),
                        LocalGet(5),
                        cast(chars),
                        LocalGet(6),
                        LocalGet(1),
                        LocalGet(6),
                        LocalGet(3),
                        I32Add,
                        Call(virtual_call(it, "setIndex", "(I)C", l)?),
                        ArraySet(chars),
                        LocalGet(6),
                        I32Const(1),
                        I32Add,
                        LocalTee(6),
                        LocalGet(4),
                        I32LtU,
                        BrIf(0),
                        End,
                        LocalGet(1),
                        Call(virtual_call(it, "first", "()C", l)?),
                        Drop,
                        // Shape a private UTF-16 copy before bidi resolution and
                        // glyph selection. The source iterator keeps its digits.
                        Call(l.initialize(key_ty)),
                        LocalGet(1),
                        GlobalGet(l.object_constant(key, "NUMERIC_SHAPING").index),
                        Call(virtual_call(
                            Builtin::Text(TextClass::AttributedIterator),
                            "getAttribute",
                            "(Ljava/text/AttributedCharacterIterator$Attribute;)Ljava/lang/Object;",
                            l,
                        )?),
                        LocalTee(7),
                        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(shaper))),
                        If(BlockType::Empty),
                        LocalGet(7),
                        LocalGet(5),
                        I32Const(0),
                        LocalGet(4),
                        Call(virtual_call(shaper, "shape", "([CII)V", l)?),
                        End,
                        LocalGet(5),
                        cast(chars),
                        StructNew(l.runtime_string()),
                        LocalGet(1),
                        Call(virtual_call(
                            Builtin::Text(TextClass::AttributedIterator),
                            "getAttributes",
                            "()Ljava/util/Map;",
                            l,
                        )?),
                        LocalTee(5),
                        Call(font),
                        LocalGet(2),
                    ]);
                }
                c.push(Call(init));
                runs::collect(class, font, l, c, &mut locals)?;
            }
            Self::Init(_) | Self::Update => {
                let scratch = if matches!(self, Self::Init(true)) {
                    4
                } else {
                    3
                };
                locals.push(PAYLOAD);
                let (ty, init) = collections::constructor(class, TL, ATTR, l)?;
                c.extend([StructNewDefault(ty), LocalTee(scratch), LocalGet(1)]);
                if matches!(self, Self::Update) {
                    read_layout(class, tl, 4, c)
                } else {
                    c.push(LocalGet(scratch - 1));
                }
                c.extend([
                    Call(init),
                    LocalGet(0),
                    cast(class),
                    LocalGet(scratch),
                    store(class, 0),
                ]);
                runs::snapshot(class, scratch, l, c)?;
                for i in [1, 2] {
                    c.extend([
                        LocalGet(0),
                        cast(class),
                        LocalGet(1),
                        Call(virtual_call(
                            Builtin::Text(TextClass::CharacterIterator),
                            "getBeginIndex",
                            "()I",
                            l,
                        )?),
                        store(class, i),
                    ]);
                }
                if bi {
                    if let Self::Init(explicit) = self {
                        c.extend([LocalGet(0), cast(class)]);
                        if explicit {
                            nonnull(2, l, c);
                            c.push(LocalGet(2));
                        } else {
                            c.push(Call(static_call(
                                class,
                                BI,
                                "getLineInstance",
                                "()Ljava/text/BreakIterator;",
                                l,
                            )?));
                        }
                        c.push(store(class, 3));
                    }
                    field(class, 3, 0, c);
                    read_layout(class, tl, 2, c);
                    c.push(Call(virtual_call(
                        BI,
                        "setText",
                        "(Ljava/lang/String;)V",
                        l,
                    )?));
                }
            }
            Self::Position => field(class, 2, 0, c),
            Self::SetPosition | Self::Break => {
                c.push(LocalGet(1));
                field(class, 1, 0, c);
                c.push(I32Sub);
                read_layout(class, tl, 0, c);
                c.push(I32GtU);
                fail(l, c);
                if matches!(self, Self::SetPosition) {
                    c.extend([LocalGet(0), cast(class), LocalGet(1), store(class, 2)]);
                } else {
                    break_index(class, tl, 1, 2, l, c);
                }
            }
            Self::Range(layout) => {
                if !layout {
                    c.extend([
                        LocalGet(1),
                        LocalGet(2),
                        I32Eq,
                        If(BlockType::Empty),
                        F32Const(0f32.into()),
                        Return,
                        End,
                    ]);
                }
                locals.push(PAYLOAD);
                runs::range(class, tl, 1, 2, 3, l, c)?;
                if !layout {
                    c.push(Call(virtual_call(TL, "getAdvance", "()F", l)?));
                }
            }
            Self::Next(layout, full) => {
                let start = if full { 4 } else { 2 };
                let end = start + 1;
                let limit = start + 2;
                locals.extend([I, I, I, PAYLOAD]);
                field(class, 2, 0, c);
                c.push(LocalSet(start));
                read_layout(class, tl, 0, c);
                field(class, 1, 0, c);
                c.extend([I32Add, LocalSet(limit)]);
                c.extend([
                    LocalGet(start),
                    LocalGet(limit),
                    I32GeS,
                    If(BlockType::Empty),
                    if layout { NIL } else { LocalGet(start) },
                    Return,
                    End,
                ]);
                if full {
                    c.extend([LocalGet(2), LocalGet(start), I32LeS]);
                    fail(l, c);
                }
                read_layout(class, tl, 1, c);
                c.extend([RefAsNonNull, I32Const(7)]);
                break_index(class, tl, start, 1, l, c);
                field(class, 1, 0, c);
                c.extend([
                    I32Sub,
                    F32Const(0f32.into()),
                    Call(l.import(Import::TextCaret)),
                ]);
                field(class, 1, 0, c);
                c.push(I32Add);
                c.push(LocalSet(end));
                c.extend([LocalGet(end), LocalGet(limit), I32LtS, If(BlockType::Empty)]);
                field(class, 3, 0, c);
                c.push(LocalGet(end));
                field(class, 1, 0, c);
                c.extend([
                    I32Sub,
                    I32Const(1),
                    I32Add,
                    Call(virtual_call(BI, "preceding", "(I)I", l)?),
                ]);
                field(class, 1, 0, c);
                c.extend([
                    I32Add,
                    LocalTee(limit),
                    LocalGet(start),
                    I32GtS,
                    If(BlockType::Empty),
                    LocalGet(limit),
                    LocalSet(end),
                    Else,
                ]);
                if full {
                    c.extend([
                        LocalGet(3),
                        If(BlockType::Empty),
                        LocalGet(start),
                        LocalSet(end),
                        Else,
                    ]);
                }
                c.extend([
                    LocalGet(end),
                    LocalGet(start),
                    I32Eq,
                    If(BlockType::Empty),
                    LocalGet(start),
                    I32Const(1),
                    I32Add,
                    LocalSet(end),
                    End,
                ]);
                if full {
                    c.push(End);
                }
                c.extend([End, End]);
                if full {
                    c.extend([
                        LocalGet(end),
                        LocalGet(2),
                        I32GtS,
                        If(BlockType::Empty),
                        LocalGet(2),
                        LocalSet(end),
                        End,
                    ]);
                }
                if layout {
                    c.extend([
                        LocalGet(start),
                        LocalGet(end),
                        I32Eq,
                        If(BlockType::Empty),
                        NIL,
                        Return,
                        End,
                    ]);
                    runs::range(class, tl, start, end, start + 3, l, c)?;
                    c.extend([LocalGet(0), cast(class), LocalGet(end), store(class, 2)]);
                } else {
                    c.push(LocalGet(end));
                }
            }
            Self::Baseline => {
                measure(class, 8, l, c);
                c.push(I32TruncSatF32S);
            }
            Self::Visible => measure(class, 4, l, c),
            Self::Draw => {
                nonnull(1, l, c);
                locals.push(PAYLOAD);
                runs::draw(class, l, c, &mut locals)?;
                let graphics = Builtin::Desktop(Graphics);
                c.push(LocalGet(runs::FOREGROUND));
                c.extend([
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
                    LocalTee(4),
                ]);
                c.push(LocalGet(runs::FOREGROUND));
                c.extend([
                    Call(virtual_call(
                        Builtin::Desktop(Graphics2D),
                        "setPaint",
                        "(Ljava/awt/Paint;)V",
                        l,
                    )?),
                    LocalGet(4),
                    End,
                    LocalTee(10),
                ]);
                field(class, 3, 0, c);
                field(class, 4, 0, c);
                field(class, 1, 0, c);
                c.push(RefAsNonNull);
                let font = l.classes.load_builtin(FONT);
                for slot in [3, 2] {
                    field(class, 3, 0, c);
                    c.extend([
                        cast(font),
                        StructGet {
                            struct_type_index: font,
                            field_index: slot,
                        },
                    ]);
                    if slot == 3 {
                        c.push(RefAsNonNull);
                    }
                }
                c.extend([
                    Call(l.import(Import::TextRun)),
                    StructNew(l.builtin_instance(Builtin::Desktop(GlyphRun))),
                    LocalGet(2),
                    LocalGet(3),
                    Call(virtual_call(
                        Builtin::Desktop(Graphics2D),
                        "drawGlyphVector",
                        "(Ljava/awt/font/GlyphVector;FF)V",
                        l,
                    )?),
                ]);
                runs::decorations(class, 10, None, l, c)?;
                c.extend([
                    LocalGet(4),
                    RefIsNull,
                    I32Eqz,
                    If(BlockType::Empty),
                    LocalGet(4),
                    Call(virtual_call(graphics, "dispose", "()V", l)?),
                    End,
                ]);
            }
            Self::Description => {
                c.push(literal("java.awt.font.TextLayout[", l));
                field(class, 2, 0, c);
                let concat = virtual_call(
                    Builtin::String,
                    "concat",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    l,
                )?;
                c.extend([Call(concat), literal("]", l), Call(concat)]);
            }
            Self::Justify(create) => {
                if create {
                    c.extend([LocalGet(1), F32Const(0f32.into()), F32Le]);
                    fail(l, c);
                    field(class, 1, 0, c);
                    c.extend([
                        RefAsNonNull,
                        I32Const(6),
                        I32Const(0),
                        F32Const(0f32.into()),
                        Call(l.import(Import::TextCaret)),
                        If(BlockType::Empty),
                    ]);
                    exceptions::throw_new_with_message(
                        l.exception(Builtin::Error),
                        literal("Can't justify again.", l),
                        c,
                    );
                    c.push(End);
                    field(class, 0, 0, c);
                    field(class, 1, 0, c);
                    c.extend([
                        RefAsNonNull,
                        LocalGet(1),
                        Call(l.import(Import::TextJustify)),
                    ]);
                    for i in 2..7 {
                        field(class, i, 0, c);
                    }
                    c.push(NIL); // Justification changes the path lengths.
                    c.push(StructNew(class));
                }
            }
            Self::Geometry(op) => {
                let font = l.classes.load_builtin(FONT);
                field(class, 1, 0, c);
                c.push(RefAsNonNull);
                for slot in [3, 2] {
                    field(class, 3, 0, c);
                    c.extend([
                        cast(font),
                        StructGet {
                            struct_type_index: font,
                            field_index: slot,
                        },
                    ]);
                    if slot == 3 {
                        c.push(RefAsNonNull);
                    }
                }
                if op == 3 {
                    return font::pixels(class, 4, 1, Import::TextPixels, l, c);
                }
                c.push(I32Const(op));
                if op == 1 {
                    for slot in 1..=2 {
                        c.push(LocalGet(slot));
                        field(class, 0, 0, c);
                        c.push(I32GtU);
                        fail(l, c);
                    }
                    c.extend([LocalGet(1), LocalGet(2)]);
                } else {
                    c.push(I32Const(0));
                    field(class, 0, 0, c);
                }
                c.extend([F32Const(0f32.into()), F32Const(0f32.into())]);
                let path = Builtin::Desktop(PathDouble);
                c.extend([
                    Call(l.import(Import::TextGeometry)),
                    StructNew(l.builtin_instance(path)),
                ]);
                match op {
                    0 => {
                        locals.push(PAYLOAD);
                        c.extend([LocalSet(2)]);
                        runs::outline(class, l, c, &mut locals)?;
                        c.extend([
                            LocalGet(1),
                            RefIsNull,
                            I32Eqz,
                            If(BlockType::Empty),
                            LocalGet(2),
                            LocalGet(1),
                            Call(virtual_call(
                                path,
                                "transform",
                                "(Ljava/awt/geom/AffineTransform;)V",
                                l,
                            )?),
                            End,
                            LocalGet(2),
                        ]);
                    }
                    2 => c.push(Call(virtual_call(
                        path,
                        "getBounds2D",
                        "()Ljava/awt/geom/Rectangle2D;",
                        l,
                    )?)),
                    _ => {}
                }
            }
            Self::Carets(n) => {
                c.push(LocalGet(1));
                field(class, 0, 0, c);
                c.push(I32GtU);
                fail(l, c);
                let left = n + 1;
                let right = n + 2;
                locals.extend([PAYLOAD, PAYLOAD]);
                let ht = l.builtin_instance(HIT);
                c.extend([
                    LocalGet(1),
                    I32Const(1),
                    StructNew(ht),
                    LocalSet(left),
                    LocalGet(1),
                    I32Const(1),
                    I32Sub,
                    I32Const(0),
                    StructNew(ht),
                    LocalSet(right),
                ]);
                if n == 3 {
                    nonnull(3, l, c);
                    c.extend([LocalGet(3),LocalGet(left),LocalGet(right),LocalGet(0),Call(virtual_call(Builtin::Desktop(CaretPolicy),"getStrongCaret","(Ljava/awt/font/TextHitInfo;Ljava/awt/font/TextHitInfo;Ljava/awt/font/TextLayout;)Ljava/awt/font/TextHitInfo;",l)?),LocalGet(right),RefEq,If(BlockType::Empty),LocalGet(left),LocalGet(right),LocalSet(left),LocalSet(right),End]);
                }
                let desc = if n >= 2 {
                    "(Ljava/awt/font/TextHitInfo;Ljava/awt/geom/Rectangle2D;)Ljava/awt/Shape;"
                } else {
                    "(Ljava/awt/font/TextHitInfo;)Ljava/awt/Shape;"
                };
                let shape = virtual_call(TL, "getCaretShape", desc, l)?;
                for slot in [left, right] {
                    if slot == right {
                        c.extend([
                            LocalGet(0),
                            LocalGet(left),
                            Call(virtual_call(TL, "getVisualOtherHit", WITH_HIT, l)?),
                            LocalGet(right),
                            Call(virtual_call(
                                HIT,
                                "equals",
                                "(Ljava/awt/font/TextHitInfo;)Z",
                                l,
                            )?),
                            I32Eqz,
                            If(BlockType::Result(PAYLOAD)),
                        ]);
                    }
                    c.extend([LocalGet(0), LocalGet(slot)]);
                    if n >= 2 {
                        c.push(LocalGet(2));
                    }
                    c.push(Call(shape));
                }
                c.extend([
                    Else,
                    NIL,
                    End,
                    ArrayNewFixed {
                        array_type_index: l.classes.load("[Ljava/awt/Shape;")?,
                        array_size: 2,
                    },
                ]);
            }
            Self::Highlight(..) | Self::Ranges => {
                let (visual, bounds) = match self {
                    Self::Highlight(visual, bounds) => (visual, bounds),
                    _ => (true, false),
                };
                field(class, 1, 0, c);
                c.push(RefAsNonNull);
                for slot in 1..=2 {
                    if visual {
                        c.extend([LocalGet(slot), RefIsNull]);
                        fail(l, c);
                        c.extend([
                            LocalGet(slot),
                            Call(virtual_call(HIT, "getInsertionIndex", "()I", l)?),
                        ]);
                    } else {
                        c.push(LocalGet(slot));
                    }
                    field(class, 0, 0, c);
                    c.push(I32GtU);
                    fail(l, c);
                    if visual {
                        field(hit, 0, slot, c);
                        c.extend([I32Const(1), I32Shl]);
                        field(hit, 1, slot, c);
                        c.extend([I32Eqz, I32Or]);
                    } else {
                        c.push(LocalGet(slot));
                    }
                }
                if matches!(self, Self::Ranges) {
                    let ints = l.classes.load("[I")?;
                    c.extend([
                        I32Const(0),
                        ArrayNewDefault(ints),
                        Call(l.import(Import::TextVisualRanges)),
                        cast(ints),
                    ]);
                } else {
                    c.extend([I32Const(i32::from(visual)), I32Const(i32::from(bounds))]);
                    if bounds {
                        c.extend([LocalGet(3), RefIsNull]);
                        fail(l, c);
                        for name in ["getMinX", "getMinY", "getMaxX", "getMaxY"] {
                            c.extend([
                                LocalGet(3),
                                Call(virtual_call(
                                    Builtin::Desktop(RectangularShape),
                                    name,
                                    "()D",
                                    l,
                                )?),
                            ]);
                        }
                    } else {
                        for _ in 0..4 {
                            c.push(F64Const(0f64.into()));
                        }
                    }
                    c.extend([
                        Call(l.import(Import::TextHighlight)),
                        StructNew(l.builtin_instance(Builtin::Desktop(PathDouble))),
                    ]);
                }
            }
            // The typed overload delegates to Object.equals in JDK 25.
            Self::Equal => c.extend([LocalGet(0), LocalGet(1), RefEq]),
            Self::Move(op, arg @ (1 | 2)) => {
                let name = if op == 3 {
                    "getNextLeftHit"
                } else {
                    "getNextRightHit"
                };
                if arg == 1 {
                    c.extend([
                        Call(l.initialize(tl)),
                        LocalGet(0),
                        LocalGet(1),
                        GlobalGet(l.object_constant(TL, "DEFAULT_CARET_POLICY").index),
                        Call(virtual_call(TL, name, POLICY, l)?),
                    ]);
                } else {
                    c.push(LocalGet(1));
                    field(class, 0, 0, c);
                    c.extend([I32GtU, LocalGet(2), RefIsNull, I32Or]);
                    fail(l, c);
                    let strong = virtual_call(
                        Builtin::Desktop(CaretPolicy),
                        "getStrongCaret",
                        "(Ljava/awt/font/TextHitInfo;Ljava/awt/font/TextHitInfo;Ljava/awt/font/TextLayout;)Ljava/awt/font/TextHitInfo;",
                        l,
                    )?;
                    // Resolve the insertion offset before moving, then choose
                    // between the two hits at the destination in visual order.
                    let ht = l.builtin_instance(HIT);
                    locals.push(PAYLOAD);
                    c.extend([
                        LocalGet(0),
                        LocalGet(2),
                        LocalGet(1),
                        I32Const(1),
                        StructNew(ht),
                        LocalGet(1),
                        I32Const(1),
                        I32Sub,
                        I32Const(0),
                        StructNew(ht),
                        LocalGet(0),
                        Call(strong),
                        Call(virtual_call(TL, name, WITH_HIT, l)?),
                        LocalTee(3),
                        RefIsNull,
                        If(BlockType::Empty),
                        NIL,
                        Return,
                        End,
                        LocalGet(2),
                        LocalGet(0),
                        LocalGet(3),
                        Call(virtual_call(TL, "getVisualOtherHit", WITH_HIT, l)?),
                        LocalGet(3),
                        LocalGet(0),
                        Call(strong),
                    ]);
                }
            }
            Self::HitTest(_) | Self::Move(..) => {
                let op = if let Self::Move(op, _) = self { op } else { 2 };
                let local = match self {
                    Self::HitTest(true) => 4,
                    Self::HitTest(false) => 3,
                    _ => 2,
                };
                locals.push(I);
                if let Self::HitTest(bounded) = self {
                    if bounded {
                        nonnull(3, l, c);
                    }
                    field(class, 1, 0, c);
                    c.extend([
                        RefAsNonNull,
                        LocalGet(1),
                        LocalGet(2),
                        I32Const(i32::from(bounded)),
                    ]);
                    for name in ["getMinX", "getMaxX"] {
                        if bounded {
                            c.extend([
                                LocalGet(3),
                                Call(virtual_call(
                                    Builtin::Desktop(RectangularShape),
                                    name,
                                    "()D",
                                    l,
                                )?),
                            ]);
                        } else {
                            c.push(F64Const(0f64.into()));
                        }
                    }
                    c.push(Call(l.import(Import::TextHitTest)));
                } else {
                    c.extend([LocalGet(1), RefIsNull]);
                    fail(l, c);
                    c.extend([
                        LocalGet(1),
                        Call(virtual_call(HIT, "getInsertionIndex", "()I", l)?),
                    ]);
                    field(class, 0, 0, c);
                    c.push(I32GtU);
                    fail(l, c);
                    field(class, 1, 0, c);
                    c.extend([RefAsNonNull, I32Const(op)]);
                    hit_code(hit, l, c);
                    c.extend([F32Const(0f32.into()), Call(l.import(Import::TextCaret))]);
                }
                c.push(LocalSet(local));
                let load = |c: &mut Vec<W<'static>>| c.push(LocalGet(local));
                load(c);
                c.extend([
                    I32Const(i32::MIN),
                    I32Eq,
                    If(BlockType::Empty),
                    NIL,
                    Return,
                    End,
                ]);
                load(c);
                c.extend([I32Const(1), I32ShrS]);
                load(c);
                c.extend([
                    I32Const(1),
                    I32And,
                    I32Eqz,
                    StructNew(l.builtin_instance(HIT)),
                ]);
            }
            Self::Point | Self::Info(_) | Self::Caret(_) => {
                if matches!(self, Self::Point) {
                    nonnull(1, l, c);
                    nonnull(2, l, c);
                } else {
                    c.extend([LocalGet(1), RefIsNull]);
                    fail(l, c);
                }
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(HIT, "getInsertionIndex", "()I", l)?),
                ]);
                field(class, 0, 0, c);
                c.push(I32GtU);
                fail(l, c);
                if matches!(self, Self::Caret(true)) {
                    c.extend([LocalGet(2), RefIsNull]);
                    fail(l, c);
                }
                if matches!(self, Self::Info(true)) {
                    nonnull(2, l, c);
                }
                let pos = |op, l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
                    field(class, 1, 0, c);
                    c.extend([RefAsNonNull, I32Const(op)]);
                    hit_code(hit, l, c);
                    c.extend([
                        F32Const(0f32.into()),
                        Call(l.import(Import::TextCaret)),
                        F32ReinterpretI32,
                    ]);
                };
                if matches!(self, Self::Point) {
                    c.push(LocalGet(2));
                    pos(18, l, c);
                    c.push(F64PromoteF32);
                    pos(19, l, c);
                    c.extend([
                        F64PromoteF32,
                        Call(virtual_call(
                            Builtin::Desktop(Point2D),
                            "setLocation",
                            "(DD)V",
                            l,
                        )?),
                    ]);
                } else {
                    if let Self::Info(bounds) = self {
                        let bottom = if bounds { 3 } else { 2 };
                        let slope = bottom + 1;
                        locals.extend([ValType::F32; 2]);
                        pos(16, l, c);
                        pos(17, l, c);
                        c.extend([LocalTee(bottom), F32Sub, F64PromoteF32]);
                        if bounds {
                            c.extend([LocalGet(2), Call(virtual_call(Builtin::Desktop(Rectangle2D), "getHeight", "()D", l)?)]);
                        } else {
                            measure(class, 1, l, c);
                            measure(class, 2, l, c);
                            c.extend([F32Add, F64PromoteF32]);
                        }
                        c.extend([F64Div, F32DemoteF64, LocalTee(slope), F64PromoteF32]);
                        if bounds {
                            c.extend([LocalGet(2), Call(virtual_call(Builtin::Desktop(RectangularShape), "getMaxY", "()D", l)?)]);
                        } else {
                            measure(class, 2, l, c);
                            c.push(F64PromoteF32);
                        }
                        c.extend([F64Mul, LocalGet(bottom), F64PromoteF32, F64Add, F32DemoteF64, LocalGet(slope)]);
                    }
                    if matches!(self, Self::Info(_)) {
                        pos(14, l, c);
                        pos(11, l, c);
                        pos(15, l, c);
                        pos(12, l, c);
                        c.push(ArrayNewFixed {
                            array_type_index: l.classes.load("[F")?,
                            array_size: 6,
                        });
                    } else {
                        for op in 20..=23 {
                            pos(op, l, c);
                        }
                        c.push(StructNew(l.builtin_instance(Builtin::Desktop(LineFloat))));
                    }
                }
            }
        }
        Ok(locals)
    }
}
fn store(class: u32, field_index: u32) -> W<'static> {
    StructSet {
        struct_type_index: class,
        field_index,
    }
}
fn fail<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(If(BlockType::Empty));
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(End);
}
fn read_layout(class: u32, tl: u32, i: u32, c: &mut Vec<W<'static>>) {
    field(class, 0, 0, c);
    c.extend([
        cast(tl),
        StructGet {
            struct_type_index: tl,
            field_index: i,
        },
    ]);
}
fn break_index<R: Read + Seek>(
    class: u32,
    tl: u32,
    start: u32,
    width: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    read_layout(class, tl, 1, c);
    c.extend([RefAsNonNull, I32Const(1), LocalGet(start)]);
    field(class, 1, 0, c);
    c.extend([I32Sub, LocalGet(width), Call(l.import(Import::TextCaret))]);
    field(class, 1, 0, c);
    c.push(I32Add);
}
fn plain_range<R: Read + Seek>(
    class: u32,
    tl: u32,
    start: u32,
    end: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, ctor) = collections::constructor(class, TL, CTOR, l)?;
    c.extend([StructNewDefault(ty), LocalTee(temp)]);
    read_layout(class, tl, 2, c);
    for i in [start, end] {
        c.push(LocalGet(i));
        field(class, 1, 0, c);
        c.push(I32Sub);
    }
    c.push(Call(virtual_call(
        Builtin::String,
        "substring",
        "(II)Ljava/lang/String;",
        l,
    )?));
    for i in [3, 4] {
        read_layout(class, tl, i, c);
    }
    c.extend([Call(ctor), LocalGet(temp), cast(tl)]);
    read_layout(class, tl, 5, c);
    c.extend([store(tl, 5), LocalGet(temp)]);
    Ok(())
}
fn measure<R: Read + Seek>(class: u32, i: i32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    field(class, 1, 0, c);
    c.extend([
        RefAsNonNull,
        I32Const(i),
        Call(l.import(Import::TextMeasure)),
    ]);
}
fn hit_code<R: Read + Seek>(hit: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    nonnull(1, l, c);
    field(hit, 0, 1, c);
    c.extend([I32Const(1), I32Shl]);
    field(hit, 1, 1, c);
    c.extend([I32Eqz, I32Or]);
}
