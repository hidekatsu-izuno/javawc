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

    // Gray-alpha transfers have one entry per band, including ushort images.
    let mut cases = Vec::new();
    for (transfer, count) in [(0, 1), (0, 2), (0, 3), (0, 4), (1, 1), (1, 2), (3, 1)] {
        let (array, primitive) = match transfer {
            0 => (byte, "byte/boolean"),
            1 => (short, "short"),
            _ => (integer, "int"),
        };
        let mut body = Vec::new();
        prepare_array(array, primitive, count, set, linker, &mut body);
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
        FORMATS.map(|format| (format.transfer_type, format.elements)),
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
    Ok(vec![ValType::I32; 4])
}

fn prepare_array<R: Read + Seek>(
    array: u32,
    primitive: &str,
    count: i32,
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
        code.extend([
            W::I32Const(count),
            W::ArrayNewDefault(array),
            W::LocalSet(ARRAY),
        ]);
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
