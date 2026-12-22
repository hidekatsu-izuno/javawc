//! Convert each text input to a checked UTF-16 range before calling the face.
use super::*;
use W::*;
const ITER: Builtin = Builtin::Text(crate::wasm::bytecode::text::Class::CharacterIterator);
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Bounds(Input),
    Coverage(Input),
    Requires,
    IteratorGlyphs,
    Max,
}
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Input {
    String,
    Slice,
    Chars,
    Iterator,
}
impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let ty = l.classes.load("[C")?;
        let (input, text, frc, base) = match self {
            Self::Bounds(Input::String) => (Input::String, 1, 2, 3),
            Self::Bounds(i) => (i, 1, 4, 5),
            Self::Coverage(Input::String) => (Input::String, 1, 0, 2),
            Self::Coverage(i) => (i, 1, 0, 4),
            Self::Requires => (Input::Chars, 0, 0, 3),
            Self::Max => (Input::Chars, 0, 1, 2),
            Self::IteratorGlyphs => (Input::Iterator, 2, 1, 3),
        };
        let [buf, begin, limit, index, offset] = [0, 1, 2, 3, 4].map(|i| base + i);
        if frc != 0 {
            nonnull(frc, l, c);
        }
        if matches!(self, Self::Max) {
            c.extend([
                I32Const(0),
                ArrayNewDefault(ty),
                LocalSet(buf),
                I32Const(-1),
                LocalSet(limit),
            ]);
        } else {
            nonnull(text, l, c);
            if matches!(input, Input::Iterator) {
                let get = |name, l: &mut Linker<R>| virtual_call(ITER, name, "()I", l);
                c.extend([
                    LocalGet(text),
                    Call(get("getBeginIndex", l)?),
                    LocalSet(begin),
                    LocalGet(text),
                    Call(get("getEndIndex", l)?),
                    LocalSet(limit),
                ]);
                if !matches!(self, Self::IteratorGlyphs) {
                    c.extend([
                        LocalGet(2),
                        LocalGet(begin),
                        I32LtS,
                        LocalGet(3),
                        LocalGet(limit),
                        I32GtS,
                        I32Or,
                        LocalGet(2),
                        LocalGet(3),
                        I32GtS,
                        I32Or,
                    ]);
                    fail(Builtin::IndexOutOfBoundsException, l, c);
                    c.extend([LocalGet(2), LocalSet(begin), LocalGet(3), LocalSet(limit)]);
                }
                if matches!(self, Self::Bounds(_)) {
                    c.extend([
                        LocalGet(text),
                        LocalGet(begin),
                        Call(virtual_call(ITER, "setIndex", "(I)C", l)?),
                        Drop,
                    ]);
                }
                c.extend([
                    LocalGet(begin),
                    LocalTee(offset),
                    LocalSet(index),
                    LocalGet(limit),
                    LocalGet(begin),
                    I32Sub,
                    ArrayNewDefault(ty),
                    LocalSet(buf),
                    Block(BlockType::Empty),
                    Loop(BlockType::Empty),
                    LocalGet(index),
                    LocalGet(limit),
                    I32GeS,
                    BrIf(1),
                    LocalGet(buf),
                    cast(ty),
                    LocalGet(index),
                    LocalGet(begin),
                    I32Sub,
                    LocalGet(text),
                ]);
                if matches!(self, Self::Bounds(_)) {
                    c.extend([
                        Call(virtual_call(ITER, "current", "()C", l)?),
                        ArraySet(ty),
                        LocalGet(text),
                        Call(virtual_call(ITER, "next", "()C", l)?),
                        Drop,
                    ]);
                } else {
                    c.extend([
                        LocalGet(index),
                        Call(virtual_call(ITER, "setIndex", "(I)C", l)?),
                        ArraySet(ty),
                    ]);
                }
                c.extend([
                    LocalGet(index),
                    I32Const(1),
                    I32Add,
                    LocalSet(index),
                    Br(0),
                    End,
                    End,
                    LocalGet(limit),
                    LocalGet(begin),
                    I32Sub,
                    LocalSet(limit),
                    I32Const(0),
                    LocalSet(begin),
                ]);
            } else {
                if matches!(input, Input::Chars) {
                    c.push(LocalGet(text));
                } else {
                    c.extend(standard::text(text, l.runtime_string(), ty));
                }
                c.extend([LocalTee(buf), cast(ty), ArrayLen, LocalSet(limit)]);
                if !matches!(input, Input::String) {
                    if matches!(self, Self::Requires) {
                        c.extend([
                            LocalGet(1),
                            I32Const(0),
                            I32LtS,
                            LocalGet(2),
                            LocalGet(limit),
                            I32GtS,
                            I32Or,
                        ]);
                        fail(Builtin::ArrayIndexOutOfBoundsException, l, c);
                        c.extend([
                            LocalGet(1),
                            LocalGet(2),
                            I32GeS,
                            If(BlockType::Empty),
                            I32Const(0),
                            Return,
                            End,
                        ]);
                    }
                    c.extend([
                        LocalGet(text + 1),
                        LocalGet(text + 2),
                        I32GtU,
                        LocalGet(text + 2),
                        LocalGet(limit),
                        I32GtU,
                        I32Or,
                    ]);
                    fail(
                        if matches!(self, Self::Bounds(_)) {
                            Builtin::IndexOutOfBoundsException
                        } else {
                            Builtin::ArrayIndexOutOfBoundsException
                        },
                        l,
                        c,
                    );
                    c.extend([
                        LocalGet(text + 1),
                        LocalSet(begin),
                        LocalGet(text + 2),
                        LocalSet(limit),
                    ]);
                }
            }
        }
        match self {
            Self::IteratorGlyphs => c.extend([
                LocalGet(0),
                LocalGet(1),
                LocalGet(buf),
                Call(virtual_call(
                    Builtin::Desktop(Font),
                    "createGlyphVector",
                    "(Ljava/awt/font/FontRenderContext;[C)Ljava/awt/font/GlyphVector;",
                    l,
                )?),
            ]),
            _ => {
                if frc != 0 {
                    c.push(F32Const(0f32.into()));
                }
                if matches!(self, Self::Requires) {
                    c.push(RefNull(RefType::EXTERNREF.heap_type));
                } else if frc != 0 {
                    properties::strike(0, base + 5, l, c)?;
                } else {
                    handle(class, 3, c);
                }
                c.extend([
                    LocalGet(buf),
                    cast(ty),
                    LocalGet(begin),
                    LocalGet(limit),
                    LocalGet(begin),
                    I32Sub,
                ]);
                if frc != 0 {
                    field(class, 2, 0, c);
                    field(
                        l.classes.load_builtin(Builtin::Desktop(FontRenderContext)),
                        1,
                        frc,
                        c,
                    );
                    if matches!(self, Self::Bounds(_)) {
                        features(0, buf, l, c)?;
                        c.push(I32Or);
                    }
                    tracking(0, buf, l, c)?;
                    c.extend([
                        Call(l.import(Import::FontBoundsTracked)),
                        StructNew(l.builtin_instance(Builtin::Desktop(RectangleFloat))),
                    ]);
                } else {
                    c.push(Call(l.import(Import::FontCoverage)));
                    if matches!(input, Input::Iterator) {
                        c.extend([
                            LocalTee(index),
                            I32Const(0),
                            I32LtS,
                            If(BlockType::Result(ValType::I32)),
                            I32Const(-1),
                            Else,
                            LocalGet(index),
                            LocalGet(offset),
                            I32Add,
                            End,
                        ]);
                    }
                }
            }
        }
        Ok(vec![
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            ValType::I32,
            ValType::I32,
            PAYLOAD,
        ])
    }
}
