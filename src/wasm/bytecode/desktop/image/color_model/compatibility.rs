//! Live alpha views and layout checks for the built-in color models.
use super::*;
use crate::wasm::bytecode::documents::{cast, nonnull, throw};
use crate::wasm::bytecode::link::NULL_REF;

const COLOR: Builtin = Builtin::Desktop(ColorModel);
const RASTER: Builtin = Builtin::Desktop(Raster);
const SAMPLE: Builtin = Builtin::Desktop(SampleModel);

pub(super) fn alpha<R: Read + Seek>(
    owner: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if owner == BufferedImage {
        let image = Builtin::Desktop(BufferedImage);
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(image, "getColorModel", MODEL_RESULT, l)?),
            W::LocalGet(0),
            W::Call(virtual_call(
                image,
                "getRaster",
                "()Ljava/awt/image/WritableRaster;",
                l,
            )?),
            W::Call(virtual_call(
                COLOR,
                "getAlphaRaster",
                "(Ljava/awt/image/WritableRaster;)Ljava/awt/image/WritableRaster;",
                l,
            )?),
        ]);
    } else if owner == ColorModel {
        // Indexed transparency lives in the palette, not in a separate band.
        c.push(W::RefNull(NULL_REF));
    } else {
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(COLOR, "hasAlpha", "()Z", l)?),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
        nonnull(1, l, c);
        c.push(W::LocalGet(1));
        for name in [
            "getMinX",
            "getMinY",
            "getWidth",
            "getHeight",
            "getMinX",
            "getMinY",
        ] {
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(RASTER, name, "()I", l)?),
            ]);
        }
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(RASTER, "getNumBands", "()I", l)?),
            W::I32Const(1),
            W::I32Sub,
            W::ArrayNewFixed {
                array_type_index: l.classes.load("[I")?,
                array_size: 1,
            },
            W::Call(virtual_call(
                Builtin::Desktop(WritableRaster),
                "createWritableChild",
                "(IIIIII[I)Ljava/awt/image/WritableRaster;",
                l,
            )?),
        ]);
    }
    Ok(vec![])
}

fn require(c: &mut Vec<W<'static>>) {
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
}

pub(super) fn check<R: Read + Seek>(
    owner: Class,
    raster: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if owner == ColorModel {
        throw(Builtin::UnsupportedOperationException, l, c);
        return Ok(vec![]);
    }
    const SM: u32 = 2;
    const COUNT: u32 = 3;
    const BAND: u32 = 4;
    const MASKS: u32 = 5;
    let packed = matches!(owner, DirectColorModel | PackedColorModel);
    let indexed = owner == IndexColorModel;
    if raster {
        nonnull(1, l, c);
    }
    c.push(W::LocalGet(1));
    if raster {
        c.push(W::Call(virtual_call(
            RASTER,
            "getSampleModel",
            "()Ljava/awt/image/SampleModel;",
            l,
        )?));
    }
    c.push(W::LocalSet(SM));
    // An indexed raster is tested by palette capacity. Its sample model
    // alone is tested by layout, even when its bit depth is insufficient.
    if !(indexed && raster) {
        let expected = if packed {
            SinglePixelPackedSampleModel
        } else {
            ComponentSampleModel
        };
        for ty in [expected, MultiPixelPackedSampleModel]
            .into_iter()
            .take(if indexed { 2 } else { 1 })
        {
            let index = l.builtin_instance(Builtin::Desktop(ty));
            c.extend([
                W::LocalGet(SM),
                W::RefTestNonNull(HeapType::Concrete(index)),
            ]);
        }
        if indexed {
            c.push(W::I32Or);
        }
        require(c);
    }
    let (src, slot) = if raster { (RASTER, 1) } else { (SAMPLE, SM) };
    c.extend([
        W::LocalGet(slot),
        W::Call(virtual_call(src, "getTransferType", "()I", l)?),
        W::LocalGet(0),
        W::Call(virtual_call(COLOR, "getTransferType", "()I", l)?),
        W::I32Eq,
    ]);
    require(c);
    c.extend([
        W::LocalGet(SM),
        W::Call(virtual_call(SAMPLE, "getNumBands", "()I", l)?),
        W::LocalTee(COUNT),
    ]);
    if indexed {
        c.push(W::I32Const(1));
    } else {
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(COLOR, "getNumComponents", "()I", l)?),
        ]);
    }
    c.push(W::I32Eq);
    require(c);
    if indexed && raster {
        c.extend([
            W::I32Const(1),
            W::LocalGet(SM),
            W::I32Const(0),
            W::Call(virtual_call(SAMPLE, "getSampleSize", "(I)I", l)?),
            W::I32Shl,
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Desktop(IndexColorModel),
                "getMapSize",
                "()I",
                l,
            )?),
            W::I32GeS,
        ]);
    } else if packed || (owner == ComponentColorModel && raster) {
        if packed {
            c.extend([
                W::LocalGet(SM),
                W::Call(virtual_call(
                    Builtin::Desktop(SinglePixelPackedSampleModel),
                    "getBitMasks",
                    "()[I",
                    l,
                )?),
                W::LocalSet(MASKS),
            ]);
        }
        c.push(W::Loop(BlockType::Empty));
        if packed {
            let ints = l.classes.load("[I")?;
            c.extend([
                W::LocalGet(MASKS),
                cast(ints),
                W::LocalGet(BAND),
                W::ArrayGet(ints),
                W::LocalGet(0),
                W::LocalGet(BAND),
                W::Call(virtual_call(
                    Builtin::Desktop(PackedColorModel),
                    "getMask",
                    "(I)I",
                    l,
                )?),
                W::I32Eq,
            ]);
        } else {
            c.extend([
                W::LocalGet(SM),
                W::LocalGet(BAND),
                W::Call(virtual_call(SAMPLE, "getSampleSize", "(I)I", l)?),
                W::LocalGet(0),
                W::LocalGet(BAND),
                W::Call(virtual_call(COLOR, "getComponentSize", "(I)I", l)?),
                W::I32GeS,
            ]);
        }
        require(c);
        c.extend([
            W::LocalGet(BAND),
            W::I32Const(1),
            W::I32Add,
            W::LocalTee(BAND),
            W::LocalGet(COUNT),
            W::I32LtU,
            W::BrIf(0),
            W::End,
            W::I32Const(1),
        ]);
    } else {
        c.push(W::I32Const(1));
    }
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD])
}

// ColorModel factories use increasing component offsets. The built-in
// BGR/ABGR storage can expose that layout through a reversed band map.
pub(super) fn create<R: Read + Seek>(
    owner: Class,
    class: u32,
    writable: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if owner == ColorModel {
        throw(Builtin::UnsupportedOperationException, l, c);
        return Ok(vec![]);
    }
    if owner == IndexColorModel {
        use W::*;
        read(class, indexed::DEPTH, c);
        c.push(If(BlockType::Empty));
        if writable {
            read(class, indexed::DEPTH, c);
            c.extend([
                I32Const(8),
                I32GtU,
                If(BlockType::Empty),
                I32Const(1),
                LocalGet(1),
                LocalGet(2),
                I32Const(1),
                RefNull(crate::wasm::bytecode::link::NULL_REF),
                Call(static_call(
                    class,
                    RASTER,
                    "createInterleavedRaster",
                    "(IIIILjava/awt/Point;)Ljava/awt/image/WritableRaster;",
                    l,
                )?),
                Return,
                End,
            ]);
        } else {
            for bits in [1, 2, 4] {
                read(class, indexed::DEPTH, c);
                c.extend([I32Const(bits), I32Eq, If(BlockType::Empty)]);
                let (id, ctor) = crate::wasm::bytecode::collections::constructor(
                    class,
                    Builtin::Desktop(MultiPixelPackedSampleModel),
                    "(IIII)V",
                    l,
                )?;
                c.extend([StructNewDefault(id), LocalTee(4)]);
                read(class, indexed::TRANSFER, c);
                c.extend([
                    LocalGet(1),
                    LocalGet(2),
                    I32Const(bits),
                    Call(ctor),
                    LocalGet(4),
                    Return,
                    End,
                ]);
            }
            let (id, ctor) = crate::wasm::bytecode::collections::constructor(
                class,
                Builtin::Desktop(ComponentSampleModel),
                "(IIIII[I)V",
                l,
            )?;
            c.extend([StructNewDefault(id), LocalTee(4)]);
            read(class, indexed::TRANSFER, c);
            c.extend([
                LocalGet(1),
                LocalGet(2),
                I32Const(1),
                LocalGet(1),
                I32Const(1),
                ArrayNewDefault(l.classes.load("[I")?),
                Call(ctor),
                LocalGet(4),
                Return,
            ]);
        }
        c.push(End);
    }
    const STORAGE: u32 = 3;
    const MODEL_LOCAL: u32 = 4;
    read(class, FORMAT, c);
    c.push(W::LocalSet(STORAGE));
    if writable && owner == IndexColorModel {
        // Raster.createPackedRaster allocates the byte bank before checking
        // dimensions. A negative packed size fails at that earlier step.
        raster::by_kind(
            STORAGE,
            BlockType::Result(ValType::I32),
            FORMATS.map(|f| {
                if f.class == IndexColorModel && f.size < 8 {
                    8 / f.size
                } else {
                    0
                }
            }),
            c,
            raster::emit_number,
        );
        const PER_BYTE: u32 = 5;
        c.extend([
            W::LocalTee(PER_BYTE),
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::F64ConvertI32S,
            W::LocalGet(PER_BYTE),
            W::F64ConvertI32S,
            W::F64Div,
            W::F64Ceil,
            W::I32TruncSatF64S,
            W::LocalGet(2),
            W::I32Mul,
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::NegativeArraySizeException, l, c);
        c.extend([W::End, W::End]);
    }
    c.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::I32LeS,
        W::LocalGet(2),
        W::I32Const(0),
        W::I32LeS,
        W::I32Or,
        W::LocalGet(1),
        W::I64ExtendI32S,
        W::LocalGet(2),
        W::I64ExtendI32S,
        W::I64Mul,
    ]);
    // Check the full interleaved storage size before allocating a Wasm array.
    raster::by_kind(
        STORAGE,
        BlockType::Result(ValType::I32),
        FORMATS.map(|f| {
            if f.class == ComponentColorModel {
                f.components()
            } else {
                1
            }
        }),
        c,
        raster::emit_number,
    );
    c.extend([
        W::I64ExtendI32U,
        W::I64Mul,
        W::I64Const(i32::MAX as i64),
        W::I64GeU,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(W::End);
    let ints = l.classes.load("[I")?;
    let layouts = std::array::from_fn(|i| {
        let f = FORMATS[i];
        let ty = match f.class {
            DirectColorModel => SinglePixelPackedSampleModel,
            IndexColorModel if f.size < 8 => MultiPixelPackedSampleModel,
            IndexColorModel if !writable => ComponentSampleModel,
            _ => PixelInterleavedSampleModel,
        };
        let reverse = match i as i32 + 1 {
            BYTE_BGR => 3,
            BYTE_ABGR | BYTE_ABGR_PRE => 4,
            _ => 0,
        };
        (ty, reverse)
    });
    raster::by_kind(
        STORAGE,
        BlockType::Result(PAYLOAD),
        layouts,
        c,
        |(ty, reverse), c| {
            c.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(STORAGE),
                W::I32Const(0),
            ]);
            if reverse == 0 {
                c.push(W::RefNull(NULL_REF));
            } else {
                for i in (0..reverse).rev() {
                    c.push(W::I32Const(i));
                }
                c.push(W::ArrayNewFixed {
                    array_type_index: ints,
                    array_size: reverse as u32,
                });
            }
            raster::model::construct(ty, l, c);
        },
    );
    if writable {
        c.push(W::LocalSet(MODEL_LOCAL));
        raster::fresh(l, c)?;
        if owner == ComponentColorModel {
            return Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, ValType::I32]);
        }
        let mut locals = vec![ValType::I32, PAYLOAD];
        if owner == IndexColorModel {
            locals.push(ValType::I32);
        }
        Ok(locals)
    } else if owner == ComponentColorModel {
        Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, ValType::I32])
    } else if matches!(owner, IndexColorModel | PackedColorModel) {
        Ok(vec![ValType::I32, PAYLOAD])
    } else {
        Ok(vec![ValType::I32])
    }
}
