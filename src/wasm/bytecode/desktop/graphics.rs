//! A graphics context backed by a headless BufferedImage.

use super::*;

pub(super) mod clip;
mod composite;
mod copy_area;
mod draw_image;
use draw_image::{AFFINE_IMAGE, FILTER_IMAGE, RENDER_IMAGE, RENDERABLE_IMAGE};
mod hints;
mod shapes;
mod pattern;
mod pen;
mod skia;
mod transform;
mod text;

pub(super) fn clip_signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
    clip::Method::operation_signatures(class)
}

const TARGET: u32 = 0;
const FOREGROUND: u32 = 1;
const BACKGROUND: u32 = 2;
const TRANSLATE_X: u32 = 3;
const TRANSLATE_Y: u32 = 4;
const CLIP: u32 = 5;
const FONT: u32 = 6;
const TRANSFORM: u32 = 7;
const RASTER_TRANSFORM: u32 = 8;
const HINT_MAP: u32 = 9;
const OPTIONS: u32 = 10;
const CACHED_CONTEXT: u32 = 11;
// Null selects FOREGROUND. Installing another Paint preserves getColor().
const PATTERN: u32 = 12;
const STROKE: u32 = 13;
const OUTLINE_STROKE: u32 = 14;
const COMPOSITE: u32 = 15;
const MODE: u32 = 16;
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::Ref(wasm_encoder::RefType::EXTERNREF),
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    ValType::I32,
];

const GRAPHICS: Builtin = Builtin::Desktop(Graphics);
const SURFACE: Builtin = Builtin::Desktop(SunGraphics2D);
const CREATE: &str = "()Ljava/awt/Graphics;";
const CREATE_2D: &str = "()Ljava/awt/Graphics2D;";
const COLOR: &str = "()Ljava/awt/Color;";
const SET_COLOR: &str = "(Ljava/awt/Color;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Constructor,
    Abstract,
    CreateImage,
    GetImageGraphics,
    Copy,
    CopyArea,
    GetObject(u32),
    SetPaintObject(u32),
    SetStroke,
    SetComposite(bool),
    SetXor,
    GetPaint,
    SetPaint,
    Transform(&'static str, &'static str),
    Fill(bool),
    Line,
    Outline,
    DrawImage(draw_image::Op),
    Blit { coordinates: u32, background: bool },
    Polygon(i32),
    PolygonObject(&'static str),
    Hit,
    Bevel(bool),
    Path(bool),
    Curve(i32),
    Oval(bool),
    Text(bool, bool),
    TextOp(text::Op),
    CurrentFont,
    FontContext,
    Hints(hints::Op),
    Dispose,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::desktop) fn] class, name, descriptor => Self;
        (Graphics | Graphics2D, "<init>", "()V") => Self::Constructor,
        (Image, "getGraphics", CREATE) => Self::Abstract,
        (BufferedImage, "getGraphics", CREATE) => Self::GetImageGraphics,
        (BufferedImage, "createGraphics", CREATE_2D) => Self::CreateImage,
        (Graphics, "create", CREATE) => Self::Abstract,
        (SunGraphics2D, "create", CREATE) => Self::Copy,
        (Graphics, "copyArea", "(IIIIII)V") => Self::Abstract,
        (SunGraphics2D, "copyArea", "(IIIIII)V") => Self::CopyArea,
        (Graphics, "getColor", COLOR) => Self::Abstract,
        (Graphics2D, "getBackground", COLOR) => Self::Abstract,
        (SunGraphics2D, "getColor", COLOR) => Self::GetObject(FOREGROUND),
        (SunGraphics2D, "getBackground", COLOR) => Self::GetObject(BACKGROUND),
        (Graphics, "setColor", SET_COLOR) => Self::Abstract,
        (Graphics2D, "setBackground", SET_COLOR) => Self::Abstract,
        (SunGraphics2D, "setColor", SET_COLOR) => Self::SetPaintObject(FOREGROUND),
        (SunGraphics2D, "setBackground", SET_COLOR) => Self::SetPaintObject(BACKGROUND),
        (Graphics2D, "getComposite", "()Ljava/awt/Composite;") => Self::Abstract,
        (Graphics2D, "setComposite", "(Ljava/awt/Composite;)V") => Self::Abstract,
        (SunGraphics2D, "getComposite", "()Ljava/awt/Composite;") => Self::GetObject(COMPOSITE),
        (SunGraphics2D, "setComposite", "(Ljava/awt/Composite;)V") => Self::SetComposite(false),
        (Graphics, "setXORMode", SET_COLOR) => Self::Abstract,
        (SunGraphics2D, "setXORMode", SET_COLOR) => Self::SetXor,
        (Graphics, "setPaintMode", "()V") => Self::Abstract,
        (SunGraphics2D, "setPaintMode", "()V") => Self::SetComposite(true),
        (Graphics2D, "getStroke", "()Ljava/awt/Stroke;") => Self::Abstract,
        (Graphics2D, "setStroke", "(Ljava/awt/Stroke;)V") => Self::Abstract,
        (SunGraphics2D, "getStroke", "()Ljava/awt/Stroke;") => Self::GetObject(STROKE),
        (SunGraphics2D, "setStroke", "(Ljava/awt/Stroke;)V") => Self::SetStroke,
        (Graphics2D, "getPaint", "()Ljava/awt/Paint;") => Self::Abstract,
        (Graphics2D, "setPaint", "(Ljava/awt/Paint;)V") => Self::Abstract,
        (SunGraphics2D, "getPaint", "()Ljava/awt/Paint;") => Self::GetPaint,
        (SunGraphics2D, "setPaint", "(Ljava/awt/Paint;)V") => Self::SetPaint,
        (Graphics | Graphics2D, "translate", "(II)V") => Self::Abstract,
        (SunGraphics2D,"translate","(II)V")=>Self::Transform("translate","(II)V"),
        (Graphics2D,"translate","(DD)V")=>Self::Abstract,
        (SunGraphics2D,"translate","(DD)V")=>Self::Transform("translate","(DD)V"),
        (Graphics2D,"scale","(DD)V")=>Self::Abstract,
        (SunGraphics2D,"scale","(DD)V")=>Self::Transform("scale","(DD)V"),
        (Graphics2D,"rotate","(D)V")=>Self::Abstract,
        (SunGraphics2D,"rotate","(D)V")=>Self::Transform("rotate","(D)V"),
        (Graphics2D,"rotate","(DDD)V")=>Self::Abstract,
        (SunGraphics2D,"rotate","(DDD)V")=>Self::Transform("rotate","(DDD)V"),
        (Graphics2D,"shear","(DD)V")=>Self::Abstract,
        (SunGraphics2D,"shear","(DD)V")=>Self::Transform("shear","(DD)V"),
        (Graphics2D,"transform","(Ljava/awt/geom/AffineTransform;)V")=>Self::Abstract,
        (SunGraphics2D,"transform","(Ljava/awt/geom/AffineTransform;)V")=>Self::Transform("transform","(Ljava/awt/geom/AffineTransform;)V"),
        (Graphics2D,"setTransform","(Ljava/awt/geom/AffineTransform;)V")=>Self::Abstract,
        (SunGraphics2D,"setTransform","(Ljava/awt/geom/AffineTransform;)V")=>Self::Transform("setTransform","(Ljava/awt/geom/AffineTransform;)V"),
        (Graphics2D,"getTransform","()Ljava/awt/geom/AffineTransform;")=>Self::Abstract,
        (SunGraphics2D,"getTransform","()Ljava/awt/geom/AffineTransform;")=>Self::Transform("getTransform","()Ljava/awt/geom/AffineTransform;"),
        (Graphics2D, "hit", "(Ljava/awt/Rectangle;Ljava/awt/Shape;Z)Z") => Self::Abstract,
        (SunGraphics2D, "hit", "(Ljava/awt/Rectangle;Ljava/awt/Shape;Z)Z") => Self::Hit,
        (Graphics, "drawPolygon", "(Ljava/awt/Polygon;)V") => Self::PolygonObject("drawPolygon"),
        (Graphics, "fillPolygon", "(Ljava/awt/Polygon;)V") => Self::PolygonObject("fillPolygon"),
        (Graphics | Graphics2D, "draw3DRect" | "fill3DRect", "(IIIIZ)V") => Self::Bevel(name == "fill3DRect"),
        (Graphics2D,"fill" | "draw","(Ljava/awt/Shape;)V")=>Self::Abstract,
        (SunGraphics2D,"fill","(Ljava/awt/Shape;)V")=>Self::Path(true),
        (SunGraphics2D,"draw","(Ljava/awt/Shape;)V")=>Self::Path(false),
        (Graphics, "fillRect" | "clearRect", "(IIII)V") => Self::Abstract,
        (SunGraphics2D, "fillRect", "(IIII)V") => Self::Fill(false),
        (SunGraphics2D, "clearRect", "(IIII)V") => Self::Fill(true),
        (Graphics, "drawLine", "(IIII)V") => Self::Abstract,
        (SunGraphics2D, "drawLine", "(IIII)V") => Self::Line,
        (Graphics | SunGraphics2D, "drawRect", "(IIII)V") => Self::Outline,
        (Graphics, "getFont", "()Ljava/awt/Font;") => Self::Abstract,
        (SunGraphics2D, "getFont", "()Ljava/awt/Font;") => Self::CurrentFont,
        (Graphics, "setFont", "(Ljava/awt/Font;)V") => Self::Abstract,
        (SunGraphics2D, "setFont", "(Ljava/awt/Font;)V") => Self::SetPaintObject(FONT),
        (Graphics2D,"getRenderingHint","(Ljava/awt/RenderingHints$Key;)Ljava/lang/Object;")=>Self::Abstract,
        (SunGraphics2D,"getRenderingHint","(Ljava/awt/RenderingHints$Key;)Ljava/lang/Object;")=>Self::Hints(hints::Op::Get),
        (Graphics2D,"setRenderingHint","(Ljava/awt/RenderingHints$Key;Ljava/lang/Object;)V")=>Self::Abstract,
        (SunGraphics2D,"setRenderingHint","(Ljava/awt/RenderingHints$Key;Ljava/lang/Object;)V")=>Self::Hints(hints::Op::Set),
        (Graphics2D,"getRenderingHints","()Ljava/awt/RenderingHints;")=>Self::Abstract,
        (SunGraphics2D,"getRenderingHints","()Ljava/awt/RenderingHints;")=>Self::Hints(hints::Op::Read),
        (Graphics2D,"setRenderingHints","(Ljava/util/Map;)V")=>Self::Abstract,
        (SunGraphics2D,"setRenderingHints","(Ljava/util/Map;)V")=>Self::Hints(hints::Op::Replace),
        (Graphics2D,"addRenderingHints","(Ljava/util/Map;)V")=>Self::Abstract,
        (SunGraphics2D,"addRenderingHints","(Ljava/util/Map;)V")=>Self::Hints(hints::Op::Add),
        (Graphics2D, "getFontRenderContext", "()Ljava/awt/font/FontRenderContext;") => Self::Abstract,
        (SunGraphics2D, "getFontRenderContext", "()Ljava/awt/font/FontRenderContext;") => Self::FontContext,
        (Graphics2D, "drawImage", AFFINE_IMAGE | FILTER_IMAGE) => Self::Abstract,
        (Graphics2D, "drawRenderedImage", RENDER_IMAGE) => Self::Abstract,
        (Graphics2D, "drawRenderableImage", RENDERABLE_IMAGE) => Self::Abstract,
        (SunGraphics2D, "drawImage", AFFINE_IMAGE) => Self::DrawImage(draw_image::Op::Affine),
        (SunGraphics2D, "drawImage", FILTER_IMAGE) => Self::DrawImage(draw_image::Op::Filter),
        (SunGraphics2D, "drawRenderedImage", RENDER_IMAGE) => Self::DrawImage(draw_image::Op::Rendered),
        (SunGraphics2D, "drawRenderableImage", RENDERABLE_IMAGE) => Self::DrawImage(draw_image::Op::Renderable),
        (Graphics, "drawImage", "(Ljava/awt/Image;IILjava/awt/image/ImageObserver;)Z") => Self::Abstract,
        (SunGraphics2D, "drawImage", "(Ljava/awt/Image;IILjava/awt/image/ImageObserver;)Z") => Self::Blit { coordinates: 2, background: false },
        (Graphics, "drawImage", "(Ljava/awt/Image;IILjava/awt/Color;Ljava/awt/image/ImageObserver;)Z") => Self::Abstract,
        (SunGraphics2D, "drawImage", "(Ljava/awt/Image;IILjava/awt/Color;Ljava/awt/image/ImageObserver;)Z") => Self::Blit { coordinates: 2, background: true },
        (Graphics, "drawImage", "(Ljava/awt/Image;IIIILjava/awt/image/ImageObserver;)Z") => Self::Abstract,
        (SunGraphics2D, "drawImage", "(Ljava/awt/Image;IIIILjava/awt/image/ImageObserver;)Z") => Self::Blit { coordinates: 4, background: false },
        (Graphics, "drawImage", "(Ljava/awt/Image;IIIILjava/awt/Color;Ljava/awt/image/ImageObserver;)Z") => Self::Abstract,
        (SunGraphics2D, "drawImage", "(Ljava/awt/Image;IIIILjava/awt/Color;Ljava/awt/image/ImageObserver;)Z") => Self::Blit { coordinates: 4, background: true },
        (Graphics, "drawImage", "(Ljava/awt/Image;IIIIIIIILjava/awt/image/ImageObserver;)Z") => Self::Abstract,
        (SunGraphics2D, "drawImage", "(Ljava/awt/Image;IIIIIIIILjava/awt/image/ImageObserver;)Z") => Self::Blit { coordinates: 8, background: false },
        (Graphics, "drawImage", "(Ljava/awt/Image;IIIIIIIILjava/awt/Color;Ljava/awt/image/ImageObserver;)Z") => Self::Abstract,
        (SunGraphics2D, "drawImage", "(Ljava/awt/Image;IIIIIIIILjava/awt/Color;Ljava/awt/image/ImageObserver;)Z") => Self::Blit { coordinates: 8, background: true },
        (Graphics, "fillPolygon" | "drawPolygon" | "drawPolyline", "([I[II)V") => Self::Abstract,
        (SunGraphics2D, "drawPolyline", "([I[II)V") => Self::Polygon(0),
        (SunGraphics2D, "drawPolygon", "([I[II)V") => Self::Polygon(1),
        (SunGraphics2D, "fillPolygon", "([I[II)V") => Self::Polygon(2),
        (Graphics, "drawArc" | "fillArc" | "drawRoundRect" | "fillRoundRect", "(IIIIII)V") => Self::Abstract,
        (SunGraphics2D, "drawArc", "(IIIIII)V") => Self::Curve(0),
        (SunGraphics2D, "fillArc", "(IIIIII)V") => Self::Curve(1),
        (SunGraphics2D, "drawRoundRect", "(IIIIII)V") => Self::Curve(2),
        (SunGraphics2D, "fillRoundRect", "(IIIIII)V") => Self::Curve(3),
        (Graphics, "fillOval" | "drawOval", "(IIII)V") => Self::Abstract,
        (SunGraphics2D, "fillOval", "(IIII)V") => Self::Oval(true),
        (SunGraphics2D, "drawOval", "(IIII)V") => Self::Oval(false),
        (Graphics | SunGraphics2D, "drawChars", "([CIIII)V") => Self::TextOp(text::Op::Array(false)),
        (Graphics | SunGraphics2D, "drawBytes", "([BIIII)V") => Self::TextOp(text::Op::Array(true)),
        (Graphics | Graphics2D, "drawString", "(Ljava/text/AttributedCharacterIterator;II)V") => Self::Abstract,
        (Graphics2D, "drawString", "(Ljava/text/AttributedCharacterIterator;FF)V") => Self::Abstract,
        (SunGraphics2D, "drawString", "(Ljava/text/AttributedCharacterIterator;II)V") => Self::TextOp(text::Op::Attributed(true)),
        (SunGraphics2D, "drawString", "(Ljava/text/AttributedCharacterIterator;FF)V") => Self::TextOp(text::Op::Attributed(false)),
        (Graphics, "toString", "()Ljava/lang/String;") => Self::TextOp(text::Op::Describe),
        (Graphics, "finalize", "()V") => Self::TextOp(text::Op::Finalize(true)),
        (SunGraphics2D, "finalize", "()V") => Self::TextOp(text::Op::Finalize(false)),
        (Graphics | Graphics2D, "drawString", "(Ljava/lang/String;II)V") => Self::Abstract,
        (Graphics2D, "drawString", "(Ljava/lang/String;FF)V") => Self::Abstract,
        (Graphics2D, "drawGlyphVector", "(Ljava/awt/font/GlyphVector;FF)V") => Self::Abstract,
        (SunGraphics2D, "drawString", "(Ljava/lang/String;II)V") => Self::Text(false,true),
        (SunGraphics2D, "drawString", "(Ljava/lang/String;FF)V") => Self::Text(false,false),
        (SunGraphics2D, "drawGlyphVector", "(Ljava/awt/font/GlyphVector;FF)V") => Self::Text(true,false),
        (Graphics, "dispose", "()V") => Self::Abstract,
        (SunGraphics2D, "dispose", "()V") => Self::Dispose,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Constructor => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Constructor => {}
            Self::Abstract => code.push(W::Unreachable),
            Self::CreateImage => {
                image::check_graphics_layout(linker, code)?;
                create_from_image(linker, code);
            }
            Self::GetImageGraphics => {
                let create = virtual_call(
                    Builtin::Desktop(BufferedImage),
                    "createGraphics",
                    CREATE_2D,
                    linker,
                )?;
                code.extend([W::LocalGet(0), W::Call(create)]);
            }
            Self::CopyArea => return copy_area::emit(class, linker, code),
            Self::Copy => {
                for index in 0..FIELDS.len() as u32 {
                    get(class, index, code);
                }
                code.push(W::StructNew(class));
            }
            Self::GetObject(field) => get(class, field, code),
            Self::SetXor => composite::xor(class, linker, code)?,
            Self::SetComposite(reset) => composite::install(class, reset, linker, code),
            Self::SetStroke => pen::install(class, linker, code),
            Self::GetPaint => {
                get(class, FOREGROUND, code);
                get(class, PATTERN, code);
                get(class, PATTERN, code);
                code.extend([W::RefIsNull, W::TypedSelect(PAYLOAD)]);
            }
            Self::SetPaint => {
                let color = linker.classes.load_builtin(color::CLASS);
                code.extend([
                    W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty), W::Return, W::End,
                    W::LocalGet(1), W::RefTestNonNull(HeapType::Concrete(color)),
                    W::If(BlockType::Empty),
                ]);
                set(class, FOREGROUND, [W::LocalGet(1)], code);
                set(class, PATTERN, [W::RefNull(super::super::link::NULL_REF)], code);
                code.push(W::Else);
                set(class, PATTERN, [W::LocalGet(1)], code);
                code.push(W::End);
            }
            Self::SetPaintObject(field) => {
                if field == FOREGROUND || field == FONT {
                    code.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        W::Return,
                        W::End,
                    ]);
                }
                if field == FOREGROUND {
                    set(class, PATTERN, [W::RefNull(super::super::link::NULL_REF)], code);
                }
                set(class, field, [W::LocalGet(1)], code);
            }
            Self::Transform(name, desc) => return transform::emit(class, name, desc, linker, code),
            Self::Fill(_) | Self::Line | Self::Outline => {
                let mut fast = Vec::new();
                let locals = match self {
                    Self::Fill(clear) => fill(class, clear, linker, &mut fast)?,
                    Self::Line => line(class, linker, &mut fast)?,
                    _ => outline(class, linker, &mut fast)?,
                };
                if class != linker.classes.load_builtin(SURFACE) {
                    code.extend(fast);
                    return Ok(locals);
                }
                if matches!(self, Self::Line | Self::Outline) {
                    pen::draw(class, self, linker, code)?;
                }
                get(class, RASTER_TRANSFORM, code);
                code.extend([W::RefIsNull, W::I32Eqz]);
                if matches!(self, Self::Line | Self::Outline) {
                    get(class, MODE, code);
                    code.push(W::I32Or);
                }
                if !matches!(self, Self::Fill(true)) {
                    get(class, PATTERN, code);
                    code.extend([W::RefIsNull, W::I32Eqz, W::I32Or]);
                }
                get(class, OPTIONS, code);
                code.extend([W::I32Const(1), W::I32And, W::I32Or, W::If(BlockType::Empty)]);
                let mut raster = skia::draw(class, self, linker, code)?;
                code.extend([W::Return, W::End]);
                // The integer outline uses two i32 scratch locals instead of
                // the image and face references used by the raster path.
                if matches!(self, Self::Outline) {
                    for op in &mut fast {
                        match op {
                            W::LocalGet(i) | W::LocalSet(i) | W::LocalTee(i) if *i >= 5 => {
                                *i += raster.len() as u32
                            }
                            _ => {}
                        }
                    }
                    raster.extend(locals);
                }
                code.extend(fast);
                return Ok(raster);
            }
            Self::DrawImage(op) => return op.emit(class, linker, code),
            Self::Hit => shapes::hit(class, linker, code)?,
            Self::PolygonObject(name) => shapes::polygon(name, linker, code)?,
            Self::Bevel(fill) => return shapes::bevel(class, fill, linker, code),
            Self::Path(_)
            | Self::Curve(_)
            | Self::Blit { .. }
            | Self::Polygon(_)
            | Self::Oval(_)
            | Self::Text(..) => {
                if matches!(
                    self,
                    Self::Path(false) | Self::Oval(false) | Self::Curve(0 | 2) | Self::Polygon(0 | 1)
                ) {
                    pen::draw(class, self, linker, code)?;
                }
                return skia::draw(class, self, linker, code);
            }
            Self::TextOp(op) => return op.emit(class, linker, code),
            Self::CurrentFont => skia::font(class, linker, code)?,
            Self::FontContext => return hints::context(class, linker, code),
            Self::Hints(op) => return op.emit(class, linker, code),
            Self::Dispose => set(
                class,
                TARGET,
                [W::RefNull(super::super::link::NULL_REF)],
                code,
            ),
        }
        Ok(Vec::new())
    }
}

fn create_from_image<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let color = linker.classes.load_builtin(color::CLASS);
    let create = linker.initialize(color);
    let white = linker.object_constant(color::CLASS, "white").index;
    let black = linker.object_constant(color::CLASS, "black").index;
    code.extend([
        W::Call(create),
        W::LocalGet(0),
        W::GlobalGet(white),
        W::GlobalGet(black),
        W::I32Const(0),
        W::I32Const(0),
        W::RefNull(super::super::link::NULL_REF),
        W::RefNull(super::super::link::NULL_REF),
    ]);
    affine::identity(linker, code);
    code.extend([
        W::RefNull(wasm_encoder::RefType::EXTERNREF.heap_type),
        W::RefNull(super::super::link::NULL_REF),
        W::I32Const(0),
        W::RefNull(super::super::link::NULL_REF),
        W::RefNull(super::super::link::NULL_REF),
    ]);
    code.extend(stroke::defaults());
    code.extend([
        W::StructNew(linker.builtin_instance(Builtin::Desktop(BasicStroke))),
        W::I32Const(0),
    ]);
    composite::default_composite(linker, code);
    code.extend([
        W::I32Const(0),
        W::StructNew(linker.builtin_instance(SURFACE)),
    ]);
}

fn get(class: u32, field_index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

fn set(
    class: u32,
    field_index: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))]);
    code.extend(value);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index,
    });
}

fn fill<R: Read + Seek>(
    class: u32,
    clear: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const IMAGE: u32 = 5;
    const PAINT: u32 = 6;
    let get_rgb = virtual_call(color::CLASS, "getRGB", "()I", linker)?;
    let draw = static_call(
        class,
        image::GRAPHICS_OPERATIONS,
        image::DRAW_RECTANGLE,
        image::RECTANGLE_ARGS,
        linker,
    )?;
    get(class, TARGET, code);
    code.extend([
        W::LocalTee(IMAGE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    if clear {
        get(class, BACKGROUND, code);
        code.extend([
            W::LocalTee(PAINT),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        get(class, FOREGROUND, code);
        code.extend([W::Else, W::LocalGet(PAINT), W::End]);
    } else {
        get(class, FOREGROUND, code);
    }
    code.push(W::LocalSet(PAINT));
    code.extend([W::LocalGet(IMAGE), W::LocalGet(1)]);
    get(class, TRANSLATE_X, code);
    code.extend([W::I32Add, W::LocalGet(2)]);
    get(class, TRANSLATE_Y, code);
    code.extend([
        W::I32Add,
        W::LocalGet(3),
        W::LocalGet(4),
        W::LocalGet(PAINT),
        W::Call(get_rgb),
    ]);
    if clear {
        code.push(W::I32Const(1));
    } else {
        composite::span_mode(class, None, false, code);
    }
    get(class, CLIP, code);
    code.push(W::Call(draw));
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn line<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let rgb = virtual_call(color::CLASS, "getRGB", "()I", linker)?;
    let draw = static_call(
        class,
        image::GRAPHICS_OPERATIONS,
        image::DRAW_LINE,
        image::LINE_ARGS,
        linker,
    )?;
    get(class, TARGET, code);
    code.extend([
        W::LocalTee(5),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(5),
    ]);
    for (axis, translation) in [
        (1, TRANSLATE_X),
        (2, TRANSLATE_Y),
        (3, TRANSLATE_X),
        (4, TRANSLATE_Y),
    ] {
        code.push(W::LocalGet(axis));
        get(class, translation, code);
        code.push(W::I32Add);
    }
    get(class, FOREGROUND, code);
    code.push(W::Call(rgb));
    get(class, CLIP, code);
    code.push(W::Call(draw));
    Ok(vec![PAYLOAD])
}

fn outline<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let draw = virtual_call(GRAPHICS, "drawLine", "(IIII)V", linker)?;
    code.extend([
        W::LocalGet(3),
        W::LocalGet(4),
        W::I32Or,
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::LocalGet(3),
        W::I32Add,
        W::LocalSet(5),
        W::LocalGet(2),
        W::LocalGet(4),
        W::I32Add,
        W::LocalSet(6),
        W::LocalGet(3),
        W::I32Eqz,
        W::LocalGet(4),
        W::I32Eqz,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    if class == linker.classes.load_builtin(SURFACE) {
        let rgb = virtual_call(color::CLASS, "getRGB", "()I", linker)?;
        get(class, FOREGROUND, code);
        code.extend([
            W::Call(rgb),
            W::I32Const(0xff00_0000u32 as i32),
            W::I32And,
            W::I32Const(0xff00_0000u32 as i32),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        closed_degenerate_outline(linker.classes.target_release() >= 21, code);
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(5),
        W::LocalGet(6),
        W::Call(draw),
        W::Return,
        W::End,
    ]);
    for edge in [
        [(1, 0), (2, 0), (5, -1), (2, 0)],
        [(5, 0), (2, 0), (5, 0), (6, -1)],
        [(5, 0), (6, 0), (1, 1), (6, 0)],
        [(1, 0), (6, 0), (1, 0), (2, 1)],
    ] {
        code.push(W::LocalGet(0));
        for (coordinate, delta) in edge {
            code.push(W::LocalGet(coordinate));
            if delta != 0 {
                code.extend([W::I32Const(delta), W::I32Add]);
            }
        }
        code.push(W::Call(draw));
    }
    Ok(vec![ValType::I32; 2])
}

fn closed_degenerate_outline(omit_vertical_endpoint: bool, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(3),
        W::LocalGet(4),
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    omit_outline_endpoint(3, 5, code);
    if omit_vertical_endpoint {
        omit_outline_endpoint(4, 6, code);
    }
}

fn omit_outline_endpoint(dimension: u32, endpoint: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(endpoint),
        W::LocalGet(dimension),
        W::I32Const(0),
        W::I32GtS,
        W::I32Sub,
        W::LocalSet(endpoint),
    ]);
}
