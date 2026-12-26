//! Single-pixel transfer arrays for the built-in raster formats.

use super::*;

const ARRAY: u32 = 3;
const OFFSET: u32 = 4;
const IMAGE_KIND: u32 = 5;
const LENGTH: u32 = 6;
const ELEMENT: u32 = 7;
const SHIFTS: [i32; 4] = [16, 8, 0, 24];

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let byte = linker.classes.load("[B")?;
    let short = linker.classes.load("[S")?;
    let integer = linker.classes.load("[I")?;
    raster_offset(class, linker, code);
    code.push(W::LocalSet(OFFSET));
    read(class, KIND, code);
    code.push(W::LocalSet(IMAGE_KIND));

    // Component transfers follow logical band order. A packed subset
    // still transfers one complete packed integer or unsigned short.
    bands::mapping(class, linker, code);
    code.extend([W::RefIsNull, W::I32Eqz]);
    by_kind(
        IMAGE_KIND,
        BlockType::Result(ValType::I32),
        FORMATS.map(|f| i32::from(model::model_type(f) == PixelInterleavedSampleModel)),
        code,
        emit_number,
    );
    code.extend([W::I32And, W::LocalGet(IMAGE_KIND), W::I32Const(storage::RGB16),
        W::I32GeU, W::I32Or, W::If(BlockType::Empty)]);
    component_transfer(class, false, set, linker, code)?;
    code.extend([W::Return, W::End]);

    // Gray-alpha transfers have one entry per band, including ushort images.
    let mut cases = Vec::new();
    for (transfer, count) in [(0, 1), (0, 2), (0, 3), (0, 4), (1, 1), (1, 2), (3, 1)] {
        let (array, primitive) = match transfer {
            0 => (byte, "byte/boolean"),
            1 => (short, "short"),
            _ => (integer, "int"),
        };
        let mut body = Vec::new();
        prepare_array(array, primitive, W::I32Const(count), set, linker, &mut body);
        for index in 0..count {
            body.extend([
                W::I32Const(index),
                W::LocalTee(ELEMENT),
                W::LocalGet(LENGTH),
                W::I32GeU,
                W::If(BlockType::Empty),
            ]);
            throw_array_index(ELEMENT, LENGTH, linker, &mut body)?;
            body.push(W::End);
            if set {
                write_element(
                    class,
                    integer,
                    array,
                    transfer,
                    count,
                    index as usize,
                    &mut body,
                );
            } else {
                read_element(class, integer, array, count, index as usize, &mut body);
            }
        }
        body.push(W::LocalGet(ARRAY));
        cases.push(((transfer, count), body));
    }
    by_kind(
        IMAGE_KIND,
        BlockType::Result(PAYLOAD),
        // Wide RGB uses the component loop above rather than a packed word.
        FORMATS.map(|format| {
            let count = if format.transfer_type == 1 {
                format.elements.min(2)
            } else {
                format.elements
            };
            (format.transfer_type, count)
        }),
        code,
        |shape, code| {
            code.extend(
                cases
                    .iter()
                    .find(|(key, _)| *key == shape)
                    .unwrap()
                    .1
                    .iter()
                    .cloned(),
            );
        },
    );
    if set {
        code.push(W::Drop);
    }
    Ok(vec![ValType::I32; 5])
}

// Raster and SampleModel have the same first three arguments. For
// SampleModel local 4 is the caller's buffer instead of the pixel offset.
fn component_transfer<R: Read + Seek>(
    class: u32,
    model: bool,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let byte = linker.classes.load("[B")?;
    let short = linker.classes.load("[S")?;
    const COUNT: u32 = 8;
    bands::count(class, IMAGE_KIND, true, linker, code);
    code.push(W::LocalSet(COUNT));
    by_kind(
        IMAGE_KIND,
        BlockType::Result(ValType::I32),
        FORMATS.map(|f| i32::from(f.transfer_type == 1)),
        code,
        emit_number,
    );
    code.push(W::If(BlockType::Empty));
    let method = if model {
        samples::method(pixel::Samples::Int, set, linker)?
    } else if set {
        virtual_call(
            Builtin::Desktop(WritableRaster),
            "setSample",
            "(IIII)V",
            linker,
        )?
    } else {
        virtual_call(Builtin::Desktop(Raster), "getSample", "(III)I", linker)?
    };
    for (array, primitive) in [(short, "short"), (byte, "byte/boolean")] {
        prepare_array(array, primitive, W::LocalGet(COUNT), set, linker, code);
        code.extend([
            W::Loop(BlockType::Empty),
            W::LocalGet(ELEMENT),
            W::LocalGet(LENGTH),
            W::I32GeU,
            W::If(BlockType::Empty),
        ]);
        throw_array_index(ELEMENT, LENGTH, linker, code)?;
        code.push(W::End);
        if !set {
            transfer_array(array, code);
        }
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(ELEMENT),
        ]);
        if set {
            transfer_array(array, code);
            code.push(W::ArrayGetU(array));
        }
        if model {
            code.push(W::LocalGet(4));
        }
        code.push(W::Call(method));
        if !set {
            code.push(W::ArraySet(array));
        }
        code.extend([
            W::LocalGet(ELEMENT),
            W::I32Const(1),
            W::I32Add,
            W::LocalTee(ELEMENT),
            W::LocalGet(COUNT),
            W::I32LtU,
            W::BrIf(0),
            W::End,
        ]);
        code.push(if array == short { W::Else } else { W::End });
    }
    if !set {
        code.push(W::LocalGet(ARRAY));
    }
    Ok(())
}

pub(super) fn model_pixel<R: Read + Seek>(
    owner: Class,
    class: u32,
    set: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if owner != SinglePixelPackedSampleModel {
        banded::explicit(class, c);
        banded::transfer(class, set, l, c)?;
        c.extend([W::Return, W::End]);
    }
    const BUFFER: u32 = 4;
    samples::bounds(class, false, l, c);
    read(class, KIND, c);
    c.push(W::LocalSet(IMAGE_KIND));
    if owner != SinglePixelPackedSampleModel {
        // A multi-pixel packed model transfers one unpacked sample.
        component_transfer(class, true, set, l, c)?;
        return Ok(vec![ValType::I32; 4]);
    }
    // A single-pixel packed model transfers the entire underlying element,
    // including bits outside the selected bands.
    let storage = Builtin::Desktop(DataBuffer);
    crate::wasm::bytecode::documents::nonnull(BUFFER, l, c);
    c.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Desktop(owner),
            "getOffset",
            "(II)I",
            l,
        )?),
        W::LocalSet(ELEMENT),
    ]);
    let transfer = virtual_call(Builtin::Desktop(SampleModel), "getTransferType", "()I", l)?;
    for (ty, name, primitive) in [
        (3, "[I", "int"),
        (1, "[S", "short"),
        (0, "[B", "byte/boolean"),
    ] {
        c.extend([
            W::LocalGet(0),
            W::Call(transfer),
            W::I32Const(ty),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        let array = l.classes.load(name)?;
        prepare_array(array, primitive, W::I32Const(1), set, l, c);
        c.extend([W::LocalGet(LENGTH), W::I32Eqz, W::If(BlockType::Empty)]);
        throw_array_index(LENGTH, LENGTH, l, c)?;
        c.push(W::End);
        let target = [W::LocalGet(BUFFER), W::LocalGet(ELEMENT)];
        let cell = [
            W::LocalGet(ARRAY),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::I32Const(0),
        ];
        if set {
            c.extend(target);
            c.extend(cell);
            c.push(if name == "[I" {
                W::ArrayGet(array)
            } else {
                W::ArrayGetU(array)
            });
            c.push(W::Call(virtual_call(storage, "setElem", "(II)V", l)?));
        } else {
            c.extend(cell);
            c.extend(target);
            c.extend([
                W::Call(virtual_call(storage, "getElem", "(I)I", l)?),
                W::ArraySet(array),
            ]);
        }
        c.push(W::End);
    }
    if !set {
        c.push(W::LocalGet(ARRAY));
    }
    Ok(vec![ValType::I32; 3])
}

fn prepare_array<R: Read + Seek>(
    array: u32,
    primitive: &str,
    count: W<'static>,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(ARRAY), W::RefIsNull, W::If(BlockType::Empty)]);
    if set {
        let error = linker.exception(Builtin::NullPointerException);
        let release = linker.classes.target_release();
        if release >= 17 {
            let argument = if release >= 25 { "inData" } else { "<local4>" };
            let message =
                format!("Cannot load from {primitive} array because \"{argument}\" is null");
            exceptions::throw_new_with_message(error, literal(&message, linker), code);
        } else {
            code.extend(exceptions::throw_new(error));
        }
    } else {
        code.extend([count, W::ArrayNewDefault(array), W::LocalSet(ARRAY)]);
    }
    code.extend([W::End, W::LocalGet(ARRAY)]);
    linker.checked_cast(array, ARRAY, code);
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::ArrayLen,
        W::LocalSet(LENGTH),
    ]);
}

fn pixel_storage(class: u32, storage: u32, code: &mut Vec<W<'static>>) {
    read(class, PIXELS, code);
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(storage)),
        W::LocalGet(OFFSET),
    ]);
}

fn transfer_array(array: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(ARRAY),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::LocalGet(ELEMENT),
    ]);
}

fn shift(count: i32, index: usize) -> i32 {
    if count == 2 {
        16 * index as i32
    } else {
        SHIFTS[index]
    }
}

fn read_element(
    class: u32,
    storage: u32,
    array: u32,
    count: i32,
    index: usize,
    code: &mut Vec<W<'static>>,
) {
    transfer_array(array, code);
    pixel_storage(class, storage, code);
    code.push(W::ArrayGet(storage));
    if count > 1 {
        code.extend([W::I32Const(shift(count, index)), W::I32ShrU]);
    }
    code.push(W::ArraySet(array));
}

fn write_element(
    class: u32,
    storage: u32,
    array: u32,
    transfer: i32,
    count: i32,
    index: usize,
    code: &mut Vec<W<'static>>,
) {
    pixel_storage(class, storage, code);
    if count > 1 {
        pixel_storage(class, storage, code);
        code.extend([
            W::ArrayGet(storage),
            W::I32Const(!((if transfer == 1 { 65535 } else { 255 }) << shift(count, index))),
            W::I32And,
        ]);
    }
    transfer_array(array, code);
    code.push(if transfer == 3 {
        W::ArrayGet(array)
    } else {
        W::ArrayGetU(array)
    });
    if count > 1 {
        code.extend([W::I32Const(shift(count, index)), W::I32Shl, W::I32Or]);
    } else if transfer == 0 {
        by_kind(
            IMAGE_KIND,
            BlockType::Result(ValType::I32),
            FORMATS.map(|format| (1 << format.bands[0].1.min(8)) - 1),
            code,
            emit_number,
        );
        code.push(W::I32And);
    }
    code.push(W::ArraySet(storage));
}

// Transfer arrays use the raster's physical element type, which differs
// from the logical samples of getPixels for packed color models.
pub(super) fn region<R: Read + Seek>(
    class: u32,
    set: bool,
    model: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::documents::{cast, nonnull, throw};
    const VALUES: u32 = 5;
    const BUFFER: u32 = 6;
    let cell_slot = if model { 13 } else { 6 };
    const KIND_LOCAL: u32 = 7;
    const COUNT: u32 = 8;
    const LIMIT: u32 = 9;
    const POS: u32 = 10;
    const X: u32 = 11;
    const Y: u32 = 12;
    let op = if model {
        samples::bounds(class, true, l, c);
        let (name, descriptor) = if set {
            (
                "setDataElements",
                "(IILjava/lang/Object;Ljava/awt/image/DataBuffer;)V",
            )
        } else {
            (
                "getDataElements",
                "(IILjava/lang/Object;Ljava/awt/image/DataBuffer;)Ljava/lang/Object;",
            )
        };
        virtual_call(Builtin::Desktop(SampleModel), name, descriptor, l)?
    } else {
        region_bounds(class, l, c);
        if set {
            virtual_call(
                Builtin::Desktop(WritableRaster),
                "setDataElements",
                "(IILjava/lang/Object;)V",
                l,
            )?
        } else {
            virtual_call(
                Builtin::Desktop(Raster),
                "getDataElements",
                "(IILjava/lang/Object;)Ljava/lang/Object;",
                l,
            )?
        }
    };
    let receiver = Builtin::Desktop(if model { SampleModel } else { Raster });
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(receiver, "getTransferType", "()I", l)?),
        W::LocalSet(KIND_LOCAL),
        W::LocalGet(0),
        W::Call(virtual_call(receiver, "getNumDataElements", "()I", l)?),
        W::LocalSet(COUNT),
    ]);
    for (ty, name) in ["[B", "[S", "[S", "[I", "[F", "[D"].into_iter().enumerate() {
        if !model && matches!(ty, 2 | 4 | 5) {
            continue;
        }
        let array = l.classes.load(name)?;
        let mut body = Vec::new();
        let b = &mut body;
        if set {
            nonnull(VALUES, l, b);
        } else {
            b.extend([
                W::LocalGet(VALUES),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::LocalGet(3),
                W::LocalGet(4),
                W::I32Mul,
                W::LocalGet(COUNT),
                W::I32Mul,
                W::ArrayNewDefault(array),
                W::LocalSet(VALUES),
                W::End,
            ]);
        }
        b.push(W::LocalGet(VALUES));
        l.checked_cast(array, VALUES, b);
        b.extend([
            cast(array),
            W::ArrayLen,
            W::LocalSet(LIMIT),
            W::LocalGet(COUNT),
            W::ArrayNewDefault(array),
            W::LocalSet(cell_slot),
            W::Block(BlockType::Empty),
            W::LocalGet(3),
            W::I32Eqz,
            W::BrIf(0),
            W::LocalGet(4),
            W::I32Eqz,
            W::BrIf(0),
            W::Loop(BlockType::Empty),
            W::I32Const(0),
            W::LocalSet(X),
            W::Loop(BlockType::Empty),
            W::LocalGet(LIMIT),
            W::LocalGet(POS),
            W::I32Sub,
            W::LocalGet(COUNT),
            W::I32LtU,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::ArrayIndexOutOfBoundsException, l, b);
        b.push(W::End);
        let mut args = vec![
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(X),
            W::I32Add,
            W::LocalGet(2),
            W::LocalGet(Y),
            W::I32Add,
            W::LocalGet(cell_slot),
        ];
        if model {
            args.push(W::LocalGet(BUFFER));
        }
        args.push(W::Call(op));
        let transfer = [W::LocalGet(VALUES), cast(array), W::LocalGet(POS)];
        let cell = [W::LocalGet(cell_slot), cast(array), W::I32Const(0)];
        let copy = [
            W::LocalGet(COUNT),
            W::ArrayCopy {
                array_type_index_src: array,
                array_type_index_dst: array,
            },
        ];
        if set {
            b.extend(cell);
            b.extend(transfer);
            b.extend(copy);
            b.extend(args);
        } else {
            b.extend(args);
            b.push(W::LocalSet(cell_slot));
            b.extend(transfer);
            b.extend(cell);
            b.extend(copy);
        }
        b.extend([
            W::LocalGet(POS),
            W::LocalGet(COUNT),
            W::I32Add,
            W::LocalSet(POS),
        ]);
        for (counter, limit) in [(X, 3), (Y, 4)] {
            b.extend([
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
        b.push(W::End);
        c.extend([
            W::LocalGet(KIND_LOCAL),
            W::I32Const(ty as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        c.extend(body);
        c.push(W::End);
    }
    if !set {
        c.push(W::LocalGet(VALUES));
    }
    let mut locals = vec![ValType::I32; 6];
    locals.insert(if model { 6 } else { 0 }, PAYLOAD);
    Ok(locals)
}
