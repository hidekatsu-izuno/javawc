//! Extend reader options for band selection and existing TIFF and BMP destinations.
//! The final two slots describe a translated destination raster.
use super::*;
use crate::wasm::archive_runtime::image_storage::BAND_OPTIONS;

pub(super) fn arguments<R: Read + Seek>(
    class: u32,
    param: u32,
    array: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<()> {
    let image = l.classes.load_builtin(IMAGE);
    let copy = || W::ArrayCopy {
        array_type_index_dst: array,
        array_type_index_src: array,
    };
    // Local 6 holds the original options, 4 the extended options, 5 the
    // destination backing array, and 12 a temporary band count.
    b.extend([
        W::LocalSet(6),
        W::RefNull(NULL_REF),
        W::LocalSet(5),
        W::Block(BlockType::Empty),
        W::LocalGet(2),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    // Packed BMP reads need the destination stride and base even without band selection.
    // TIFF copies the file's bands even with no explicit mapping. Preserve
    // extra channels (notably alpha) in a caller-supplied destination.
    field(class, 12, 0, b);
    b.extend([literal("tiff", l), W::Call(l.string_equals())]);
    field(class, 12, 0, b);
    b.extend([
        literal("bmp", l),
        W::Call(l.string_equals()),
        W::I32Or,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(3),
        W::RefIsNull,
        W::Else,
    ]);
    field(class, 12, 0, b);
    b.extend([literal("png", l), W::Call(l.string_equals())]);
    field(class, 12, 0, b);
    b.extend([
        literal("jpeg", l),
        W::Call(l.string_equals()),
        W::I32Or,
        W::I32Eqz,
        W::BrIf(1),
    ]);
    // Four-component JPEGs copy raw samples into the supplied raster
    // even without explicit band lists. Send its offset and stride.
    field(class, 12, 0, b);
    b.extend([
        literal("jpeg", l),
        W::Call(l.string_equals()),
        W::I32Eqz,
        W::LocalGet(3),
        W::RefIsNull,
        W::I32Or,
        W::End,
    ]);
    field(param, 5, 2, b);
    b.push(W::RefIsNull);
    field(param, 10, 2, b);
    b.extend([
        W::RefIsNull,
        W::I32And,
        W::I32And,
        W::BrIf(0),
        W::I32Const(BAND_OPTIONS as i32),
        W::ArrayNewDefault(array),
        W::LocalTee(4),
        cast(array),
        W::I32Const(0),
        W::LocalGet(6),
        cast(array),
        W::I32Const(0),
        W::I32Const(16),
        copy(),
    ]);
    // Distinguish the extended prefix from older abbreviated JPEG streams
    // whose table byte count occupies slot 14.
    field(class, 12, 0, b);
    b.extend([
        literal("jpeg", l),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
        W::LocalGet(4),
        cast(array),
        W::I32Const(14),
        W::I32Const(-1),
        W::ArraySet(array),
        W::End,
    ]);
    for (field_index, slot) in [(5, 16), (10, 21)] {
        field(param, field_index, 2, b);
        b.extend([
            W::LocalTee(6),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(4),
            cast(array),
            W::I32Const(slot),
            W::I32Const(-1),
            W::ArraySet(array),
            W::Else,
            W::LocalGet(6),
            cast(array),
            W::ArrayLen,
            W::LocalTee(12),
            W::I32Const(4),
            W::I32GtU,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IllegalArgumentException, l, b);
        b.extend([
            W::End,
            W::LocalGet(4),
            cast(array),
            W::I32Const(slot),
            W::LocalGet(12),
            W::ArraySet(array),
            W::LocalGet(4),
            cast(array),
            W::I32Const(slot + 1),
            W::LocalGet(6),
            cast(array),
            W::I32Const(0),
            W::LocalGet(12),
            copy(),
            W::End,
        ]);
    }
    b.extend([
        W::I32Const(0),
        W::LocalSet(12),
        W::LocalGet(4),
        W::LocalSet(6),
        W::LocalGet(3),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    for (field_index, slot) in [(4, 26), (5, 27)] {
        b.extend([W::LocalGet(4), cast(array), W::I32Const(slot)]);
        field(image, field_index, 3, b);
        b.push(W::ArraySet(array));
    }
    field(image, 3, 3, b);
    b.extend([W::LocalSet(5), W::End, W::LocalGet(6), cast(array)]);
    jpeg_options(false, 6, l, b)?;
    b.extend([
        W::LocalGet(5),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::Else,
        W::LocalGet(5),
        W::End,
        cast(array),
    ]);
    Ok(())
}
