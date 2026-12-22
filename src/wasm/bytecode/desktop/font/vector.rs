//! GlyphVector access to mutable physical glyph runs.
use super::*;
use crate::wasm::bytecode::NIL;
use W::*;
const VECTOR: Builtin = Builtin::Desktop(GlyphVector);
const SHAPE: Builtin = Builtin::Desktop(Shape);
const BOUNDS: &str = "()Ljava/awt/geom/Rectangle2D;";
const MATRIX: &str = "()Ljava/awt/geom/AffineTransform;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Reset,
    SetPosition,
    SetMatrix,
    Matrix,
    Flags,
    Equal,
    Hash,
    Logical,
    Visual,
    GlyphBounds(bool),
    Outline(bool, bool),
    Pixel(bool),
}
impl Op {
    pub(super) fn base(self) -> bool {
        matches!(
            self,
            Self::Flags | Self::Pixel(_) | Self::Outline(true, true)
        )
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        base: bool,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if base {
            match self {
                Self::Flags => c.push(I32Const(0)),
                Self::Outline(true, true) => {
                    c.extend([
                        LocalGet(2),
                        F64PromoteF32,
                        LocalGet(3),
                        F64PromoteF32,
                        Call(static_call(
                            class,
                            TX,
                            "getTranslateInstance",
                            "(DD)Ljava/awt/geom/AffineTransform;",
                            l,
                        )?),
                        LocalGet(0),
                        LocalGet(1),
                        Call(virtual_call(
                            VECTOR,
                            "getGlyphOutline",
                            "(I)Ljava/awt/Shape;",
                            l,
                        )?),
                        Call(virtual_call(
                            TX,
                            "createTransformedShape",
                            "(Ljava/awt/Shape;)Ljava/awt/Shape;",
                            l,
                        )?),
                    ]);
                }
                Self::Pixel(one) => {
                    c.push(LocalGet(0));
                    if one {
                        c.extend([
                            LocalGet(1),
                            Call(virtual_call(
                                VECTOR,
                                "getGlyphVisualBounds",
                                "(I)Ljava/awt/Shape;",
                                l,
                            )?),
                        ]);
                    } else {
                        c.push(Call(virtual_call(VECTOR, "getVisualBounds", BOUNDS, l)?));
                    }
                    c.push(Call(virtual_call(
                        SHAPE,
                        "getBounds",
                        "()Ljava/awt/Rectangle;",
                        l,
                    )?));
                    let offset = 2 + u32::from(one);
                    c.push(LocalTee(offset + 2));
                    for i in [offset, offset + 1] {
                        c.extend([LocalGet(i), F32Floor, I32TruncSatF32S]);
                    }
                    c.extend([
                        Call(virtual_call(
                            Builtin::Desktop(Rectangle),
                            "translate",
                            "(II)V",
                            l,
                        )?),
                        LocalGet(offset + 2),
                    ]);
                    return Ok(vec![PAYLOAD]);
                }
                _ => c.push(Unreachable),
            }
            return Ok(vec![]);
        }
        let indexed = matches!(
            self,
            Self::SetPosition
                | Self::SetMatrix
                | Self::Matrix
                | Self::GlyphBounds(_)
                | Self::Outline(true, _)
                | Self::Pixel(true)
        );
        if indexed {
            c.push(LocalGet(1));
            handle(class, 2, c);
            c.extend([
                I32Const(0),
                I32Const(0),
                Call(l.import(Import::GlyphInfo)),
                if matches!(self, Self::SetPosition) {
                    I32GtU
                } else {
                    I32GeU
                },
            ]);
            fail(Builtin::IndexOutOfBoundsException, l, c);
        }
        if matches!(self, Self::Equal) {
            c.extend([
                LocalGet(1),
                RefTestNonNull(HeapType::Concrete(class)),
                I32Eqz,
                If(BlockType::Empty),
                I32Const(0),
                Return,
                End,
            ]);
            for (slot, ty) in [(0, Builtin::Desktop(Font)), (1, FRC)] {
                field(class, slot, 0, c);
                field(class, slot, 1, c);
                c.extend([
                    Call(virtual_call(ty, "equals", "(Ljava/lang/Object;)Z", l)?),
                    I32Eqz,
                    If(BlockType::Empty),
                    I32Const(0),
                    Return,
                    End,
                ]);
            }
        }
        handle(class, 2, c);
        match self {
            Self::Reset => c.extend([
                I32Const(-1),
                F32Const(0.0.into()),
                F32Const(0.0.into()),
                Call(l.import(Import::GlyphEdit)),
            ]),
            Self::SetPosition => {
                nonnull(2, l, c);
                c.push(LocalGet(1));
                for name in ["getX", "getY"] {
                    c.extend([
                        LocalGet(2),
                        Call(virtual_call(Builtin::Desktop(Point2D), name, "()D", l)?),
                        F32DemoteF64,
                    ]);
                }
                c.push(Call(l.import(Import::GlyphEdit)));
            }
            Self::SetMatrix => {
                c.extend([LocalGet(2), RefIsNull, If(BlockType::Empty)]);
                affine::identity(l, c);
                c.extend([LocalSet(2), End, LocalGet(1)]);
                let tx = l.classes.load_builtin(TX);
                for i in 0..6 {
                    field(tx, i, 2, c);
                }
                c.push(Call(l.import(Import::GlyphSetMatrix)));
            }
            Self::Matrix => {
                c.extend([
                    LocalGet(1),
                    Call(l.import(Import::GlyphMatrix)),
                    I32Const(-1),
                    StructNew(l.builtin_instance(TX)),
                    LocalTee(2),
                    Call(virtual_call(TX, "isIdentity", "()Z", l)?),
                    If(BlockType::Result(PAYLOAD)),
                    NIL,
                    Else,
                    LocalGet(2),
                    End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Flags => c.extend([I32Const(0), I32Const(3), Call(l.import(Import::GlyphInfo))]),
            Self::Hash => {
                // Position and transform edits preserve the vector's hash.
                c.extend([I32Const(0), I32Const(0), Call(l.import(Import::GlyphInfo))]);
                field(class, 0, 0, c);
                c.extend([Call(virtual_call(Builtin::Desktop(Font), "hashCode", "()I", l)?), I32Xor]);
            }
            Self::Equal => {
                field(class, 2, 1, c);
                c.extend([RefAsNonNull, Call(l.import(Import::GlyphEquals))]);
            }
            Self::Logical => c.extend([
                Call(l.import(Import::GlyphLogical)),
                StructNew(l.builtin_instance(Builtin::Desktop(RectangleFloat))),
            ]),
            _ => {
                c.push(if indexed { LocalGet(1) } else { I32Const(-1) });
                c.push(I32Const(i32::from(matches!(self, Self::GlyphBounds(true)))));
                let offset = 1 + u32::from(indexed) + u32::from(matches!(self, Self::Pixel(_)));
                if matches!(self, Self::Outline(_, true) | Self::Pixel(_)) {
                    c.extend([LocalGet(offset), LocalGet(offset + 1)]);
                } else {
                    c.extend([F32Const(0.0.into()), F32Const(0.0.into())]);
                }
                c.extend([
                    I32Const(i32::from(l.classes.target_release() >= 21)),
                    Call(l.import(Import::GlyphGeometry)),
                    StructNew(l.builtin_instance(Builtin::Desktop(GeneralPath))),
                ]);
                if matches!(self, Self::Pixel(_)) {
                    let local = offset + 2;
                    c.extend([
                        LocalTee(local),
                        LocalGet(offset - 1),
                        RefIsNull,
                        If(BlockType::Result(PAYLOAD)),
                    ]);
                    field(class, 1, 0, c);
                    c.extend([
                        Else,
                        LocalGet(offset - 1),
                        End,
                        Call(virtual_call(FRC, "getTransform", MATRIX, l)?),
                        Call(virtual_call(
                            Builtin::Desktop(Path2D),
                            "transform",
                            "(Ljava/awt/geom/AffineTransform;)V",
                            l,
                        )?),
                        LocalGet(local),
                        Call(virtual_call(
                            SHAPE,
                            "getBounds",
                            "()Ljava/awt/Rectangle;",
                            l,
                        )?),
                    ]);
                    return Ok(vec![PAYLOAD]);
                }
                if matches!(self, Self::Visual | Self::GlyphBounds(false)) {
                    c.push(Call(virtual_call(SHAPE, "getBounds2D", BOUNDS, l)?));
                }
            }
        }
        Ok(vec![])
    }
}
