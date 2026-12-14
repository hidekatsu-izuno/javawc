//! Headless font and glyph-vector lowering. Physical faces and shaped runs
//! are externrefs so derived fonts can share immutable font data.
use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        documents::{cast, field, nonnull, read_stream, throw},
        standard,
    },
};
use hints::MapOp;
use wasm_encoder::RefType;
const EXT: ValType = ValType::Ref(RefType::EXTERNREF);
pub(super) const FONT: &[ValType] = &[PAYLOAD, ValType::I32, ValType::F32, EXT];
pub(super) const LAYOUT: &[ValType] = &[ValType::I32, EXT];
pub(super) const RUN: &[ValType] = &[PAYLOAD, PAYLOAD, EXT];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    New,
    Load,
    Derive,
    Name,
    Get(u32),
    Size,
    Style(i32),
    Count,
    CanDisplay,
    Zero,
    HintMap(MapOp),
    HintConstruct,
    HintKeyId,
    HintEquals,
    HintHash,
    HintValid,
    HintAbstract,
    HintString,
    Context(bool),
    DefaultContext,
    Transform,
    TransformType(bool),
    Hint(u32),
    ContextEquals,
    ContextHash,
    Identity,
    Vector(bool, bool),
    Info(i32),
    Position,
    Hit(bool, bool),
    HitIndex,
    HitShift(bool),
    HitEquals,
    HitString,
    Layout,
    Measure(i32),
    Level(bool),
    Base,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (TextHitInfo, "leading" | "afterOffset", "(I)Ljava/awt/font/TextHitInfo;") => Self::Hit(true, false),
        (TextHitInfo, "trailing", "(I)Ljava/awt/font/TextHitInfo;") => Self::Hit(false, false),
        (TextHitInfo, "beforeOffset", "(I)Ljava/awt/font/TextHitInfo;") => Self::Hit(false, true),
        (TextHitInfo, "getCharIndex" | "hashCode", "()I") => Self::Get(0),
        (TextHitInfo, "isLeadingEdge", "()Z") => Self::Get(1),
        (TextHitInfo, "getInsertionIndex", "()I") => Self::HitIndex,
        (TextHitInfo, "getOffsetHit", "(I)Ljava/awt/font/TextHitInfo;") => Self::HitShift(false),
        (TextHitInfo, "getOtherHit", "()Ljava/awt/font/TextHitInfo;") => Self::HitShift(true),
        (TextHitInfo, "equals", "(Ljava/lang/Object;)Z" | "(Ljava/awt/font/TextHitInfo;)Z") => Self::HitEquals,
        (TextHitInfo, "toString", "()Ljava/lang/String;") => Self::HitString,
        (TextLayout, "<init>", "(Ljava/lang/String;Ljava/awt/Font;Ljava/awt/font/FontRenderContext;)V") => Self::Layout,
        (TextLayout, "getCharacterCount", "()I") => Self::Get(0),
        (TextLayout, "getAdvance", "()F") => Self::Measure(0),
        (TextLayout, "getAscent", "()F") => Self::Measure(1),
        (TextLayout, "getDescent", "()F") => Self::Measure(2),
        (TextLayout, "getLeading", "()F") => Self::Measure(3),
        (TextLayout, "getCharacterLevel", "(I)B") => Self::Level(false),
        (TextLayout, "isLeftToRight", "()Z") => Self::Level(true),
        (TextLayout, "isVertical", "()Z") => Self::Zero,
        (Font,"<init>","(Ljava/lang/String;II)V")=>Self::New,
        (Font,"createFont","(ILjava/io/InputStream;)Ljava/awt/Font;")=>Self::Load,
        (Font,"deriveFont","(F)Ljava/awt/Font;")=>Self::Derive,
        (Font,"getName","()Ljava/lang/String;")=>Self::Get(0),
        (Font,"getFontName","()Ljava/lang/String;")=>Self::Name,
        (Font,"getStyle","()I")=>Self::Get(1),
        (Font,"getSize2D","()F")=>Self::Get(2),
        (Font,"getSize","()I")=>Self::Size,
        (Font,"isPlain","()Z")=>Self::Style(0),
        (Font,"isBold","()Z")=>Self::Style(1),
        (Font,"isItalic","()Z")=>Self::Style(2),
        (Font,"getNumGlyphs","()I")=>Self::Count,
        (Font,"getMissingGlyphCode","()I")=>Self::Zero,
        (Font,"canDisplay","(I)Z"|"(C)Z")=>Self::CanDisplay,
        (RenderingHints, "<init>", "(Ljava/util/Map;)V") => Self::HintMap(MapOp::Init(false)),
        (RenderingHints, "<init>", "(Ljava/awt/RenderingHints$Key;Ljava/lang/Object;)V") => Self::HintMap(MapOp::Init(true)),
        (RenderingHints, "size", "()I") => Self::HintMap(MapOp::Read("size", "()I")),
        (RenderingHints, "isEmpty", "()Z") => Self::HintMap(MapOp::Read("isEmpty", "()Z")),
        (RenderingHints, "containsKey", "(Ljava/lang/Object;)Z") => Self::HintMap(MapOp::Query("containsKey")),
        (RenderingHints, "containsValue", "(Ljava/lang/Object;)Z") => Self::HintMap(MapOp::Query("containsValue")),
        (RenderingHints, "get", "(Ljava/lang/Object;)Ljava/lang/Object;") => Self::HintMap(MapOp::Query("get")),
        (RenderingHints, "remove", "(Ljava/lang/Object;)Ljava/lang/Object;") => Self::HintMap(MapOp::Query("remove")),
        (RenderingHints, "put", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;") => Self::HintMap(MapOp::Put),
        (RenderingHints, "putAll", "(Ljava/util/Map;)V") => Self::HintMap(MapOp::PutAll),
        (RenderingHints, "add", "(Ljava/awt/RenderingHints;)V") => Self::HintMap(MapOp::Add),
        (RenderingHints, "clear", "()V") => Self::HintMap(MapOp::Read("clear", "()V")),
        (RenderingHints, "keySet", "()Ljava/util/Set;") => Self::HintMap(MapOp::Read("keySet", "()Ljava/util/Set;")),
        (RenderingHints, "values", "()Ljava/util/Collection;") => Self::HintMap(MapOp::Read("values", "()Ljava/util/Collection;")),
        (RenderingHints, "entrySet", "()Ljava/util/Set;") => Self::HintMap(MapOp::Entries),
        (RenderingHints, "equals", "(Ljava/lang/Object;)Z") => Self::HintMap(MapOp::Equals),
        (RenderingHints, "hashCode", "()I") => Self::HintMap(MapOp::Read("hashCode", "()I")),
        (RenderingHints, "clone", "()Ljava/lang/Object;") => Self::HintMap(MapOp::Clone),
        (RenderingHints, "toString", "()Ljava/lang/String;") => Self::HintMap(MapOp::Read("toString", "()Ljava/lang/String;")),
        (HintKey,"<init>","(I)V")=>Self::HintConstruct,
        (HintKey,"intKey","()I")=>Self::HintKeyId,
        (HintKey,"equals","(Ljava/lang/Object;)Z")=>Self::HintEquals,
        (HintKey,"hashCode","()I")=>Self::HintHash,
        (HintKey,"isCompatibleValue","(Ljava/lang/Object;)Z")=>Self::HintAbstract,
        (SunHintKey,"isCompatibleValue","(Ljava/lang/Object;)Z")=>Self::HintValid,
        (SunHintKey|SunHintValue,"toString","()Ljava/lang/String;")=>Self::HintString,
        (FontRenderContext,"<init>","()V")=>Self::DefaultContext,
        (FontRenderContext,"<init>","(Ljava/awt/geom/AffineTransform;ZZ)V")=>Self::Context(false),
        (FontRenderContext,"<init>","(Ljava/awt/geom/AffineTransform;Ljava/lang/Object;Ljava/lang/Object;)V")=>Self::Context(true),
        (FontRenderContext,"isAntiAliased","()Z")=>Self::Get(0),
        (FontRenderContext,"usesFractionalMetrics","()Z")=>Self::Get(1),
        (FontRenderContext,"getAntiAliasingHint","()Ljava/lang/Object;")=>Self::Hint(0),
        (FontRenderContext,"getFractionalMetricsHint","()Ljava/lang/Object;")=>Self::Hint(1),
        (FontRenderContext,"getTransform","()Ljava/awt/geom/AffineTransform;")=>Self::Transform,
        (FontRenderContext,"isTransformed","()Z")=>Self::TransformType(true),
        (FontRenderContext,"getTransformType","()I")=>Self::TransformType(false),
        (FontRenderContext,"equals","(Ljava/awt/font/FontRenderContext;)Z"|"(Ljava/lang/Object;)Z")=>Self::ContextEquals,
        (FontRenderContext,"hashCode","()I")=>Self::ContextHash,
        (Font,"isTransformed","()Z")=>Self::Zero,
        (Font,"getTransform","()Ljava/awt/geom/AffineTransform;")=>Self::Identity,
        (Font,"createGlyphVector","(Ljava/awt/font/FontRenderContext;Ljava/lang/String;)Ljava/awt/font/GlyphVector;")=>Self::Vector(false,true),
        (Font,"createGlyphVector","(Ljava/awt/font/FontRenderContext;[C)Ljava/awt/font/GlyphVector;")=>Self::Vector(false,false),
        (Font,"layoutGlyphVector","(Ljava/awt/font/FontRenderContext;[CIII)Ljava/awt/font/GlyphVector;")=>Self::Vector(true,false),
        (GlyphVector,"<init>","()V")=>Self::Base,
        (GlyphVector|GlyphRun,"getFont","()Ljava/awt/Font;")=>Self::Get(0),
        (GlyphVector|GlyphRun,"getFontRenderContext","()Ljava/awt/font/FontRenderContext;")=>Self::Get(1),
        (GlyphVector|GlyphRun,"getNumGlyphs","()I")=>Self::Info(0),
        (GlyphVector|GlyphRun,"getGlyphCode","(I)I")=>Self::Info(1),
        (GlyphVector|GlyphRun,"getGlyphCharIndex","(I)I")=>Self::Info(2),
        (GlyphVector|GlyphRun,"getGlyphPosition","(I)Ljava/awt/geom/Point2D;")=>Self::Position,
    }
    pub(super) fn access(self, owner: Class) -> u16 {
        match (owner, self) {
            (_, Self::Load | Self::Hit(..)) => PUBLIC | STATIC,
            (_, Self::DefaultContext | Self::HintConstruct) => PROTECTED,
            (_, Self::HintKeyId) => PROTECTED | FINAL,
            (_, Self::HintAbstract) => PUBLIC | ABSTRACT,
            (_, Self::HintEquals | Self::HintHash | Self::HintString) => PUBLIC | FINAL,
            (GlyphVector, Self::Base | Self::Info(2)) => PUBLIC,
            (GlyphVector, _) => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        owner: Class,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if owner == GlyphVector {
            match self {
                Self::Base => {}
                Self::Info(2) => code.push(W::LocalGet(1)),
                _ => code.push(W::Unreachable),
            }
            return Ok(vec![]);
        }
        match self {
            Self::Base => {}
            Self::Hit(leading, before) => {
                code.push(W::LocalGet(0));
                if before {
                    code.extend([W::I32Const(1), W::I32Sub]);
                }
                code.extend([
                    W::I32Const(leading as i32),
                    W::StructNew(linker.builtin_instance(Builtin::Desktop(TextHitInfo))),
                ]);
            }
            Self::HitIndex => {
                field(class, 0, 0, code);
                field(class, 1, 0, code);
                code.extend([W::I32Eqz, W::I32Add]);
            }
            Self::HitShift(other) => {
                field(class, 0, 0, code);
                if other {
                    field(class, 1, 0, code);
                    code.extend([
                        W::If(BlockType::Result(ValType::I32)),
                        W::I32Const(-1),
                        W::Else,
                        W::I32Const(1),
                        W::End,
                    ]);
                } else {
                    code.push(W::LocalGet(1));
                }
                code.push(W::I32Add);
                field(class, 1, 0, code);
                if other {
                    code.push(W::I32Eqz);
                }
                code.push(W::StructNew(
                    linker.builtin_instance(Builtin::Desktop(TextHitInfo)),
                ));
            }
            Self::HitEquals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                for i in 0..2 {
                    field(class, i, 0, code);
                    field(class, i, 1, code);
                    code.push(W::I32Eq);
                }
                code.extend([W::I32And, W::Else, W::I32Const(0), W::End]);
            }
            Self::HitString => {
                let number = static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(I)Ljava/lang/String;",
                    linker,
                )?;
                code.push(literal("TextHitInfo[", linker));
                field(class, 0, 0, code);
                code.push(W::Call(number));
                field(class, 1, 0, code);
                code.extend([
                    W::If(BlockType::Result(PAYLOAD)),
                    literal("L]", linker),
                    W::Else,
                    literal("T]", linker),
                    W::End,
                    W::Call(linker.concatenate_strings(3)),
                ]);
            }
            Self::Layout => {
                for local in 1..=3 {
                    code.extend([W::LocalGet(local), W::RefIsNull]);
                    fail(Builtin::IllegalArgumentException, linker, code);
                }
                let text = standard::text(1, linker.runtime_string(), linker.classes.load("[C")?);
                code.extend([W::LocalGet(0), cast(class)]);
                code.extend(text.clone());
                code.push(W::ArrayLen);
                set(class, 0, code);
                field(class, 0, 0, code);
                code.push(W::I32Eqz);
                fail(Builtin::IllegalArgumentException, linker, code);
                code.extend([W::LocalGet(0), cast(class)]);
                let font = linker.classes.load_builtin(Builtin::Desktop(Font));
                field(font, 3, 2, code);
                code.push(W::RefAsNonNull);
                code.extend(text);
                field(font, 2, 2, code);
                field(
                    linker
                        .classes
                        .load_builtin(Builtin::Desktop(FontRenderContext)),
                    1,
                    3,
                    code,
                );
                code.push(W::Call(linker.import(Import::TextLayout)));
                set(class, 1, code);
            }
            Self::Measure(k) => {
                handle(class, 1, code);
                code.extend([W::I32Const(k), W::Call(linker.import(Import::TextMeasure))]);
            }
            Self::Level(base) => {
                handle(class, 1, code);
                code.extend([
                    if base {
                        W::I32Const(-1)
                    } else {
                        W::LocalGet(1)
                    },
                    W::Call(linker.import(Import::TextLevel)),
                ]);
                if base {
                    code.push(W::I32Eqz);
                } else {
                    code.extend([W::LocalTee(1), W::I32Const(0), W::I32LtS]);
                    fail(Builtin::IllegalArgumentException, linker, code);
                    code.push(W::LocalGet(1));
                }
            }
            Self::New => {
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    literal("Default", linker),
                    W::LocalSet(1),
                    W::End,
                    W::LocalGet(2),
                    W::I32Const(3),
                    W::I32GtU,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::LocalSet(2),
                    W::End,
                ]);
                for i in 0..4 {
                    code.extend([W::LocalGet(0), cast(class)]);
                    match i {
                        0 | 1 => code.push(W::LocalGet(i + 1)),
                        2 => code.extend([W::LocalGet(3), W::F32ConvertI32S]),
                        _ => {
                            code.extend(standard::text(
                                1,
                                linker.runtime_string(),
                                linker.classes.load("[C")?,
                            ));
                            code.extend([
                                W::LocalGet(2),
                                W::Call(linker.import(Import::FontOpen)),
                                W::LocalTee(4),
                                W::RefIsNull,
                            ]);
                            fail(Builtin::Desktop(AwtError), linker, code);
                            code.push(W::LocalGet(4));
                        }
                    }
                    set(class, i, code);
                }
                return Ok(vec![EXT]);
            }
            Self::Load => {
                code.extend([W::LocalGet(0), W::I32Const(1), W::I32GtU]);
                fail(Builtin::IllegalArgumentException, linker, code);
                nonnull(1, linker, code);
                read_stream(1, 2, false, linker, code)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.import(Import::FontLoad)),
                    W::LocalTee(3),
                    W::RefIsNull,
                ]);
                fail(Builtin::Desktop(FontFormatException), linker, code);
                code.extend([W::LocalGet(3), W::RefAsNonNull]);
                name(linker, code)?;
                code.extend([
                    W::I32Const(0),
                    W::F32Const(1f32.into()),
                    W::LocalGet(3),
                    W::StructNew(linker.builtin_instance(Builtin::Desktop(Font))),
                ]);
                return Ok(vec![PAYLOAD, EXT, ValType::I32]);
            }
            Self::Name => {
                handle(class, 3, code);
                name(linker, code)?;
            }
            Self::Derive => {
                field(class, 0, 0, code);
                field(class, 1, 0, code);
                code.push(W::LocalGet(1));
                field(class, 3, 0, code);
                code.push(W::StructNew(
                    linker.builtin_instance(Builtin::Desktop(Font)),
                ));
            }
            Self::Get(i) => field(class, i, 0, code),
            Self::Style(mask) => {
                field(class, 1, 0, code);
                if mask != 0 {
                    code.extend([W::I32Const(mask), W::I32And, W::I32Eqz]);
                }
                code.push(W::I32Eqz);
            }
            Self::Size => {
                field(class, 2, 0, code);
                code.extend([W::F32Const(0.5f32.into()), W::F32Add, W::I32TruncSatF32S]);
            }
            Self::Zero => code.push(W::I32Const(0)),
            Self::Count | Self::CanDisplay => {
                let count = matches!(self, Self::Count);
                if !count {
                    code.extend([W::LocalGet(1), W::I32Const(0x10ffff), W::I32GtU]);
                    fail(Builtin::IllegalArgumentException, linker, code);
                }
                handle(class, 3, code);
                code.push(if count {
                    W::I32Const(-1)
                } else {
                    W::LocalGet(1)
                });
                code.push(W::Call(linker.import(Import::FontGlyph)));
                if !count {
                    code.extend([W::I32Const(0), W::I32Ne]);
                }
            }
            Self::Identity => super::affine::identity(linker, code),
            Self::HintMap(op) => return op.emit(class, linker, code),
            Self::HintConstruct => return hints::register(class, linker, code),
            Self::HintKeyId => field(class, 0, 0, code),
            Self::HintString => field(class, 1, 0, code),
            Self::HintAbstract => code.push(W::Unreachable),
            Self::HintEquals => code.extend([W::LocalGet(0), W::LocalGet(1), W::RefEq]),
            Self::HintHash => {
                let hash = static_call(
                    class,
                    Builtin::System,
                    "identityHashCode",
                    "(Ljava/lang/Object;)I",
                    linker,
                )?;
                code.extend([W::LocalGet(0), W::Call(hash)]);
            }
            Self::HintValid => hints::compatible(class, linker, code)?,
            Self::DefaultContext => {
                code.extend([W::LocalGet(0), cast(class), W::I32Const(1)]);
                set(class, 5, code);
            }
            Self::Context(objects) => {
                // Keep an immutable snapshot. Never expose the caller's mutable transform.
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(class),
                ]);
                copy_transform(1, linker, code);
                set(class, 2, code);
                code.push(W::End);
                if objects {
                    initialize_hints(linker, code);
                }
                for i in 0..2 {
                    let arg = i + 2;
                    code.extend([W::LocalGet(0), cast(class)]);
                    if objects {
                        let base = if i == 0 { 0 } else { 8 };
                        let end = if i == 0 { 8 } else { 11 };
                        for n in base..end {
                            code.extend([W::LocalGet(arg), hint(n, linker), W::RefEq]);
                            if n != base {
                                code.push(W::I32Or);
                            }
                        }
                        code.push(W::I32Eqz);
                        fail(Builtin::IllegalArgumentException, linker, code);
                        code.extend([
                            W::LocalGet(arg),
                            hint(base, linker),
                            W::RefEq,
                            W::LocalGet(arg),
                            hint(base + 1, linker),
                            W::RefEq,
                            W::I32Or,
                            W::I32Eqz,
                        ]);
                    } else {
                        code.push(W::LocalGet(arg));
                    }
                    set(class, i, code);
                    if objects {
                        code.extend([W::LocalGet(0), cast(class), W::LocalGet(arg)]);
                        set(class, i + 3, code);
                    }
                }
            }
            Self::Hint(i) => {
                initialize_hints(linker, code);
                field(class, i + 3, 0, code);
                code.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
                // Only the protected constructor derives hint values from
                // overridable accessors. Public boolean inputs stay fixed.
                field(class, 5, 0, code);
                code.extend([
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        FRC,
                        if i == 0 {
                            "isAntiAliased"
                        } else {
                            "usesFractionalMetrics"
                        },
                        "()Z",
                        linker,
                    )?),
                    W::Else,
                ]);
                field(class, i, 0, code);
                code.extend([
                    W::End,
                    W::If(BlockType::Result(PAYLOAD)),
                    hint(if i == 0 { 2 } else { 10 }, linker),
                    W::Else,
                    hint(if i == 0 { 1 } else { 9 }, linker),
                    W::End,
                    W::Else,
                ]);
                field(class, i + 3, 0, code);
                code.push(W::End);
            }
            Self::Transform => {
                field(class, 2, 0, code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                super::affine::identity(linker, code);
                code.push(W::Else);
                copy_transform(1, linker, code);
                code.push(W::End);
                return Ok(vec![PAYLOAD]);
            }
            Self::TransformType(flag) => {
                context_transform(0, linker, code)?;
                code.push(W::Call(virtual_call(TX, "getType", "()I", linker)?));
                if flag {
                    code.extend([W::I32Eqz, W::I32Eqz]);
                }
            }
            Self::ContextEquals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                for getter in HINT_GETTERS {
                    let target = virtual_call(FRC, getter, "()Ljava/lang/Object;", linker)?;
                    code.extend([
                        W::LocalGet(0),
                        W::Call(target),
                        W::LocalGet(1),
                        W::Call(target),
                        W::RefEq,
                    ]);
                }
                code.push(W::I32And);
                context_transform(0, linker, code)?;
                context_transform(1, linker, code)?;
                code.extend([
                    W::Call(virtual_call(TX, "equals", "(Ljava/lang/Object;)Z", linker)?),
                    W::I32And,
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
            Self::ContextHash => {
                context_transform(0, linker, code)?;
                code.extend([
                    W::LocalTee(1),
                    W::Call(virtual_call(TX, "isIdentity", "()Z", linker)?),
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                    W::LocalGet(1),
                    W::Call(virtual_call(TX, "hashCode", "()I", linker)?),
                    W::End,
                ]);
                for getter in HINT_GETTERS {
                    code.extend([
                        W::LocalGet(0),
                        W::Call(virtual_call(FRC, getter, "()Ljava/lang/Object;", linker)?),
                        W::Call(virtual_call(Builtin::Object, "hashCode", "()I", linker)?),
                        W::I32Add,
                    ]);
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::Vector(layout, string) => {
                nonnull(1, linker, code);
                nonnull(2, linker, code);
                let chars = linker.classes.load("[C")?;
                if layout {
                    code.extend([
                        W::LocalGet(3),
                        W::LocalGet(4),
                        W::I32GtU,
                        W::LocalGet(4),
                        W::LocalGet(2),
                        cast(chars),
                        W::ArrayLen,
                        W::I32GtU,
                        W::I32Or,
                    ]);
                    fail(Builtin::ArrayIndexOutOfBoundsException, linker, code);
                }
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                handle(class, 3, code);
                let mut text = |code: &mut Vec<W<'static>>| {
                    if string {
                        code.extend(standard::text(2, linker.runtime_string(), chars))
                    } else {
                        code.extend([W::LocalGet(2), cast(chars)])
                    }
                };

                text(code);
                if layout {
                    code.extend([W::LocalGet(3), W::LocalGet(4), W::LocalGet(3), W::I32Sub]);
                } else {
                    code.push(W::I32Const(0));
                    text(code);
                    code.push(W::ArrayLen);
                }
                field(class, 2, 0, code);
                if layout {
                    code.extend([W::LocalGet(5), W::I32Const(7), W::I32And]);
                    if linker.classes.target_release() == 8 {
                        code.extend([W::I32Const(16), W::I32Or]);
                    } else if linker.classes.target_release() >= 25 {
                        code.extend([W::I32Const(32), W::I32Or]);
                    }
                } else {
                    code.push(W::I32Const(-1));
                }
                field(
                    linker
                        .classes
                        .load_builtin(Builtin::Desktop(FontRenderContext)),
                    1,
                    1,
                    code,
                );
                code.extend([
                    W::Call(linker.import(Import::FontShape)),
                    W::StructNew(linker.builtin_instance(Builtin::Desktop(GlyphRun))),
                ]);
            }
            Self::Info(_) | Self::Position => {
                let at_end = matches!(self, Self::Position);
                if !matches!(self, Self::Info(0)) {
                    code.push(W::LocalGet(1));
                    handle(class, 2, code);
                    code.extend([
                        W::I32Const(0),
                        W::I32Const(0),
                        W::Call(linker.import(Import::GlyphInfo)),
                        if at_end { W::I32GtU } else { W::I32GeU },
                    ]);
                    fail(Builtin::ArrayIndexOutOfBoundsException, linker, code);
                }
                handle(class, 2, code);
                if let Self::Info(k) = self {
                    code.extend([
                        if k == 0 {
                            W::I32Const(0)
                        } else {
                            W::LocalGet(1)
                        },
                        W::I32Const(k),
                        W::Call(linker.import(Import::GlyphInfo)),
                    ]);
                } else {
                    code.extend([
                        W::LocalGet(1),
                        W::Call(linker.import(Import::GlyphPosition)),
                        W::StructNew(linker.builtin_instance(Builtin::Desktop(Point2DFloat))),
                    ]);
                }
            }
        }
        Ok(vec![])
    }
}
fn name<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::FontName)),
        cast(chars),
        W::StructNew(linker.runtime_string()),
    ]);
    Ok(())
}
fn set(class: u32, field_index: u32, code: &mut Vec<W<'static>>) {
    code.push(W::StructSet {
        struct_type_index: class,
        field_index,
    });
}
fn handle(class: u32, i: u32, code: &mut Vec<W<'static>>) {
    field(class, i, 0, code);
    code.push(W::RefAsNonNull);
}
fn fail<R: Read + Seek>(error: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    throw(error, linker, code);
    code.push(W::End);
}

pub(super) const CONTEXT: &[ValType] = &[
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
];
const FRC: Builtin = Builtin::Desktop(FontRenderContext);
const TX: Builtin = Builtin::Desktop(AffineTransform);
const HINT_GETTERS: [&str; 2] = ["getAntiAliasingHint", "getFractionalMetricsHint"];
pub(in crate::wasm::bytecode) const HINTS: Builtin = Builtin::Desktop(RenderingHints);
pub(in crate::wasm::bytecode) mod hints;
fn hint<R: Read + Seek>(index: usize, linker: &mut Linker<R>) -> W<'static> {
    W::GlobalGet(linker.object_constant(HINTS, hints::NAMES[index]).index)
}
fn initialize_hints<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let class = linker.classes.load_builtin(HINTS);
    code.push(W::Call(linker.initialize(class)));
}
fn context_transform<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(local),
        W::Call(virtual_call(
            FRC,
            "getTransform",
            "()Ljava/awt/geom/AffineTransform;",
            linker,
        )?),
    ]);
    Ok(())
}
fn copy_transform<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let tx = linker.builtin_instance(TX);
    for i in 0..6 {
        field(tx, i, local, code);
    }
    code.extend([W::I32Const(-1), W::StructNew(tx)]);
}
