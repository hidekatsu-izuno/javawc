//! Inline graphics use the caller's baseline and draw through Graphics.
use super::*;
use crate::wasm::bytecode::link::NULL_REF;

const BASE: Builtin = Builtin::Desktop(GraphicAttribute);
const ALIGN: u32 = 0;
// The first subclass field holds the source image or shape.
const SOURCE: u32 = 1;
const STROKE: u32 = 2;
const SHAPE_BOUNDS: u32 = 3;
const WIDTH: u32 = 2;
const HEIGHT: u32 = 3;
const X: u32 = 4;
const Y: u32 = 5;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Init,
    Abstract,
    Bounds,
    Outline,
    Justification,
    ShapeInit,
    Extent(&'static str),
    ShapeBounds,
    ShapeDraw,
    ShapeOutline,
    ShapeEquals,
    ImageInit(bool),
    Advance,
    Ascent,
    Descent,
    ImageBounds,
    Draw,
    Hash,
    Equals,
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        use Op::*;
        match self {
            Abstract => c.push(W::Unreachable),
            Init | ImageInit(_) | ShapeInit => {
                let slot = if matches!(self, Init) { 1 } else { 2 };
                c.extend([
                    W::LocalGet(slot),
                    W::I32Const(2),
                    W::I32Add,
                    W::I32Const(4),
                    W::I32GtU,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::IllegalArgumentException),
                    literal("bad alignment", l),
                    c,
                );
                c.extend([W::End, W::LocalGet(0), cast(class), W::LocalGet(slot)]);
                set(class, ALIGN, c);
                if !matches!(self, Init) {
                    nonnull(1, l, c);
                    c.extend([W::LocalGet(0), cast(class), W::LocalGet(1)]);
                    set(class, SOURCE, c);
                }
                if matches!(self, ShapeInit) {
                    c.extend([W::LocalGet(0), cast(class), W::LocalGet(3)]);
                    set(class, STROKE, c);
                    // The layout bounds are captured once. Drawing and outlines
                    // still use the original (possibly mutable) shape.
                    c.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            Builtin::Desktop(Shape),
                            "getBounds2D",
                            "()Ljava/awt/geom/Rectangle2D;",
                            l,
                        )?),
                    ]);
                    set(class, SHAPE_BOUNDS, c);
                }
                if let ImageInit(origin) = self {
                    for (i, name) in [(WIDTH, "getWidth"), (HEIGHT, "getHeight")] {
                        c.extend([
                            W::LocalGet(0),
                            cast(class),
                            W::LocalGet(1),
                            W::RefNull(NULL_REF),
                            W::Call(virtual_call(
                                Builtin::Desktop(Image),
                                name,
                                "(Ljava/awt/image/ImageObserver;)I",
                                l,
                            )?),
                            W::F32ConvertI32S,
                        ]);
                        set(class, i, c);
                    }
                    if origin {
                        for (i, arg) in [(X, 3), (Y, 4)] {
                            c.extend([W::LocalGet(0), cast(class), W::LocalGet(arg)]);
                            set(class, i, c);
                        }
                    }
                }
            }
            Bounds => {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(BASE, "getAscent", "()F", l)?),
                    W::LocalSet(1),
                    W::F32Const(0.0.into()),
                    W::LocalGet(1),
                    W::F32Neg,
                    W::LocalGet(0),
                    W::Call(virtual_call(BASE, "getAdvance", "()F", l)?),
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::Call(virtual_call(BASE, "getDescent", "()F", l)?),
                    W::F32Add,
                    W::StructNew(l.builtin_instance(rectangle::FLOAT)),
                ]);
                return Ok(vec![ValType::F32]);
            }
            Outline | ShapeOutline => {
                if matches!(self, ShapeOutline) {
                    field(class, SOURCE, 0, c);
                } else {
                    c.extend([
                        W::LocalGet(0),
                        W::Call(virtual_call(
                            BASE,
                            "getBounds",
                            "()Ljava/awt/geom/Rectangle2D;",
                            l,
                        )?),
                    ]);
                }
                c.extend([
                    W::LocalSet(2),
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(2),
                    W::Else,
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        TX,
                        "createTransformedShape",
                        "(Ljava/awt/Shape;)Ljava/awt/Shape;",
                        l,
                    )?),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Justification => {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(BASE, "getAdvance", "()F", l)?),
                    W::LocalTee(1),
                    W::F32Const(0.0.into()),
                    W::F32Lt,
                ]);
                fail(Builtin::IllegalArgumentException, l, c);
                c.extend([W::LocalGet(1), W::I32Const(0), W::I32Const(2)]);
                for _ in 0..2 {
                    c.extend([W::LocalGet(1), W::F32Const(3.0.into()), W::F32Div]);
                }
                c.extend([
                    W::I32Const(0),
                    W::I32Const(1),
                    W::F32Const(0.0.into()),
                    W::F32Const(0.0.into()),
                    W::StructNew(l.builtin_instance(Builtin::Desktop(GlyphJustificationInfo))),
                ]);
                return Ok(vec![ValType::F32]);
            }
            Advance | Descent | Ascent => {
                c.push(W::F32Const(0.0.into()));
                if matches!(self, Ascent) {
                    field(class, Y, 0, c);
                } else {
                    let (extent, origin) = if matches!(self, Advance) {
                        (WIDTH, X)
                    } else {
                        (HEIGHT, Y)
                    };
                    field(class, extent, 0, c);
                    field(class, origin, 0, c);
                    c.push(W::F32Sub);
                }
                c.push(W::F32Max);
            }
            Extent(getter) => {
                c.push(W::F64Const(0.0.into()));
                field(class, SHAPE_BOUNDS, 0, c);
                c.push(W::Call(virtual_call(
                    Builtin::Desktop(RectangularShape),
                    getter,
                    "()D",
                    l,
                )?));
                if getter == "getMinY" {
                    c.push(W::F64Neg);
                }
                c.extend([W::F64Max, W::F32DemoteF64]);
            }
            ShapeBounds => {
                for name in ["getX", "getY", "getWidth", "getHeight"] {
                    field(class, SHAPE_BOUNDS, 0, c);
                    c.extend([
                        W::Call(virtual_call(
                            Builtin::Desktop(RectangularShape),
                            name,
                            "()D",
                            l,
                        )?),
                        W::F32DemoteF64,
                    ]);
                    if matches!(name, "getWidth" | "getHeight") {
                        field(class, STROKE, 0, c);
                        c.extend([W::F32ConvertI32S, W::F32Add]);
                    }
                }
                c.push(W::StructNew(l.builtin_instance(rectangle::FLOAT)));
            }
            ShapeDraw => return draw_shape(class, l, c),
            ImageBounds => {
                for i in [X, Y] {
                    field(class, i, 0, c);
                    c.push(W::F32Neg);
                }
                for i in [WIDTH, HEIGHT] {
                    field(class, i, 0, c);
                }
                c.push(W::StructNew(l.builtin_instance(rectangle::FLOAT)));
            }
            Draw => {
                nonnull(1, l, c);
                c.push(W::LocalGet(1));
                field(class, SOURCE, 0, c);
                for (arg, origin) in [(2, X), (3, Y)] {
                    c.push(W::LocalGet(arg));
                    field(class, origin, 0, c);
                    c.extend([W::F32Sub, W::I32TruncSatF32S]);
                }
                c.extend([
                    W::RefNull(NULL_REF),
                    W::Call(virtual_call(
                        Builtin::Desktop(Graphics),
                        "drawImage",
                        "(Ljava/awt/Image;IILjava/awt/image/ImageObserver;)Z",
                        l,
                    )?),
                    W::Drop,
                ]);
            }
            Hash => {
                field(class, SOURCE, 0, c);
                c.push(W::Call(virtual_call(
                    Builtin::Object,
                    "hashCode",
                    "()I",
                    l,
                )?));
            }
            Equals | ShapeEquals => {
                c.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                ]);
                let fields: &[u32] = if matches!(self, ShapeEquals) {
                    &[STROKE, ALIGN]
                } else {
                    &[X, Y, ALIGN]
                };
                for &i in fields {
                    field(class, i, 0, c);
                    field(class, i, 1, c);
                    c.push(if matches!(i, X | Y) {
                        W::F32Ne
                    } else {
                        W::I32Ne
                    });
                    c.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
                }
                field(class, SOURCE, 0, c);
                field(class, SOURCE, 1, c);
                c.push(W::Call(virtual_call(
                    Builtin::Object,
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?));
            }
        }
        Ok(vec![])
    }
}

// Restore the caller's graphics translation even if a custom Shape throws.
fn draw_shape<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ERROR: u32 = 4;
    nonnull(1, l, c);
    let translate = virtual_call(Builtin::Desktop(Graphics), "translate", "(II)V", l)?;
    let shift = |reverse: bool, c: &mut Vec<W<'static>>| {
        c.push(W::LocalGet(1));
        for slot in [2, 3] {
            if reverse {
                c.push(W::I32Const(0));
            }
            c.extend([W::LocalGet(slot), W::I32TruncSatF32S]);
            if reverse {
                c.push(W::I32Sub);
            }
        }
        c.push(W::Call(translate));
    };
    shift(false, c);
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    field(class, STROKE, 0, c);
    c.push(W::If(BlockType::Empty));
    for name in ["draw", "fill"] {
        c.push(W::LocalGet(1));
        field(class, SOURCE, 0, c);
        c.push(W::Call(virtual_call(
            Builtin::Desktop(Graphics2D),
            name,
            "(Ljava/awt/Shape;)V",
            l,
        )?));
        c.push(if name == "draw" { W::Else } else { W::End });
    }
    c.push(W::Br(2));
    exceptions::close_catch(c);
    c.extend([W::LocalSet(ERROR), W::End]);
    shift(true, c);
    c.extend([
        W::LocalGet(ERROR),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ERROR),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}
