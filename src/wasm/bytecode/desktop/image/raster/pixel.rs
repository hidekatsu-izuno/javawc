//! Primitive arrays of logical samples for individual pixels.

use super::*;

const ARRAY: u32 = 3;
const FORMAT: u32 = 4;
const COUNT: u32 = 5;
const LENGTH: u32 = 6;
const BAND: u32 = 7;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Samples {
    Int,
    Float,
    Double,
}

impl Samples {
    fn methods(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::Int => ("[I", "getSample", "(III)I", "(IIII)V"),
            Self::Float => ("[F", "getSampleFloat", "(III)F", "(IIIF)V"),
            Self::Double => ("[D", "getSampleDouble", "(III)D", "(IIID)V"),
        }
    }
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    representation: Samples,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (descriptor, getter, read_sample, write_sample) = representation.methods();
    let array = linker.classes.load(descriptor)?;
    let owner = Builtin::Desktop(if set { WritableRaster } else { Raster });
    let method = virtual_call(
        owner,
        if set { "setSample" } else { getter },
        if set { write_sample } else { read_sample },
        linker,
    )?;
    raster_offset(class, linker, code);
    code.push(W::Drop);
    read(class, KIND, code);
    code.push(W::LocalSet(FORMAT));
    by_kind(
        FORMAT,
        BlockType::Result(ValType::I32),
        FORMATS.map(band_count),
        code,
        emit_number,
    );
    code.extend([
        W::LocalSet(COUNT),
        W::LocalGet(ARRAY),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    if set {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::NullPointerException),
        ));
    } else {
        code.extend([
            W::LocalGet(COUNT),
            W::ArrayNewDefault(array),
            W::LocalSet(ARRAY),
        ]);
    }
    code.extend([
        W::End,
        W::LocalGet(ARRAY),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::ArrayLen,
        W::LocalSet(LENGTH),
    ]);
    if set {
        // A packed sample model computes one integer before writing it.
        code.extend([
            W::LocalGet(COUNT),
            W::I32Const(1),
            W::I32GtU,
            W::LocalGet(FORMAT),
            W::I32Const(BYTE_BGR),
            W::I32LtU,
            W::LocalGet(FORMAT),
            W::I32Const(BYTE_ABGR_PRE),
            W::I32GtU,
            W::I32Or,
            W::I32And,
            W::LocalGet(LENGTH),
            W::LocalGet(COUNT),
            W::I32LtU,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        throw_array_index(LENGTH, LENGTH, linker, code)?;
        code.push(W::End);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(BAND),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(BAND),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    throw_array_index(BAND, LENGTH, linker, code)?;
    code.push(W::End);
    let sample_args = [
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(BAND),
    ];
    let array_args = [
        W::LocalGet(ARRAY),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::LocalGet(BAND),
    ];
    if set {
        code.extend(sample_args);
        code.extend(array_args);
        code.extend([W::ArrayGet(array), W::Call(method)]);
    } else {
        code.extend(array_args);
        code.extend(sample_args);
        code.extend([W::Call(method), W::ArraySet(array)]);
    }
    code.extend([
        W::LocalGet(BAND),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(BAND),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if !set {
        code.push(W::LocalGet(ARRAY));
    }
    Ok(vec![ValType::I32; 4])
}
