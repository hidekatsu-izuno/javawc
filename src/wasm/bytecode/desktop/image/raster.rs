//! Writable views over the storage of a built-in headless image.

use super::*;

mod elements;
pub(in crate::wasm::bytecode::desktop) mod model;
use model::GET;
mod pixel;
mod translate;

pub(super) const VIEW: u32 = 6;
pub(super) const TRANSLATE_X: u32 = 6;
pub(super) const TRANSLATE_Y: u32 = 7;
const PARENT: u32 = 8;
const MIN_X: u32 = 9;
const MIN_Y: u32 = 10;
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

const FORMATS: [Format; 19] = [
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
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    View(bool),
    Snapshot,
    Model(model::Op),
    Parent,
    Translate,
    Bounds,
    Number(i32),
    Dimension(u32),
    Bands,
    DataElements,
    TransferType,
    DataType,
    Elements(bool),
    Pixel(pixel::Samples, bool),
    Read(ValType),
    Write(ValType),
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::desktop) fn] class, name, descriptor => Self;
        (RenderedImage, "getSampleModel", GET) => Self::Abstract,
        (BufferedImage | Raster, "getSampleModel", GET) => Self::Model(model::Op::Get(class == BufferedImage)),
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
        (MultiPixelPackedSampleModel,"getDataBitOffset","()I")=>Self::Number(0),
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
        (Raster, "getParent", RASTER_PARENT) => Self::Parent,
        (Raster, "createTranslatedChild", "(II)Ljava/awt/image/Raster;") => Self::Translate,
        (WritableRaster, "createWritableTranslatedChild", "(II)Ljava/awt/image/WritableRaster;") => Self::Translate,
        (Raster, "getBounds", "()Ljava/awt/Rectangle;") => Self::Bounds,
        (WritableRaster, "getWritableParent", RASTER_TYPE) => Self::Parent,
        (Raster, "getNumBands", "()I") => Self::Bands,
        (Raster, "getNumDataElements", "()I") => Self::DataElements,
        (Raster, "getTransferType", "()I") => Self::TransferType,
        (Raster, "getDataElements", "(IILjava/lang/Object;)Ljava/lang/Object;") => Self::Elements(false),
        (WritableRaster, "setDataElements", "(IILjava/lang/Object;)V") => Self::Elements(true),
        (Raster, "getPixel", "(II[I)[I") => Self::Pixel(pixel::Samples::Int, false),
        (Raster, "getPixel", "(II[F)[F") => Self::Pixel(pixel::Samples::Float, false),
        (Raster, "getPixel", "(II[D)[D") => Self::Pixel(pixel::Samples::Double, false),
        (WritableRaster, "setPixel", "(II[I)V") => Self::Pixel(pixel::Samples::Int, true),
        (WritableRaster, "setPixel", "(II[F)V") => Self::Pixel(pixel::Samples::Float, true),
        (WritableRaster, "setPixel", "(II[D)V") => Self::Pixel(pixel::Samples::Double, true),
        (Raster, "getSample", "(III)I") => Self::Read(ValType::I32),
        (Raster, "getSampleFloat", "(III)F") => Self::Read(ValType::F32),
        (Raster, "getSampleDouble", "(III)D") => Self::Read(ValType::F64),
        (WritableRaster, "setSample", "(IIII)V") => Self::Write(ValType::I32),
        (WritableRaster, "setSample", "(IIIF)V") => Self::Write(ValType::F32),
        (WritableRaster, "setSample", "(IIID)V") => Self::Write(ValType::F64),
    }

    pub(in crate::wasm::bytecode::desktop) fn access(self, class: Class) -> u16 {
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
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::View(tile) => return Ok(view(class, tile, linker, code)),
            Self::Snapshot => return snapshot(class, linker, code),
            Self::Model(op) => return op.emit(class, linker, code),
            Self::Parent => read(class, PARENT, code),
            Self::Translate => return Ok(translate::emit(class, linker, code)),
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
                let value: fn(Format) -> i32 = match self {
                    Self::Bands => band_count,
                    Self::DataElements => |format| format.elements,
                    _ => |format| format.transfer_type,
                };
                read(class, KIND, code);
                code.push(W::LocalSet(1));
                by_kind(
                    1,
                    BlockType::Result(ValType::I32),
                    FORMATS.map(value),
                    code,
                    emit_number,
                );
                return Ok(vec![ValType::I32]);
            }
            Self::Read(representation) => {
                return sample(class, representation, false, linker, code);
            }
            Self::Elements(write) => return elements::emit(class, write, linker, code),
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
    by_kind(
        kind,
        BlockType::Result(PAYLOAD),
        FORMATS.map(|format| format.view),
        code,
        |view, code| {
            fields(code);
            code.push(W::StructNew(
                linker.builtin_instance(Builtin::Desktop(view)),
            ));
        },
    );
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
    read(class, KIND, code);
    code.push(W::LocalSet(kind));
    by_kind(
        kind,
        BlockType::Result(ValType::I32),
        FORMATS.map(band_count),
        code,
        emit_number,
    );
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

// getData owns its storage. A subimage can have a larger scanline stride
// and a nonzero base, so copy the visible rows into a dense buffer.
fn snapshot<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[I")?;
    let cast = W::RefCastNonNull(HeapType::Concrete(array));
    read(class, KIND, code);
    code.push(W::LocalSet(1));
    read(class, WIDTH, code);
    read(class, HEIGHT, code);
    code.extend([
        W::I32Mul,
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
    read(class, WIDTH, code);
    code.push(W::I32Mul);
    read(class, PIXELS, code);
    code.extend([cast, W::LocalGet(3)]);
    read(class, SCANLINE, code);
    code.push(W::I32Mul);
    read(class, PIXEL_BASE, code);
    code.push(W::I32Add);
    read(class, WIDTH, code);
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
    let sample_model = virtual_call(
        Builtin::Desktop(BufferedImage),
        "getSampleModel",
        GET,
        linker,
    )?;
    allocate(1, linker, code, |c| {
        read(class, WIDTH, c);
        read(class, HEIGHT, c);
        c.extend([W::LocalGet(1), W::LocalGet(2)]);
        read(class, WIDTH, c);
        c.extend([
            W::I32Const(0),
            W::I32Const(0),
            W::I32Const(0),
            W::RefNull(crate::wasm::bytecode::link::NULL_REF),
            W::I32Const(0),
            W::I32Const(0),
            W::LocalGet(0),
            W::Call(sample_model),
        ]);
    });
    Ok(vec![ValType::I32, PAYLOAD, ValType::I32])
}
