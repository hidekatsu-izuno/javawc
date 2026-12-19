//! Color-model metadata for the predefined BufferedImage formats.

use super::*;

mod element;
pub(in crate::wasm::bytecode::desktop) mod indexed;
mod pixel;

pub(super) const MODEL: u32 = 7;
const FORMAT: u32 = 0;
const MODEL_RESULT: &str = "()Ljava/awt/image/ColorModel;";

#[derive(Clone, Copy, PartialEq)]
struct Format {
    cmyk: bool,
    class: Class,
    size: i32,
    transfer: i32,
    sizes: &'static [i32],
    masks: [i32; 4],
    premultiplied: bool,
}

impl Format {
    const fn direct(
        size: i32,
        transfer: i32,
        sizes: &'static [i32],
        masks: [i32; 4],
        premultiplied: bool,
    ) -> Self {
        Self {
            cmyk: false,
            class: DirectColorModel,
            size,
            transfer,
            sizes,
            masks,
            premultiplied,
        }
    }

    const fn other(
        class: Class,
        size: i32,
        transfer: i32,
        sizes: &'static [i32],
        premultiplied: bool,
    ) -> Self {
        Self {
            cmyk: false,
            class,
            size,
            transfer,
            sizes,
            masks: [0; 4],
            premultiplied,
        }
    }

    fn components(self) -> i32 {
        self.sizes.len() as i32
    }

    fn has_alpha(self) -> bool {
        !self.cmyk && matches!(self.sizes.len(), 2 | 4)
    }
}

const RGB: &[i32] = &[8, 8, 8];
const RGBA: &[i32] = &[8, 8, 8, 8];
const RGB_MASKS: [i32; 4] = [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0];
const RGBA_MASKS: [i32; 4] = [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000u32 as i32];

const FORMATS: [Format; 19] = [
    Format::direct(24, 3, RGB, RGB_MASKS, false),
    Format::direct(32, 3, RGBA, RGBA_MASKS, false),
    Format::direct(32, 3, RGBA, RGBA_MASKS, true),
    Format::direct(24, 3, RGB, [0xff, 0xff00, 0xff0000, 0], false),
    Format::other(ComponentColorModel, 24, 0, RGB, false),
    Format::other(ComponentColorModel, 32, 0, RGBA, false),
    Format::other(ComponentColorModel, 32, 0, RGBA, true),
    Format::direct(16, 1, &[5, 6, 5], [0xf800, 0x07e0, 0x001f, 0], false),
    Format::direct(15, 1, &[5, 5, 5], [0x7c00, 0x03e0, 0x001f, 0], false),
    Format::other(ComponentColorModel, 8, 0, &[8], false),
    Format::other(ComponentColorModel, 16, 1, &[16], false),
    Format::other(IndexColorModel, 1, 0, RGB, false),
    Format::other(IndexColorModel, 8, 0, RGB, false),
    Format::other(IndexColorModel, 2, 0, RGB, false),
    Format::other(IndexColorModel, 4, 0, RGB, false),
    Format::other(ComponentColorModel, 16, 0, &[8, 8], false),
    Format::other(ComponentColorModel, 32, 1, &[16, 16], false),
    Format::other(IndexColorModel, 8, 0, RGB, false),
    Format {
        cmyk: true,
        ..Format::other(ComponentColorModel, 32, 0, RGBA, false)
    },
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Model,
    Default,
    Alpha,
    Premultiplied,
    Transparency,
    Transfer,
    Size,
    Components(bool),
    ComponentSizes(bool),
    Mask(Option<usize>),
    Masks,
    MapSize,
    TransparentPixel,
    Valid(bool),
    Palette(Option<i32>),
    Channel(i32, bool),
    Rgb(bool),
    Space,
    Element,
    Elements,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::desktop) fn] class, name, descriptor => Self;
        (BufferedImage, "getColorModel", MODEL_RESULT) => Self::Model,
        (RenderedImage, "getColorModel", MODEL_RESULT) => Self::Model,
        (ColorModel, "getRGBdefault", MODEL_RESULT) => Self::Default,
        (ColorModel, "hasAlpha", "()Z") => Self::Alpha,
        (ColorModel, "isAlphaPremultiplied", "()Z") => Self::Premultiplied,
        (ColorModel | IndexColorModel, "getTransparency", "()I") => Self::Transparency,
        (ColorModel, "getTransferType", "()I") => Self::Transfer,
        (ColorModel, "getPixelSize", "()I") => Self::Size,
        (ColorModel, "getNumComponents", "()I") => Self::Components(false),
        (ColorModel, "getNumColorComponents", "()I") => Self::Components(true),
        (ColorModel | IndexColorModel, "getComponentSize", "()[I") => Self::ComponentSizes(false),
        (ColorModel, "getComponentSize", "(I)I") => Self::ComponentSizes(true),
        (PackedColorModel, "getMask", "(I)I") => Self::Mask(None),
        (PackedColorModel, "getMasks", "()[I") => Self::Masks,
        (DirectColorModel, "getRedMask", "()I") => Self::Mask(Some(0)),
        (DirectColorModel, "getGreenMask", "()I") => Self::Mask(Some(1)),
        (DirectColorModel, "getBlueMask", "()I") => Self::Mask(Some(2)),
        (DirectColorModel, "getAlphaMask", "()I") => Self::Mask(Some(3)),
        (IndexColorModel, "getMapSize", "()I") => Self::MapSize,
        (IndexColorModel, "getTransparentPixel", "()I") => Self::TransparentPixel,
        (IndexColorModel, "isValid", "()Z") => Self::Valid(false),
        (IndexColorModel, "isValid", "(I)Z") => Self::Valid(true),
        (IndexColorModel, "getRGBs", "([I)V") => Self::Palette(None),
        (IndexColorModel, "getReds", "([B)V") => Self::Palette(Some(16)),
        (IndexColorModel, "getGreens", "([B)V") => Self::Palette(Some(8)),
        (IndexColorModel, "getBlues", "([B)V") => Self::Palette(Some(0)),
        (IndexColorModel, "getAlphas", "([B)V") => Self::Palette(Some(24)),
        (ColorModel | DirectColorModel | ComponentColorModel | IndexColorModel, "getRed", "(I)I") => Self::Channel(16, false),
        (ColorModel | DirectColorModel | ComponentColorModel | IndexColorModel, "getGreen", "(I)I") => Self::Channel(8, false),
        (ColorModel | DirectColorModel | ComponentColorModel | IndexColorModel, "getBlue", "(I)I") => Self::Channel(0, false),
        (ColorModel | DirectColorModel | ComponentColorModel | IndexColorModel, "getAlpha", "(I)I") => Self::Channel(24, false),
        (ColorModel | DirectColorModel | ComponentColorModel, "getRed", "(Ljava/lang/Object;)I") => Self::Channel(16, true),
        (ColorModel | DirectColorModel | ComponentColorModel, "getGreen", "(Ljava/lang/Object;)I") => Self::Channel(8, true),
        (ColorModel | DirectColorModel | ComponentColorModel, "getBlue", "(Ljava/lang/Object;)I") => Self::Channel(0, true),
        (ColorModel | DirectColorModel | ComponentColorModel, "getAlpha", "(Ljava/lang/Object;)I") => Self::Channel(24, true),
        (ColorModel | DirectColorModel | ComponentColorModel | IndexColorModel, "getRGB", "(I)I") => Self::Rgb(false),
        (ColorModel | DirectColorModel | ComponentColorModel, "getRGB", "(Ljava/lang/Object;)I") => Self::Rgb(true),
        (ColorModel, "getColorSpace", "()Ljava/awt/color/ColorSpace;") => Self::Space,
        (ColorModel | DirectColorModel | ComponentColorModel | IndexColorModel, "getDataElement", "([II)I") => Self::Element,
        (ColorModel | DirectColorModel | ComponentColorModel | IndexColorModel, "getDataElements", "(ILjava/lang/Object;)Ljava/lang/Object;") => Self::Elements,
    }

    pub(in crate::wasm::bytecode::desktop) fn access(self, class: Class) -> u16 {
        PUBLIC
            | match self {
                Self::Model if class == RenderedImage => ABSTRACT,
                Self::Default => STATIC,
                Self::Alpha
                | Self::Premultiplied
                | Self::Transfer
                | Self::Mask(_)
                | Self::Masks
                | Self::MapSize
                | Self::TransparentPixel
                | Self::Palette(_) => FINAL,
                Self::Channel(_, false) if class == ColorModel => ABSTRACT,
                Self::Rgb(false) | Self::Channel(_, false)
                    if matches!(class, DirectColorModel | IndexColorModel) =>
                {
                    FINAL
                }
                Self::Space => FINAL,
                Self::Elements if class == IndexColorModel => crate::java::classfile::SYNCHRONIZED,
                _ => 0,
            }
    }

    pub(in crate::wasm::bytecode::desktop) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if matches!(
            self,
            Self::Alpha
                | Self::Transparency
                | Self::Components(false)
                | Self::ComponentSizes(_)
                | Self::TransparentPixel
        ) {
            indexed::property(self, linker, code)?;
        }
        match self {
            Self::Model if owner == RenderedImage => code.push(W::Unreachable),
            Self::Model => {
                read(class, KIND, code);
                code.push(W::LocalSet(1));
                ensure_model(class, 1, linker, code);
                return Ok(vec![ValType::I32]);
            }
            Self::Default => default_model(linker, code),
            Self::Alpha => return Ok(property(class, |format| format.has_alpha() as i32, code)),
            Self::Premultiplied => {
                return Ok(property(class, |format| format.premultiplied as i32, code));
            }
            Self::Transparency => {
                return Ok(property(
                    class,
                    |format| if format.has_alpha() { 3 } else { 1 },
                    code,
                ));
            }
            Self::Transfer => return Ok(property(class, |format| format.transfer, code)),
            Self::Size => return Ok(property(class, |format| format.size, code)),
            Self::Components(false) => return Ok(property(class, Format::components, code)),
            Self::Components(true) => {
                return Ok(property(
                    class,
                    |format| format.components() - i32::from(format.has_alpha()),
                    code,
                ));
            }
            Self::ComponentSizes(false) => return list(class, false, linker, code),
            Self::ComponentSizes(true) => return indexed_value(class, false, linker, code),
            Self::Masks => return list(class, true, linker, code),
            Self::Mask(None) => return indexed_value(class, true, linker, code),
            Self::Mask(Some(index)) => {
                read(class, FORMAT, code);
                code.push(W::LocalSet(1));
                raster::by_kind(
                    1,
                    BlockType::Result(ValType::I32),
                    FORMATS.map(|format| format.masks[index]),
                    code,
                    raster::emit_number,
                );
                return Ok(vec![ValType::I32]);
            }
            Self::MapSize => map_size(class, code),
            Self::TransparentPixel => code.push(W::I32Const(-1)),
            Self::Valid(false) => code.push(W::I32Const(1)),
            Self::Valid(true) => {
                code.push(W::LocalGet(1));
                map_size(class, code);
                code.push(W::I32LtU);
            }
            Self::Palette(shift) => return palette_colors(class, shift, linker, code),
            Self::Channel(shift, object) => {
                let model = Builtin::Desktop(ColorModel);
                if shift == 24 && owner == ComponentColorModel {
                    code.extend([
                        W::LocalGet(0),
                        W::Call(virtual_call(model, "hasAlpha", "()Z", linker)?),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(255),
                        W::Return,
                        W::End,
                    ]);
                }
                let descriptor = if object {
                    "(Ljava/lang/Object;)I"
                } else {
                    "(I)I"
                };
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(model, "getRGB", descriptor, linker)?),
                    W::I32Const(shift),
                    W::I32ShrU,
                    W::I32Const(255),
                    W::I32And,
                ]);
            }
            Self::Rgb(object) => return pixel::rgb(class, object, linker, code),
            Self::Space => {
                let get_instance = static_call(
                    class,
                    color_space::SPACE,
                    "getInstance",
                    color_space::LOOKUP,
                    linker,
                )?;
                read(class, FORMAT, code);
                code.extend([
                    W::I32Const(crate::wasm::archive_runtime::image_storage::CMYK8),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                color_space::cmyk(linker, code);
                code.extend([
                    W::Return,
                    W::End,
                    W::I32Const(color_space::GRAY),
                    W::I32Const(color_space::SRGB),
                ]);
                read(class, FORMAT, code);
                code.extend([W::I32Const(gray::BYTE_GRAY), W::I32Eq]);
                read(class, FORMAT, code);
                code.extend([W::I32Const(gray::SHORT_GRAY), W::I32Eq, W::I32Or]);
                read(class, FORMAT, code);
                code.extend([
                    W::I32Const(gray::GRAY_ALPHA8),
                    W::I32Sub,
                    W::I32Const(2),
                    W::I32LtU,
                    W::I32Or,
                    W::Select,
                    W::Call(get_instance),
                ]);
            }
            Self::Element => return element::emit(class, owner, linker, code),
            Self::Elements if owner == ColorModel => exceptions::throw_new_with_message(
                linker.exception(Builtin::UnsupportedOperationException),
                literal("This method is not supported by this color model.", linker),
                code,
            ),
            Self::Elements => {
                let body = code.len();
                let locals = pixel::encode::emit(class, linker, code)?;
                return Ok(if owner == IndexColorModel {
                    crate::wasm::bytecode::documents::synchronize(
                        body,
                        3,
                        Some(PAYLOAD),
                        locals,
                        [W::LocalGet(0)],
                        linker,
                        code,
                    )
                } else {
                    locals
                });
            }
        }
        Ok(Vec::new())
    }
}

fn default_model<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let default = linker
        .object_constant(Builtin::Desktop(ColorModel), "defaultRGB")
        .index;
    let direct = linker.builtin_instance(Builtin::Desktop(DirectColorModel));
    code.extend([
        W::GlobalGet(default),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(PACKED_ARGB),
        W::StructNew(direct),
        W::GlobalSet(default),
        W::End,
        W::GlobalGet(default),
    ]);
}

pub(super) fn ensure_model<R: Read + Seek>(
    class: u32,
    kind: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    read(class, MODEL, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    let mut create = vec![
        W::LocalGet(kind),
        W::I32Const(PACKED_ARGB),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ];
    default_model(linker, &mut create);
    create.push(W::Else);
    raster::by_kind(
        kind,
        BlockType::Result(PAYLOAD),
        FORMATS.map(|format| format.class),
        &mut create,
        |class, code| {
            code.push(W::LocalGet(kind));
            if class == IndexColorModel {
                code.push(W::RefNull(crate::wasm::bytecode::link::NULL_REF));
            }
            code.push(W::StructNew(
                linker.builtin_instance(Builtin::Desktop(class)),
            ));
        },
    );
    create.push(W::End);
    write(class, MODEL, create, code);
    code.push(W::End);
    read(class, MODEL, code);
}

fn property(class: u32, property: fn(Format) -> i32, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    read(class, FORMAT, code);
    code.push(W::LocalSet(1));
    raster::by_kind(
        1,
        BlockType::Result(ValType::I32),
        FORMATS.map(property),
        code,
        raster::emit_number,
    );
    vec![ValType::I32]
}

fn values(format: Format, masks: bool) -> ([i32; 4], usize) {
    let size = format.sizes.len();
    let mut values = format.masks;
    if !masks {
        values[..size].copy_from_slice(format.sizes);
    }
    (values, size)
}

fn list<R: Read + Seek>(
    class: u32,
    masks: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[I")?;
    read(class, FORMAT, code);
    code.push(W::LocalSet(1));
    raster::by_kind(
        1,
        BlockType::Result(PAYLOAD),
        FORMATS.map(|format| values(format, masks)),
        code,
        |(values, size), code| {
            code.extend(values[..size].iter().copied().map(W::I32Const));
            code.push(W::ArrayNewFixed {
                array_type_index: array,
                array_size: size as u32,
            });
        },
    );
    Ok(vec![ValType::I32])
}

fn indexed_value<R: Read + Seek>(
    class: u32,
    masks: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const KIND: u32 = 2;
    const COUNT: u32 = 3;
    read(class, FORMAT, code);
    code.push(W::LocalSet(KIND));
    raster::by_kind(
        KIND,
        BlockType::Result(ValType::I32),
        FORMATS.map(Format::components),
        code,
        raster::emit_number,
    );
    code.extend([
        W::LocalTee(COUNT),
        W::LocalGet(1),
        W::I32LeU,
        W::If(BlockType::Empty),
    ]);
    throw_array_index(1, COUNT, linker, code)?;
    code.push(W::End);
    raster::by_kind(
        KIND,
        BlockType::Result(ValType::I32),
        FORMATS.map(|format| values(format, masks)),
        code,
        |(values, size), code| {
            for (index, value) in values[..size - 1].iter().enumerate() {
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(index as i32),
                    W::I32Eq,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(*value),
                    W::Else,
                ]);
            }
            code.push(W::I32Const(values[size - 1]));
            code.extend(std::iter::repeat_n(W::End, size - 1));
        },
    );
    Ok(vec![ValType::I32, ValType::I32])
}

fn map_size(class: u32, code: &mut Vec<W<'static>>) {
    indexed::map_size(class, code);
    for (kind, size) in [(palette::GRAY2, 4), (palette::GRAY4, 16)] {
        read(class, FORMAT, code);
        code.extend([
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(size),
            W::Else,
        ]);
    }
    code.extend([W::I32Const(2), W::I32Const(256)]);
    read(class, FORMAT, code);
    code.extend([
        W::I32Const(palette::BINARY),
        W::I32Eq,
        W::Select,
        W::End,
        W::End,
    ]);
    indexed::end_size(class, code);
}

fn palette_colors<R: Read + Seek>(
    class: u32,
    shift: Option<i32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ARRAY: u32 = 1;
    const INDEX: u32 = 2;
    const COUNT: u32 = 3;
    const LENGTH: u32 = 4;
    let array = linker
        .classes
        .load(if shift.is_some() { "[B" } else { "[I" })?;
    let decode = static_call(
        class,
        gray::CONVERSIONS,
        palette::READ,
        PALETTE_CONVERT,
        linker,
    )?;
    code.extend([W::LocalGet(ARRAY), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NullPointerException),
    ));
    code.extend([
        W::End,
        W::LocalGet(ARRAY),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::ArrayLen,
        W::LocalSet(LENGTH),
    ]);
    map_size(class, code);
    code.extend([
        W::LocalSet(COUNT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    throw_array_index(INDEX, LENGTH, linker, code)?;
    code.extend([
        W::End,
        W::LocalGet(ARRAY),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::LocalGet(INDEX),
        W::LocalGet(INDEX),
    ]);
    read(class, FORMAT, code);
    code.extend([W::LocalGet(0), W::Call(decode)]);
    if let Some(shift) = shift {
        // The byte array store keeps only the low eight bits.
        code.extend([W::I32Const(shift), W::I32ShrU]);
    }
    code.extend([
        W::ArraySet(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![ValType::I32; 3])
}
