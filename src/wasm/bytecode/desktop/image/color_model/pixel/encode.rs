//! Convert ARGB colors to transfer arrays, reusing caller arrays when supplied.

use super::*;

const RGB: u32 = 1;
const OUTPUT: u32 = 2;
const KIND: u32 = 3;
const RAW: u32 = 4;
const ALPHA: u32 = 5;
const LENGTH: u32 = 6;
const ELEMENT: u32 = 7;

pub(in crate::wasm::bytecode::desktop::image::color_model) fn emit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    read(class, FORMAT, code);
    code.push(W::LocalSet(KIND));
    components(
        FormatField {
            class,
            index: FORMAT,
        },
        RGB,
        ALPHA,
        true,
        conversions(class, true, linker)?,
        code,
    );
    code.push(W::LocalSet(RAW));

    let mut cases = Vec::new();
    for transfer in [
        Transfer::Int,
        Transfer::Short,
        Transfer::Byte,
        Transfer::Rgb,
        Transfer::Rgba,
        Transfer::GrayAlpha8,
        Transfer::GrayAlpha16,
        Transfer::Rgb16,
        Transfer::Rgba16,
    ] {
        let array = linker.classes.load(transfer.descriptor())?;
        let shifts: &[i32] = match transfer {
            Transfer::GrayAlpha8 | Transfer::GrayAlpha16 => &[0, 16],
            Transfer::Rgb | Transfer::Rgb16 => &[16, 8, 0],
            Transfer::Rgba | Transfer::Rgba16 => &[16, 8, 0, 24],
            _ => &[0],
        };
        let mut body = vec![
            W::LocalGet(OUTPUT),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(shifts.len() as i32),
            W::ArrayNewDefault(array),
            W::LocalSet(OUTPUT),
            W::End,
            W::LocalGet(OUTPUT),
        ];
        linker.checked_cast(array, OUTPUT, &mut body);
        body.extend([
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::ArrayLen,
            W::LocalSet(LENGTH),
        ]);
        for (index, shift) in shifts.iter().copied().enumerate() {
            body.extend([
                W::I32Const(index as i32),
                W::LocalTee(ELEMENT),
                W::LocalGet(LENGTH),
                W::I32GeU,
                W::If(BlockType::Empty),
            ]);
            throw_array_index(ELEMENT, LENGTH, linker, &mut body)?;
            body.extend([
                W::End,
                W::LocalGet(OUTPUT),
                W::RefCastNonNull(HeapType::Concrete(array)),
                W::LocalGet(ELEMENT),
                W::LocalGet(RAW),
            ]);
            if shift > 0 {
                body.extend([W::I32Const(shift), W::I32ShrU]);
            }
            if matches!(transfer, Transfer::Rgb16 | Transfer::Rgba16) {
                body.extend([W::I32Const(255), W::I32And, W::I32Const(257), W::I32Mul]);
            }
            body.push(W::ArraySet(array));
        }
        cases.push((transfer, body));
    }
    if class
        == linker
            .classes
            .load_builtin(Builtin::Desktop(IndexColorModel))
    {
        read(class, indexed::TRANSFER, code);
        code.push(W::If(BlockType::Empty));
        code.extend(
            cases
                .iter()
                .find(|(t, _)| *t == Transfer::Short)
                .unwrap()
                .1
                .iter()
                .cloned(),
        );
        code.push(W::Else);
    }
    raster::by_kind(
        KIND,
        BlockType::Empty,
        FORMATS.map(Transfer::of),
        code,
        |transfer, code| {
            code.extend(
                cases
                    .iter()
                    .find(|(kind, _)| *kind == transfer)
                    .unwrap()
                    .1
                    .iter()
                    .cloned(),
            );
        },
    );
    if class
        == linker
            .classes
            .load_builtin(Builtin::Desktop(IndexColorModel))
    {
        code.push(W::End);
    }
    code.push(W::LocalGet(OUTPUT));
    Ok(vec![ValType::I32; 5])
}
