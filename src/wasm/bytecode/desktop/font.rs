//! Headless font and glyph-vector lowering. Physical faces and shaped runs
//! are externrefs so derived fonts can share immutable font data.
use super::*;
use crate::java::classfile::MethodRef;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        documents::{cast, field, nonnull, read_stream, throw},
        standard,
    },
};
mod graphic;
mod load;
mod properties;
pub(in crate::wasm::bytecode) mod stream;
pub(super) use properties::{features, matrix_fields, tracking};
mod measure;
use measure::{Op as MeasureFont,Input};
use properties::Op as Property;
mod strike;
mod vector;
use vector::Op as GlyphOp;
pub(super) use vector::pixels;
use graphic::Op as Graphic;
use hints::MapOp;
use wasm_encoder::RefType;
const EXT: ValType = ValType::Ref(RefType::EXTERNREF);
pub(super) const PATH: &[ValType] = &[EXT];
// Name, style, point size, physical face, integer size, transform, attributes,
// created, optional weight/posture overrides, defined secondary attributes,
// and whether the JDK's lazily initialized attribute values are in use.
pub(super) const FONT: &[ValType] = &[
    PAYLOAD, ValType::I32, ValType::F32, EXT, ValType::I32, PAYLOAD, PAYLOAD, ValType::I32,
    ValType::F32, ValType::F32, ValType::I32, ValType::I32,
];
const WEIGHT: u32 = 8;
const POSTURE: u32 = 9;
const SECONDARY: u32 = 10;
const HAS_VALUES: u32 = 11;
// EAttribute bits 8 through 21, from CHAR_REPLACEMENT through LIGATURES.
const SECONDARY_MASK: i32 = 0x003f_ff00;
pub(super) const LAYOUT: &[ValType] = &[ValType::I32, EXT];
// Font, rendering context, validated host run and optional caller-owned int[].
pub(super) const RUN: &[ValType] = &[PAYLOAD, PAYLOAD, EXT, PAYLOAD];

// Orientation, advances, a snapshot of the float bounds and the signed type byte.
pub(super) const METRICS: &[ValType] = &[
    ValType::I32,
    ValType::F32,
    ValType::F32,
    ValType::F32,
    ValType::F32,
    ValType::F32,
    ValType::F32,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    New,
    Load(bool,bool),
    Property(Property),
    MeasureFont(MeasureFont),
    Angle,
    Codes,
    Get(u32),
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
    AttributeNew,
    AttributeIdentity,
    AttributeResolve,
    AttributeEquals,
    AttributeHash,
    Transform(u32),
    TransformType(bool),
    Hint(u32),
    ContextEquals,
    ContextHash,
    Vector(bool, bool),
    Info(i32),
    Position,
    GlyphRange(i32),
    Glyph(GlyphOp),
    Strike(bool),
    Graphic(Graphic),
    Metrics(bool),
    MetricAxis(u32),
    MetricRsb,
    MetricBounds,
    MetricFlag(i32),
    Justification,
    Hit(bool, bool),
    HitIndex,
    HitShift(bool),
    HitEquals,
    HitString,
    Line(bool),
    LineEquals,
    LineHash,
    LineClone,
    PathTransform(bool),
    GetLayoutPath,
    Layout,
    Measure(i32),
    BaselineOffsets,
    StrongCaret,
    Level(bool),
    Base,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (GraphicAttribute, "<init>", "(I)V") => Self::Graphic(Graphic::Init),
        (GraphicAttribute, "getAlignment", "()I") => Self::Get(0),
        (GraphicAttribute, "getAscent" | "getDescent" | "getAdvance", "()F") => Self::Graphic(Graphic::Abstract),
        (GraphicAttribute, "draw", "(Ljava/awt/Graphics2D;FF)V") => Self::Graphic(Graphic::Abstract),
        (GraphicAttribute, "getBounds", "()Ljava/awt/geom/Rectangle2D;") => Self::Graphic(Graphic::Bounds),
        (GraphicAttribute, "getOutline", "(Ljava/awt/geom/AffineTransform;)Ljava/awt/Shape;") => Self::Graphic(Graphic::Outline),
        (GraphicAttribute, "getJustificationInfo", "()Ljava/awt/font/GlyphJustificationInfo;") => Self::Graphic(Graphic::Justification),
        (ShapeGraphicAttribute, "<init>", "(Ljava/awt/Shape;IZ)V") => Self::Graphic(Graphic::ShapeInit),
        (ShapeGraphicAttribute, "getAdvance", "()F") => Self::Graphic(Graphic::Extent("getMaxX")),
        (ShapeGraphicAttribute, "getAscent", "()F") => Self::Graphic(Graphic::Extent("getMinY")),
        (ShapeGraphicAttribute, "getDescent", "()F") => Self::Graphic(Graphic::Extent("getMaxY")),
        (ShapeGraphicAttribute, "getBounds", "()Ljava/awt/geom/Rectangle2D;") => Self::Graphic(Graphic::ShapeBounds),
        (ShapeGraphicAttribute, "getOutline", "(Ljava/awt/geom/AffineTransform;)Ljava/awt/Shape;") => Self::Graphic(Graphic::ShapeOutline),
        (ShapeGraphicAttribute, "draw", "(Ljava/awt/Graphics2D;FF)V") => Self::Graphic(Graphic::ShapeDraw),
        (ShapeGraphicAttribute, "hashCode", "()I") => Self::Graphic(Graphic::Hash),
        (ShapeGraphicAttribute, "equals", "(Ljava/lang/Object;)Z" | "(Ljava/awt/font/ShapeGraphicAttribute;)Z") => Self::Graphic(Graphic::ShapeEquals),
        (ImageGraphicAttribute, "<init>", "(Ljava/awt/Image;I)V") => Self::Graphic(Graphic::ImageInit(false)),
        (ImageGraphicAttribute, "<init>", "(Ljava/awt/Image;IFF)V") => Self::Graphic(Graphic::ImageInit(true)),
        (ImageGraphicAttribute, "getAdvance", "()F") => Self::Graphic(Graphic::Advance),
        (ImageGraphicAttribute, "getAscent", "()F") => Self::Graphic(Graphic::Ascent),
        (ImageGraphicAttribute, "getDescent", "()F") => Self::Graphic(Graphic::Descent),
        (ImageGraphicAttribute, "getBounds", "()Ljava/awt/geom/Rectangle2D;") => Self::Graphic(Graphic::ImageBounds),
        (ImageGraphicAttribute, "draw", "(Ljava/awt/Graphics2D;FF)V") => Self::Graphic(Graphic::Draw),
        (ImageGraphicAttribute, "hashCode", "()I") => Self::Graphic(Graphic::Hash),
        (ImageGraphicAttribute, "equals", "(Ljava/lang/Object;)Z" | "(Ljava/awt/font/ImageGraphicAttribute;)Z") => Self::Graphic(Graphic::Equals),
        (GlyphMetrics, "<init>", "(FLjava/awt/geom/Rectangle2D;B)V") => Self::Metrics(false),
        (GlyphMetrics, "<init>", "(ZFFLjava/awt/geom/Rectangle2D;B)V") => Self::Metrics(true),
        (GlyphMetrics, "getAdvance", "()F") => Self::MetricAxis(1),
        (GlyphMetrics, "getAdvanceX", "()F") => Self::Get(1),
        (GlyphMetrics, "getAdvanceY", "()F") => Self::Get(2),
        (GlyphMetrics, "getBounds2D", "()Ljava/awt/geom/Rectangle2D;") => Self::MetricBounds,
        (GlyphMetrics, "getLSB", "()F") => Self::MetricAxis(3),
        (GlyphMetrics, "getRSB", "()F") => Self::MetricRsb,
        (GlyphMetrics, "getType", "()I") => Self::Get(7),
        (GlyphMetrics, "isStandard", "()Z") => Self::MetricFlag(0),
        (GlyphMetrics, "isLigature", "()Z") => Self::MetricFlag(1),
        (GlyphMetrics, "isCombining", "()Z") => Self::MetricFlag(2),
        (GlyphMetrics, "isComponent", "()Z") => Self::MetricFlag(3),
        (GlyphMetrics, "isWhitespace", "()Z") => Self::MetricFlag(4),
        (GlyphJustificationInfo, "<init>", "(FZIFFZIFF)V") => Self::Justification,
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
        (Font, "hasUniformLineMetrics", "()Z") => Self::Zero,
        (Font, "getLineMetrics", "(Ljava/lang/String;Ljava/awt/font/FontRenderContext;)Ljava/awt/font/LineMetrics;") => Self::Line(false),
        (Font, "getLineMetrics", "(Ljava/lang/String;IILjava/awt/font/FontRenderContext;)Ljava/awt/font/LineMetrics;"
            | "([CIILjava/awt/font/FontRenderContext;)Ljava/awt/font/LineMetrics;"
            | "(Ljava/text/CharacterIterator;IILjava/awt/font/FontRenderContext;)Ljava/awt/font/LineMetrics;") => Self::Line(true),
        (FontLineMetrics, "equals", "(Ljava/lang/Object;)Z") => Self::LineEquals,
        (FontLineMetrics, "hashCode", "()I") => Self::LineHash,
        (FontLineMetrics, "clone", "()Ljava/lang/Object;") => Self::LineClone,
        (LineMetrics, "<init>", "()V") => Self::Base,
        (LineMetrics | FontLineMetrics, "getNumChars", "()I") => Self::Get(0),
        (LineMetrics | FontLineMetrics, "getBaselineIndex", "()I") => Self::Zero,
        (LineMetrics | FontLineMetrics, "getBaselineOffsets", "()[F") => Self::BaselineOffsets,
        (LineMetrics | FontLineMetrics, "getHeight", "()F") => Self::Measure(0),
        (LineMetrics | FontLineMetrics, "getAscent", "()F") => Self::Measure(1),
        (LineMetrics | FontLineMetrics, "getDescent", "()F") => Self::Measure(2),
        (LineMetrics | FontLineMetrics, "getLeading", "()F") => Self::Measure(3),
        (LineMetrics | FontLineMetrics, "getStrikethroughOffset", "()F") => Self::Measure(4),
        (LineMetrics | FontLineMetrics, "getStrikethroughThickness", "()F") => Self::Measure(5),
        (LineMetrics | FontLineMetrics, "getUnderlineOffset", "()F") => Self::Measure(6),
        (LineMetrics | FontLineMetrics, "getUnderlineThickness", "()F") => Self::Measure(7),
        (LayoutPath, "<init>", "()V") => Self::Base,
        (LayoutPath | SegmentPath, "pointToPath", "(Ljava/awt/geom/Point2D;Ljava/awt/geom/Point2D;)Z") => Self::PathTransform(true),
        (LayoutPath | SegmentPath, "pathToPoint", "(Ljava/awt/geom/Point2D;ZLjava/awt/geom/Point2D;)V") => Self::PathTransform(false),
        (TextLayout, "getLayoutPath", "()Ljava/awt/font/LayoutPath;") => Self::GetLayoutPath,
        (TextLayout, "<init>", "(Ljava/lang/String;Ljava/awt/Font;Ljava/awt/font/FontRenderContext;)V") => Self::Layout,
        (CaretPolicy, "<init>", "()V") => Self::Base,
        (CaretPolicy, "getStrongCaret", "(Ljava/awt/font/TextHitInfo;Ljava/awt/font/TextHitInfo;Ljava/awt/font/TextLayout;)Ljava/awt/font/TextHitInfo;") => Self::StrongCaret,
        (TextLayout, "getBaselineOffsets", "()[F") => Self::BaselineOffsets,
        (TextLayout, "getCharacterCount", "()I") => Self::Get(0),
        (TextLayout, "getAdvance", "()F") => Self::Measure(0),
        (TextLayout, "getAscent", "()F") => Self::Measure(1),
        (TextLayout, "getDescent", "()F") => Self::Measure(2),
        (TextLayout, "getLeading", "()F") => Self::Measure(3),
        (TextLayout, "getCharacterLevel", "(I)B") => Self::Level(false),
        (TextLayout, "isLeftToRight", "()Z") => Self::Level(true),
        (TextLayout, "isVertical", "()Z") => Self::Zero,
        (Font,"<init>","(Ljava/lang/String;II)V")=>Self::New,
        (Font,"createFont","(ILjava/io/InputStream;)Ljava/awt/Font;")=>Self::Load(false,false),
        (Font,"createFont","(ILjava/io/File;)Ljava/awt/Font;")=>Self::Load(false,true),
        (Font,"createFonts","(Ljava/io/InputStream;)[Ljava/awt/Font;")=>Self::Load(true,false),
        (Font,"createFonts","(Ljava/io/File;)[Ljava/awt/Font;")=>Self::Load(true,true),
        (Font,"<init>","(Ljava/awt/Font;)V")=>Self::Property(Property::Copy),
        (Font,"<init>","(Ljava/util/Map;)V")=>Self::Property(Property::FromMap(false,false)),
        (Font,"getFont","(Ljava/util/Map;)Ljava/awt/Font;")=>Self::Property(Property::FromMap(true,false)),
        (Font,"getFont","(Ljava/lang/String;)Ljava/awt/Font;")=>Self::Property(Property::Property(false)),
        (Font,"getFont","(Ljava/lang/String;Ljava/awt/Font;)Ljava/awt/Font;")=>Self::Property(Property::Property(true)),
        (Font,"deriveFont","(Ljava/util/Map;)Ljava/awt/Font;")=>Self::Property(Property::FromMap(false,true)),
        (Font,"deriveFont","(F)Ljava/awt/Font;")=>Self::Property(Property::Derive(false,true,false)),
        (Font,"deriveFont","(I)Ljava/awt/Font;")=>Self::Property(Property::Derive(true,false,false)),
        (Font,"deriveFont","(IF)Ljava/awt/Font;")=>Self::Property(Property::Derive(true,true,false)),
        (Font,"deriveFont","(Ljava/awt/geom/AffineTransform;)Ljava/awt/Font;")=>Self::Property(Property::Derive(false,false,true)),
        (Font,"deriveFont","(ILjava/awt/geom/AffineTransform;)Ljava/awt/Font;")=>Self::Property(Property::Derive(true,false,true)),
        (Font,"decode","(Ljava/lang/String;)Ljava/awt/Font;")=>Self::Property(Property::Decode),
        (Font,"getName","()Ljava/lang/String;")=>Self::Get(0),
        (Font,"getFontName"|"getFamily","()Ljava/lang/String;"|"(Ljava/util/Locale;)Ljava/lang/String;")=>Self::Property(Property::Describe(i32::from(name=="getFontName"),descriptor.starts_with("(L"))),
        (Font,"getPSName","()Ljava/lang/String;")=>Self::Property(Property::Describe(2,false)),
        (Font,"toString","()Ljava/lang/String;")=>Self::Property(Property::Describe(3,false)),
        (Font,"equals","(Ljava/lang/Object;)Z")=>Self::Property(Property::Equals),
        (Font,"hashCode","()I")=>Self::Property(Property::Hash),
        (Font,"getAttributes","()Ljava/util/Map;")=>Self::Property(Property::Attributes(false)),
        (Font,"getAvailableAttributes","()[Ljava/text/AttributedCharacterIterator$Attribute;")=>Self::Property(Property::Attributes(true)),
        (Font,"hasLayoutAttributes","()Z")=>Self::Property(Property::Layout),
        (Font,"getStyle","()I")=>Self::Get(1),
        (Font,"getSize2D","()F")=>Self::Get(2),
        (Font,"getSize","()I")=>Self::Get(4),
        (Font,"isPlain","()Z")=>Self::Style(0),
        (Font,"isBold","()Z")=>Self::Style(1),
        (Font,"isItalic","()Z")=>Self::Style(2),
        (Font,"getNumGlyphs","()I")=>Self::Count,
        (Font,"getMissingGlyphCode","()I")=>Self::Zero,
        (Font,"createGlyphVector","(Ljava/awt/font/FontRenderContext;[I)Ljava/awt/font/GlyphVector;")=>Self::Codes,
        (Font,"getBaselineFor","(C)B")=>Self::Zero,
        (Font,"getItalicAngle","()F")=>Self::Angle,
        (Font,"textRequiresLayout","([CII)Z")=>Self::MeasureFont(MeasureFont::Requires),
        (Font,"canDisplayUpTo","(Ljava/lang/String;)I")=>Self::MeasureFont(MeasureFont::Coverage(Input::String)),
        (Font,"canDisplayUpTo","([CII)I")=>Self::MeasureFont(MeasureFont::Coverage(Input::Chars)),
        (Font,"canDisplayUpTo","(Ljava/text/CharacterIterator;II)I")=>Self::MeasureFont(MeasureFont::Coverage(Input::Iterator)),
        (Font,"getMaxCharBounds","(Ljava/awt/font/FontRenderContext;)Ljava/awt/geom/Rectangle2D;")=>Self::MeasureFont(MeasureFont::Max),
        (Font,"getStringBounds","(Ljava/lang/String;Ljava/awt/font/FontRenderContext;)Ljava/awt/geom/Rectangle2D;")=>Self::MeasureFont(MeasureFont::Bounds(Input::String)),
        (Font,"getStringBounds","(Ljava/lang/String;IILjava/awt/font/FontRenderContext;)Ljava/awt/geom/Rectangle2D;")=>Self::MeasureFont(MeasureFont::Bounds(Input::Slice)),
        (Font,"getStringBounds","([CIILjava/awt/font/FontRenderContext;)Ljava/awt/geom/Rectangle2D;")=>Self::MeasureFont(MeasureFont::Bounds(Input::Chars)),
        (Font,"getStringBounds","(Ljava/text/CharacterIterator;IILjava/awt/font/FontRenderContext;)Ljava/awt/geom/Rectangle2D;")=>Self::MeasureFont(MeasureFont::Bounds(Input::Iterator)),
        (Font,"createGlyphVector","(Ljava/awt/font/FontRenderContext;Ljava/text/CharacterIterator;)Ljava/awt/font/GlyphVector;")=>Self::MeasureFont(MeasureFont::IteratorGlyphs),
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
        (TransformAttribute,"<init>","(Ljava/awt/geom/AffineTransform;)V")=>Self::AttributeNew,
        (TransformAttribute,"getTransform","()Ljava/awt/geom/AffineTransform;")=>Self::Transform(0),
        (TransformAttribute,"readResolve","()Ljava/lang/Object;")=>Self::AttributeResolve,
        (TransformAttribute,"isIdentity","()Z")=>Self::AttributeIdentity,
        (TransformAttribute,"equals","(Ljava/lang/Object;)Z")=>Self::AttributeEquals,
        (TransformAttribute,"hashCode","()I")=>Self::AttributeHash,
        (FontRenderContext,"getTransform","()Ljava/awt/geom/AffineTransform;")=>Self::Transform(2),
        (FontRenderContext,"isTransformed","()Z")=>Self::TransformType(true),
        (FontRenderContext,"getTransformType","()I")=>Self::TransformType(false),
        (FontRenderContext,"equals","(Ljava/awt/font/FontRenderContext;)Z"|"(Ljava/lang/Object;)Z")=>Self::ContextEquals,
        (FontRenderContext,"hashCode","()I")=>Self::ContextHash,
        (Font,"isTransformed","()Z")=>Self::Property(Property::Transform(true)),
        (Font,"getTransform","()Ljava/awt/geom/AffineTransform;")=>Self::Property(Property::Transform(false)),
        (Font,"createGlyphVector","(Ljava/awt/font/FontRenderContext;Ljava/lang/String;)Ljava/awt/font/GlyphVector;")=>Self::Vector(false,true),
        (Font,"createGlyphVector","(Ljava/awt/font/FontRenderContext;[C)Ljava/awt/font/GlyphVector;")=>Self::Vector(false,false),
        (Font,"layoutGlyphVector","(Ljava/awt/font/FontRenderContext;[CIII)Ljava/awt/font/GlyphVector;")=>Self::Vector(true,false),
        (GlyphVector|GlyphRun,"performDefaultLayout","()V")=>Self::Glyph(GlyphOp::Reset),
        (GlyphVector|GlyphRun,"setGlyphPosition","(ILjava/awt/geom/Point2D;)V")=>Self::Glyph(GlyphOp::SetPosition),
        (GlyphVector|GlyphRun,"setGlyphTransform","(ILjava/awt/geom/AffineTransform;)V")=>Self::Glyph(GlyphOp::SetMatrix),
        (GlyphVector|GlyphRun,"getGlyphTransform","(I)Ljava/awt/geom/AffineTransform;")=>Self::Glyph(GlyphOp::Matrix),
        (GlyphVector|GlyphRun,"getLayoutFlags","()I")=>Self::Glyph(GlyphOp::Flags),
        (GlyphVector|GlyphRun,"equals","(Ljava/awt/font/GlyphVector;)Z")=>Self::Glyph(GlyphOp::Equal),
        (GlyphRun,"equals","(Ljava/lang/Object;)Z")=>Self::Glyph(GlyphOp::Equal),
        (GlyphRun,"hashCode","()I")=>Self::Glyph(GlyphOp::Hash),
        (GlyphVector|GlyphRun,"getLogicalBounds","()Ljava/awt/geom/Rectangle2D;")=>Self::Glyph(GlyphOp::Logical),
        (GlyphVector|GlyphRun,"getVisualBounds","()Ljava/awt/geom/Rectangle2D;")=>Self::Glyph(GlyphOp::Visual),
        (GlyphVector|GlyphRun,"getGlyphLogicalBounds"|"getGlyphVisualBounds","(I)Ljava/awt/Shape;")=>Self::Glyph(GlyphOp::GlyphBounds(name=="getGlyphLogicalBounds")),
        (GlyphVector|GlyphRun,"getOutline","()Ljava/awt/Shape;"|"(FF)Ljava/awt/Shape;")=>Self::Glyph(GlyphOp::Outline(false,descriptor.starts_with("(F"))),
        (GlyphVector|GlyphRun,"getGlyphOutline","(I)Ljava/awt/Shape;"|"(IFF)Ljava/awt/Shape;")=>Self::Glyph(GlyphOp::Outline(true,descriptor.starts_with("(IF"))),
        (GlyphVector|GlyphRun,"getPixelBounds","(Ljava/awt/font/FontRenderContext;FF)Ljava/awt/Rectangle;")=>Self::Glyph(GlyphOp::Pixel(false)),
        (GlyphVector|GlyphRun,"getGlyphPixelBounds","(ILjava/awt/font/FontRenderContext;FF)Ljava/awt/Rectangle;")=>Self::Glyph(GlyphOp::Pixel(true)),
        (GlyphVector,"<init>","()V")=>Self::Base,
        (GlyphVector|GlyphRun,"getFont","()Ljava/awt/Font;")=>Self::Get(0),
        (GlyphVector|GlyphRun,"getFontRenderContext","()Ljava/awt/font/FontRenderContext;")=>Self::Get(1),
        (GlyphVector|GlyphRun,"getNumGlyphs","()I")=>Self::Info(0),
        (GlyphVector|GlyphRun,"getGlyphCode","(I)I")=>Self::Info(1),
        (GlyphVector|GlyphRun,"getGlyphCharIndex","(I)I")=>Self::Info(2),
        (GlyphVector|GlyphRun,"getGlyphCodes","(II[I)[I")=>Self::GlyphRange(1),
        (GlyphVector|GlyphRun,"getGlyphCharIndices","(II[I)[I")=>Self::GlyphRange(2),
        (GlyphVector|GlyphRun,"getGlyphPositions","(II[F)[F")=>Self::GlyphRange(0),
        (GlyphVector|GlyphRun,"getGlyphMetrics","(I)Ljava/awt/font/GlyphMetrics;")=>Self::Strike(true),
        (GlyphVector|GlyphRun,"getGlyphJustificationInfo","(I)Ljava/awt/font/GlyphJustificationInfo;")=>Self::Strike(false),
        (GlyphVector|GlyphRun,"getGlyphPosition","(I)Ljava/awt/geom/Point2D;")=>Self::Position,
    }
    pub(super) fn access(self, owner: Class) -> u16 {
        match (owner, self) {
            (_, Self::MeasureFont(MeasureFont::Requires)) => PUBLIC | STATIC,
            (_, Self::AttributeResolve) => crate::java::classfile::PRIVATE,
            (_, Self::Property(op)) => op.access(),
            (GraphicAttribute, Self::Get(0)) => PUBLIC | FINAL,
            (_, Self::Graphic(Graphic::Init)) => PROTECTED,
            (_, Self::Graphic(Graphic::Abstract)) => PUBLIC | ABSTRACT,
            (_, Self::Load(..) | Self::Hit(..)) => PUBLIC | STATIC,
            (_, Self::DefaultContext | Self::HintConstruct) => PROTECTED,
            (_, Self::HintKeyId) => PROTECTED | FINAL,
            (_, Self::HintAbstract) => PUBLIC | ABSTRACT,
            (_, Self::HintEquals | Self::HintHash | Self::HintString) => PUBLIC | FINAL,
            (GlyphVector, Self::Glyph(op)) if op.base() => PUBLIC,
            (GlyphVector, Self::Base | Self::Info(2) | Self::GlyphRange(2)) => PUBLIC,
            (LayoutPath, Self::Base) => PROTECTED,
            (LayoutPath, Self::PathTransform(_)) => PUBLIC | ABSTRACT,
            (LineMetrics, Self::Base) => PUBLIC,
            (LineMetrics | GlyphVector, _) => PUBLIC | ABSTRACT,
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
        if owner == LineMetrics {
            if !matches!(self, Self::Base) {
                code.push(W::Unreachable);
            }
            return Ok(vec![]);
        }
        if owner == GlyphVector {
            match self {
                Self::Base => {}
                Self::Glyph(op) => return op.emit(class,true,linker,code),
                Self::GlyphRange(2) => return glyph_range(class, 2, true, linker, code),
                Self::Info(2) => code.push(W::LocalGet(1)),
                _ => code.push(W::Unreachable),
            }
            return Ok(vec![]);
        }
        match self {
            Self::Base => {}
            Self::Graphic(op) => return op.emit(class, linker, code),
            Self::Metrics(full) => {
                let bounds = if full { 4 } else { 2 };
                nonnull(bounds, linker, code);
                for i in 0..8 {
                    code.extend([W::LocalGet(0), cast(class)]);
                    match i {
                        0 if !full => code.push(W::I32Const(1)),
                        1 if !full => code.push(W::LocalGet(1)),
                        2 if !full => code.push(W::F32Const(0.0.into())),
                        0..=2 => code.push(W::LocalGet(i + 1)),
                        3..=6 => {
                            let getter = ["getX", "getY", "getWidth", "getHeight"][(i - 3) as usize];
                            code.extend([
                                W::LocalGet(bounds),
                                W::Call(virtual_call(
                                    Builtin::Desktop(RectangularShape),
                                    getter,
                                    "()D",
                                    linker,
                                )?),
                                W::F32DemoteF64,
                            ]);
                        }
                        _ => code.extend([W::LocalGet(bounds + 1), W::I32Extend8S]),
                    }
                    set(class, i, code);
                }
            }
            Self::MetricAxis(i) => metric_axis(class, i, code),
            Self::MetricRsb => {
                metric_axis(class, 1, code);
                for i in [3, 5] {
                    metric_axis(class, i, code);
                    code.push(W::F32Sub);
                }
            }
            Self::MetricBounds => {
                for i in 3..=6 {
                    field(class, i, 0, code);
                }
                code.push(W::StructNew(linker.builtin_instance(rectangle::FLOAT)));
            }
            Self::MetricFlag(flag) => {
                field(class, 7, 0, code);
                code.extend([
                    W::I32Const(if flag == 4 { 4 } else { 3 }),
                    W::I32And,
                    W::I32Const(flag),
                    W::I32Eq,
                ]);
            }
            Self::Justification => {
                for (i, message) in [
                    (1, "weight is negative"),
                    (3, "Invalid grow priority"),
                    (4, "growLeftLimit is negative"),
                    (5, "growRightLimit is negative"),
                    (7, "Invalid shrink priority"),
                    (8, "shrinkLeftLimit is negative"),
                    (9, "shrinkRightLimit is negative"),
                ] {
                    code.push(W::LocalGet(i));
                    if i == 3 || i == 7 {
                        code.extend([W::I32Const(3), W::I32GtU]);
                    } else {
                        code.extend([W::F32Const(0.0.into()), W::F32Lt]);
                    }
                    code.push(W::If(BlockType::Empty));
                    exceptions::throw_new_with_message(
                        linker.exception(Builtin::IllegalArgumentException),
                        literal(message, linker),
                        code,
                    );
                    code.push(W::End);
                }
                for field_index in 0..9 {
                    code.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(field_index + 1),
                        W::StructSet {
                            struct_type_index: class,
                            field_index,
                        },
                    ]);
                }
            }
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
            Self::PathTransform(_) if owner == LayoutPath => code.push(W::Unreachable),
            Self::PathTransform(inverse) => {
                use W::*;
                let dest = if inverse { 2 } else { 3 };
                nonnull(1, linker, code);
                nonnull(dest, linker, code);
                let point = Builtin::Desktop(Point2D);
                code.push(LocalGet(dest));
                handle(class, 0, code);
                for name in ["getX", "getY"] {
                    code.extend([LocalGet(1), Call(virtual_call(point, name, "()D", linker)?)]);
                }
                code.push(I32Const(i32::from(inverse)));
                code.push(if inverse { I32Const(0) } else { LocalGet(2) });
                code.extend([
                    Call(linker.import(Import::TextMapPoint)),
                    if inverse { LocalSet(3) } else { Drop },
                    Call(virtual_call(point, "setLocation", "(DD)V", linker)?),
                ]);
                if inverse {
                    code.push(LocalGet(3));
                    return Ok(vec![ValType::I32]);
                }
            }
            Self::GetLayoutPath => {
                use W::*;
                field(class, 7, 0, code);
                code.extend([RefIsNull, If(BlockType::Empty)]);
                handle(class, 1, code);
                code.extend([Call(linker.import(Import::TextHasPath)), If(BlockType::Empty),
                    LocalGet(0), cast(class)]);
                handle(class, 1, code);
                code.push(StructNew(linker.builtin_instance(Builtin::Desktop(SegmentPath))));
                set(class, 7, code);
                code.extend([End, End]);
                field(class, 7, 0, code);
            }
            Self::LineClone => {
                field(class, 0, 0, code);
                handle(class, 1, code);
                code.push(W::StructNew(linker.builtin_instance(Builtin::Desktop(FontLineMetrics))));
            }
            Self::LineEquals => {
                use W::*;
                nonnull(1, linker, code);
                code.extend([
                    LocalGet(0), LocalGet(1), RefEq, If(BlockType::Empty),
                    I32Const(1), Return, End,
                    LocalGet(1), RefTestNonNull(HeapType::Concrete(class)), I32Eqz,
                    If(BlockType::Empty), I32Const(0), Return, End,
                ]);
                // Character count and rendering context are not part of CoreMetrics.
                // Height and all three offsets are derived from ascent/descent/leading.
                let measure = linker.import(Import::TextMeasure);
                for slot in (1..=7).chain([12, 13]) {
                    for object in [0, 1] {
                        field(class, 1, object, code);
                        code.extend([RefAsNonNull, I32Const(slot), Call(measure)]);
                    }
                    code.extend([F32Ne, If(BlockType::Empty), I32Const(0), Return, End]);
                }
                code.push(I32Const(1));
            }
            Self::LineHash => {
                for slot in [1, 12] {
                    handle(class, 1, code);
                    code.extend([W::I32Const(slot), W::Call(linker.import(Import::TextMeasure))]);
                }
                code.extend([W::F32Add, W::Call(linker.call(class, &MethodRef {
                    class: "java/lang/Float".into(),
                    name: "floatToIntBits".into(),
                    descriptor: "(F)I".into(),
                }, false)?)]);
            }
            Self::Line(range) => {
                nonnull(if range { 4 } else { 2 }, linker, code);
                if range {
                    // OpenJDK derives the count from the offsets alone.
                    code.extend([
                        W::LocalGet(3), W::LocalGet(2), W::I32Sub,
                        W::LocalTee(3), W::I32Const(0), W::LocalGet(3),
                        W::I32Const(0), W::I32GtS, W::Select,
                    ]);
                } else {
                    nonnull(1, linker, code);
                    code.extend(standard::text(1, linker.runtime_string(), linker.classes.load("[C")?));
                    code.push(W::ArrayLen);
                }
                properties::strike(0, if range { 5 } else { 3 }, linker, code)?;
                field(class, 2, 0, code);
                code.push(W::Call(linker.import(Import::FontLineMetrics)));
                code.push(W::StructNew(linker.builtin_instance(Builtin::Desktop(FontLineMetrics))));
                return Ok(vec![PAYLOAD]);
            }
            Self::Layout => {
                layout::check_string(false, linker, code)?;
                nonnull(3, linker, code);
                let text = standard::text(1, linker.runtime_string(), linker.classes.load("[C")?);
                code.extend([W::LocalGet(0), cast(class)]);
                code.extend(text.clone());
                code.push(W::ArrayLen);
                set(class, 0, code);
                code.extend([W::LocalGet(0), cast(class)]);
                let font = linker.classes.load_builtin(Builtin::Desktop(Font));
                properties::strike(2, 4, linker, code)?;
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
                features(2, 4, linker, code)?;
                code.push(W::I32Or);
                tracking(2, 4, linker, code)?;
                code.push(W::Call(linker.import(Import::TextLayoutTracked)));
                set(class, 1, code);
                for arg in 1..=3 {
                    code.extend([W::LocalGet(0), cast(class), W::LocalGet(arg)]);
                    set(class, arg + 1, code);
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::BaselineOffsets => {
                for slot in 9..=11 {
                    handle(class, 1, code);
                    code.extend([W::I32Const(slot), W::Call(linker.import(Import::TextMeasure))]);
                }
                code.push(W::ArrayNewFixed {
                    array_type_index: linker.classes.load("[F")?,
                    array_size: 3,
                });
            }
            Self::StrongCaret => {
                nonnull(3, linker, code);
                let hit = linker.classes.load_builtin(Builtin::Desktop(TextHitInfo));
                let level = virtual_call(Builtin::Desktop(TextLayout), "getCharacterLevel", "(I)B", linker)?;
                // A smaller bidi level wins. Use the low bit to prefer the
                // leading edge, retaining the first argument on an exact tie.
                for slot in [1, 2] {
                    nonnull(slot, linker, code);
                    code.push(W::LocalGet(3));
                    field(hit, 0, slot, code);
                    code.extend([W::Call(level), W::I32Const(1), W::I32Shl]);
                    field(hit, 1, slot, code);
                    code.extend([W::I32Eqz, W::I32Or]);
                }
                code.extend([
                    W::I32LeS,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(1),
                    W::Else,
                    W::LocalGet(2),
                    W::End,
                ]);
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
                    layout::invalid("Index is out of range in getCharacterLevel.", linker, code);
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
                code.extend([W::LocalGet(0), cast(class), W::LocalGet(3)]);
                set(class,4,code);
                load::registered(class, linker, code)?;
                return Ok(vec![EXT,PAYLOAD,ValType::I32,PAYLOAD]);
            }
            Self::Load(all,file) => return load::emit(class,all,file,linker,code),
            Self::MeasureFont(op) => return op.emit(class, linker, code),
            Self::Codes => {
                nonnull(1,linker,code);
                nonnull(2,linker,code);
                code.extend([W::LocalGet(0),W::LocalGet(1)]);
                properties::strike(0, 3, linker, code)?;
                code.extend([W::LocalGet(2),cast(linker.classes.load("[I")?)]);
                field(class,2,0,code);
                field(linker.classes.load_builtin(Builtin::Desktop(FontRenderContext)),1,1,code);
                tracking(0, 3, linker, code)?;
                code.extend([
                    W::Call(linker.import(Import::FontCodesTracked)),
                    W::LocalGet(2),
                    W::StructNew(linker.builtin_instance(Builtin::Desktop(GlyphRun))),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Angle => {
                properties::strike(0, 1, linker, code)?;
                field(class, 2, 0, code);
                code.push(W::Call(linker.import(Import::FontItalicAngle)));
                return Ok(vec![PAYLOAD]);
            }
            Self::Property(op) => return op.emit(class,linker,code),
            Self::Get(i) => field(class, i, 0, code),
            Self::Style(mask) => {
                field(class, 1, 0, code);
                if mask != 0 {
                    code.extend([W::I32Const(mask), W::I32And, W::I32Eqz]);
                }
                code.push(W::I32Eqz);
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
                let import = if linker.classes.target_release() < 25 { Import::FontGlyphCmap } else { Import::FontGlyph };
                code.push(W::Call(linker.import(import)));
                if !count {
                    code.extend([W::I32Const(0), W::I32Ne]);
                }
            }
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
            Self::AttributeNew => {
                // A null snapshot represents identity, including the IDENTITY constant.
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::Call(virtual_call(TX, "isIdentity", "()Z", linker)?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(class),
                ]);
                copy_transform(1, linker, code);
                set(class, 0, code);
                code.push(W::End);
            }
            Self::AttributeResolve => {
                let attribute = Builtin::Desktop(TransformAttribute);
                field(class, 0, 0, code);
                code.extend([W::RefIsNull, W::If(BlockType::Result(ValType::I32)), W::I32Const(1), W::Else]);
                field(class, 0, 0, code);
                code.extend([
                    W::Call(virtual_call(TX, "isIdentity", "()Z", linker)?),
                    W::End,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(linker.initialize(class)),
                    W::GlobalGet(linker.object_constant(attribute, "IDENTITY").index),
                    W::Else,
                    W::LocalGet(0),
                    W::End,
                ]);
            }
            Self::AttributeIdentity => {
                field(class, 0, 0, code);
                code.push(W::RefIsNull);
            }
            Self::AttributeEquals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                field(class, 0, 0, code);
                code.extend([W::RefIsNull, W::If(BlockType::Result(ValType::I32))]);
                field(class, 0, 1, code);
                code.extend([W::RefIsNull, W::Else]);
                field(class, 0, 0, code);
                field(class, 0, 1, code);
                code.extend([
                    W::Call(virtual_call(TX, "equals", "(Ljava/lang/Object;)Z", linker)?),
                    W::End,
                ]);
            }
            Self::AttributeHash => {
                field(class, 0, 0, code);
                code.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                ]);
                field(class, 0, 0, code);
                code.extend([W::Call(virtual_call(TX, "hashCode", "()I", linker)?), W::End]);
            }
            Self::Transform(slot) => {
                field(class, slot, 0, code);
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
                properties::strike(0, if layout { 6 } else { 3 }, linker, code)?;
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
                    features(0, 6, linker, code)?;
                    code.push(W::I32Or);
                } else if linker.classes.target_release() < 25 {
                    code.push(W::I32Const(crate::wasm::archive_runtime::font_features::DIRECT_CMAP));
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
                tracking(0, if layout { 6 } else { 3 }, linker, code)?;
                code.extend([
                    W::Call(linker.import(Import::FontShapeTracked)),
                    crate::wasm::bytecode::NIL,
                    W::StructNew(linker.builtin_instance(Builtin::Desktop(GlyphRun))),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Glyph(op) => return op.emit(class,false,linker,code),
            Self::Strike(metrics) => return strike::emit(class, metrics, linker, code),
            Self::GlyphRange(kind) => return glyph_range(class, kind, false, linker, code),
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
                if matches!(self, Self::Info(1)) {
                    glyph_code(class, linker, code)?;
                    return Ok(vec![]);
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
fn metric_axis(class: u32, x: u32, code: &mut Vec<W<'static>>) {
    field(class, x, 0, code);
    field(class, x + 1, 0, code);
    field(class, 0, 0, code);
    code.push(W::Select);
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
pub(in crate::wasm::bytecode) fn copy_transform<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let tx = linker.builtin_instance(TX);
    for i in 0..6 {
        field(tx, i, local, code);
    }
    code.extend([W::I32Const(-1), W::StructNew(tx)]);
}

// The position range includes the extra endpoint after the last glyph.
// The public code array remains live even after the strike has validated
// and snapshotted its glyphs. The caller has checked the index in local 1.
fn glyph_code<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, 3, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Result(ValType::I32))]);
    handle(class, 2, code);
    code.extend([
        W::LocalGet(1),
        W::I32Const(1),
        W::Call(linker.import(Import::GlyphInfo)),
        W::Else,
    ]);
    field(class, 3, 0, code);
    let array = linker.classes.load("[I")?;
    code.extend([cast(array), W::LocalGet(1), W::ArrayGet(array), W::End]);
    Ok(())
}

fn glyph_range<R: Read + Seek>(
    class: u32,
    kind: i32,
    base: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let positions = kind == 0;
    let array = linker.classes.load(if positions { "[F" } else { "[I" })?;
    code.extend([W::LocalGet(2), W::I32Const(0), W::I32LtS]);
    fail(Builtin::IllegalArgumentException, linker, code);
    if !base {
        handle(class, 2, code);
        code.extend([
            W::I32Const(0),
            W::I32Const(0),
            W::Call(linker.import(Import::GlyphInfo)),
            W::I32Const(i32::from(positions)),
            W::I32Add,
            W::LocalTee(4),
            W::LocalGet(1),
            W::I32LtU,
            W::LocalGet(4),
            W::LocalGet(1),
            W::I32Sub,
            W::LocalGet(2),
            W::I32LtU,
            W::I32Or,
        ]);
        fail(Builtin::IndexOutOfBoundsException, linker, code);
    }
    code.extend([
        W::LocalGet(2),
        W::I32Const(if positions { 2 } else { 1 }),
        W::I32Mul,
        W::LocalSet(4),
        W::LocalGet(3),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::ArrayNewDefault(array),
        W::LocalSet(3),
        W::Else,
        W::LocalGet(3),
        cast(array),
        W::ArrayLen,
        W::LocalGet(4),
        W::I32LtU,
    ]);
    fail(Builtin::ArrayIndexOutOfBoundsException, linker, code);
    code.extend([
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(5),
        W::LocalGet(4),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(3),
        cast(array),
        W::LocalGet(5),
    ]);
    if base {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(
                Builtin::Desktop(GlyphVector),
                "getGlyphCharIndex",
                "(I)I",
                linker,
            )?),
        ]);
    } else if kind == 1 {
        glyph_code(class, linker, code)?;
    } else {
        handle(class, 2, code);
        code.push(W::LocalGet(1));
        if positions {
            code.extend([
                W::Call(linker.import(Import::GlyphPosition)),
                W::LocalSet(6),
                W::ArraySet(array),
                W::LocalGet(3),
                cast(array),
                W::LocalGet(5),
                W::I32Const(1),
                W::I32Add,
                W::LocalGet(6),
            ]);
        } else {
            code.extend([W::I32Const(kind), W::Call(linker.import(Import::GlyphInfo))]);
        }
    }
    code.extend([
        W::ArraySet(array),
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(1),
        W::LocalGet(5),
        W::I32Const(if positions { 2 } else { 1 }),
        W::I32Add,
        W::LocalSet(5),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(3),
    ]);
    Ok(vec![ValType::I32, ValType::I32, ValType::F32])
}
