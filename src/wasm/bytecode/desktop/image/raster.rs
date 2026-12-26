//! Writable views over the storage of a built-in headless image.

use super::*;

mod banded;
mod bands;
pub(in crate::wasm::bytecode::desktop) mod buffer;
mod copy;
mod elements;
mod factory;
pub(in crate::wasm::bytecode::desktop) mod model;
use model::GET;
mod layout;
mod packed;
mod pixel;
mod samples;
mod translate;
pub(super) use translate::fresh;

pub(super) const VIEW: u32 = 6;
pub(super) const TRANSLATE_X: u32 = 6;
pub(super) const TRANSLATE_Y: u32 = 7;
const PARENT: u32 = 8;
const MIN_X: u32 = 9;
const MIN_Y: u32 = 10;
const NUM_BANDS: u32 = 13;
const NUM_ELEMENTS: u32 = 14;
const RASTER_TYPE: &str = "()Ljava/awt/image/WritableRaster;";
const RASTER_PARENT: &str = "()Ljava/awt/image/Raster;";
const TILE: &str = "(II)Ljava/awt/image/Raster;";
const COORDINATE: &str = "Coordinate out of bounds!";
const BAND_LAYOUT_BITS: i32 = 16;

#[derive(Clone, Copy)]
struct Format {
    view: Class,
    transfer_type: i32,
    elements: i32,
    bands: &'static [(u8, u8)],
}

const RGB: &[(u8, u8)] = &[(16, 8), (8, 8), (0, 8)];
const RGBA: &[(u8, u8)] = &[(16, 8), (8, 8), (0, 8), (24, 8)];

const fn format(
    view: Class,
    transfer_type: i32,
    elements: i32,
    bands: &'static [(u8, u8)],
) -> Format {
    Format {
        view,
        transfer_type,
        elements,
        bands,
    }
}

const FORMATS: [Format; storage::GRAY_ALPHA_PRE16 as usize] = [
    format(IntegerInterleavedRaster, 3, 1, RGB),
    format(IntegerInterleavedRaster, 3, 1, RGBA),
    format(IntegerInterleavedRaster, 3, 1, RGBA),
    format(IntegerInterleavedRaster, 3, 1, &[(0, 8), (8, 8), (16, 8)]),
    format(ByteInterleavedRaster, 0, 3, RGB),
    format(ByteInterleavedRaster, 0, 4, RGBA),
    format(ByteInterleavedRaster, 0, 4, RGBA),
    format(ShortInterleavedRaster, 1, 1, &[(11, 5), (5, 6), (0, 5)]),
    format(ShortInterleavedRaster, 1, 1, &[(10, 5), (5, 5), (0, 5)]),
    format(ByteInterleavedRaster, 0, 1, &[(0, 8)]),
    format(ShortInterleavedRaster, 1, 1, &[(0, 16)]),
    format(BytePackedRaster, 0, 1, &[(0, 1)]),
    format(ByteInterleavedRaster, 0, 1, &[(0, 8)]),
    format(BytePackedRaster, 0, 1, &[(0, 2)]),
    format(BytePackedRaster, 0, 1, &[(0, 4)]),
    format(ByteInterleavedRaster, 0, 2, &[(0, 8), (16, 8)]),
    format(ShortInterleavedRaster, 1, 2, &[(0, 16), (16, 16)]),
    format(ByteInterleavedRaster, 0, 1, &[(0, 8)]),
    format(ByteInterleavedRaster, 0, 4, RGBA),
    format(IntegerInterleavedRaster, 3, 1, &[(16, 8), (8, 8), (0, 8), (24, 1)]),
    format(ByteInterleavedRaster, 0, 3, RGB),
    format(ByteInterleavedRaster, 0, 4, RGBA),
    format(ByteInterleavedRaster, 0, 3, RGB),
    format(ByteInterleavedRaster, 0, 4, RGBA),
    format(ByteInterleavedRaster, 0, 3, RGB),
    format(ByteInterleavedRaster, 0, 4, RGBA),
    format(ByteInterleavedRaster, 0, 2, &[(0, 8), (16, 8)]),
    format(ByteInterleavedRaster, 0, 2, &[(0, 8), (16, 8)]),
    format(ShortInterleavedRaster, 1, 3, &[(0,16),(16,16),(0,16)]),
    format(ShortInterleavedRaster, 1, 4, &[(0,16),(16,16),(0,16),(16,16)]),
    format(ShortInterleavedRaster, 1, 2, &[(0,16),(16,16)]),
    format(ShortInterleavedRaster, 1, 2, &[(0,16),(16,16)]),
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    SampleInit,
    Factory(factory::Op),
    PackedInit(Class,bool),
    Banded(banded::Op),
    Abstract,
    View(bool),
    Snapshot,
    Buffer,
    Model(model::Op),
    Subset(Class),
    CompatibleModel(Class),
    NewBuffer(Class),
    ModelElements(Class, bool),
    ModelRegion(bool),
    Layout(Class, bool),
    Sample(Class, pixel::Samples, bool),
    SamplePixel(pixel::Samples, bool),
    SampleRegion(Class, pixel::Samples, bool, bool),
    Parent,
    Translate,
    Child,
    Compatible(u32),
    Copy(copy::Op),
    Bounds,
    Number(i32),
    Dimension(u32),
    Bands,
    DataElements,
    TransferType,
    DataType,
    Elements(bool),
    TransferRegion(bool),
    Pixel(pixel::Samples, bool),
    Region(pixel::Samples, bool, bool),
    Read(ValType),
    Write(ValType),
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::desktop) fn] class, name, descriptor => Self;
        (SampleModel, "<init>", "(IIII)V") => Self::SampleInit,
        (Raster, "<init>", "(Ljava/awt/image/SampleModel;Ljava/awt/Point;)V") => Self::Factory(factory::Op::Init(2)),
        (Raster, "<init>", "(Ljava/awt/image/SampleModel;Ljava/awt/image/DataBuffer;Ljava/awt/Point;)V") => Self::Factory(factory::Op::Init(3)),
        (Raster, "<init>", "(Ljava/awt/image/SampleModel;Ljava/awt/image/DataBuffer;Ljava/awt/Rectangle;Ljava/awt/Point;Ljava/awt/image/Raster;)V") => Self::Factory(factory::Op::Init(5)),
        (Raster, "createBandedRaster", "(IIIILjava/awt/Point;)Ljava/awt/image/WritableRaster;") => Self::Factory(factory::Op::Simple(BandedSampleModel)),
        (Raster, "createBandedRaster", "(IIII[I[ILjava/awt/Point;)Ljava/awt/image/WritableRaster;") => Self::Factory(factory::Op::Layout(BandedSampleModel,false)),
        (Raster, "createBandedRaster", "(Ljava/awt/image/DataBuffer;III[I[ILjava/awt/Point;)Ljava/awt/image/WritableRaster;") => Self::Factory(factory::Op::Layout(BandedSampleModel,true)),
        (Raster, "createInterleavedRaster", "(IIIII[ILjava/awt/Point;)Ljava/awt/image/WritableRaster;") => Self::Factory(factory::Op::Layout(PixelInterleavedSampleModel,false)),
        (Raster, "createInterleavedRaster", "(IIIILjava/awt/Point;)Ljava/awt/image/WritableRaster;") => Self::Factory(factory::Op::Simple(PixelInterleavedSampleModel)),
        (Raster, "createInterleavedRaster", "(Ljava/awt/image/DataBuffer;IIII[ILjava/awt/Point;)Ljava/awt/image/WritableRaster;") => Self::Factory(factory::Op::Layout(PixelInterleavedSampleModel,true)),
        (Raster, "createPackedRaster", "(IIIIILjava/awt/Point;)Ljava/awt/image/WritableRaster;") => Self::Factory(factory::Op::Bits),
        (Raster, "createPackedRaster", "(III[ILjava/awt/Point;)Ljava/awt/image/WritableRaster;") => Self::Factory(factory::Op::Layout(SinglePixelPackedSampleModel,false)),
        (Raster, "createPackedRaster", "(Ljava/awt/image/DataBuffer;IIILjava/awt/Point;)Ljava/awt/image/WritableRaster;") => Self::Factory(factory::Op::Layout(MultiPixelPackedSampleModel,true)),
        (Raster, "createPackedRaster", "(Ljava/awt/image/DataBuffer;III[ILjava/awt/Point;)Ljava/awt/image/WritableRaster;") => Self::Factory(factory::Op::Layout(SinglePixelPackedSampleModel,true)),
        (Raster, "createRaster", "(Ljava/awt/image/SampleModel;Ljava/awt/image/DataBuffer;Ljava/awt/Point;)Ljava/awt/image/Raster;") => Self::Factory(factory::Op::Wrap(false,true)),
        (Raster, "createWritableRaster", "(Ljava/awt/image/SampleModel;Ljava/awt/Point;)Ljava/awt/image/WritableRaster;") => Self::Factory(factory::Op::Wrap(true,false)),
        (Raster, "createWritableRaster", "(Ljava/awt/image/SampleModel;Ljava/awt/image/DataBuffer;Ljava/awt/Point;)Ljava/awt/image/WritableRaster;") => Self::Factory(factory::Op::Wrap(true,true)),
        (WritableRaster, "<init>", "(Ljava/awt/image/SampleModel;Ljava/awt/Point;)V") => Self::Factory(factory::Op::Init(2)),
        (WritableRaster, "<init>", "(Ljava/awt/image/SampleModel;Ljava/awt/image/DataBuffer;Ljava/awt/Point;)V") => Self::Factory(factory::Op::Init(3)),
        (WritableRaster, "<init>", "(Ljava/awt/image/SampleModel;Ljava/awt/image/DataBuffer;Ljava/awt/Rectangle;Ljava/awt/Point;Ljava/awt/image/WritableRaster;)V") => Self::Factory(factory::Op::Init(5)),
        (RenderedImage, "getSampleModel", GET) => Self::Abstract,
        (BufferedImage | Raster, "getSampleModel", GET) => Self::Model(model::Op::Get(class == BufferedImage)),
        (SinglePixelPackedSampleModel,"<init>","(III[I)V")=>Self::PackedInit(class,false),
        (MultiPixelPackedSampleModel,"<init>","(IIII)V")=>Self::PackedInit(class,false),
        (SinglePixelPackedSampleModel,"<init>","(IIII[I)V")=>Self::PackedInit(class,true),
        (MultiPixelPackedSampleModel,"<init>","(IIIIII)V")=>Self::PackedInit(class,true),
        (ComponentSampleModel|PixelInterleavedSampleModel,"<init>","(IIIII[I)V")=>Self::Banded(banded::Op::Component(class,false)),
        (ComponentSampleModel,"<init>","(IIIII[I[I)V")=>Self::Banded(banded::Op::Component(class,true)),
        (BandedSampleModel,"<init>","(IIII)V")=>Self::Banded(banded::Op::Init(false)),
        (BandedSampleModel,"<init>","(IIII[I[I)V")=>Self::Banded(banded::Op::Init(true)),
        (BandedSampleModel,"createDataBuffer","()Ljava/awt/image/DataBuffer;")=>Self::Banded(banded::Op::Buffer),
        (BandedSampleModel,"createCompatibleSampleModel","(II)Ljava/awt/image/SampleModel;")=>Self::Banded(banded::Op::Compatible),
        (BandedSampleModel,"createSubsetSampleModel","([I)Ljava/awt/image/SampleModel;")=>Self::Banded(banded::Op::Subset),
        (BandedSampleModel,"hashCode","()I")=>Self::Banded(banded::Op::Hash),
        (BandedSampleModel,"getDataElements","(IILjava/lang/Object;Ljava/awt/image/DataBuffer;)Ljava/lang/Object;")=>Self::Banded(banded::Op::Transfer(false)),
        (BandedSampleModel,"setDataElements","(IILjava/lang/Object;Ljava/awt/image/DataBuffer;)V")=>Self::Banded(banded::Op::Transfer(true)),
        (SampleModel, "getSample", "(IIILjava/awt/image/DataBuffer;)I") => Self::Abstract,
        (BandedSampleModel | ComponentSampleModel | SinglePixelPackedSampleModel | MultiPixelPackedSampleModel, "getSample", "(IIILjava/awt/image/DataBuffer;)I") => Self::Sample(class, pixel::Samples::Int, false),
        (SampleModel | BandedSampleModel | ComponentSampleModel | SinglePixelPackedSampleModel | MultiPixelPackedSampleModel, "getPixel", "(II[ILjava/awt/image/DataBuffer;)[I") => Self::SamplePixel(pixel::Samples::Int, false),
        (SampleModel | BandedSampleModel | ComponentSampleModel | SinglePixelPackedSampleModel, "getPixels", "(IIII[ILjava/awt/image/DataBuffer;)[I") => Self::SampleRegion(class, pixel::Samples::Int, false, false),
        (SampleModel | BandedSampleModel | ComponentSampleModel | SinglePixelPackedSampleModel, "getSamples", "(IIIII[ILjava/awt/image/DataBuffer;)[I") => Self::SampleRegion(class, pixel::Samples::Int, false, true),
        (SampleModel, "setSample", "(IIIILjava/awt/image/DataBuffer;)V") => Self::Abstract,
        (BandedSampleModel | ComponentSampleModel | SinglePixelPackedSampleModel | MultiPixelPackedSampleModel, "setSample", "(IIIILjava/awt/image/DataBuffer;)V") => Self::Sample(class, pixel::Samples::Int, true),
        (SampleModel | BandedSampleModel | ComponentSampleModel | SinglePixelPackedSampleModel | MultiPixelPackedSampleModel, "setPixel", "(II[ILjava/awt/image/DataBuffer;)V") => Self::SamplePixel(pixel::Samples::Int, true),
        (SampleModel | BandedSampleModel | ComponentSampleModel | SinglePixelPackedSampleModel, "setPixels", "(IIII[ILjava/awt/image/DataBuffer;)V") => Self::SampleRegion(class, pixel::Samples::Int, true, false),
        (SampleModel | BandedSampleModel | ComponentSampleModel | SinglePixelPackedSampleModel, "setSamples", "(IIIII[ILjava/awt/image/DataBuffer;)V") => Self::SampleRegion(class, pixel::Samples::Int, true, true),
        (SampleModel | BandedSampleModel | ComponentSampleModel, "getSampleFloat", "(IIILjava/awt/image/DataBuffer;)F") => Self::Sample(class, pixel::Samples::Float, false),
        (SampleModel, "getPixel", "(II[FLjava/awt/image/DataBuffer;)[F") => Self::SamplePixel(pixel::Samples::Float, false),
        (SampleModel, "getPixels", "(IIII[FLjava/awt/image/DataBuffer;)[F") => Self::SampleRegion(class, pixel::Samples::Float, false, false),
        (SampleModel, "getSamples", "(IIIII[FLjava/awt/image/DataBuffer;)[F") => Self::SampleRegion(class, pixel::Samples::Float, false, true),
        (SampleModel | BandedSampleModel | ComponentSampleModel, "setSample", "(IIIFLjava/awt/image/DataBuffer;)V") => Self::Sample(class, pixel::Samples::Float, true),
        (SampleModel, "setPixel", "(II[FLjava/awt/image/DataBuffer;)V") => Self::SamplePixel(pixel::Samples::Float, true),
        (SampleModel, "setPixels", "(IIII[FLjava/awt/image/DataBuffer;)V") => Self::SampleRegion(class, pixel::Samples::Float, true, false),
        (SampleModel, "setSamples", "(IIIII[FLjava/awt/image/DataBuffer;)V") => Self::SampleRegion(class, pixel::Samples::Float, true, true),
        (SampleModel | BandedSampleModel | ComponentSampleModel, "getSampleDouble", "(IIILjava/awt/image/DataBuffer;)D") => Self::Sample(class, pixel::Samples::Double, false),
        (SampleModel, "getPixel", "(II[DLjava/awt/image/DataBuffer;)[D") => Self::SamplePixel(pixel::Samples::Double, false),
        (SampleModel, "getPixels", "(IIII[DLjava/awt/image/DataBuffer;)[D") => Self::SampleRegion(class, pixel::Samples::Double, false, false),
        (SampleModel, "getSamples", "(IIIII[DLjava/awt/image/DataBuffer;)[D") => Self::SampleRegion(class, pixel::Samples::Double, false, true),
        (SampleModel | BandedSampleModel | ComponentSampleModel, "setSample", "(IIIDLjava/awt/image/DataBuffer;)V") => Self::Sample(class, pixel::Samples::Double, true),
        (SampleModel, "setPixel", "(II[DLjava/awt/image/DataBuffer;)V") => Self::SamplePixel(pixel::Samples::Double, true),
        (SampleModel, "setPixels", "(IIII[DLjava/awt/image/DataBuffer;)V") => Self::SampleRegion(class, pixel::Samples::Double, true, false),
        (SampleModel, "setSamples", "(IIIII[DLjava/awt/image/DataBuffer;)V") => Self::SampleRegion(class, pixel::Samples::Double, true, true),
        (SampleModel,"getDataElements","(IILjava/lang/Object;Ljava/awt/image/DataBuffer;)Ljava/lang/Object;")=>Self::Abstract,
        (SampleModel,"setDataElements","(IILjava/lang/Object;Ljava/awt/image/DataBuffer;)V")=>Self::Abstract,
        (ComponentSampleModel|SinglePixelPackedSampleModel|MultiPixelPackedSampleModel,"getDataElements","(IILjava/lang/Object;Ljava/awt/image/DataBuffer;)Ljava/lang/Object;")=>Self::ModelElements(class,false),
        (ComponentSampleModel|SinglePixelPackedSampleModel|MultiPixelPackedSampleModel,"setDataElements","(IILjava/lang/Object;Ljava/awt/image/DataBuffer;)V")=>Self::ModelElements(class,true),
        (SampleModel,"getDataElements","(IIIILjava/lang/Object;Ljava/awt/image/DataBuffer;)Ljava/lang/Object;")=>Self::ModelRegion(false),
        (SampleModel,"setDataElements","(IIIILjava/lang/Object;Ljava/awt/image/DataBuffer;)V")=>Self::ModelRegion(true),
        (ComponentSampleModel|SinglePixelPackedSampleModel|MultiPixelPackedSampleModel,"equals","(Ljava/lang/Object;)Z")=>Self::Layout(class,false),
        (ComponentSampleModel|PixelInterleavedSampleModel|SinglePixelPackedSampleModel|MultiPixelPackedSampleModel,"hashCode","()I")=>Self::Layout(class,true),
        (SampleModel,"createDataBuffer","()Ljava/awt/image/DataBuffer;")=>Self::Abstract,
        (ComponentSampleModel|MultiPixelPackedSampleModel|SinglePixelPackedSampleModel,"createDataBuffer","()Ljava/awt/image/DataBuffer;")=>Self::NewBuffer(class),
        (SampleModel,"createCompatibleSampleModel","(II)Ljava/awt/image/SampleModel;")=>Self::Abstract,
        (ComponentSampleModel|PixelInterleavedSampleModel|SinglePixelPackedSampleModel|MultiPixelPackedSampleModel,"createCompatibleSampleModel","(II)Ljava/awt/image/SampleModel;")=>Self::CompatibleModel(class),
        (SampleModel,"createSubsetSampleModel","([I)Ljava/awt/image/SampleModel;")=>Self::Abstract,
        (ComponentSampleModel|PixelInterleavedSampleModel|SinglePixelPackedSampleModel|MultiPixelPackedSampleModel,"createSubsetSampleModel","([I)Ljava/awt/image/SampleModel;")=>Self::Subset(class),
        (SampleModel,"getWidth","()I")=>Self::Dimension(WIDTH),
        (SampleModel,"getHeight","()I")=>Self::Dimension(HEIGHT),
        (SampleModel,"getNumBands","()I")=>Self::Bands,
        (SampleModel,"getDataType","()I")=>Self::DataType,
        (SampleModel|MultiPixelPackedSampleModel,"getTransferType","()I")=>Self::TransferType,
        (SampleModel,"getNumDataElements","()I")=>Self::Abstract,
        (SampleModel,"getSampleSize","()[I"|"(I)I")=>Self::Abstract,
        (ComponentSampleModel|SinglePixelPackedSampleModel|MultiPixelPackedSampleModel,"getNumDataElements","()I")=>Self::DataElements,
        (ComponentSampleModel|SinglePixelPackedSampleModel|MultiPixelPackedSampleModel,"getSampleSize","()[I")=>Self::Model(model::Op::SampleSizes),
        (ComponentSampleModel|SinglePixelPackedSampleModel|MultiPixelPackedSampleModel,"getSampleSize","(I)I")=>Self::Model(model::Op::SampleSize(class==SinglePixelPackedSampleModel)),
        (ComponentSampleModel|SinglePixelPackedSampleModel|MultiPixelPackedSampleModel,"getScanlineStride","()I")=>Self::Model(model::Op::Stride(false)),
        (ComponentSampleModel|SinglePixelPackedSampleModel|MultiPixelPackedSampleModel,"getOffset","(II)I")=>Self::Model(model::Op::Offset(class,false)),
        (ComponentSampleModel,"getOffset","(III)I")=>Self::Model(model::Op::Offset(class,true)),
        (ComponentSampleModel,"getBandOffsets","()[I")=>Self::Model(model::Op::Offsets),
        (ComponentSampleModel,"getBankIndices","()[I")=>Self::Model(model::Op::Banks),
        (ComponentSampleModel,"getPixelStride","()I")=>Self::Model(model::Op::Stride(true)),
        (SinglePixelPackedSampleModel,"getBitMasks"|"getBitOffsets","()[I")=>Self::Model(model::Op::Masks(name=="getBitMasks")),
        (MultiPixelPackedSampleModel,"getPixelBitStride","()I")=>Self::Model(model::Op::BitStride),
        (MultiPixelPackedSampleModel,"getBitOffset","(I)I")=>Self::Model(model::Op::BitOffset),
        (MultiPixelPackedSampleModel,"getDataBitOffset","()I")=>Self::Dimension(packed::START),
        (BufferedImage, "getRaster", RASTER_TYPE) => Self::View(false),
        (RenderedImage, "getData", RASTER_PARENT | "(Ljava/awt/Rectangle;)Ljava/awt/image/Raster;") => Self::Abstract,
        (BufferedImage, "getData", RASTER_PARENT) => Self::Snapshot,
        (RenderedImage, "getTile", TILE) => Self::Abstract,
        (BufferedImage, "getTile", TILE) => Self::View(true),
        (RenderedImage, "getNumXTiles" | "getNumYTiles" | "getMinTileX" | "getMinTileY" | "getTileWidth" | "getTileHeight" | "getTileGridXOffset" | "getTileGridYOffset", "()I") => Self::Abstract,
        (BufferedImage, "getNumXTiles" | "getNumYTiles", "()I") => Self::Number(1),
        (BufferedImage, "getMinTileX" | "getMinTileY" | "getTileGridXOffset" | "getTileGridYOffset", "()I") => Self::Number(0),
        (BufferedImage, "getTileWidth", "()I") => Self::Dimension(WIDTH),
        (BufferedImage, "getTileHeight", "()I") => Self::Dimension(HEIGHT),
        (Raster, "getWidth", "()I") => Self::Dimension(WIDTH),
        (Raster, "getHeight", "()I") => Self::Dimension(HEIGHT),
        (Raster, "getMinX", "()I") => Self::Dimension(MIN_X),
        (Raster, "getMinY", "()I") => Self::Dimension(MIN_Y),
        (Raster, "getSampleModelTranslateX", "()I") => Self::Dimension(TRANSLATE_X),
        (Raster, "getSampleModelTranslateY", "()I") => Self::Dimension(TRANSLATE_Y),
        (Raster, "getDataBuffer", "()Ljava/awt/image/DataBuffer;") => Self::Buffer,
        (Raster, "getParent", RASTER_PARENT) => Self::Parent,
        (Raster, "createCompatibleWritableRaster", RASTER_TYPE) => Self::Compatible(0),
        (Raster, "createCompatibleWritableRaster", "(Ljava/awt/Rectangle;)Ljava/awt/image/WritableRaster;") => Self::Compatible(1),
        (Raster, "createCompatibleWritableRaster", "(II)Ljava/awt/image/WritableRaster;") => Self::Compatible(2),
        (Raster, "createCompatibleWritableRaster", "(IIII)Ljava/awt/image/WritableRaster;") => Self::Compatible(4),
        (Raster, "createChild", "(IIIIII[I)Ljava/awt/image/Raster;") => Self::Child,
        (WritableRaster, "createWritableChild", "(IIIIII[I)Ljava/awt/image/WritableRaster;") => Self::Child,
        (WritableRaster, "setRect", "(Ljava/awt/image/Raster;)V") => Self::Copy(copy::Op::SetRect(false)),
        (WritableRaster, "setRect", "(IILjava/awt/image/Raster;)V") => Self::Copy(copy::Op::SetRect(true)),
        (WritableRaster, "setDataElements", "(IILjava/awt/image/Raster;)V") => Self::Copy(copy::Op::Transfer),
        (RenderedImage, "copyData", "(Ljava/awt/image/WritableRaster;)Ljava/awt/image/WritableRaster;") => Self::Abstract,
        (WritableRenderedImage, "setData", "(Ljava/awt/image/Raster;)V") => Self::Abstract,
        (BufferedImage, "getData", "(Ljava/awt/Rectangle;)Ljava/awt/image/Raster;") => Self::Copy(copy::Op::Region),
        (BufferedImage, "copyData", "(Ljava/awt/image/WritableRaster;)Ljava/awt/image/WritableRaster;") => Self::Copy(copy::Op::CopyData),
        (BufferedImage, "setData", "(Ljava/awt/image/Raster;)V") => Self::Copy(copy::Op::SetData),
        (Raster, "createTranslatedChild", "(II)Ljava/awt/image/Raster;") => Self::Translate,
        (WritableRaster, "createWritableTranslatedChild", "(II)Ljava/awt/image/WritableRaster;") => Self::Translate,
        (Raster, "getBounds", "()Ljava/awt/Rectangle;") => Self::Bounds,
        (WritableRaster, "getWritableParent", RASTER_TYPE) => Self::Parent,
        (Raster, "getNumBands", "()I") => Self::Bands,
        (Raster, "getNumDataElements", "()I") => Self::DataElements,
        (Raster, "getTransferType", "()I") => Self::TransferType,
        (Raster, "getDataElements", "(IIIILjava/lang/Object;)Ljava/lang/Object;") => Self::TransferRegion(false),
        (WritableRaster, "setDataElements", "(IIIILjava/lang/Object;)V") => Self::TransferRegion(true),
        (Raster, "getDataElements", "(IILjava/lang/Object;)Ljava/lang/Object;") => Self::Elements(false),
        (WritableRaster, "setDataElements", "(IILjava/lang/Object;)V") => Self::Elements(true),
        (Raster, "getPixel", "(II[I)[I") => Self::Pixel(pixel::Samples::Int, false),
        (Raster, "getPixel", "(II[F)[F") => Self::Pixel(pixel::Samples::Float, false),
        (Raster, "getPixel", "(II[D)[D") => Self::Pixel(pixel::Samples::Double, false),
        (WritableRaster, "setPixel", "(II[I)V") => Self::Pixel(pixel::Samples::Int, true),
        (WritableRaster, "setPixel", "(II[F)V") => Self::Pixel(pixel::Samples::Float, true),
        (WritableRaster, "setPixel", "(II[D)V") => Self::Pixel(pixel::Samples::Double, true),
        (Raster, "getPixels", "(IIII[I)[I") => Self::Region(pixel::Samples::Int, false, false),
        (Raster, "getPixels", "(IIII[F)[F") => Self::Region(pixel::Samples::Float, false, false),
        (Raster, "getPixels", "(IIII[D)[D") => Self::Region(pixel::Samples::Double, false, false),
        (Raster, "getSamples", "(IIIII[I)[I") => Self::Region(pixel::Samples::Int, false, true),
        (Raster, "getSamples", "(IIIII[F)[F") => Self::Region(pixel::Samples::Float, false, true),
        (Raster, "getSamples", "(IIIII[D)[D") => Self::Region(pixel::Samples::Double, false, true),
        (WritableRaster, "setPixels", "(IIII[I)V") => Self::Region(pixel::Samples::Int, true, false),
        (WritableRaster, "setPixels", "(IIII[F)V") => Self::Region(pixel::Samples::Float, true, false),
        (WritableRaster, "setPixels", "(IIII[D)V") => Self::Region(pixel::Samples::Double, true, false),
        (WritableRaster, "setSamples", "(IIIII[I)V") => Self::Region(pixel::Samples::Int, true, true),
        (WritableRaster, "setSamples", "(IIIII[F)V") => Self::Region(pixel::Samples::Float, true, true),
        (WritableRaster, "setSamples", "(IIIII[D)V") => Self::Region(pixel::Samples::Double, true, true),
        (Raster, "getSample", "(III)I") => Self::Read(ValType::I32),
        (Raster, "getSampleFloat", "(III)F") => Self::Read(ValType::F32),
        (Raster, "getSampleDouble", "(III)D") => Self::Read(ValType::F64),
        (WritableRaster, "setSample", "(IIII)V") => Self::Write(ValType::I32),
        (WritableRaster, "setSample", "(IIIF)V") => Self::Write(ValType::F32),
        (WritableRaster, "setSample", "(IIID)V") => Self::Write(ValType::F64),
    }

    pub(in crate::wasm::bytecode::desktop) fn access(self, class: Class) -> u16 {
        if let Self::Factory(op) = self {
            return if matches!(op, factory::Op::Init(_)) { PROTECTED } else { PUBLIC | STATIC };
        }
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Bands | Self::DataType => FINAL,
                Self::DataElements | Self::TransferType
                    if matches!(class, Raster | ComponentSampleModel) =>
                {
                    FINAL
                }
                Self::Dimension(_) if class == SampleModel => FINAL,
                Self::Model(op)
                    if class == ComponentSampleModel && !matches!(op, model::Op::Offset(..)) =>
                {
                    FINAL
                }
                Self::Dimension(_) | Self::Number(_) if class == Raster => FINAL,
                _ => 0,
            }
    }

    pub(in crate::wasm::bytecode::desktop) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        factory::forward(self, class, linker, code)?;
        packed::query(self, linker, code)?;
        banded::inherited(self, linker, code)?;
        match self {
            Self::SampleInit => factory::sample_init(class, linker, code),
            Self::Factory(op) => return op.emit(class, linker, code),
            Self::PackedInit(owner,full) => return packed::init(owner,class,full,linker,code),
            Self::Banded(op) => return banded::emit(op,class,linker,code),
            Self::Abstract => code.push(W::Unreachable),
            Self::View(tile) => return Ok(view(class, tile, linker, code)),
            Self::Buffer => return buffer::get(class, linker, code),
            Self::Snapshot => return snapshot(class, linker, code),
            Self::Sample(owner, ty, write) => {
                return samples::scalar(owner, class, ty, write, linker, code);
            }
            Self::SamplePixel(ty, write) => return samples::pixel(ty, write, linker, code),
            Self::SampleRegion(owner, ty, write, single) => {
                return pixel::region(class, ty, write, single, Some(owner), linker, code);
            }
            Self::Layout(owner, hash) => return layout::emit(owner, class, hash, linker, code),
            Self::ModelElements(owner, write) => {
                return elements::model_pixel(owner, class, write, linker, code);
            }
            Self::ModelRegion(write) => return elements::region(class, write, true, linker, code),
            Self::NewBuffer(owner) => return model::new_buffer(owner, class, linker, code),
            Self::CompatibleModel(owner) => return bands::compatible(owner, class, linker, code),
            Self::Subset(owner) => return bands::subset(owner, class, linker, code),
            Self::Model(op) => return op.emit(class, linker, code),
            Self::Parent => read(class, PARENT, code),
            Self::Translate => return Ok(translate::emit(class, linker, code)),
            Self::Child => return translate::child(class, linker, code),
            Self::Compatible(arity) => return translate::compatible(class, arity, linker, code),
            Self::Copy(op) => return op.emit(linker, code),
            Self::Bounds => {
                read(class, MIN_X, code);
                read(class, MIN_Y, code);
                read(class, WIDTH, code);
                read(class, HEIGHT, code);
                code.push(W::StructNew(linker.builtin_instance(rectangle::OWNER)));
            }
            Self::Number(value) => code.push(W::I32Const(value)),
            Self::Dimension(field) => read(class, field, code),
            Self::Bands | Self::DataElements | Self::TransferType | Self::DataType => {
                read(class, KIND, code);
                code.push(W::LocalSet(1));
                if class == linker.classes.load_builtin(Builtin::Desktop(SampleModel)) {
                    code.extend([W::LocalGet(1),W::I32Const(0),W::I32LtS,W::If(BlockType::Empty)]);
                    if matches!(self,Self::Bands) {
                        read(class,model::NUM_BANDS,code);
                    } else {
                        read(class,model::CUSTOM,code);
                    }
                    code.extend([W::Return,W::End]);
                }
                if matches!(self, Self::Bands | Self::DataElements) {
                    bands::count(class, 1, matches!(self, Self::DataElements), linker, code);
                } else {
                    by_kind(
                        1,
                        BlockType::Result(ValType::I32),
                        FORMATS.map(|f| f.transfer_type),
                        code,
                        emit_number,
                    );
                }
                return Ok(vec![ValType::I32]);
            }
            Self::Read(representation) => {
                return sample(class, representation, false, linker, code);
            }
            Self::TransferRegion(write) => {
                return elements::region(class, write, false, linker, code);
            }
            Self::Elements(write) => return elements::emit(class, write, linker, code),
            Self::Region(samples, write, single) => {
                return pixel::region(class, samples, write, single, None, linker, code);
            }
            Self::Pixel(samples, write) => return pixel::emit(class, samples, write, linker, code),
            Self::Write(representation) => {
                return sample(class, representation, true, linker, code);
            }
        }
        Ok(Vec::new())
    }
}

fn band_count(format: Format) -> i32 {
    format.bands.len() as i32
}

fn view<R: Read + Seek>(
    class: u32,
    tile: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let kind = if tile { 3 } else { 1 };
    if tile {
        code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::ArrayIndexOutOfBoundsException),
            literal("BufferedImages only have one tile with index 0,0", linker),
            code,
        );
        code.push(W::End);
    }
    read(class, KIND, code);
    code.push(W::LocalSet(kind));
    ensure_view(class, kind, linker, code);
    vec![ValType::I32]
}

pub(super) fn ensure_view<R: Read + Seek>(
    class: u32,
    kind: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    read(class, VIEW, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    let mut create = Vec::new();
    allocate(kind, linker, &mut create, |code| {
        for field in [WIDTH, HEIGHT, KIND, PIXELS, SCANLINE, PIXEL_BASE] {
            read(class, field, code);
        }
        code.extend([
            W::I32Const(0),
            W::I32Const(0),
            W::RefNull(crate::wasm::bytecode::link::NULL_REF),
            W::I32Const(0),
            W::I32Const(0),
            W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        ]);
    });
    write(class, VIEW, create, code);
    code.push(W::End);
    read(class, VIEW, code);
}

pub(super) fn allocate<R: Read + Seek>(
    kind: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    mut fields: impl FnMut(&mut Vec<W<'static>>),
) {
    code.extend([W::LocalGet(kind), W::I32Eqz, W::If(BlockType::Result(PAYLOAD))]);
    fields(code);
    code.extend([W::RefNull(crate::wasm::bytecode::link::NULL_REF), W::I32Const(-1), W::I32Const(-1)]);
    code.push(W::StructNew(linker.builtin_instance(Builtin::Desktop(WritableRaster))));
    code.push(W::Else);
    by_kind(
        kind,
        BlockType::Result(PAYLOAD),
        FORMATS.map(|format| format.view),
        code,
        |view, code| {
            fields(code);
            code.extend([W::RefNull(crate::wasm::bytecode::link::NULL_REF), W::I32Const(-1), W::I32Const(-1)]);
            code.push(W::StructNew(
                linker.builtin_instance(Builtin::Desktop(view)),
            ));
        },
    );
    code.push(W::End);
}

pub(super) fn emit_number(value: i32, code: &mut Vec<W<'static>>) {
    code.push(W::I32Const(value));
}

pub(super) fn by_kind<T: Copy + PartialEq>(
    kind: u32,
    block_type: BlockType,
    values: [T; FORMATS.len()],
    code: &mut Vec<W<'static>>,
    mut value: impl FnMut(T, &mut Vec<W<'static>>),
) {
    let mut branches = 0;
    for (index, pair) in values.windows(2).enumerate() {
        if pair[0] != pair[1] {
            code.extend([
                W::LocalGet(kind),
                W::I32Const((index + 1) as i32),
                W::I32LeU,
                W::If(block_type),
            ]);
            value(pair[0], code);
            code.push(W::Else);
            branches += 1;
        }
    }
    value(values[values.len() - 1], code);
    code.extend(std::iter::repeat_n(W::End, branches));
}

fn band_layout(format: Format) -> i64 {
    format
        .bands
        .iter()
        .enumerate()
        .fold(0, |packed, (band, &(shift, width))| {
            packed
                | (i64::from(shift) | (i64::from(width) << 8)) << (BAND_LAYOUT_BITS as usize * band)
        })
}

fn sample<R: Read + Seek>(
    class: u32,
    representation: ValType,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let kind = if set { 5 } else { 4 };
    let count = kind + 1;
    let offset = kind + 2;
    let shift = kind + 3;
    let mask = kind + 4;
    let array = linker.classes.load("[I")?;
    raster_offset(class, linker, code);
    code.push(W::LocalSet(offset));
    sample_layout(class, kind, count, shift, mask, linker, code)?;
    // Band remapping in sample_layout has already selected the source band.
    code.extend([
        W::LocalGet(kind), W::I32Const(storage::RGB16), W::I32Sub, W::I32Const(2), W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(offset), W::I32Const(1), W::I32Shl,
        W::LocalGet(3), W::I32Const(1), W::I32ShrU, W::I32Add, W::LocalSet(offset),
        W::End,
    ]);
    if set {
        read(class, PIXELS, code);
        code.extend([
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::LocalGet(offset),
        ]);
    }
    read(class, PIXELS, code);
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::LocalGet(offset),
        W::ArrayGet(array),
    ]);
    if set {
        code.extend([
            W::LocalGet(mask),
            W::LocalGet(shift),
            W::I32Shl,
            W::I32Const(-1),
            W::I32Xor,
            W::I32And,
            W::LocalGet(4),
        ]);
        match representation {
            ValType::F32 => code.push(W::I32TruncSatF32S),
            ValType::F64 => code.push(W::I32TruncSatF64S),
            _ => {}
        }
        code.extend([
            W::LocalGet(mask),
            W::I32And,
            W::LocalGet(shift),
            W::I32Shl,
            W::I32Or,
            W::ArraySet(array),
        ]);
    } else {
        code.extend([W::LocalGet(shift), W::I32ShrU, W::LocalGet(mask), W::I32And]);
        match representation {
            ValType::F32 => code.push(W::F32ConvertI32U),
            ValType::F64 => code.push(W::F64ConvertI32U),
            _ => {}
        }
    }
    Ok(vec![ValType::I32; 5])
}

fn raster_offset<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    for (index, origin, extent) in [(1, MIN_X, WIDTH), (2, MIN_Y, HEIGHT)] {
        code.push(W::LocalGet(index));
        read(class, origin, code);
        code.push(W::I32Sub);
        read(class, extent, code);
        code.push(W::I32GeU);
    }
    code.extend([W::I32Or, W::If(BlockType::Empty)]);
    let error = linker.exception(Builtin::ArrayIndexOutOfBoundsException);
    exceptions::throw_new_with_message(error, literal(COORDINATE, linker), code);
    code.extend([W::End, W::LocalGet(2)]);
    read(class, MIN_Y, code);
    code.push(W::I32Sub);
    read(class, SCANLINE, code);
    code.extend([W::I32Mul, W::LocalGet(1)]);
    read(class, MIN_X, code);
    code.extend([W::I32Sub, W::I32Add]);
    read(class, PIXEL_BASE, code);
    code.push(W::I32Add);
}

// The snapshot retains the sample model and its coordinate system.
// Only the visible rows of a subimage are copied into the new storage.
fn snapshot<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[I")?;
    let cast = W::RefCastNonNull(HeapType::Concrete(array));
    read(class, KIND, code);
    code.push(W::LocalSet(1));
    let raster = linker.classes.load_builtin(Builtin::Desktop(Raster));
    let model = linker.classes.load_builtin(Builtin::Desktop(SampleModel));
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Desktop(BufferedImage),
            "getRaster",
            RASTER_TYPE,
            linker,
        )?),
        W::LocalTee(4),
        W::Call(virtual_call(
            Builtin::Desktop(Raster),
            "getSampleModel",
            GET,
            linker,
        )?),
        W::LocalSet(5),
    ]);
    read_at(model, 5, WIDTH, code);
    read_at(model, 5, HEIGHT, code);
    let scale = |c: &mut Vec<W<'static>>| {
        c.extend([W::LocalGet(1), W::I32Const(storage::RGB16), W::I32Sub, W::I32Const(2), W::I32LtU, W::I32Shl]);
    };
    code.push(W::I32Mul);
    scale(code);
    code.extend([
        W::ArrayNewDefault(array),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
    ]);
    read(class, HEIGHT, code);
    code.extend([
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(2),
        cast.clone(),
        W::LocalGet(3),
    ]);
    read(class, SCANLINE, code);
    code.push(W::I32Mul);
    read(class, PIXEL_BASE, code);
    code.push(W::I32Add);
    scale(code);
    read(class, PIXELS, code);
    code.extend([cast, W::LocalGet(3)]);
    read(class, SCANLINE, code);
    code.push(W::I32Mul);
    read(class, PIXEL_BASE, code);
    code.push(W::I32Add);
    scale(code);
    read(class, WIDTH, code);
    scale(code);
    code.extend([
        W::ArrayCopy {
            array_type_index_src: array,
            array_type_index_dst: array,
        },
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
    ]);
    allocate(1, linker, code, |c| {
        read_at(model, 5, WIDTH, c);
        read_at(model, 5, HEIGHT, c);
        c.extend([W::LocalGet(1), W::LocalGet(2)]);
        read_at(model, 5, WIDTH, c);
        c.push(W::I32Const(0));
        read_at(raster, 4, TRANSLATE_X, c);
        read_at(raster, 4, TRANSLATE_Y, c);
        c.push(W::RefNull(crate::wasm::bytecode::link::NULL_REF));
        read_at(raster, 4, TRANSLATE_X, c);
        read_at(raster, 4, TRANSLATE_Y, c);
        c.push(W::LocalGet(5));
    });
    Ok(vec![ValType::I32, PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}

fn region_bounds<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    // Use relative coordinates and a widened sum to avoid signed overflow.
    for (at, min, extent) in [(1, MIN_X, WIDTH), (2, MIN_Y, HEIGHT)] {
        c.extend([
            W::LocalGet(at + 2),
            W::I32Const(0),
            W::I32LtS,
            W::LocalGet(at),
        ]);
        read(class, min, c);
        c.extend([
            W::I32Sub,
            W::I64ExtendI32U,
            W::LocalGet(at + 2),
            W::I64ExtendI32U,
            W::I64Add,
        ]);
        read(class, extent, c);
        c.extend([
            W::I64ExtendI32U,
            W::I64GtU,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            l.exception(Builtin::ArrayIndexOutOfBoundsException),
            literal(COORDINATE, l),
            c,
        );
        c.push(W::End);
    }
}

// Resolve the logical band to the bit range of the packed storage cell.
fn sample_layout<R: Read + Seek>(
    class: u32,
    kind: u32,
    count: u32,
    shift: u32,
    mask: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    read(class, KIND, code);
    code.push(W::LocalSet(kind));
    bands::count(class, kind, false, linker, code);
    code.extend([
        W::LocalTee(count),
        W::LocalGet(3),
        W::I32LeU,
        W::If(BlockType::Empty),
        W::LocalGet(kind),
        W::I32Const(palette::BINARY),
        W::I32Eq,
        W::LocalGet(kind),
        W::I32Const(palette::GRAY2),
        W::I32Sub,
        W::I32Const(1),
        W::I32LeU,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    let invalid = Builtin::ArrayIndexOutOfBoundsException;
    exceptions::throw_new_with_message(
        linker.exception(invalid),
        literal(COORDINATE, linker),
        code,
    );
    code.push(W::End);
    throw_array_index(3, count, linker, code)?;
    code.push(W::End);
    bands::remap(class, 3, linker, code)?;

    by_kind(
        kind,
        BlockType::Result(ValType::I64),
        FORMATS.map(band_layout),
        code,
        |value, code| {
            code.push(W::I64Const(value));
        },
    );
    code.extend([
        W::LocalGet(3),
        W::I32Const(BAND_LAYOUT_BITS),
        W::I32Mul,
        W::I64ExtendI32U,
        W::I64ShrU,
        W::I32WrapI64,
        W::LocalTee(mask),
        W::I32Const(31),
        W::I32And,
        W::LocalSet(shift),
        W::I32Const(1),
        W::LocalGet(mask),
        W::I32Const(8),
        W::I32ShrU,
        W::I32Const(31),
        W::I32And,
        W::I32Shl,
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(mask),
    ]);

    Ok(())
}
