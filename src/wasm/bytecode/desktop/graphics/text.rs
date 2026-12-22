//! Graphics convenience methods. Attributed text uses the same layout and
//! glyph-vector renderer as explicit TextLayout.draw calls.
use super::*;
use crate::wasm::bytecode::{collections, documents::cast, text::Class as Text};
use W::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Array(bool),
    Attributed(bool),
    Describe,
    Finalize(bool),
}

fn reject<R: Read + Seek>(
    error: Builtin,
    message: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.push(If(BlockType::Empty));
    exceptions::throw_new_with_message(l.exception(error), literal(message, l), c);
    c.push(End);
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = Vec::new();
        match self {
            Self::Finalize(dispose) => {
                // The base class releases resources via dispose. SunGraphics2D
                // owns no native peer and leaves explicit finalize calls inert.
                if dispose {
                    c.extend([
                        LocalGet(0),
                        Call(virtual_call(GRAPHICS, "dispose", "()V", l)?),
                    ]);
                }
            }
            Self::Describe => {
                c.extend([
                    LocalGet(0),
                    Call(virtual_call(
                        Builtin::Object,
                        "getClass",
                        "()Ljava/lang/Class;",
                        l,
                    )?),
                    Call(virtual_call(
                        Builtin::Class,
                        "getName",
                        "()Ljava/lang/String;",
                        l,
                    )?),
                    literal("[font=", l),
                    LocalGet(0),
                    Call(virtual_call(GRAPHICS, "getFont", "()Ljava/awt/Font;", l)?),
                    Call(l.object_to_string()?),
                    literal(",color=", l),
                    LocalGet(0),
                    Call(virtual_call(GRAPHICS, "getColor", COLOR, l)?),
                    Call(l.object_to_string()?),
                    literal("]", l),
                    Call(l.concatenate_strings(6)),
                ]);
            }
            Self::Array(bytes) => {
                if class == l.classes.load_builtin(SURFACE) {
                    c.extend([LocalGet(1), RefIsNull]);
                    reject(
                        Builtin::NullPointerException,
                        if bytes {
                            "byte data is null"
                        } else {
                            "char data is null"
                        },
                        l,
                        c,
                    );
                    let array = l.classes.load(if bytes { "[B" } else { "[C" })?;
                    // Unsigned sum comparison detects overflow after rejecting
                    // either negative argument.
                    c.extend([
                        LocalGet(2),
                        LocalGet(3),
                        I32Or,
                        I32Const(0),
                        I32LtS,
                        LocalGet(2),
                        LocalGet(3),
                        I32Add,
                        LocalGet(1),
                        cast(array),
                        ArrayLen,
                        I32GtU,
                        I32Or,
                    ]);
                    reject(
                        Builtin::ArrayIndexOutOfBoundsException,
                        "bad offset/length",
                        l,
                        c,
                    );
                }
                c.push(LocalGet(0));
                if bytes {
                    // The high byte is zero. This is independent of the default charset.
                    let (ty, ctor) =
                        collections::constructor(class, Builtin::String, "([BIII)V", l)?;
                    locals.push(PAYLOAD);
                    c.extend([
                        StructNewDefault(ty),
                        LocalTee(6),
                        LocalGet(1),
                        I32Const(0),
                        LocalGet(2),
                        LocalGet(3),
                        Call(ctor),
                        LocalGet(6),
                    ]);
                } else {
                    c.extend([
                        LocalGet(1),
                        LocalGet(2),
                        LocalGet(3),
                        Call(static_call(
                            class,
                            Builtin::String,
                            "valueOf",
                            "([CII)Ljava/lang/String;",
                            l,
                        )?),
                    ]);
                }
                c.extend([
                    LocalGet(4),
                    LocalGet(5),
                    Call(virtual_call(
                        GRAPHICS,
                        "drawString",
                        "(Ljava/lang/String;II)V",
                        l,
                    )?),
                ]);
            }
            Self::Attributed(integer) => {
                let it = Builtin::Text(Text::CharacterIterator);
                let layout = Builtin::Desktop(TextLayout);
                c.extend([LocalGet(1), RefIsNull]);
                reject(
                    Builtin::NullPointerException,
                    "AttributedCharacterIterator is null",
                    l,
                    c,
                );
                for method in ["getBeginIndex", "getEndIndex"] {
                    c.extend([LocalGet(1), Call(virtual_call(it, method, "()I", l)?)]);
                }
                c.extend([I32Eq, If(BlockType::Empty), Return, End]);
                let (ty, ctor) = collections::constructor(
                    class,
                    layout,
                    "(Ljava/text/AttributedCharacterIterator;Ljava/awt/font/FontRenderContext;)V",
                    l,
                )?;
                locals.push(PAYLOAD);
                c.extend([
                    StructNewDefault(ty),
                    LocalTee(4),
                    LocalGet(1),
                    LocalGet(0),
                    Call(virtual_call(
                        Builtin::Desktop(Graphics2D),
                        "getFontRenderContext",
                        "()Ljava/awt/font/FontRenderContext;",
                        l,
                    )?),
                    Call(ctor),
                    LocalGet(4),
                    LocalGet(0),
                ]);
                for coord in 2..=3 {
                    c.push(LocalGet(coord));
                    if integer {
                        c.push(F32ConvertI32S);
                    }
                }
                c.push(Call(virtual_call(
                    layout,
                    "draw",
                    "(Ljava/awt/Graphics2D;FF)V",
                    l,
                )?));
            }
        }
        Ok(locals)
    }
}

pub(super) fn draw_with_font<R: Read + Seek>(
    class: u32,
    font: u32,
    tmp: u32,
    integer: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let layout = Builtin::Desktop(TextLayout);
    let (ty, ctor) = collections::constructor(
        class,
        layout,
        "(Ljava/lang/String;Ljava/awt/Font;Ljava/awt/font/FontRenderContext;)V",
        l,
    )?;
    c.extend([
        LocalGet(1),
        Call(virtual_call(Builtin::String, "length", "()I", l)?),
        If(BlockType::Empty),
        StructNewDefault(ty),
        LocalTee(tmp),
        LocalGet(1),
        LocalGet(font),
        LocalGet(0),
        Call(virtual_call(
            Builtin::Desktop(Graphics2D),
            "getFontRenderContext",
            "()Ljava/awt/font/FontRenderContext;",
            l,
        )?),
        Call(ctor),
        LocalGet(tmp),
        LocalGet(0),
    ]);
    for coord in 2..=3 {
        c.push(LocalGet(coord));
        if integer {
            c.push(F32ConvertI32S);
        }
    }
    c.extend([
        Call(virtual_call(layout, "draw", "(Ljava/awt/Graphics2D;FF)V", l)?),
        End,
    ]);
    Ok(())
}
