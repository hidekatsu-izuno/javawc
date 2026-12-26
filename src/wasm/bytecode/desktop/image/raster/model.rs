//! Public sample layouts describe Java's raster, independently of the packed
//! i32 cells used internally. TIFF and reordered BMPs use a custom offset word.
use super::*;
use crate::wasm::bytecode::documents::throw;
pub(in crate::wasm::bytecode::desktop) const MODEL: u32 = 11;
pub(super) const GET: &str = "()Ljava/awt/image/SampleModel;";
pub(super) const CUSTOM: u32 = 3;
pub(super) const NUM_BANDS: u32 = 5;
const INT: ValType = ValType::I32;
const RASTER: Builtin = Builtin::Desktop(Raster);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Get(bool),
    Stride(bool),
    SampleSizes,
    SampleSize(bool),
    Offsets,
    Banks,
    Masks(bool),
    BitStride,
    BitOffset,
    Offset(Class, bool),
}

pub(in crate::wasm::bytecode::desktop::image) fn custom<R: Read + Seek>(
    image: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    // Do not force a raster or sample model allocation for getType().
    c.push(W::Block(BlockType::Empty));
    read(image, VIEW, c);
    c.extend([W::LocalTee(1), W::RefIsNull, W::BrIf(0)]);
    read_at(l.classes.load_builtin(RASTER), 1, MODEL, c);
    c.extend([W::LocalTee(1), W::RefIsNull, W::BrIf(0)]);
    let model = l.classes.load_builtin(Builtin::Desktop(SampleModel));
    read_at(model, 1, CUSTOM, c);
    // A ComponentColorModel creates increasing byte offsets. For the
    // packed BGR and ABGR backing stores this is a reversed band mapping,
    // and the resulting BufferedImage has TYPE_CUSTOM.
    read_at(model, 1, KIND, c);
    c.extend([
        W::I32Const(BYTE_BGR),
        W::I32Sub,
        W::I32Const(BYTE_ABGR_PRE - BYTE_BGR),
        W::I32LeU,
    ]);
    read_at(model, 1, bands::MAP, c);
    c.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::I32Or,
        W::I32Eqz,
        W::BrIf(0),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
}

// Map internal sample layouts to BufferedImage's public type numbers.
pub(in crate::wasm::bytecode::desktop) fn buffered_type(
    class: u32,
    local: u32,
    c: &mut Vec<W<'static>>,
) {
    c.push(W::I32Const(0));
    public_type(class, local, c);
    read_at(class, local, CUSTOM, c);
    c.push(W::Select);
}

// Models synthesized for built-in image layouts derive their strides
// and offsets from KIND. Only explicit Java constructors fill these slots.
pub(in crate::wasm::bytecode::desktop) fn construct<R: Read + Seek>(
    ty: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    // Image-backed layouts derive their counts from the format and band map.
    c.push(W::I32Const(0));
    if matches!(ty, ComponentSampleModel | PixelInterleavedSampleModel) {
        c.push(W::RefNull(crate::wasm::bytecode::link::NULL_REF));
        c.extend((0..5).map(|_| W::I32Const(0)));
    }
    if ty == SinglePixelPackedSampleModel {
        let null = crate::wasm::bytecode::link::NULL_REF;
        c.extend([W::I32Const(0), W::RefNull(null), W::RefNull(null)]);
    } else if ty == MultiPixelPackedSampleModel {
        c.extend((0..4).map(|_| W::I32Const(0)));
    }
    c.push(W::StructNew(l.builtin_instance(Builtin::Desktop(ty))));
}

pub(super) fn model_type(f: Format) -> Class {
    match f.view {
        BytePackedRaster => MultiPixelPackedSampleModel,
        IntegerInterleavedRaster => SinglePixelPackedSampleModel,
        ShortInterleavedRaster if f.elements == 1 && f.bands.len() == 3 => SinglePixelPackedSampleModel,
        _ => PixelInterleavedSampleModel,
    }
}

fn get<R: Read + Seek>(
    image: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let get = virtual_call(RASTER, "getSampleModel", GET, l)?;
    if image {
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Desktop(BufferedImage),
                "getRaster",
                RASTER_TYPE,
                l,
            )?),
            W::Call(get),
        ]);
        return Ok(vec![]);
    }
    read(class, MODEL, c);
    c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    read(class, KIND, c);
    c.push(W::LocalSet(1));
    let mut init = vec![];
    read(class, PARENT, &mut init);
    init.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
    by_kind(
        1,
        BlockType::Result(PAYLOAD),
        FORMATS.map(model_type),
        &mut init,
        |ty, c| {
            for f in [WIDTH, HEIGHT, KIND] {
                read(class, f, c);
            }
            c.extend([
                W::I32Const(0),
                W::RefNull(crate::wasm::bytecode::link::NULL_REF),
            ]);
            construct(ty, l, c);
        },
    );
    init.push(W::Else);
    read(class, PARENT, &mut init);
    init.extend([W::Call(get), W::End]);
    write(class, MODEL, init, c);
    c.push(W::End);
    read(class, MODEL, c);
    Ok(vec![INT])
}

fn values_for(op: Op, index: usize, f: Format) -> Vec<i32> {
    match op {
        Op::Offsets if matches!(index + 1, 6 | 7) => vec![3, 2, 1, 0],
        Op::Offsets if index + 1 == 5 => vec![2, 1, 0],
        Op::Offsets => (0..f.elements).collect(),
        Op::Banks => vec![0; f.bands.len()],
        Op::Masks(mask) => f
            .bands
            .iter()
            .map(|&(shift, bits)| {
                if mask {
                    (((1u32 << bits) - 1) << shift) as i32
                } else {
                    i32::from(shift)
                }
            })
            .collect(),
        Op::SampleSizes => f.bands.iter().map(|&(_, bits)| i32::from(bits)).collect(),
        _ => unreachable!(),
    }
}

fn array<R: Read + Seek>(
    op: Op,
    class: u32,
    kind: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<u32> {
    let arr = l.classes.load("[I")?;
    if matches!(op, Op::Offsets) {
        read(class, CUSTOM, c);
        c.push(W::If(BlockType::Result(PAYLOAD)));
        read(class, CUSTOM, c);
        c.extend([
            W::I32Const(24),
            W::I32ShrU,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        for count in [4, 3] {
            for i in 0..count {
                read(class, CUSTOM, c);
                c.extend([W::I32Const(8 * i), W::I32ShrU, W::I32Const(255), W::I32And]);
            }
            c.push(W::ArrayNewFixed {
                array_type_index: arr,
                array_size: count as u32,
            });
            c.push(if count == 4 { W::Else } else { W::End });
        }
        c.push(W::Else);
    }
    let layouts: [_; FORMATS.len()] = std::array::from_fn(|i| values_for(op, i, FORMATS[i]));
    by_kind(
        kind,
        BlockType::Result(PAYLOAD),
        layouts.each_ref().map(Vec::as_slice),
        c,
        |values, c| {
            c.extend(values.iter().copied().map(W::I32Const));
            c.push(W::ArrayNewFixed {
                array_type_index: arr,
                array_size: values.len() as u32,
            });
        },
    );
    if matches!(op, Op::Offsets) {
        c.push(W::End);
    }
    Ok(arr)
}

fn stride(class: u32, kind: u32, pixel: bool, c: &mut Vec<W<'static>>) {
    if pixel {
        by_kind(
            kind,
            BlockType::Result(INT),
            FORMATS.map(|f| {
                if f.view == BytePackedRaster {
                    i32::from(f.bands[0].1)
                } else {
                    f.elements
                }
            }),
            c,
            emit_number,
        );
    } else {
        by_kind(
            kind,
            BlockType::Result(INT),
            FORMATS.map(|f| {
                (
                    f.elements,
                    if f.view == BytePackedRaster {
                        f.bands[0].1
                    } else {
                        0
                    },
                )
            }),
            c,
            |(elements, bits), c| {
                read(class, WIDTH, c);
                if bits == 0 {
                    c.extend([W::I32Const(elements), W::I32Mul]);
                } else {
                    c.extend([
                        W::I32Const(i32::from(bits)),
                        W::I32Mul,
                        W::I32Const(7),
                        W::I32Add,
                        W::I32Const(3),
                        W::I32ShrU,
                    ]);
                }
            },
        );
    }
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let kind = match self {
            Self::Get(image) => return get(image, class, l, c),
            Self::SampleSize(_) | Self::BitOffset => 2,
            Self::Offset(_, band) => {
                if band {
                    4
                } else {
                    3
                }
            }
            _ => 1,
        };
        read(class, KIND, c);
        c.push(W::LocalSet(kind));
        match self {
            Self::Get(_) => unreachable!(),
            Self::Stride(pixel) => stride(class, kind, pixel, c),
            Self::BitStride | Self::BitOffset => {
                stride(class, kind, true, c);
                if matches!(self, Self::BitOffset) {
                    c.extend([W::LocalGet(1), W::I32Mul, W::I32Const(8), W::I32RemS]);
                }
            }
            Self::Offset(owner, band) => {
                stride(class, kind, false, c);
                c.extend([W::LocalGet(2), W::I32Mul, W::LocalGet(1)]);
                match owner {
                    MultiPixelPackedSampleModel => {
                        stride(class, kind, true, c);
                        c.extend([W::I32Mul, W::I32Const(8), W::I32DivS]);
                    }
                    ComponentSampleModel => {
                        stride(class, kind, true, c);
                        c.extend([W::I32Mul, W::I32Add]);
                        if band {
                            check_band(class, 3, kind, l, c)?;
                        }
                        if band {
                            scalar(Self::Offsets, class, kind, Some(3), c);
                        } else {
                            c.push(W::I32Const(0));
                            c.push(W::LocalSet(1));
                            bands::remap(class, 1, l, c)?;
                            scalar(Self::Offsets, class, kind, Some(1), c);
                        }
                    }
                    _ => {}
                }
                c.push(W::I32Add);
            }
            Self::SampleSize(packed) => {
                // Component and multi-pixel models return their common bit
                // depth without consulting the band index.
                if packed {
                    check_band(class, 1, kind, l, c)?;
                }
                scalar(Self::SampleSizes, class, kind, packed.then_some(1), c);
            }
            _ => {
                c.push(W::Block(BlockType::Result(PAYLOAD)));
                let ints = array(self, class, kind, l, c)?;
                return Ok(bands::project(class, ints, c));
            }
        }
        Ok(vec![INT])
    }
}

// Scalar accessors are often called inside pixel loops. Select one byte
// from a constant layout word instead of allocating a defensive int[].
fn scalar(op: Op, class: u32, kind: u32, band: Option<u32>, c: &mut Vec<W<'static>>) {
    if matches!(op, Op::Offsets) {
        read(class, CUSTOM, c);
        c.push(W::If(BlockType::Result(INT)));
        read(class, CUSTOM, c);
        c.push(W::Else);
    }
    let words = std::array::from_fn(|i| {
        values_for(op, i, FORMATS[i])
            .into_iter()
            .rev()
            .fold(0, |word, byte| (word << 8) | byte)
    });
    by_kind(kind, BlockType::Result(INT), words, c, emit_number);
    if matches!(op, Op::Offsets) {
        c.push(W::End);
    }
    if let Some(index) = band {
        c.extend([W::LocalGet(index), W::I32Const(3), W::I32Shl, W::I32ShrU]);
    }
    c.extend([W::I32Const(255), W::I32And]);
}

fn check_band<R: Read + Seek>(
    class: u32,
    band: u32,
    kind: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(W::LocalGet(band));
    bands::count(class, kind, false, l, c);
    c.extend([W::I32GeU, W::If(BlockType::Empty)]);
    throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
    c.push(W::End);
    bands::remap(class, band, l, c)
}

// A detached buffer owns a Java primitive array, unlike the DataBuffer
// view returned by an image-backed raster.
pub(super) fn new_buffer<R: Read + Seek>(
    owner: Class,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if owner == ComponentSampleModel {
        banded::explicit(class, c);
        banded::buffer(class, 3, l, c)?;
        c.push(W::End);
    } else {
        packed::buffer(owner, class, l, c)?;
    }
    use crate::wasm::bytecode::{collections, documents::cast};
    const FORMAT: u32 = 1;
    const SIZE: u32 = 2;
    const ARRAY: u32 = 3;
    const INDEX: u32 = 4;
    const MAX: u32 = 5;
    const OFFSET: u32 = 6;
    read(class, KIND, c);
    c.push(W::LocalSet(FORMAT));
    stride(class, FORMAT, false, c);
    read(class, HEIGHT, c);
    c.extend([W::I32Mul, W::LocalSet(SIZE)]);
    if owner == ComponentSampleModel {
        // A subset can omit trailing components of the final pixel. Include
        // only through the highest selected offset, preserving the stride.
        let ints = l.classes.load("[I")?;
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Desktop(ComponentSampleModel),
                "getBandOffsets",
                "()[I",
                l,
            )?),
            W::LocalSet(ARRAY),
            W::Loop(BlockType::Empty),
            W::LocalGet(ARRAY),
            cast(ints),
            W::LocalGet(INDEX),
            W::ArrayGet(ints),
            W::LocalTee(OFFSET),
            W::LocalGet(MAX),
            W::I32GtU,
            W::If(BlockType::Empty),
            W::LocalGet(OFFSET),
            W::LocalSet(MAX),
            W::End,
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalTee(INDEX),
            W::LocalGet(ARRAY),
            cast(ints),
            W::ArrayLen,
            W::I32LtU,
            W::BrIf(0),
            W::End,
            W::LocalGet(SIZE),
        ]);
        stride(class, FORMAT, true, c);
        c.extend([
            W::I32Sub,
            W::LocalGet(MAX),
            W::I32Add,
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(SIZE),
        ]);
    }
    for (transfer, ty) in [
        (0, DataBufferByte),
        (1, DataBufferUShort),
        (3, DataBufferInt),
    ] {
        if transfer != 3 {
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Desktop(SampleModel),
                    "getDataType",
                    "()I",
                    l,
                )?),
                W::I32Const(transfer),
                W::I32Eq,
                W::If(BlockType::Result(PAYLOAD)),
            ]);
        }
        let (buffer, init) = collections::constructor(class, Builtin::Desktop(ty), "(I)V", l)?;
        c.extend([
            W::StructNewDefault(buffer),
            W::LocalTee(ARRAY),
            W::LocalGet(SIZE),
            W::Call(init),
            W::LocalGet(ARRAY),
        ]);
        if transfer != 3 {
            c.push(W::Else);
        }
    }
    c.extend([W::End, W::End]);
    Ok(vec![INT, INT, PAYLOAD, INT, INT, INT])
}
