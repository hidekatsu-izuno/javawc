//! Headless pixel storage in the application WasmGC heap.

use super::*;

pub(super) mod color_model;
mod composition;
mod fill;
mod gray;
mod line;
mod palette;
pub(super) mod raster;
mod subimage;
mod surface_index;
pub(super) mod tiles;
use composition::DESCRIPTOR as COMPOSITE;
use gray::CONVERT;
use surface_index::DESCRIPTOR as INDEX_SURFACE;

pub(super) const GRAPHICS_OPERATIONS: Builtin = gray::CONVERSIONS;
pub(super) const DRAW_RECTANGLE: &str = fill::DRAW;
pub(super) const RECTANGLE_ARGS: &str = fill::ARGS;
pub(super) const DRAW_LINE: &str = line::DRAW;
pub(super) const LINE_ARGS: &str = line::ARGS;

pub(super) fn color_model_signatures(
    class: Class,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    color_model::Method::operation_signatures(class)
}

pub(super) fn tile_signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
    tiles::Method::operation_signatures(class)
}

pub(super) fn raster_signatures(
    class: Class,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    raster::Method::operation_signatures(class)
}

const WIDTH: u32 = 0;
const HEIGHT: u32 = 1;
const KIND: u32 = 2;
const PIXELS: u32 = 3;
const SCANLINE: u32 = 4;
const PIXEL_BASE: u32 = 5;
const PALETTE_CONVERT: &str = "(IILjava/awt/image/ColorModel;)I";
const COLOR: &str = "(II)I";
const COLORS: &str = "(IIII[III)[I";
const SET_COLOR: &str = "(III)V";
const SET_COLORS: &str = "(IIII[III)V";
const PACKED_RGB: i32 = 1;
const PACKED_ARGB: i32 = 2;
const PACKED_PREMULTIPLIED: i32 = 3;
const PACKED_BGR: i32 = 4;
const BYTE_BGR: i32 = 5;
const BYTE_ABGR: i32 = 6;
const BYTE_ABGR_PRE: i32 = 7;
const SHORT_RGB_565: i32 = 8;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Init,
    Dimension(u32),
    Source,
    Premultiplied,
    Transparency,
    Origin,
    Pixel(bool),
    Region(bool),
    Subimage,
    Gray(bool),
    Palette(bool),
    Composite,
    Fill,
    Line,
    IndexedSurface,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::desktop) fn] class, name, descriptor => Self;
        (Image,"getSource","()Ljava/awt/image/ImageProducer;")=>Self::Abstract,
        (BufferedImage,"getSource","()Ljava/awt/image/ImageProducer;")=>Self::Source,
        (Image, "getWidth" | "getHeight", "(Ljava/awt/image/ImageObserver;)I") => Self::Abstract,
        (RenderedImage, "getWidth" | "getHeight" | "getMinX" | "getMinY", "()I") => Self::Abstract,
        (ImageObserver, "imageUpdate", "(Ljava/awt/Image;IIIII)Z") => Self::Abstract,
        (Transparency, "getTransparency", "()I") => Self::Abstract,
        (BufferedImage, "<init>", "(III)V") => Self::Init,
        (BufferedImage, "getWidth", "()I" | "(Ljava/awt/image/ImageObserver;)I") => Self::Dimension(WIDTH),
        (BufferedImage, "getHeight", "()I" | "(Ljava/awt/image/ImageObserver;)I") => Self::Dimension(HEIGHT),
        (BufferedImage, "getType", "()I") => Self::Dimension(KIND),
        (BufferedImage, "isAlphaPremultiplied", "()Z") => Self::Premultiplied,
        (BufferedImage, "getTransparency", "()I") => Self::Transparency,
        (BufferedImage, "getMinX" | "getMinY", "()I") => Self::Origin,
        (BufferedImage, "getRGB", COLOR) => Self::Pixel(false),
        (BufferedImage, "setRGB", SET_COLOR) => Self::Pixel(true),
        (BufferedImage, "getRGB", COLORS) => Self::Region(false),
        (BufferedImage, "setRGB", SET_COLORS) => Self::Region(true),
        (BufferedImage, "getSubimage", "(IIII)Ljava/awt/image/BufferedImage;") => Self::Subimage,
        (ImageColors, "toLinearGray", CONVERT) => Self::Gray(true),
        (ImageColors, "fromLinearGray", CONVERT) => Self::Gray(false),
        (ImageColors, "toPalette", PALETTE_CONVERT) => Self::Palette(true),
        (ImageColors, "fromPalette", PALETTE_CONVERT) => Self::Palette(false),
        (ImageColors, "sourceOver", COMPOSITE) => Self::Composite,
        (ImageColors, "paintRectangle", RECTANGLE_ARGS) => Self::Fill,
        (ImageColors, "paintLine", LINE_ARGS) => Self::Line,
        (ImageColors, "ditherIndexed", INDEX_SURFACE) => Self::IndexedSurface,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Gray(_)
                | Self::Palette(_)
                | Self::Composite
                | Self::Fill
                | Self::Line
                | Self::IndexedSurface => STATIC,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::Init => return initialize(class, linker, code),
            Self::Source => {
                crate::wasm::bytecode::renderable::url_image::source(
                    class, 1, false, linker, code,
                )?;
                return Ok(vec![PAYLOAD]);
            }
            Self::Dimension(KIND) => {
                raster::model::custom(class, linker, code);
                public_type(class, 0, code);
                return Ok(vec![PAYLOAD]);
            }
            Self::Dimension(field) => read(class, field, code),
            Self::Premultiplied => premultiplied(FormatField::image(class), code),
            Self::Transparency => {
                read(class, color_model::MODEL, code);
                code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                read(class, color_model::MODEL, code);
                code.extend([
                    W::Call(virtual_call(
                        Builtin::Desktop(ColorModel),
                        "getTransparency",
                        "()I",
                        linker,
                    )?),
                    W::Return,
                    W::End,
                ]);
                premultiplied(FormatField::image(class), code);
                for kind in [
                    PACKED_ARGB,
                    BYTE_ABGR,
                    gray::GRAY_ALPHA8,
                    gray::GRAY_ALPHA16,
                ] {
                    read(class, KIND, code);
                    code.extend([W::I32Const(kind), W::I32Eq, W::I32Or]);
                }
                code.extend([W::I32Const(1), W::I32Shl, W::I32Const(1), W::I32Add]);
            }
            Self::Origin => code.push(W::I32Const(0)),
            Self::Pixel(write) => return pixel(class, write, linker, code),
            Self::Region(write) => return region(class, write, linker, code),
            Self::Subimage => return subimage::emit(class, linker, code),
            Self::Gray(write) => return gray::emit(write, linker, code),
            Self::Palette(write) => return color_model::indexed::convert(write, linker, code),
            Self::Composite => return Ok(composition::source_over(code)),
            Self::Fill => return fill::emit(class, linker, code),
            Self::Line => return line::emit(class, linker, code),
            Self::IndexedSurface => return surface_index::emit(linker, code),
        }
        Ok(Vec::new())
    }
}

// BufferedImage and SampleModel share the same internal storage code.
fn public_type(class: u32, object: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Const(palette::INDEXED),
        W::I32Const(0),
        W::I32Const(palette::BINARY),
    ]);
    read_at(class, object, KIND, code);
    read_at(class, object, KIND, code);
    code.extend([W::I32Const(palette::GRAY2), W::I32GeU, W::Select]);
    read_at(class, object, KIND, code);
    code.extend([W::I32Const(gray::GRAY_ALPHA8), W::I32GeU, W::Select]);
    read_at(class, object, KIND, code);
    code.extend([W::I32Const(palette::GRAY_INDEXED), W::I32Eq, W::Select]);
}

fn read(class: u32, field_index: u32, code: &mut Vec<W<'static>>) {
    read_at(class, 0, field_index, code);
}

fn read_at(class: u32, object: u32, field_index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(object),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

fn write(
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

fn initialize<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let int_to_string = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let invalid = linker.exception(Builtin::IllegalArgumentException);
    code.extend([
        W::LocalGet(3),
        W::I32Const(PACKED_RGB),
        W::I32LtS,
        W::LocalGet(3),
        W::I32Const(palette::INDEXED),
        W::I32GtS,
        W::I32Or,
        W::If(BlockType::Empty),
        literal("Unknown image type ", linker),
        W::LocalGet(3),
        W::Call(int_to_string),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(4),
    ]);
    exceptions::throw_new_with_message(invalid, W::LocalGet(4), code);
    code.extend([
        W::End,
        W::LocalGet(1),
        W::I32Const(0),
        W::I32LeS,
        W::LocalGet(2),
        W::I32Const(0),
        W::I32LeS,
        W::I32Or,
        W::If(BlockType::Empty),
        literal("Width (", linker),
        W::LocalGet(1),
        W::Call(int_to_string),
        literal(") and height (", linker),
        W::LocalGet(2),
        W::Call(int_to_string),
        literal(") cannot be <= 0", linker),
        W::Call(linker.concatenate_strings(5)),
        W::LocalSet(4),
    ]);
    exceptions::throw_new_with_message(invalid, W::LocalGet(4), code);
    code.extend([
        W::End,
        W::LocalGet(1),
        W::I64ExtendI32U,
        W::LocalGet(2),
        W::I64ExtendI32U,
        W::I64Mul,
        W::I64Const(i64::from(i32::MAX)),
        W::I64GtU,
        W::If(BlockType::Empty),
        literal("Pixel dimensions exceed the supported array size", linker),
        W::LocalSet(4),
    ]);
    exceptions::throw_new_with_message(invalid, W::LocalGet(4), code);
    code.push(W::End);
    write(class, WIDTH, [W::LocalGet(1)], code);
    write(class, HEIGHT, [W::LocalGet(2)], code);
    write(class, KIND, [W::LocalGet(3)], code);
    write(class, SCANLINE, [W::LocalGet(1)], code);
    let array = linker.classes.load("[I")?;
    write(
        class,
        PIXELS,
        [
            W::LocalGet(1),
            W::LocalGet(2),
            W::I32Mul,
            W::ArrayNewDefault(array),
        ],
        code,
    );
    Ok(vec![PAYLOAD])
}

#[derive(Clone, Copy)]
struct FormatField {
    class: u32,
    index: u32,
}

impl FormatField {
    fn image(class: u32) -> Self {
        Self { class, index: KIND }
    }

    fn read(self, code: &mut Vec<W<'static>>) {
        read(self.class, self.index, code);
    }
}

fn premultiplied(format: FormatField, code: &mut Vec<W<'static>>) {
    format.read(code);
    code.extend([W::I32Const(PACKED_PREMULTIPLIED), W::I32Eq]);
    format.read(code);
    code.extend([W::I32Const(BYTE_ABGR_PRE), W::I32Eq, W::I32Or]);
}

fn pixel_offset<R: Read + Seek>(
    class: u32,
    x: u32,
    y: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalGet(x));
    read(class, WIDTH, code);
    code.extend([W::I32GeU, W::LocalGet(y)]);
    read(class, HEIGHT, code);
    code.extend([W::I32GeU, W::I32Or, W::If(BlockType::Empty)]);
    let error = linker.exception(Builtin::ArrayIndexOutOfBoundsException);
    exceptions::throw_new_with_message(error, literal("Coordinate out of bounds!", linker), code);
    code.push(W::End);
    storage_offset(class, x, y, code);
}

fn storage_offset(class: u32, x: u32, y: u32, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(y));
    read(class, SCANLINE, code);
    code.extend([W::I32Mul, W::LocalGet(x), W::I32Add]);
    read(class, PIXEL_BASE, code);
    code.push(W::I32Add);
}

fn pixel<R: Read + Seek>(
    class: u32,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let color = 3;
    let alpha = 4;
    let conversions = conversions(class, set, linker)?;
    let array = linker.classes.load("[I")?;
    read(class, PIXELS, code);
    code.push(W::RefCastNonNull(HeapType::Concrete(array)));
    pixel_offset(class, 1, 2, linker, code);
    if set {
        components(
            FormatField::image(class),
            color,
            alpha,
            true,
            conversions,
            code,
        );
        code.push(W::ArraySet(array));
        Ok(vec![ValType::I32])
    } else {
        code.extend([W::ArrayGet(array), W::LocalSet(color)]);
        components(
            FormatField::image(class),
            color,
            alpha,
            false,
            conversions,
            code,
        );
        Ok(vec![ValType::I32; 2])
    }
}

#[derive(Clone, Copy)]
struct Conversions {
    indexed: u32,
    gray: u32,
    palette: u32,
}

fn conversions<R: Read + Seek>(
    class: u32,
    set: bool,
    linker: &mut Linker<R>,
) -> Result<Conversions> {
    let (gray, palette) = if set {
        (gray::STORE, palette::STORE)
    } else {
        (gray::READ, palette::READ)
    };
    Ok(Conversions {
        indexed: linker.builtin_instance(Builtin::Desktop(IndexColorModel)),
        gray: static_call(class, gray::CONVERSIONS, gray, CONVERT, linker)?,
        palette: static_call(class, gray::CONVERSIONS, palette, PALETTE_CONVERT, linker)?,
    })
}

fn components(
    format: FormatField,
    color: u32,
    alpha: u32,
    set: bool,
    conversions: Conversions,
    code: &mut Vec<W<'static>>,
) {
    premultiplied(format, code);
    code.extend([
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(color),
        W::I32Const(24),
        W::I32ShrU,
        W::LocalTee(alpha),
        W::I32Eqz,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(alpha),
        W::I32Const(24),
        W::I32Shl,
    ]);
    for shift in [16, 8, 0] {
        if set {
            channel(color, shift, code);
            code.extend([
                W::LocalGet(alpha),
                W::I32Mul,
                W::I32Const(127),
                W::I32Add,
                W::I32Const(255),
                W::I32DivU,
            ]);
        } else {
            format.read(code);
            code.extend([
                W::I32Const(BYTE_ABGR_PRE),
                W::I32Eq,
                W::If(BlockType::Result(ValType::I32)),
            ]);
            channel(color, shift, code);
            // ComponentColorModel normalizes each term in single precision.
            code.extend([
                W::F32ConvertI32U,
                W::F32Const(255.0f32.into()),
                W::F32Div,
                W::F32Const(255.0f32.into()),
                W::LocalGet(alpha),
                W::F32ConvertI32U,
                W::F32Div,
                W::F32Mul,
                W::F32Const(255.0f32.into()),
                W::F32Mul,
                W::F32Const(0.5f32.into()),
                W::F32Add,
                W::I32TruncF32U,
                W::Else,
            ]);
            channel(color, shift, code);
            code.extend([
                W::I32Const(255),
                W::I32Mul,
                W::LocalGet(alpha),
                W::I32Const(1),
                W::I32ShrU,
                W::I32Add,
                W::LocalGet(alpha),
                W::I32DivU,
                W::End,
            ]);
        }
        code.extend([W::I32Const(shift), W::I32Shl, W::I32Or]);
    }
    code.extend([W::End, W::Else]);
    format.read(code);
    code.extend([
        W::I32Const(gray::BYTE_GRAY),
        W::I32GeU,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    format.read(code);
    code.extend([
        W::I32Const(palette::BINARY),
        W::I32Sub,
        W::I32Const(gray::GRAY_ALPHA8 - palette::BINARY),
        W::I32LtU,
    ]);
    format.read(code);
    code.extend([
        W::I32Const(palette::GRAY_INDEXED),
        W::I32Eq,
        W::I32Or,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(color),
    ]);
    format.read(code);
    if format.index == KIND {
        read(format.class, color_model::MODEL, code);
    } else {
        code.push(W::LocalGet(0));
    }
    code.extend([W::Call(conversions.palette), W::Else, W::LocalGet(color)]);
    format.read(code);
    code.extend([W::Call(conversions.gray), W::End, W::Else]);
    format.read(code);
    code.extend([
        W::I32Const(SHORT_RGB_565),
        W::I32GeU,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    packed_components(format, color, set, code);
    code.push(W::Else);
    format.read(code);
    code.extend([
        W::I32Const(PACKED_BGR),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    swap_red_blue(color, code);
    code.extend([W::Else, W::LocalGet(color), W::End]);
    if set {
        code.extend([W::I32Const(0x00ff_ffff), W::I32Const(-1)]);
        format.read(code);
        code.extend([W::I32Const(PACKED_RGB), W::I32Eq]);
        format.read(code);
        code.extend([W::I32Const(PACKED_BGR), W::I32Eq, W::I32Or]);
        format.read(code);
        code.extend([
            W::I32Const(BYTE_BGR),
            W::I32Eq,
            W::I32Or,
            W::Select,
            W::I32And,
        ]);
    }
    code.extend([W::End, W::End]);
    if !set {
        for kind in [PACKED_ARGB, BYTE_ABGR] {
            format.read(code);
            code.extend([W::I32Const(kind), W::I32Ne]);
        }
        code.push(W::I32And);
        format.read(code);
        code.extend([
            // Palette conversions already returned the full ARGB value.
            W::I32Const(palette::BINARY),
            W::I32Sub,
            W::I32Const(palette::GRAY_INDEXED - palette::BINARY + 1),
            W::I32GeU,
            W::I32And,
            W::I32Const(0xff000000u32 as i32),
            W::I32Mul,
            W::I32Or,
        ]);
    }
    code.push(W::End);
}

fn packed_components(format: FormatField, color: u32, set: bool, code: &mut Vec<W<'static>>) {
    code.push(W::I32Const(0));
    for shift in [16, 8, 0] {
        if set {
            channel(color, shift, code);
            packed_max(format, shift, code);
            code.extend([
                W::I32Mul,
                W::I32Const(127),
                W::I32Add,
                W::I32Const(255),
                W::I32DivU,
            ]);
            packed_shift(format, shift, code);
        } else {
            code.push(W::LocalGet(color));
            packed_shift(format, shift, code);
            code.push(W::I32ShrU);
            packed_max(format, shift, code);
            code.push(W::I32And);
            code.extend([W::I32Const(255), W::I32Mul]);
            packed_max(format, shift, code);
            code.extend([W::I32Const(1), W::I32ShrU, W::I32Add]);
            packed_max(format, shift, code);
            code.extend([W::I32DivU, W::I32Const(shift)]);
        }
        code.extend([W::I32Shl, W::I32Or]);
    }
}

fn swap_red_blue(color: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(color),
        W::I32Const(0xff00_ff00u32 as i32),
        W::I32And,
    ]);
    channel(color, 16, code);
    code.push(W::I32Or);
    channel(color, 0, code);
    code.extend([W::I32Const(16), W::I32Shl, W::I32Or]);
}

fn packed_shift(format: FormatField, shift: i32, code: &mut Vec<W<'static>>) {
    match shift {
        16 => {
            format.read(code);
            code.extend([
                W::I32Const(SHORT_RGB_565),
                W::I32Eq,
                W::I32Const(10),
                W::I32Add,
            ]);
        }
        8 => code.push(W::I32Const(5)),
        _ => code.push(W::I32Const(0)),
    }
}

fn packed_max(format: FormatField, shift: i32, code: &mut Vec<W<'static>>) {
    if shift == 8 {
        format.read(code);
        code.extend([
            W::I32Const(SHORT_RGB_565),
            W::I32Eq,
            W::I32Const(5),
            W::I32Shl,
            W::I32Const(31),
            W::I32Add,
        ]);
    } else {
        code.push(W::I32Const(31));
    }
}

fn channel(color: u32, shift: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(color),
        W::I32Const(shift),
        W::I32ShrU,
        W::I32Const(255),
        W::I32And,
    ]);
}

fn region<R: Read + Seek>(
    class: u32,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ARRAY: u32 = 5;
    const OFFSET: u32 = 6;
    const STRIDE: u32 = 7;
    const ROW: u32 = 8;
    const COLUMN: u32 = 9;
    const X: u32 = 10;
    const Y: u32 = 11;
    const INDEX: u32 = 12;
    const DATA: u32 = 13;
    const ALPHA: u32 = 14;

    let array = linker.classes.load("[I")?;
    let conversions = conversions(class, set, linker)?;
    if !set {
        code.extend([
            W::LocalGet(ARRAY),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(OFFSET),
            W::LocalGet(STRIDE),
            W::LocalGet(4),
            W::I32Mul,
            W::I32Add,
            W::LocalTee(INDEX),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::NegativeArraySizeException),
        ));
        code.extend([
            W::End,
            W::LocalGet(INDEX),
            W::ArrayNewDefault(array),
            W::LocalSet(ARRAY),
            W::End,
        ]);
    }
    let format = FormatField::image(class);
    format.read(code);
    code.extend([W::I32Const(PACKED_RGB), W::I32Eq, W::If(BlockType::Empty)]);
    for (packed_rgb, end) in [(true, W::Else), (false, W::End)] {
        let color = |code: &mut Vec<W<'static>>| {
            if packed_rgb {
                code.push(W::LocalGet(DATA));
                code.extend(if set {
                    [W::I32Const(0x00ff_ffff), W::I32And]
                } else {
                    [W::I32Const(0xff00_0000u32 as i32), W::I32Or]
                });
            } else {
                components(format, DATA, ALPHA, set, conversions, code);
            }
        };
        code.extend([
            W::I32Const(0),
            W::LocalSet(ROW),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(ROW),
            W::LocalGet(4),
            W::I32GeS,
            W::BrIf(1),
            W::LocalGet(2),
            W::LocalGet(ROW),
            W::I32Add,
            W::LocalSet(Y),
            W::I32Const(0),
            W::LocalSet(COLUMN),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(COLUMN),
            W::LocalGet(3),
            W::I32GeS,
            W::BrIf(1),
            W::LocalGet(1),
            W::LocalGet(COLUMN),
            W::I32Add,
            W::LocalSet(X),
            W::LocalGet(OFFSET),
            W::LocalGet(ROW),
            W::LocalGet(STRIDE),
            W::I32Mul,
            W::I32Add,
            W::LocalGet(COLUMN),
            W::I32Add,
            W::LocalSet(INDEX),
        ]);
        if set {
            check_caller_array(ARRAY, INDEX, linker, code);
            code.extend([
                W::LocalGet(ARRAY),
                W::RefCastNonNull(HeapType::Concrete(array)),
                W::LocalGet(INDEX),
                W::ArrayGet(array),
                W::LocalSet(DATA),
            ]);
            read(class, PIXELS, code);
            code.push(W::RefCastNonNull(HeapType::Concrete(array)));
            pixel_offset(class, X, Y, linker, code);
            color(code);
            code.push(W::ArraySet(array));
        } else {
            read(class, PIXELS, code);
            code.push(W::RefCastNonNull(HeapType::Concrete(array)));
            pixel_offset(class, X, Y, linker, code);
            code.extend([W::ArrayGet(array), W::LocalSet(DATA)]);
            check_caller_array(ARRAY, INDEX, linker, code);
            code.extend([
                W::LocalGet(ARRAY),
                W::RefCastNonNull(HeapType::Concrete(array)),
                W::LocalGet(INDEX),
            ]);
            color(code);
            code.push(W::ArraySet(array));
        }
        code.extend([
            W::LocalGet(COLUMN),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(COLUMN),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(ROW),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(ROW),
            W::Br(0),
            W::End,
            W::End,
            end,
        ]);
    }
    if !set {
        code.push(W::LocalGet(ARRAY));
    }
    Ok(vec![ValType::I32; 7])
}

fn check_caller_array<R: Read + Seek>(
    local: u32,
    index: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NullPointerException),
    ));
    code.push(W::End);
    super::super::arrays::check_index(
        local,
        index,
        linker.exception(Builtin::ArrayIndexOutOfBoundsException),
        code,
    );
}

pub(super) fn throw_array_index<R: Read + Seek>(
    index: u32,
    count: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let parts: &[_] = if linker.classes.target_release() < 9 {
        &[("", index)]
    } else {
        &[("Index ", index), (" out of bounds for length ", count)]
    };
    super::super::standard::string_ranges::throw_index_message(
        Builtin::ArrayIndexOutOfBoundsException,
        [string, chars],
        parts,
        linker,
        code,
    );
    Ok(())
}
