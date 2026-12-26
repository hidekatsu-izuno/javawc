//! Convert transfer elements from the models used by the predefined images.

use super::*;

pub(super) mod encode;

const INPUT: u32 = 1;
const KIND: u32 = 2;
const COLOR: u32 = 3;
const ALPHA: u32 = 4;
const LENGTH: u32 = 5;
const ELEMENT: u32 = 6;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Transfer {
    Int,
    Short,
    Byte,
    Rgb,
    Rgba,
    GrayAlpha8,
    GrayAlpha16,
    Rgb16,
    Rgba16,
}

impl Transfer {
    fn of(format: Format) -> Self {
        match (format.transfer, format.class, format.components()) {
            (3, _, _) => Self::Int,
            (0, ComponentColorModel, 2) => Self::GrayAlpha8,
            (1, ComponentColorModel, 2) => Self::GrayAlpha16,
            (1, ComponentColorModel, 3) => Self::Rgb16,
            (1, ComponentColorModel, 4) => Self::Rgba16,
            (1, _, _) => Self::Short,
            (_, ComponentColorModel, 3) => Self::Rgb,
            (_, ComponentColorModel, 4) => Self::Rgba,
            _ => Self::Byte,
        }
    }

    fn descriptor(self) -> &'static str {
        match self {
            Self::Int => "[I",
            Self::Short | Self::GrayAlpha16 | Self::Rgb16 | Self::Rgba16 => "[S",
            _ => "[B",
        }
    }

    fn channels(self) -> &'static [(i32, i32)] {
        match self {
            Self::GrayAlpha8 | Self::GrayAlpha16 => &[(0, 0), (1, 16)],
            Self::Rgb | Self::Rgb16 => &[(0, 16), (1, 8), (2, 0)],
            Self::Rgba | Self::Rgba16 => &[(3, 24), (0, 16), (1, 8), (2, 0)],
            _ => &[(0, 0)],
        }
    }
}

pub(super) fn rgb<R: Read + Seek>(
    class: u32,
    object: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    read(class, FORMAT, code);
    code.push(W::LocalSet(KIND));
    if object {
        let id = linker
            .classes
            .load_builtin(Builtin::Desktop(IndexColorModel));
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(id)),
            W::If(BlockType::Empty),
        ]);
        read(id, indexed::DEPTH, code);
        code.push(W::If(BlockType::Empty));
        crate::wasm::bytecode::documents::nonnull(INPUT, linker, code);
        read(id, indexed::TRANSFER, code);
        code.push(W::If(BlockType::Empty));
        for desc in ["[S", "[B"] {
            let array = linker.classes.load(desc)?;
            code.push(W::LocalGet(INPUT));
            linker.checked_cast(array, INPUT, code);
            code.extend([
                W::RefCastNonNull(HeapType::Concrete(array)),
                W::ArrayLen,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            crate::wasm::bytecode::documents::throw(
                Builtin::ArrayIndexOutOfBoundsException,
                linker,
                code,
            );
            code.extend([
                W::End,
                W::LocalGet(0),
                W::LocalGet(INPUT),
                W::RefCastNonNull(HeapType::Concrete(array)),
                W::I32Const(0),
                W::ArrayGetU(array),
                W::Call(virtual_call(
                    Builtin::Desktop(IndexColorModel),
                    "getRGB",
                    "(I)I",
                    linker,
                )?),
                W::Return,
                if desc == "[S" { W::Else } else { W::End },
            ]);
        }
        code.extend([W::End, W::End]);
        transfer_value(linker, code)?;
    } else {
        code.extend([
            W::LocalGet(KIND),
            W::I32Const(BYTE_BGR),
            W::I32GeU,
            W::LocalGet(KIND),
            W::I32Const(BYTE_ABGR_PRE),
            W::I32LeU,
            W::I32And,
            W::LocalGet(KIND),
            W::I32Const(gray::GRAY_ALPHA8),
            W::I32Sub,
            W::I32Const(2),
            W::I32LtU,
            W::I32Or,
            W::LocalGet(KIND),
            W::I32Const(storage::GRAY_AUX8), W::I32Sub, W::I32Const(6), W::I32LtU, W::I32Or,
            W::LocalGet(KIND),
            W::I32Const(crate::wasm::archive_runtime::image_storage::CMYK8),
            W::I32Eq,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            literal("More than one component per pixel", linker),
            code,
        );
        code.extend([W::End, W::LocalGet(INPUT)]);
    }

    // Packed color models use only the bits exposed by their masks. Gray and
    // indexed models likewise ignore bits above their supported sample size.
    let masks = FORMATS.map(|format| match (format.class, format.size) {
        (ComponentColorModel, 8) | (IndexColorModel, 8) => 255,
        (ComponentColorModel, 16) if !format.has_alpha() => 65_535,
        (IndexColorModel, bits) => (1 << bits) - 1,
        _ => -1,
    });
    raster::by_kind(
        KIND,
        BlockType::Result(ValType::I32),
        masks,
        code,
        raster::emit_number,
    );
    code.extend([W::I32And, W::LocalSet(COLOR)]);
    components(
        FormatField {
            class,
            index: FORMAT,
        },
        COLOR,
        ALPHA,
        false,
        conversions(class, false, linker)?,
        code,
    );
    Ok(vec![ValType::I32; if object { 5 } else { 3 }])
}

fn transfer_value<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([W::LocalGet(INPUT), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NullPointerException),
    ));
    code.push(W::End);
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
        let mut body = vec![W::LocalGet(INPUT)];
        linker.checked_cast(array, INPUT, &mut body);
        body.extend([
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::ArrayLen,
            W::LocalSet(LENGTH),
        ]);
        for (channel, (index, shift)) in transfer.channels().iter().copied().enumerate() {
            body.extend([
                W::I32Const(index),
                W::LocalTee(ELEMENT),
                W::LocalGet(LENGTH),
                W::I32GeU,
                W::If(BlockType::Empty),
            ]);
            throw_array_index(ELEMENT, LENGTH, linker, &mut body)?;
            body.extend([
                W::End,
                W::LocalGet(INPUT),
                W::RefCastNonNull(HeapType::Concrete(array)),
                W::LocalGet(ELEMENT),
                if transfer == Transfer::Int {
                    W::ArrayGet(array)
                } else {
                    W::ArrayGetU(array)
                },
            ]);
            if matches!(transfer, Transfer::Rgb16 | Transfer::Rgba16) {
                body.extend([W::I32Const(128), W::I32Add, W::I32Const(257), W::I32DivU]);
            }
            if shift > 0 {
                body.extend([W::I32Const(shift), W::I32Shl]);
            }
            if channel != 0 {
                body.push(W::I32Or);
            }
        }
        cases.push((transfer, body));
    }
    raster::by_kind(
        KIND,
        BlockType::Result(ValType::I32),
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
    Ok(())
}
