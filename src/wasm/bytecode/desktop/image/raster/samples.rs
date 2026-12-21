//! SampleModel access uses the supplied DataBuffer and model coordinates.
//! The buffer may be independent, a caller's array, or a live image bank.
use super::pixel::Samples;
use super::*;
use crate::wasm::bytecode::documents::nonnull;

const MODEL: Builtin = Builtin::Desktop(SampleModel);
const BUFFER: Builtin = Builtin::Desktop(DataBuffer);
const INT: ValType = ValType::I32;

pub(super) fn method<R: Read + Seek>(ty: Samples, write: bool, l: &mut Linker<R>) -> Result<u32> {
    let (name, desc) = match (ty, write) {
        (Samples::Int, false) => ("getSample", "(IIILjava/awt/image/DataBuffer;)I"),
        (Samples::Float, false) => ("getSampleFloat", "(IIILjava/awt/image/DataBuffer;)F"),
        (Samples::Double, false) => ("getSampleDouble", "(IIILjava/awt/image/DataBuffer;)D"),
        (Samples::Int, true) => ("setSample", "(IIIILjava/awt/image/DataBuffer;)V"),
        (Samples::Float, true) => ("setSample", "(IIIFLjava/awt/image/DataBuffer;)V"),
        (Samples::Double, true) => ("setSample", "(IIIDLjava/awt/image/DataBuffer;)V"),
    };
    virtual_call(MODEL, name, desc, l)
}

pub(super) fn bounds<R: Read + Seek>(
    class: u32,
    region: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    for (at, extent) in [(1, WIDTH), (2, HEIGHT)] {
        c.push(W::LocalGet(at));
        read(class, extent, c);
        c.push(W::I32GeU);
        if region {
            c.extend([W::LocalGet(at + 2)]);
            read(class, extent, c);
            c.extend([W::LocalGet(at), W::I32Sub, W::I32GtU, W::I32Or]);
        }
        c.push(W::If(BlockType::Empty));
        exceptions::throw_new_with_message(
            l.exception(Builtin::ArrayIndexOutOfBoundsException),
            literal(COORDINATE, l),
            c,
        );
        c.push(W::End);
    }
}

pub(super) fn scalar<R: Read + Seek>(
    owner: Class,
    class: u32,
    ty: Samples,
    write: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let buffer = if write { 5 } else { 4 };
    if owner == SampleModel {
        // Packed models inherit the floating point conversions from SampleModel.
        c.extend((0..4).map(W::LocalGet));
        if write {
            c.push(W::LocalGet(4));
            c.push(if matches!(ty, Samples::Float) {
                W::I32TruncSatF32S
            } else {
                W::I32TruncSatF64S
            });
        }
        c.extend([
            W::LocalGet(buffer),
            W::Call(method(Samples::Int, write, l)?),
        ]);
        if !write {
            c.push(if matches!(ty, Samples::Float) {
                W::F32ConvertI32S
            } else {
                W::F64ConvertI32S
            });
        }
        return Ok(vec![]);
    }
    bounds(class, false, l, c);
    nonnull(buffer, l, c);
    let offset = buffer + 1;
    c.extend([W::LocalGet(0), W::LocalGet(1), W::LocalGet(2)]);
    if matches!(owner, ComponentSampleModel | BandedSampleModel) {
        c.extend([
            W::LocalGet(3),
            W::Call(virtual_call(
                Builtin::Desktop(ComponentSampleModel),
                "getOffset",
                "(III)I",
                l,
            )?),
            W::LocalSet(offset),
            W::LocalGet(buffer),
        ]);
        read(class, KIND, c);
        c.extend([W::I32Eqz, W::If(BlockType::Result(INT))]);
        {
            let ints = l.classes.load("[I")?;
            read(class, bands::MAP, c);
            c.extend([
                W::RefCastNonNull(HeapType::Concrete(ints)),
                W::LocalGet(3),
                W::ArrayGet(ints),
            ]);
        }
        c.extend([W::Else, W::I32Const(0), W::End, W::LocalGet(offset)]);
        let (name, desc) = match (ty, write) {
            (Samples::Int, false) => ("getElem", "(II)I"),
            (Samples::Float, false) => ("getElemFloat", "(II)F"),
            (Samples::Double, false) => ("getElemDouble", "(II)D"),
            (Samples::Int, true) => ("setElem", "(III)V"),
            (Samples::Float, true) => ("setElemFloat", "(IIF)V"),
            (Samples::Double, true) => ("setElemDouble", "(IID)V"),
        };
        if write {
            c.push(W::LocalGet(4));
        }
        c.push(W::Call(virtual_call(BUFFER, name, desc, l)?));
        return Ok(vec![INT]);
    }
    c.extend([
        W::Call(virtual_call(
            Builtin::Desktop(owner),
            "getOffset",
            "(II)I",
            l,
        )?),
        W::LocalSet(offset),
    ]);
    let shift = offset + 1;
    let mask = offset + 2;
    packed::sample(owner, class, shift, mask, l, c)?;
    sample_layout(class, offset + 3, offset + 4, shift, mask, l, c)?;
    if owner == MultiPixelPackedSampleModel {
        // The first sample in a packed byte occupies the most significant bits.
        c.extend([
            W::I32Const(8),
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(
                Builtin::Desktop(owner),
                "getBitOffset",
                "(I)I",
                l,
            )?),
            W::I32Sub,
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Desktop(owner),
                "getPixelBitStride",
                "()I",
                l,
            )?),
            W::I32Sub,
            W::LocalSet(shift),
        ]);
    }
    c.push(W::End);
    if write {
        c.extend([W::LocalGet(buffer), W::LocalGet(offset)]);
    }
    c.extend([
        W::LocalGet(buffer),
        W::LocalGet(offset),
        W::Call(virtual_call(BUFFER, "getElem", "(I)I", l)?),
    ]);
    if write {
        c.extend([
            W::LocalGet(mask),
            W::LocalGet(shift),
            W::I32Shl,
            W::I32Const(-1),
            W::I32Xor,
            W::I32And,
            W::LocalGet(4),
            W::LocalGet(mask),
            W::I32And,
            W::LocalGet(shift),
            W::I32Shl,
            W::I32Or,
            W::Call(virtual_call(BUFFER, "setElem", "(II)V", l)?),
        ]);
    } else {
        c.extend([W::LocalGet(shift), W::I32ShrU, W::LocalGet(mask), W::I32And]);
    }
    Ok(vec![INT; 5])
}

pub(super) fn pixel<R: Read + Seek>(
    ty: Samples,
    write: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let desc = match (ty, write) {
        (Samples::Int, false) => "(IIII[ILjava/awt/image/DataBuffer;)[I",
        (Samples::Float, false) => "(IIII[FLjava/awt/image/DataBuffer;)[F",
        (Samples::Double, false) => "(IIII[DLjava/awt/image/DataBuffer;)[D",
        (Samples::Int, true) => "(IIII[ILjava/awt/image/DataBuffer;)V",
        (Samples::Float, true) => "(IIII[FLjava/awt/image/DataBuffer;)V",
        (Samples::Double, true) => "(IIII[DLjava/awt/image/DataBuffer;)V",
    };
    c.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Const(1),
        W::LocalGet(3),
        W::LocalGet(4),
        W::Call(virtual_call(
            MODEL,
            if write { "setPixels" } else { "getPixels" },
            desc,
            l,
        )?),
    ]);
    Ok(vec![])
}
