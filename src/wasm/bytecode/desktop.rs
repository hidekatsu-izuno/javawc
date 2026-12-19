//! AWT graphics environment for deployments without a display backend.

mod affine;
pub(super) mod color;
mod color_space;
pub(super) mod font;
mod graphics;
mod image;
mod image_io;
pub(super) use image_io::lookup::{can_encode, sniff};
mod image_params;
pub(super) mod jpeg;
pub(super) mod point;
pub(super) mod rectangle;
mod tiff;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, PROTECTED, PUBLIC, STATIC};

use super::{
    documents::virtual_call,
    exceptions::{self, Builtin, DETAIL_FIELD, PAYLOAD},
    instant::static_call,
    link::Linker,
};

use Class::*;

const ENVIRONMENT: Builtin = Builtin::Desktop(Class::GraphicsEnvironment);
const HEADLESS: Builtin = Builtin::Desktop(Class::HeadlessException);
const AWT_ERROR: Builtin = Builtin::Desktop(Class::AwtError);
const STRING: &str = "()Ljava/lang/String;";
const NO_MESSAGE: i32 = 1;
const DEFAULT_HEADLESS: i32 = 2;
const RASTER_FIELDS: &[ValType] = &[
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
];
const IMAGE_FIELDS: &[ValType] = &[
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Font,
    FontFormatException,
    FontRenderContext,
    GlyphVector,
    TextHitInfo,
    TextLayout,
    GlyphRun,
    JPEGQTable,
    JPEGHuffmanTable,
    RenderingHints,
    HintKey,
    SunHintKey,
    SunHintValue,
    NoninvertibleTransformException,
    AffineTransform,
    GraphicsEnvironment,
    HeadlessEnvironment,
    Component,
    Window,
    Container,
    GraphicsConfiguration,
    GraphicsDevice,
    Graphics,
    Graphics2D,
    SunGraphics2D,
    HeadlessException,
    AwtError,
    Point,
    Point2D,
    Point2DFloat,
    Point2DDouble,
    Rectangle,
    TiffTag,
    TiffTagSet,
    TiffField,
    BaselineTiffTagSet,
    ExifGpsTagSet,
    ExifInteroperabilityTagSet,
    ExifParentTiffTagSet,
    ExifTiffTagSet,
    FaxTiffTagSet,
    GeoTiffTagSet,
    TiffReadParam,
    TiffDirectory,
    TiffMetadata,
    TiffRenderedImage,
    DeviceClip,
    PathIterator,
    PathCursor,
    ClipShape,
    RectangleFloat,
    RectangleDouble,
    Rectangle2D,
    RectangularShape,
    Shape,
    Image,
    ImageIo,
    CodecReader,
    ReaderIterator,
    CodecWriter,
    WriterIterator,
    TiffWriteParam,
    IIOParam,
    IIOParamController,
    ImageReadParam,
    ImageWriteParam,
    BMPImageWriteParam,
    JPEGImageReadParam,
    JPEGImageWriteParam,
    ImageTypeSpecifier,
    Dimension,
    ImageIoException,
    ImageObserver,
    TileObserver,
    RenderedImage,
    WritableRenderedImage,
    Transparency,
    BufferedImage,
    ColorModel,
    Color,
    Paint,
    ColorSpace,
    IccColorSpace,
    SimpleCmykColorSpace,
    PackedColorModel,
    DirectColorModel,
    ComponentColorModel,
    IndexColorModel,
    SampleModel,
    ComponentSampleModel,
    PixelInterleavedSampleModel,
    SinglePixelPackedSampleModel,
    MultiPixelPackedSampleModel,
    Raster,
    RasterFormatException,
    WritableRaster,
    SunWritableRaster,
    IntegerComponentRaster,
    IntegerInterleavedRaster,
    ByteComponentRaster,
    ByteInterleavedRaster,
    BytePackedRaster,
    ShortComponentRaster,
    ShortInterleavedRaster,
    ImageColors,
}

impl Class {
    pub const ALL: &'static [Self] = &[
        Self::Font,
        Self::FontFormatException,
        Self::FontRenderContext,
        Self::GlyphVector,
        Self::TextHitInfo,
        Self::TextLayout,
        Self::GlyphRun,
        Self::JPEGQTable,
        Self::JPEGHuffmanTable,
        Self::RenderingHints,
        Self::HintKey,
        Self::SunHintKey,
        Self::SunHintValue,
        Self::NoninvertibleTransformException,
        Self::AffineTransform,
        Self::GraphicsEnvironment,
        Self::HeadlessEnvironment,
        Self::Component,
        Self::Window,
        Self::Container,
        Self::GraphicsConfiguration,
        Self::GraphicsDevice,
        Self::Graphics,
        Self::Graphics2D,
        Self::SunGraphics2D,
        Self::HeadlessException,
        Self::AwtError,
        Self::Point,
        Self::Point2D,
        Self::Point2DFloat,
        Self::Point2DDouble,
        Self::Rectangle,
        Self::TiffTag,
        Self::TiffTagSet,
        Self::TiffField,
        Self::BaselineTiffTagSet,
        Self::ExifGpsTagSet,
        Self::ExifInteroperabilityTagSet,
        Self::ExifParentTiffTagSet,
        Self::ExifTiffTagSet,
        Self::FaxTiffTagSet,
        Self::GeoTiffTagSet,
        Self::TiffReadParam,
        Self::TiffDirectory,
        Self::TiffMetadata,
        Self::TiffRenderedImage,
        Self::DeviceClip,
        Self::PathIterator,
        Self::PathCursor,
        Self::ClipShape,
        Self::RectangleFloat,
        Self::RectangleDouble,
        Self::Rectangle2D,
        Self::RectangularShape,
        Self::Shape,
        Self::Image,
        Self::ImageIo,
        Self::CodecReader,
        Self::ReaderIterator,
        Self::CodecWriter,
        Self::WriterIterator,
        Self::TiffWriteParam,
        Self::IIOParam,
        Self::IIOParamController,
        Self::ImageReadParam,
        Self::ImageWriteParam,
        Self::BMPImageWriteParam,
        Self::JPEGImageReadParam,
        Self::JPEGImageWriteParam,
        Self::ImageTypeSpecifier,
        Self::Dimension,
        Self::ImageIoException,
        Self::ImageObserver,
        Self::TileObserver,
        Self::RenderedImage,
        Self::WritableRenderedImage,
        Self::Transparency,
        Self::BufferedImage,
        Self::ColorModel,
        Self::Color,
        Self::Paint,
        Self::ColorSpace,
        Self::IccColorSpace,
        Self::SimpleCmykColorSpace,
        Self::PackedColorModel,
        Self::DirectColorModel,
        Self::ComponentColorModel,
        Self::IndexColorModel,
        Self::SampleModel,
        Self::ComponentSampleModel,
        Self::PixelInterleavedSampleModel,
        Self::SinglePixelPackedSampleModel,
        Self::MultiPixelPackedSampleModel,
        Self::Raster,
        Self::RasterFormatException,
        Self::WritableRaster,
        Self::SunWritableRaster,
        Self::IntegerComponentRaster,
        Self::IntegerInterleavedRaster,
        Self::ByteComponentRaster,
        Self::ByteInterleavedRaster,
        Self::BytePackedRaster,
        Self::ShortComponentRaster,
        Self::ShortInterleavedRaster,
        Self::ImageColors,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Font => "java/awt/Font",
            Self::FontFormatException => "java/awt/FontFormatException",
            Self::FontRenderContext => "java/awt/font/FontRenderContext",
            Self::GlyphVector => "java/awt/font/GlyphVector",
            Self::TextHitInfo => "java/awt/font/TextHitInfo",
            Self::TextLayout => "java/awt/font/TextLayout",
            Self::GlyphRun => "javawc/internal/GlyphRun",
            Self::JPEGQTable => "javax/imageio/plugins/jpeg/JPEGQTable",
            Self::JPEGHuffmanTable => "javax/imageio/plugins/jpeg/JPEGHuffmanTable",
            Self::RenderingHints => "java/awt/RenderingHints",
            Self::HintKey => "java/awt/RenderingHints$Key",
            Self::SunHintKey => "sun/awt/SunHints$Key",
            Self::SunHintValue => "sun/awt/SunHints$Value",
            Self::NoninvertibleTransformException => {
                "java/awt/geom/NoninvertibleTransformException"
            }
            Self::AffineTransform => "java/awt/geom/AffineTransform",
            Self::GraphicsEnvironment => "java/awt/GraphicsEnvironment",
            Self::HeadlessEnvironment => "sun/java2d/HeadlessGraphicsEnvironment",
            Self::Component => "java/awt/Component",
            Self::GraphicsConfiguration => "java/awt/GraphicsConfiguration",
            Self::Container => "java/awt/Container",
            Self::Window => "java/awt/Window",
            Self::GraphicsDevice => "java/awt/GraphicsDevice",
            Self::Graphics => "java/awt/Graphics",
            Self::Graphics2D => "java/awt/Graphics2D",
            Self::SunGraphics2D => "sun/java2d/SunGraphics2D",
            Self::HeadlessException => "java/awt/HeadlessException",
            Self::AwtError => "java/awt/AWTError",
            Self::Point => "java/awt/Point",
            Self::Point2D => "java/awt/geom/Point2D",
            Self::Point2DFloat => "java/awt/geom/Point2D$Float",
            Self::Point2DDouble => "java/awt/geom/Point2D$Double",
            Self::Rectangle => "java/awt/Rectangle",
            Self::TiffTag => "javax/imageio/plugins/tiff/TIFFTag",
            Self::TiffTagSet => "javax/imageio/plugins/tiff/TIFFTagSet",
            Self::TiffField => "javax/imageio/plugins/tiff/TIFFField",
            Self::BaselineTiffTagSet => "javax/imageio/plugins/tiff/BaselineTIFFTagSet",
            Self::ExifGpsTagSet => "javax/imageio/plugins/tiff/ExifGPSTagSet",
            Self::ExifInteroperabilityTagSet => {
                "javax/imageio/plugins/tiff/ExifInteroperabilityTagSet"
            }
            Self::ExifParentTiffTagSet => "javax/imageio/plugins/tiff/ExifParentTIFFTagSet",
            Self::ExifTiffTagSet => "javax/imageio/plugins/tiff/ExifTIFFTagSet",
            Self::FaxTiffTagSet => "javax/imageio/plugins/tiff/FaxTIFFTagSet",
            Self::GeoTiffTagSet => "javax/imageio/plugins/tiff/GeoTIFFTagSet",
            Self::TiffReadParam => "javax/imageio/plugins/tiff/TIFFImageReadParam",
            Self::TiffRenderedImage => "com/sun/imageio/plugins/tiff/TIFFRenderedImage",
            Self::TiffMetadata => "com/sun/imageio/plugins/tiff/TIFFImageMetadata",
            Self::TiffDirectory => "javax/imageio/plugins/tiff/TIFFDirectory",
            Self::DeviceClip => "javawc/internal/DeviceClip",
            Self::PathCursor => "javawc/internal/PathCursor",
            Self::PathIterator => "java/awt/geom/PathIterator",
            Self::ClipShape => "javawc/internal/ClipShape",
            Self::RectangleDouble => "java/awt/geom/Rectangle2D$Double",
            Self::RectangleFloat => "java/awt/geom/Rectangle2D$Float",
            Self::Rectangle2D => "java/awt/geom/Rectangle2D",
            Self::RectangularShape => "java/awt/geom/RectangularShape",
            Self::Shape => "java/awt/Shape",
            Self::Image => "java/awt/Image",
            Self::WriterIterator => "javawc/internal/WriterIterator",
            Self::CodecReader => "javawc/internal/CodecReader",
            Self::ReaderIterator => "javawc/internal/ReaderIterator",
            Self::CodecWriter => "javawc/internal/CodecWriter",
            Self::TiffWriteParam => "com/sun/imageio/plugins/tiff/TIFFImageWriteParam",
            Self::ImageIo => "javax/imageio/ImageIO",
            Self::IIOParam => "javax/imageio/IIOParam",
            Self::IIOParamController => "javax/imageio/IIOParamController",
            Self::ImageReadParam => "javax/imageio/ImageReadParam",
            Self::ImageWriteParam => "javax/imageio/ImageWriteParam",
            Self::BMPImageWriteParam => "javax/imageio/plugins/bmp/BMPImageWriteParam",
            Self::JPEGImageReadParam => "javax/imageio/plugins/jpeg/JPEGImageReadParam",
            Self::JPEGImageWriteParam => "javax/imageio/plugins/jpeg/JPEGImageWriteParam",
            Self::ImageTypeSpecifier => "javax/imageio/ImageTypeSpecifier",
            Self::Dimension => "java/awt/Dimension",
            Self::ImageIoException => "javax/imageio/IIOException",
            Self::ImageObserver => "java/awt/image/ImageObserver",
            Self::TileObserver => "java/awt/image/TileObserver",
            Self::RenderedImage => "java/awt/image/RenderedImage",
            Self::WritableRenderedImage => "java/awt/image/WritableRenderedImage",
            Self::Transparency => "java/awt/Transparency",
            Self::BufferedImage => "java/awt/image/BufferedImage",
            Self::ColorModel => "java/awt/image/ColorModel",
            Self::Color => "java/awt/Color",
            Self::Paint => "java/awt/Paint",
            Self::ColorSpace => "java/awt/color/ColorSpace",
            Self::IccColorSpace => "java/awt/color/ICC_ColorSpace",
            Self::SimpleCmykColorSpace => "com/sun/imageio/plugins/common/SimpleCMYKColorSpace",
            Self::PackedColorModel => "java/awt/image/PackedColorModel",
            Self::DirectColorModel => "java/awt/image/DirectColorModel",
            Self::ComponentColorModel => "java/awt/image/ComponentColorModel",
            Self::IndexColorModel => "java/awt/image/IndexColorModel",
            Self::SampleModel => "java/awt/image/SampleModel",
            Self::ComponentSampleModel => "java/awt/image/ComponentSampleModel",
            Self::PixelInterleavedSampleModel => "java/awt/image/PixelInterleavedSampleModel",
            Self::SinglePixelPackedSampleModel => "java/awt/image/SinglePixelPackedSampleModel",
            Self::MultiPixelPackedSampleModel => "java/awt/image/MultiPixelPackedSampleModel",
            Self::Raster => "java/awt/image/Raster",
            Self::RasterFormatException => "java/awt/image/RasterFormatException",
            Self::WritableRaster => "java/awt/image/WritableRaster",
            Self::SunWritableRaster => "sun/awt/image/SunWritableRaster",
            Self::IntegerComponentRaster => "sun/awt/image/IntegerComponentRaster",
            Self::IntegerInterleavedRaster => "sun/awt/image/IntegerInterleavedRaster",
            Self::ByteComponentRaster => "sun/awt/image/ByteComponentRaster",
            Self::ByteInterleavedRaster => "sun/awt/image/ByteInterleavedRaster",
            Self::BytePackedRaster => "sun/awt/image/BytePackedRaster",
            Self::ShortComponentRaster => "sun/awt/image/ShortComponentRaster",
            Self::ShortInterleavedRaster => "sun/awt/image/ShortInterleavedRaster",
            Self::ImageColors => "javawc/internal/HeadlessColorConversions",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::GlyphRun => Builtin::Desktop(Self::GlyphVector),
            Self::SunHintKey => Builtin::Desktop(Self::HintKey),
            Self::NoninvertibleTransformException | Self::FontFormatException => Builtin::Exception,
            Self::ImageIoException => Builtin::IOException,
            Self::CodecReader => Builtin::ImageSpi(super::imagespi::Class::ImageReader),
            Self::CodecWriter => Builtin::ImageSpi(super::imagespi::Class::ImageWriter),
            Self::TiffMetadata => Builtin::ImageMeta(super::imagemeta::Class::Metadata),
            Self::TiffWriteParam => Builtin::Desktop(Self::ImageWriteParam),
            Self::ImageReadParam | Self::ImageWriteParam => Builtin::Desktop(Self::IIOParam),
            Self::JPEGImageReadParam => Builtin::Desktop(Self::ImageReadParam),
            Self::JPEGImageWriteParam | Self::BMPImageWriteParam => {
                Builtin::Desktop(Self::ImageWriteParam)
            }
            Self::HeadlessEnvironment => ENVIRONMENT,
            Self::Graphics2D => Builtin::Desktop(Self::Graphics),
            Self::SunGraphics2D => Builtin::Desktop(Self::Graphics2D),
            Self::Window => Builtin::Desktop(Self::Container),
            Self::Container => Builtin::Desktop(Self::Component),
            Self::HeadlessException => Builtin::UnsupportedOperationException,
            Self::AwtError => Builtin::Error,
            Self::Point | Self::Point2DFloat | Self::Point2DDouble => {
                Builtin::Desktop(Self::Point2D)
            }
            Self::Rectangle | Self::RectangleDouble | Self::RectangleFloat => {
                Builtin::Desktop(Self::Rectangle2D)
            }
            Self::BaselineTiffTagSet
            | Self::ExifGpsTagSet
            | Self::ExifInteroperabilityTagSet
            | Self::ExifParentTiffTagSet
            | Self::ExifTiffTagSet
            | Self::FaxTiffTagSet
            | Self::GeoTiffTagSet => Builtin::Desktop(Self::TiffTagSet),
            Self::TiffReadParam => Builtin::Desktop(Self::ImageReadParam),
            Self::DeviceClip => Builtin::Desktop(Self::Rectangle),
            Self::Rectangle2D => Builtin::Desktop(Self::RectangularShape),
            Self::BufferedImage => Builtin::Desktop(Self::Image),
            Self::PackedColorModel | Self::ComponentColorModel | Self::IndexColorModel => {
                Builtin::Desktop(Self::ColorModel)
            }
            Self::DirectColorModel => Builtin::Desktop(Self::PackedColorModel),
            Self::IccColorSpace | Self::SimpleCmykColorSpace => Builtin::Desktop(Self::ColorSpace),
            Self::RasterFormatException => Builtin::RuntimeException,
            Self::ComponentSampleModel | Self::SinglePixelPackedSampleModel | Self::MultiPixelPackedSampleModel => Builtin::Desktop(Self::SampleModel),
            Self::PixelInterleavedSampleModel => Builtin::Desktop(Self::ComponentSampleModel),
            Self::WritableRaster => Builtin::Desktop(Self::Raster),
            Self::SunWritableRaster => Builtin::Desktop(Self::WritableRaster),
            Self::IntegerComponentRaster
            | Self::ByteComponentRaster
            | Self::ShortComponentRaster
            | Self::BytePackedRaster => Builtin::Desktop(Self::SunWritableRaster),
            Self::IntegerInterleavedRaster => Builtin::Desktop(Self::IntegerComponentRaster),
            Self::ByteInterleavedRaster => Builtin::Desktop(Self::ByteComponentRaster),
            Self::ShortInterleavedRaster => Builtin::Desktop(Self::ShortComponentRaster),
            _ => Builtin::Object,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::IIOParam => image_params::BASE,
            Self::ImageReadParam => image_params::READ,
            Self::ImageWriteParam => image_params::WRITE,
            Self::ImageTypeSpecifier => &[ValType::I32, PAYLOAD],
            Self::CodecReader => &[
                PAYLOAD,
                ValType::Ref(wasm_encoder::RefType::EXTERNREF),
                ValType::I32,
                ValType::I32,
                ValType::I32, // image count after a search
            ],
            Self::ReaderIterator | Self::WriterIterator | Self::CodecWriter => &[PAYLOAD],
            Self::TiffWriteParam => &[ValType::I32; 3],
            Self::JPEGImageReadParam | Self::JPEGImageWriteParam => &[PAYLOAD; 3],
            Self::Font => font::FONT,
            Self::RenderingHints => &[PAYLOAD],
            Self::HintKey => &[ValType::I32],
            Self::SunHintKey => &[PAYLOAD],
            Self::SunHintValue => &[ValType::I32, PAYLOAD],
            Self::FontRenderContext => font::CONTEXT,
            Self::AffineTransform => affine::FIELDS,
            Self::TextHitInfo => &[ValType::I32; 2],
            Self::TextLayout => font::LAYOUT,
            Self::GlyphRun => font::RUN,
            Self::JPEGQTable => &[PAYLOAD],
            Self::JPEGHuffmanTable => &[PAYLOAD, PAYLOAD],
            Self::SampleModel => &[ValType::I32; 4],
            Self::Raster => RASTER_FIELDS,
            Self::BufferedImage => IMAGE_FIELDS,
            Self::Color => color::FIELDS,
            Self::SunGraphics2D => graphics::FIELDS,
            Self::Rectangle => rectangle::FIELDS,
            Self::RectangleDouble => &[ValType::F64; 4],
            Self::RectangleFloat => &[ValType::F32; 4],
            Self::PathCursor => &[
                ValType::Ref(wasm_encoder::RefType::EXTERNREF),
                ValType::I32,
                ValType::I32,
                ValType::I32,
            ],
            Self::ClipShape => &[
                ValType::I32,
                ValType::I32,
                ValType::I32,
                ValType::I32,
                ValType::Ref(wasm_encoder::RefType::EXTERNREF),
                ValType::I32,
            ],
            Self::TiffField => &[
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                ValType::I32,
                PAYLOAD,
            ],
            Self::TiffTag => &[
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
            ],
            Self::TiffTagSet => &[PAYLOAD, PAYLOAD],
            Self::TiffReadParam => &[PAYLOAD, ValType::I32],
            Self::TiffDirectory => &[PAYLOAD; 3],
            Self::TiffMetadata => &[PAYLOAD],
            Self::TiffRenderedImage => &[PAYLOAD, ValType::I32, PAYLOAD, ValType::I32, ValType::I32, ValType::I32, ValType::I32, PAYLOAD],
            Self::DeviceClip => &[ValType::Ref(wasm_encoder::RefType::EXTERNREF), ValType::I32],
            Self::Point => point::FIELDS,
            Self::Point2DFloat => &[ValType::F32; 2],
            Self::Point2DDouble => &[ValType::F64; 2],
            Self::ColorModel | Self::ColorSpace => &[ValType::I32],
            Self::IndexColorModel => &[PAYLOAD],
            _ => &[],
        }
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::IIOParam
                | Self::HintKey
                | Self::GlyphVector
                | Self::GraphicsEnvironment
                | Self::GraphicsConfiguration
                | Self::Component
                | Self::GraphicsDevice
                | Self::Graphics
                | Self::Graphics2D
                | Self::Point2D
                | Self::Rectangle2D
                | Self::RectangularShape
                | Self::SampleModel
                | Self::ColorModel
                | Self::ColorSpace
                | Self::PackedColorModel
                | Self::Image => ABSTRACT,
                Self::IIOParamController
                | Self::PathIterator
                | Self::Shape
                | Self::ImageObserver
                | Self::TileObserver
                | Self::RenderedImage
                | Self::WritableRenderedImage
                | Self::Paint
                | Self::Transparency => ABSTRACT | INTERFACE,
                Self::TiffReadParam
                | Self::TiffField
                | Self::BaselineTiffTagSet
                | Self::ExifGpsTagSet
                | Self::ExifInteroperabilityTagSet
                | Self::ExifParentTiffTagSet
                | Self::ExifTiffTagSet
                | Self::FaxTiffTagSet
                | Self::GeoTiffTagSet => FINAL,
                Self::ImageIo
                | Self::TextHitInfo
                | Self::TextLayout
                | Self::HeadlessEnvironment
                | Self::SimpleCmykColorSpace
                | Self::ImageColors => FINAL,
                // PrinterGraphics preserves this surface and attaches its PrinterJob.
                Self::SunGraphics2D => 0,
                _ => 0,
            }
    }

    pub fn interfaces(self) -> &'static [Builtin] {
        match self {
            Self::TiffField | Self::TiffDirectory => &[Builtin::Cloneable],
            Self::ReaderIterator | Self::WriterIterator => {
                &[Builtin::Collections(super::collections::Class::Iterator)]
            }
            Self::PathCursor => &[Builtin::Desktop(Self::PathIterator)],
            Self::ClipShape => &[Builtin::Desktop(Self::Shape)],
            Self::RenderingHints => &[
                Builtin::Collections(super::collections::Class::Map),
                Builtin::Cloneable,
            ],
            Self::TextLayout | Self::GlyphVector => &[Builtin::Cloneable],
            Self::AffineTransform => &[Builtin::Cloneable, Builtin::Serializable],
            Self::Font
            | Self::Component
            | Self::Point
            | Self::Point2DFloat
            | Self::Point2DDouble
            | Self::RectangleFloat
            | Self::RectangleDouble
            | Self::Rectangle => &[Builtin::Serializable],
            Self::Point2D => &[Builtin::Cloneable],
            Self::RectangularShape => &[Builtin::Desktop(Self::Shape), Builtin::Cloneable],
            Self::TiffRenderedImage | Self::WritableRenderedImage => &[Builtin::Desktop(Self::RenderedImage)],
            Self::ColorModel => &[Builtin::Desktop(Self::Transparency)],
            Self::Color => &[Builtin::Desktop(Self::Paint), Builtin::Serializable],
            Self::Paint => &[Builtin::Desktop(Self::Transparency)],
            Self::ColorSpace => &[Builtin::Serializable],
            Self::BufferedImage => &[
                Builtin::Desktop(Self::WritableRenderedImage),
                Builtin::Desktop(Self::Transparency),
            ],
            _ => &[],
        }
    }

    pub fn is_interface(self) -> bool {
        self.access() & INTERFACE != 0
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Abstract,
    Constructor,
    Headless(bool),
    Environment,
    CheckHeadless,
    RequiresDisplay,
    Message,
    TiffDir(tiff::directory::Method),
    Tiff(Class, tiff::Method),
    Affine(affine::Method),
    FontOp(Class, font::Method),
    Jpeg(jpeg::Method),
    ImageIoOp(image_io::Method),
    Params(image_params::Method),
    Image(image::Method),
    Graphics(graphics::Method),
    Clip(graphics::clip::Method),
    Rectangle(rectangle::Method),
    Point(Class, point::Method),
    Tile(image::tiles::Method),
    Color(color::Method),
    ColorSpace(color_space::Method),
    ColorModel(Class, image::color_model::Method),
    Raster(Class, image::raster::Method),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (GraphicsEnvironment | GraphicsDevice | Point2D | Rectangle2D | RectangularShape | Image, "<init>", "()V") => Self::Constructor,
        (GraphicsEnvironment, "getLocalGraphicsEnvironment", "()Ljava/awt/GraphicsEnvironment;") => Self::Environment,
        (GraphicsEnvironment, "isHeadless", "()Z") => Self::Headless(true),
        (GraphicsEnvironment, "isHeadlessInstance", "()Z") => Self::Headless(false),
        (GraphicsEnvironment, "checkHeadless", "()V") => Self::CheckHeadless,
        (GraphicsEnvironment, "getScreenDevices", "()[Ljava/awt/GraphicsDevice;") => Self::Abstract,
        (GraphicsEnvironment, "getDefaultScreenDevice", "()Ljava/awt/GraphicsDevice;") => Self::Abstract,
        (HeadlessEnvironment, "getScreenDevices", "()[Ljava/awt/GraphicsDevice;") => Self::RequiresDisplay,
        (HeadlessEnvironment, "getDefaultScreenDevice", "()Ljava/awt/GraphicsDevice;") => Self::RequiresDisplay,
        (GraphicsEnvironment | HeadlessEnvironment, "getCenterPoint", "()Ljava/awt/Point;") => Self::RequiresDisplay,
        (GraphicsEnvironment | HeadlessEnvironment, "getMaximumWindowBounds", "()Ljava/awt/Rectangle;") => Self::RequiresDisplay,
        (HeadlessException, "getMessage", STRING) => Self::Message,
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| {
                font::Method::operation(class, name, descriptor).map(|m| Self::FontOp(class, m))
            })
            .or_else(|| {
                tiff::Method::operation(class, name, descriptor).map(|m| Self::Tiff(class, m))
            })
            .or_else(|| {
                tiff::directory::Method::operation(class, name, descriptor).map(Self::TiffDir)
            })
            .or_else(|| affine::Method::operation(class, name, descriptor).map(Self::Affine))
            .or_else(|| jpeg::Method::operation(class, name, descriptor).map(Self::Jpeg))
            .or_else(|| image_params::Method::operation(class, name, descriptor).map(Self::Params))
            .or_else(|| image_io::Method::operation(class, name, descriptor).map(Self::ImageIoOp))
            .or_else(|| image::Method::operation(class, name, descriptor).map(Self::Image))
            .or_else(|| graphics::Method::operation(class, name, descriptor).map(Self::Graphics))
            .or_else(|| graphics::clip::Method::operation(class, name, descriptor).map(Self::Clip))
            .or_else(|| rectangle::Method::operation(class, name, descriptor).map(Self::Rectangle))
            .or_else(|| {
                point::Method::operation(class, name, descriptor)
                    .map(|method| Self::Point(class, method))
            })
            .or_else(|| image::tiles::Method::operation(class, name, descriptor).map(Self::Tile))
            .or_else(|| color::Method::operation(class, name, descriptor).map(Self::Color))
            .or_else(|| {
                color_space::Method::operation(class, name, descriptor).map(Self::ColorSpace)
            })
            .or_else(|| {
                image::color_model::Method::operation(class, name, descriptor)
                    .map(|method| Self::ColorModel(class, method))
            })
            .or_else(|| {
                image::raster::Method::operation(class, name, descriptor)
                    .map(|method| Self::Raster(class, method))
            })
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(affine::Method::operation_signatures(class))
            .chain(font::Method::operation_signatures(class))
            .chain(jpeg::Method::operation_signatures(class))
            .chain(image_params::Method::operation_signatures(class))
            .chain(image_io::Method::operation_signatures(class))
            .chain(tiff::directory_signatures(class))
            .chain(tiff::Method::operation_signatures(class))
            .chain(image::Method::operation_signatures(class))
            .chain(graphics::Method::operation_signatures(class))
            .chain(graphics::clip_signatures(class))
            .chain(rectangle::Method::operation_signatures(class))
            .chain(point::Method::operation_signatures(class))
            .chain(image::tile_signatures(class))
            .chain(color::Method::operation_signatures(class))
            .chain(color_space::Method::operation_signatures(class))
            .chain(image::color_model_signatures(class))
            .chain(image::raster_signatures(class))
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Constructor => PROTECTED,
            Self::CheckHeadless => STATIC,
            Self::Headless(true) | Self::Environment => PUBLIC | STATIC,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::TiffDir(m) => m.access(),
            Self::Tiff(_, m) => m.access(),
            Self::Affine(m) => m.access(),
            Self::FontOp(owner, m) => m.access(owner),
            Self::ImageIoOp(method) => method.access(),
            Self::Params(m) => m.access(),
            Self::Image(method) => method.access(),
            Self::Graphics(method) => method.access(),
            Self::Clip(method) => method.access(),
            Self::Rectangle(method) => method.access(),
            Self::Point(_, method) => method.access(),
            Self::Tile(method) => method.access(),
            Self::Color(method) => method.access(),
            Self::ColorSpace(method) => method.access(),
            Self::ColorModel(class, method) => method.access(class),
            Self::Raster(class, method) => method.access(class),
            _ => PUBLIC,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<super::Body> {
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Constructor => Vec::new(),
            Self::Headless(static_method) => {
                headless_status(class, if static_method { 0 } else { 1 }, linker, &mut code)?;
                code.extend([W::I32Const(0), W::I32Ne]);
                vec![PAYLOAD]
            }
            Self::Environment => environment(class, linker, &mut code)?,
            Self::CheckHeadless => {
                headless_status(class, 0, linker, &mut code)?;
                code.push(W::If(BlockType::Empty));
                code.extend(exceptions::throw_new(linker.exception(HEADLESS)));
                code.push(W::End);
                vec![PAYLOAD]
            }
            Self::RequiresDisplay => {
                code.extend(exceptions::throw_new(linker.exception(HEADLESS)));
                Vec::new()
            }
            Self::Message => message(class, linker, &mut code)?,
            Self::TiffDir(m) => m.emit(class, linker, &mut code)?,
            Self::Tiff(owner, m) => m.emit(owner, class, linker, &mut code)?,
            Self::Affine(m) => m.emit(class, linker, &mut code)?,
            Self::FontOp(owner, m) => m.emit(owner, class, linker, &mut code)?,
            Self::Jpeg(m) => m.emit(class, linker, &mut code)?,
            Self::Params(m) => m.emit(class, linker, &mut code)?,
            Self::ImageIoOp(method) => method.emit(class, linker, &mut code)?,
            Self::Image(method) => method.emit(class, linker, &mut code)?,
            Self::Graphics(method) => method.emit(class, linker, &mut code)?,
            Self::Clip(method) => method.emit(class, linker, &mut code)?,
            Self::Rectangle(method) => method.emit(class, linker, &mut code)?,
            Self::Point(owner, method) => method.emit(owner, class, linker, &mut code)?,
            Self::Tile(method) => method.emit(class, linker, &mut code)?,
            Self::Color(method) => method.emit(class, linker, &mut code)?,
            Self::ColorSpace(method) => method.emit(class, linker, &mut code)?,
            Self::ColorModel(owner, method) => method.emit(class, owner, linker, &mut code)?,
            Self::Raster(_, method) => method.emit(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(super::Body::new(locals, code))
    }
}

fn headless_status<R: Read + Seek>(
    caller: u32,
    temporary: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let cache = linker.object_constant(ENVIRONMENT, "headlessState").index;
    let property = static_call(
        caller,
        Builtin::System,
        "getProperty",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    let matches = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    code.extend([
        W::GlobalGet(cache),
        W::RefIsNull,
        W::If(BlockType::Empty),
        literal("java.awt.headless", linker),
        W::Call(property),
        W::LocalTee(temporary),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(DEFAULT_HEADLESS),
        W::Else,
        literal("true", linker),
        W::LocalGet(temporary),
        W::Call(matches),
        W::End,
        W::RefI31,
        W::GlobalSet(cache),
        W::End,
        W::GlobalGet(cache),
        W::RefCastNonNull(HeapType::I31),
        W::I31GetU,
    ]);
    Ok(())
}

fn environment<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    headless_status(caller, 0, linker, code)?;
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    let getenv = static_call(
        caller,
        Builtin::System,
        "getenv",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        literal("Can't connect to X11 window server using '", linker),
        literal("DISPLAY", linker),
        W::Call(getenv),
        W::LocalTee(0),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        literal(":0.0", linker),
        W::Else,
        W::LocalGet(0),
        W::End,
        literal("' as the value of the DISPLAY variable.", linker),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(0),
    ]);
    exceptions::throw_new_with_message(linker.exception(AWT_ERROR), W::LocalGet(0), code);
    code.push(W::End);

    let instance = linker.builtin_instance(Builtin::Desktop(Class::HeadlessEnvironment));
    let cache = linker
        .object_constant(ENVIRONMENT, "localGraphicsEnvironment")
        .index;
    code.extend([
        W::GlobalGet(cache),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(instance),
        W::GlobalSet(cache),
        W::End,
        W::GlobalGet(cache),
    ]);
    Ok(vec![PAYLOAD])
}

fn message<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let throwable = linker.builtin_instance(Builtin::Throwable);
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(throwable)),
        W::StructGet {
            struct_type_index: throwable,
            field_index: DETAIL_FIELD,
        },
        W::LocalSet(1),
    ]);
    headless_status(caller, 2, linker, code)?;
    code.extend([
        W::I32Const(NO_MESSAGE),
        W::I32LeU,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
    ]);
    let reason = if linker.classes.target_release() < 17 {
        "\nNo X11 DISPLAY variable was set, but this program performed an operation which requires it."
    } else {
        "\nNo X11 DISPLAY variable was set,\nor no headful library support was found,\nbut this program performed an operation which requires it."
    };
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        literal(reason, linker),
        W::Return,
        W::End,
        W::LocalGet(1),
        literal(reason, linker),
        W::Call(linker.concatenate_strings(2)),
    ]);
    Ok(vec![PAYLOAD; 2])
}

fn literal<R: Read + Seek>(text: &str, linker: &mut Linker<R>) -> W<'static> {
    W::Call(
        linker
            .string_literal(&text.encode_utf16().collect::<Vec<_>>())
            .1,
    )
}
