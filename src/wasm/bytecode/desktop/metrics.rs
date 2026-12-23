//! AWT FontMetrics defaults and the software graphics implementation.
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    collections,
    documents::{cast, field, nonnull},
};
use W::*;
const FM: Builtin = Builtin::Desktop(FontMetrics);
const DESIGN: Builtin = Builtin::Desktop(FontDesignMetrics);
const FONT: Builtin = Builtin::Desktop(Font);
const FRC: Builtin = Builtin::Desktop(FontRenderContext);
const LINE: Builtin = Builtin::Desktop(LineMetrics);
const G: Builtin = Builtin::Desktop(Graphics);
const G2: Builtin = Builtin::Desktop(Graphics2D);
const GET_CONTEXT: &str = "()Ljava/awt/font/FontRenderContext;";
const GET_FONT: &str = "()Ljava/awt/Font;";
const METRICS: &str = "(Ljava/awt/Font;)Ljava/awt/FontMetrics;";
const WIDTH: &str = "(Ljava/lang/String;)I";
const LINE_STRING: &str =
    "(Ljava/lang/String;Ljava/awt/font/FontRenderContext;)Ljava/awt/font/LineMetrics;";
const MAX_BOUNDS: &str = "(Ljava/awt/font/FontRenderContext;)Ljava/awt/geom/Rectangle2D;";
const EMPTY: BlockType = BlockType::Empty;

pub(in crate::wasm::bytecode) fn new_metrics<R: Read + Seek>(
    font: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        LocalGet(font),
        StructNewDefault(l.builtin_instance(FRC)),
        I32Const(1),
        StructNew(l.builtin_instance(DESIGN)),
    ]);
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Get(u32),
    DefaultContext,
    Zero,
    Ascent,
    Height,
    Forward(&'static str),
    Max,
    Widths,
    Char(bool),
    StringWidth,
    Chars(bool),
    Uniform,
    WithContext(u32, &'static str, &'static str),
    Text,
    GraphicsDefault,
    GraphicsAbstract,
    GraphicsFor,
    Measure(&'static str),
    Advance,
}

impl Method {
    runtime_methods! {
       [pub(super) fn] class,name,descriptor=>Self;
       (Graphics,"getFontMetrics","()Ljava/awt/FontMetrics;")=>Self::GraphicsDefault,
       (Graphics,"getFontMetrics",METRICS)=>Self::GraphicsAbstract,
       (SunGraphics2D,"getFontMetrics",METRICS)=>Self::GraphicsFor,
       (FontMetrics,"<init>","(Ljava/awt/Font;)V")=>Self::Init,
       (FontMetrics,"getFont",GET_FONT)=>Self::Get(0),
       (FontMetrics,"getFontRenderContext",GET_CONTEXT)=>Self::DefaultContext,
       (FontDesignMetrics,"getFontRenderContext",GET_CONTEXT)=>Self::Get(1),
       (FontMetrics,"getLeading"|"getDescent","()I")=>Self::Zero,
       (FontMetrics,"getAscent","()I")=>Self::Ascent,
       (FontMetrics,"getHeight","()I")=>Self::Height,
       (FontMetrics,"getMaxAscent","()I")=>Self::Forward("getAscent"),
       (FontMetrics,"getMaxDescent","()I")=>Self::Forward("getDescent"),
       (FontMetrics,"getMaxDecent","()I")=>Self::Forward("getMaxDescent"),
       (FontMetrics,"getMaxAdvance","()I")=>Self::Max,
       (FontMetrics,"charWidth","(I)I")=>Self::Char(true),
       (FontMetrics,"charWidth","(C)I")=>Self::Char(false),
       (FontMetrics,"getWidths","()[I")=>Self::Widths,
       (FontMetrics,"stringWidth",WIDTH)=>Self::StringWidth,
       (FontMetrics,"charsWidth","([CII)I")=>Self::Chars(false),
       (FontMetrics,"bytesWidth","([BII)I")=>Self::Chars(true),
       (FontMetrics,"hasUniformLineMetrics","()Z")=>Self::Uniform,
       (FontMetrics,"getLineMetrics","(Ljava/lang/String;Ljava/awt/Graphics;)Ljava/awt/font/LineMetrics;")=>Self::WithContext(2,"getLineMetrics",LINE_STRING),
       (FontMetrics,"getLineMetrics","(Ljava/lang/String;IILjava/awt/Graphics;)Ljava/awt/font/LineMetrics;")=>Self::WithContext(4,"getLineMetrics","(Ljava/lang/String;IILjava/awt/font/FontRenderContext;)Ljava/awt/font/LineMetrics;"),
       (FontMetrics,"getLineMetrics","([CIILjava/awt/Graphics;)Ljava/awt/font/LineMetrics;")=>Self::WithContext(4,"getLineMetrics","([CIILjava/awt/font/FontRenderContext;)Ljava/awt/font/LineMetrics;"),
       (FontMetrics,"getLineMetrics","(Ljava/text/CharacterIterator;IILjava/awt/Graphics;)Ljava/awt/font/LineMetrics;")=>Self::WithContext(4,"getLineMetrics","(Ljava/text/CharacterIterator;IILjava/awt/font/FontRenderContext;)Ljava/awt/font/LineMetrics;"),
       (FontMetrics,"getStringBounds","(Ljava/lang/String;Ljava/awt/Graphics;)Ljava/awt/geom/Rectangle2D;")=>Self::WithContext(2,"getStringBounds","(Ljava/lang/String;Ljava/awt/font/FontRenderContext;)Ljava/awt/geom/Rectangle2D;"),
       (FontMetrics,"getStringBounds","(Ljava/lang/String;IILjava/awt/Graphics;)Ljava/awt/geom/Rectangle2D;")=>Self::WithContext(4,"getStringBounds","(Ljava/lang/String;IILjava/awt/font/FontRenderContext;)Ljava/awt/geom/Rectangle2D;"),
       (FontMetrics,"getStringBounds","([CIILjava/awt/Graphics;)Ljava/awt/geom/Rectangle2D;")=>Self::WithContext(4,"getStringBounds","([CIILjava/awt/font/FontRenderContext;)Ljava/awt/geom/Rectangle2D;"),
       (FontMetrics,"getStringBounds","(Ljava/text/CharacterIterator;IILjava/awt/Graphics;)Ljava/awt/geom/Rectangle2D;")=>Self::WithContext(4,"getStringBounds","(Ljava/text/CharacterIterator;IILjava/awt/font/FontRenderContext;)Ljava/awt/geom/Rectangle2D;"),
       (FontMetrics,"getMaxCharBounds","(Ljava/awt/Graphics;)Ljava/awt/geom/Rectangle2D;")=>Self::WithContext(1,"getMaxCharBounds",MAX_BOUNDS),
       (FontMetrics,"toString",STRING)=>Self::Text,
       (FontDesignMetrics,"getAscent","()I")=>Self::Measure("getAscent"),
       (FontDesignMetrics,"getDescent","()I")=>Self::Measure("getDescent"),
       (FontDesignMetrics,"getLeading","()I")=>Self::Measure("getLeading"),
       (FontDesignMetrics,"stringWidth",WIDTH)=>Self::Advance,
       (FontDesignMetrics,"charWidth","(C)I")=>Self::Char(false),
       (FontDesignMetrics,"charWidth","(I)I")=>Self::Char(true),
       (FontDesignMetrics | BrowserFontMetrics,"getMaxAdvance","()I")=>Self::Max,
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Init => PROTECTED,
            Self::GraphicsAbstract => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = Vec::new();
        let design = class == l.classes.load_builtin(DESIGN);
        let int = |name, l: &mut Linker<R>| virtual_call(FM, name, "()I", l);
        match self {
            Self::Init => c.extend([
                LocalGet(0),
                cast(class),
                LocalGet(1),
                StructSet {
                    struct_type_index: class,
                    field_index: 0,
                },
            ]),
            Self::Get(n) => field(class, n, 0, c),
            Self::DefaultContext => c.push(StructNewDefault(l.builtin_instance(FRC))),
            Self::GraphicsDefault => c.extend([
                LocalGet(0),
                LocalGet(0),
                Call(virtual_call(G, "getFont", GET_FONT, l)?),
                Call(virtual_call(G, "getFontMetrics", METRICS, l)?),
            ]),
            Self::GraphicsAbstract => c.push(Unreachable),
            Self::GraphicsFor => {
                c.extend([
                    LocalGet(1),
                    RefIsNull,
                    If(BlockType::Result(PAYLOAD)),
                    LocalGet(0),
                    Call(virtual_call(G, "getFont", GET_FONT, l)?),
                    Else,
                    LocalGet(1),
                    End,
                    LocalGet(0),
                    Call(virtual_call(G2, "getFontRenderContext", GET_CONTEXT, l)?),
                    I32Const(1),
                    StructNew(l.builtin_instance(DESIGN)),
                ]);
            }
            Self::Zero => c.push(I32Const(0)),
            Self::Ascent | Self::Uniform => {
                field(class, 0, 0, c);
                c.push(Call(if matches!(self, Self::Ascent) {
                    virtual_call(FONT, "getSize", "()I", l)?
                } else {
                    virtual_call(FONT, "hasUniformLineMetrics", "()Z", l)?
                }));
            }
            Self::Measure(name) => {
                field(class, 0, 0, c);
                c.push(literal("", l));
                field(class, 1, 0, c);
                c.extend([Call(virtual_call(FONT, "getLineMetrics", LINE_STRING, l)?)]);
                if name == "getLeading" {
                    // Round the bottom of the line before subtracting the
                    // rounded descent, preserving the total line height.
                    locals.push(PAYLOAD);
                    c.extend([
                        LocalTee(1),
                        Call(virtual_call(LINE, "getDescent", "()F", l)?),
                        F32Const(0.95f32.into()),
                        F32Add,
                        LocalGet(1),
                        Call(virtual_call(LINE, name, "()F", l)?),
                        F32Add,
                        I32TruncSatF32S,
                        LocalGet(1),
                        Call(virtual_call(LINE, "getDescent", "()F", l)?),
                        F32Const(0.95f32.into()),
                        F32Add,
                        I32TruncSatF32S,
                        I32Sub,
                    ]);
                } else {
                    c.extend([
                        Call(virtual_call(LINE, name, "()F", l)?),
                        F32Const(0.95f32.into()),
                        F32Add,
                        I32TruncSatF32S,
                    ]);
                }
            }
            Self::Max if class == l.classes.load_builtin(FM) => c.push(I32Const(-1)),
            Self::Max => {
                // Maximum advance covers the entire face, including glyphs
                // outside the 256 entries exposed by getWidths().
                field(class, 0, 0, c);
                c.extend([
                    LocalGet(0),
                    Call(virtual_call(FM, "getFontRenderContext", GET_CONTEXT, l)?),
                    Call(virtual_call(FONT, "getMaxCharBounds", MAX_BOUNDS, l)?),
                    Call(virtual_call(
                        Builtin::Desktop(Rectangle2D),
                        "getWidth",
                        "()D",
                        l,
                    )?),
                    F32DemoteF64,
                    F32Const(0.99f32.into()),
                    F32Add,
                    I32TruncSatF32S,
                ]);
            }
            Self::Forward(name) => c.extend([LocalGet(0), Call(int(name, l)?)]),
            Self::Height => {
                c.push(I32Const(0));
                for name in ["getLeading", "getAscent", "getDescent"] {
                    c.extend([LocalGet(0), Call(int(name, l)?), I32Add]);
                }
            }
            Self::Widths => {
                let a = l.classes.load("[I")?;
                locals.extend([PAYLOAD, ValType::I32]);
                c.extend([
                    I32Const(256),
                    ArrayNewDefault(a),
                    LocalSet(1),
                    Loop(EMPTY),
                    LocalGet(1),
                    cast(a),
                    LocalGet(2),
                    LocalGet(0),
                    LocalGet(2),
                    Call(virtual_call(FM, "charWidth", "(C)I", l)?),
                    ArraySet(a),
                    LocalGet(2),
                    I32Const(1),
                    I32Add,
                    LocalTee(2),
                    I32Const(256),
                    I32LtU,
                    BrIf(0),
                    End,
                    LocalGet(1),
                ]);
            }
            Self::Char(codepoint) => {
                if !design {
                    let a = l.classes.load("[I")?;
                    c.extend([
                        LocalGet(1),
                        I32Const(256),
                        I32LtU,
                        If(EMPTY),
                        LocalGet(0),
                        Call(virtual_call(FM, "getWidths", "()[I", l)?),
                        cast(a),
                        LocalGet(1),
                        ArrayGet(a),
                        Return,
                        End,
                    ]);
                }
                c.extend([LocalGet(0), LocalGet(1)]);
                if codepoint {
                    c.extend([
                        I32Const(65535),
                        LocalGet(1),
                        I32Const(0x10ffff),
                        I32LeU,
                        Select,
                        Call(static_call(
                            class,
                            Builtin::Wrapper(Primitive::Char),
                            "toChars",
                            "(I)[C",
                            l,
                        )?),
                    ]);
                } else {
                    c.push(ArrayNewFixed {
                        array_type_index: l.classes.load("[C")?,
                        array_size: 1,
                    });
                }
                locals.push(PAYLOAD);
                c.extend([
                    LocalTee(2),
                    I32Const(0),
                    LocalGet(2),
                    cast(l.classes.load("[C")?),
                    ArrayLen,
                    Call(virtual_call(FM, "charsWidth", "([CII)I", l)?),
                ]);
            }
            Self::Chars(bytes) => {
                nonnull(1, l, c);
                c.push(LocalGet(0));
                if bytes {
                    let (ty, ctor) =
                        collections::constructor(class, Builtin::String, "([BIII)V", l)?;
                    locals.push(PAYLOAD);
                    c.extend([
                        StructNewDefault(ty),
                        LocalTee(4),
                        LocalGet(1),
                        I32Const(0),
                        LocalGet(2),
                        LocalGet(3),
                        Call(ctor),
                        LocalGet(4),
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
                c.push(Call(virtual_call(FM, "stringWidth", WIDTH, l)?));
            }
            Self::StringWidth => {
                nonnull(1, l, c);
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    Call(virtual_call(Builtin::String, "toCharArray", "()[C", l)?),
                    I32Const(0),
                    LocalGet(1),
                    Call(virtual_call(Builtin::String, "length", "()I", l)?),
                    Call(virtual_call(FM, "charsWidth", "([CII)I", l)?),
                ]);
            }
            Self::Advance => {
                nonnull(1, l, c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(Builtin::String, "length", "()I", l)?),
                    I32Eqz,
                    If(EMPTY),
                    I32Const(0),
                    Return,
                    End,
                ]);
                let (ty, ctor) = collections::constructor(
                    class,
                    Builtin::Desktop(TextLayout),
                    "(Ljava/lang/String;Ljava/awt/Font;Ljava/awt/font/FontRenderContext;)V",
                    l,
                )?;
                locals.push(PAYLOAD);
                c.extend([StructNewDefault(ty), LocalTee(2), LocalGet(1)]);
                field(class, 0, 0, c);
                field(class, 1, 0, c);
                c.extend([
                    Call(ctor),
                    LocalGet(2),
                    Call(virtual_call(
                        Builtin::Desktop(TextLayout),
                        "getAdvance",
                        "()F",
                        l,
                    )?),
                    F32Const(0.5f32.into()),
                    F32Add,
                    I32TruncSatF32S,
                ]);
            }
            Self::WithContext(n, method, desc) => {
                field(class, 0, 0, c);
                for i in 1..n {
                    c.push(LocalGet(i));
                }
                c.extend([
                    LocalGet(n),
                    RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(G2))),
                    If(BlockType::Result(PAYLOAD)),
                    LocalGet(n),
                    Call(virtual_call(G2, "getFontRenderContext", GET_CONTEXT, l)?),
                    Else,
                    StructNewDefault(l.builtin_instance(FRC)),
                    End,
                    Call(virtual_call(FONT, method, desc, l)?),
                ]);
            }
            Self::Text => {
                c.extend([
                    LocalGet(0),
                    Call(virtual_call(
                        Builtin::Object,
                        "getClass",
                        "()Ljava/lang/Class;",
                        l,
                    )?),
                    Call(virtual_call(Builtin::Class, "getName", STRING, l)?),
                    literal("[font=", l),
                    LocalGet(0),
                    Call(virtual_call(FM, "getFont", GET_FONT, l)?),
                    Call(l.object_to_string()?),
                ]);
                for (label, getter) in [
                    ("ascent=", "getAscent"),
                    (", descent=", "getDescent"),
                    (", height=", "getHeight"),
                ] {
                    c.extend([
                        literal(label, l),
                        LocalGet(0),
                        Call(int(getter, l)?),
                        Call(static_call(
                            class,
                            Builtin::String,
                            "valueOf",
                            "(I)Ljava/lang/String;",
                            l,
                        )?),
                    ]);
                }
                c.extend([literal("]", l), Call(l.concatenate_strings(10))]);
            }
        }
        Ok(locals)
    }
}

// FontDesignMetrics writes the raw strike values for compatibility. Its
// reader discards those values and measures again with the restored context.
pub(in crate::wasm::bytecode) fn stream_value<R: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    let mut c = Vec::new();
    match name {
        "font" => field(class, 0, 1, &mut c),
        "serVersion" => c.push(I32Const(1)),
        "cache" => c.extend([I32Const(-1), I32Const(256), ArrayNew(l.classes.load("[I")?)]),
        "matrix" => c.extend([I32Const(4), ArrayNewDefault(l.classes.load("[D")?)]),
        "isAntiAliased" | "usesFractionalMetrics" | "frcTx" => {
            field(class, 1, 1, &mut c);
            let (method, signature) = if name == "frcTx" {
                ("getTransform", "()Ljava/awt/geom/AffineTransform;")
            } else {
                (name, "()Z")
            };
            c.push(Call(virtual_call(FRC, method, signature, l)?));
        }
        "maxAdvance" => {
            field(class, 0, 1, &mut c);
            field(class, 1, 1, &mut c);
            c.extend([
                Call(virtual_call(FONT, "getMaxCharBounds", MAX_BOUNDS, l)?),
                Call(virtual_call(Builtin::Desktop(Rectangle2D), "getWidth", "()D", l)?),
                F32DemoteF64,
            ]);
        }
        "ascent" | "descent" | "leading" => {
            let method = match name {
                "ascent" => "getAscent",
                "descent" => "getDescent",
                _ => "getLeading",
            };
            field(class, 0, 1, &mut c);
            c.push(literal("", l));
            field(class, 1, 1, &mut c);
            c.extend([
                Call(virtual_call(FONT, "getLineMetrics", LINE_STRING, l)?),
                Call(virtual_call(LINE, method, "()F", l)?),
            ]);
        }
        _ => unreachable!("unknown FontDesignMetrics field"),
    }
    Ok(c)
}
