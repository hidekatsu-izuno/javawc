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
    bands::count(class, FORMAT, false, linker, code);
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

// A region is ordered by scanline, pixel and finally logical band. Calling
// the scalar accessors preserves sample conversion and child translations.
pub(super) fn region<R: Read + Seek>(
    class: u32,
    samples: Samples,
    store: bool,
    single: bool,
    model: Option<Class>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::documents::{cast, throw};
    let (descriptor, getter, get, set) = samples.methods();
    let array = l.classes.load(descriptor)?;
    let sample = if model.is_some() {
        samples::method(samples, store, l)?
    } else if store {
        virtual_call(Builtin::Desktop(WritableRaster), "setSample", set, l)?
    } else {
        virtual_call(Builtin::Desktop(Raster), getter, get, l)?
    };
    let data = if single { 6 } else { 5 };
    let base = data + u32::from(model.is_some());
    let bands = base + 1;
    let size = base + 2;
    let pos = base + 3;
    let x = base + 4;
    let y = base + 5;
    let band = base + 6;
    if model.is_some() {
        samples::bounds(class, true, l, c);
    } else {
        // SampleModel methods operate in root coordinates. Optimized byte
        // raster int[] overloads validate the child rectangle instead.
        if matches!(samples, Samples::Int) {
            read(class, KIND, c);
            c.push(W::LocalSet(size));
            by_kind(
                size,
                BlockType::Result(ValType::I32),
                FORMATS.map(|f| {
                    i32::from(
                        f.view != ByteInterleavedRaster && (single || f.view != BytePackedRaster),
                    )
                }),
                c,
                emit_number,
            );
            c.push(W::If(BlockType::Empty));
        }
        // A subset model describes this view, not the parent's logical bands.
        // Keep the receiver (and its translated pixel base) for mapped regions.
        bands::mapping(class, l, c);
        c.extend([
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
        ]);
        read(class, PARENT, c);
        c.extend([W::RefIsNull, W::BrIf(1)]);
        for (slot, translation) in [(1, TRANSLATE_X), (2, TRANSLATE_Y)] {
            c.push(W::LocalGet(slot));
            read(class, translation, c);
            c.extend([W::I32Sub, W::LocalSet(slot)]);
        }
        read(class, PARENT, c);
        c.push(W::LocalSet(0));
        for (slot, translation) in [(1, TRANSLATE_X), (2, TRANSLATE_Y)] {
            c.push(W::LocalGet(slot));
            read(class, translation, c);
            c.extend([W::I32Add, W::LocalSet(slot)]);
        }
        c.extend([W::Br(0), W::End, W::End, W::End]);
        if matches!(samples, Samples::Int) {
            c.push(W::End);
        }
        region_bounds(class, l, c);
    }
    if single {
        c.push(W::I32Const(1));
    } else {
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Desktop(if model.is_some() { SampleModel } else { Raster }),
                "getNumBands",
                "()I",
                l,
            )?),
        ]);
    }
    c.extend([
        W::LocalSet(bands),
        W::LocalGet(3),
        W::LocalGet(4),
        W::I32Mul,
        W::LocalGet(bands),
        W::I32Mul,
        W::LocalSet(size),
        W::LocalGet(data),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    if store {
        throw(Builtin::NullPointerException, l, c);
    } else {
        c.extend([
            W::LocalGet(size),
            W::ArrayNewDefault(array),
            W::LocalSet(data),
        ]);
    }
    c.extend([
        W::End,
        W::LocalGet(data),
        cast(array),
        W::ArrayLen,
        W::LocalSet(size),
        W::LocalGet(3),
        W::I32Eqz,
        W::LocalGet(4),
        W::I32Eqz,
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(x),
        W::Loop(BlockType::Empty),
    ]);
    if store && !single && model == Some(SinglePixelPackedSampleModel) {
        // A short input array must not leave a partially written packed pixel.
        c.extend([
            W::LocalGet(size),
            W::LocalGet(pos),
            W::I32Sub,
            W::LocalGet(bands),
            W::I32LtU,
            W::If(BlockType::Empty),
        ]);
        throw_array_index(size, size, l, c)?;
        c.push(W::End);
    }
    c.extend([
        W::I32Const(0),
        W::LocalSet(band),
        W::Loop(BlockType::Empty),
        W::LocalGet(pos),
        W::LocalGet(size),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    throw_array_index(pos, size, l, c)?;
    c.push(W::End);
    let pixel_args = [
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(x),
        W::I32Add,
        W::LocalGet(2),
        W::LocalGet(y),
        W::I32Add,
        W::LocalGet(if single { 5 } else { band }),
    ];
    let array_args = [W::LocalGet(data), cast(array), W::LocalGet(pos)];
    if store {
        c.extend(pixel_args);
        c.extend(array_args);
        c.push(W::ArrayGet(array));
    } else {
        c.extend(array_args);
        c.extend(pixel_args);
    }
    if model.is_some() {
        c.push(W::LocalGet(data + 1));
    }
    c.push(W::Call(sample));
    if !store {
        c.push(W::ArraySet(array));
    }
    c.extend([
        W::LocalGet(pos),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(pos),
    ]);
    for (counter, limit) in [(band, bands), (x, 3), (y, 4)] {
        c.extend([
            W::LocalGet(counter),
            W::I32Const(1),
            W::I32Add,
            W::LocalTee(counter),
            W::LocalGet(limit),
            W::I32LtU,
            W::BrIf(0),
            W::End,
        ]);
    }
    c.push(W::End);
    if !store {
        c.push(W::LocalGet(data));
    }
    Ok(vec![ValType::I32; 6])
}
