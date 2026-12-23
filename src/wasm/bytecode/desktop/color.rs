//! sRGB colors and the predefined AWT color constants.

use super::*;
mod space;
use crate::wasm::archive_runtime::Import;
use crate::wasm::bytecode::{boxing::Primitive, documents::cast};

pub(in crate::wasm::bytecode) const CLASS: Builtin = Builtin::Desktop(Color);
pub(super) const FIELDS: &[ValType] = &[ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD, ValType::F32];
const VALUE: u32 = 0;
const COMPONENTS: u32 = 1;
const ALPHA: u32 = 4;

pub(in crate::wasm::bytecode) fn serial_slot(name: &str) -> Option<u32> {
    Some(match name {
        "value" => VALUE,
        "falpha" => ALPHA,
        "frgbvalue" => COMPONENTS,
        "fvalue" => space::NATIVE,
        "cs" => space::SPACE,
        _ => return None,
    })
}
const ARGB: &str = "()I";
const COLOR: &str = "()Ljava/awt/Color;";
const FLOATS: &str = "([F)[F";
const OPAQUE: i32 = 0xff00_0000u32 as i32;
const CHANNELS: [(i32, &str); 4] = [
    (16, "getRed"),
    (8, "getGreen"),
    (0, "getBlue"),
    (24, "getAlpha"),
];

pub(in crate::wasm::bytecode) const SYSTEM: Builtin = Builtin::Desktop(SystemColor);

// The headless palette is ordered by the public SystemColor indices.
// Several entries share an RGB value but each is a distinct singleton.
pub(in crate::wasm::bytecode) const SYSTEM_NAMES: &[&str] = &[
    "desktop",
    "activeCaption",
    "activeCaptionText",
    "activeCaptionBorder",
    "inactiveCaption",
    "inactiveCaptionText",
    "inactiveCaptionBorder",
    "window",
    "windowBorder",
    "windowText",
    "menu",
    "menuText",
    "text",
    "textText",
    "textHighlight",
    "textHighlightText",
    "textInactiveText",
    "control",
    "controlText",
    "controlHighlight",
    "controlLtHighlight",
    "controlShadow",
    "controlDkShadow",
    "scrollbar",
    "info",
    "infoText",
];

const SYSTEM_RGB: [i32; SYSTEM_NAMES.len()] = [
    0x00_5c5c, // desktop
    0x00_0080, // activeCaption
    0xff_ffff, // activeCaptionText
    0xc0_c0c0, // activeCaptionBorder
    0x80_8080, // inactiveCaption
    0xc0_c0c0, // inactiveCaptionText
    0xc0_c0c0, // inactiveCaptionBorder
    0xff_ffff, // window
    0x00_0000, // windowBorder
    0x00_0000, // windowText
    0xc0_c0c0, // menu
    0x00_0000, // menuText
    0xc0_c0c0, // text
    0x00_0000, // textText
    0x00_0080, // textHighlight
    0xff_ffff, // textHighlightText
    0x80_8080, // textInactiveText
    0xc0_c0c0, // control
    0x00_0000, // controlText
    0xff_ffff, // controlHighlight
    0xe0_e0e0, // controlLtHighlight
    0x80_8080, // controlShadow
    0x00_0000, // controlDkShadow
    0xe0_e0e0, // scrollbar
    0xe0_e000, // info
    0x00_0000, // infoText
];

pub(in crate::wasm::bytecode) fn system_constant(
    index: usize,
    class: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::I32Const(SYSTEM_RGB[index] | OPAQUE),
        W::RefNull(super::super::link::NULL_REF),
        crate::wasm::bytecode::NIL,
        crate::wasm::bytecode::NIL,
        W::F32Const(0.0f32.into()),
        W::I32Const(index as i32),
        W::StructNew(class),
    ]);
}

pub(in crate::wasm::bytecode) const NAMES: &[&str] = &[
    "white",
    "WHITE",
    "lightGray",
    "LIGHT_GRAY",
    "gray",
    "GRAY",
    "darkGray",
    "DARK_GRAY",
    "black",
    "BLACK",
    "red",
    "RED",
    "pink",
    "PINK",
    "orange",
    "ORANGE",
    "yellow",
    "YELLOW",
    "green",
    "GREEN",
    "magenta",
    "MAGENTA",
    "cyan",
    "CYAN",
    "blue",
    "BLUE",
];

const RGB: [i32; 13] = [
    0xff_ffff, 0xc0_c0c0, 0x80_8080, 0x40_4040, 0, 0xff_0000, 0xff_afaf, 0xff_c800, 0xff_ff00,
    0x00_ff00, 0xff_00ff, 0x00_ffff, 0x00_00ff,
];

pub(in crate::wasm::bytecode) fn constant_name(name: &str) -> Option<&'static str> {
    NAMES
        .iter()
        .position(|&candidate| candidate == name)
        .map(|index| NAMES[index & !1])
}

pub(in crate::wasm::bytecode) fn constant(name: &str, class: u32, code: &mut Vec<W<'static>>) {
    let index = NAMES
        .iter()
        .position(|&candidate| candidate == name)
        .expect("AWT color constant");
    code.push(W::I32Const(RGB[index / 2] | OPAQUE));
    new_color(class, code);
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Packed(bool),
    Integers(bool),
    Floats(bool),
    Value,
    Channel(i32),
    Equals,
    Text,
    SystemText,
    SystemReplace,
    SystemResolve,
    Brightness(bool),
    Decode,
    Transparency,
    Components(bool),
    Native(bool, bool),
    FromSpace,
    FromHsb(bool),
    ToHsb,
    Property(u32),
    Space,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::desktop) fn] class, name, descriptor => Self;
        (Color, "<init>", "(I)V") => Self::Packed(false),
        (Color, "<init>", "(IZ)V") => Self::Packed(true),
        (Color, "<init>", "(III)V") => Self::Integers(false),
        (Color, "<init>", "(IIII)V") => Self::Integers(true),
        (Color, "<init>", "(FFF)V") => Self::Floats(false),
        (Color, "<init>", "(FFFF)V") => Self::Floats(true),
        (Color, "getRGB" | "hashCode", ARGB) => Self::Value,
        (Color, "getRed", ARGB) => Self::Channel(16),
        (Color, "getGreen", ARGB) => Self::Channel(8),
        (Color, "getBlue", ARGB) => Self::Channel(0),
        (Color, "getAlpha", ARGB) => Self::Channel(24),
        (Color, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Color, "toString", "()Ljava/lang/String;") => Self::Text,
        (SystemColor, "writeReplace", "()Ljava/lang/Object;") => Self::SystemReplace,
        (SystemColor, "readResolve", "()Ljava/lang/Object;") => Self::SystemResolve,
        (SystemColor, "toString", STRING) => Self::SystemText,
        (Color, "brighter", COLOR) => Self::Brightness(true),
        (Color, "darker", COLOR) => Self::Brightness(false),
        (Color, "decode", "(Ljava/lang/String;)Ljava/awt/Color;") => Self::Decode,
        (Color, "getTransparency", ARGB) => Self::Transparency,
        (Color, "getColor", "(Ljava/lang/String;)Ljava/awt/Color;") => Self::Property(0),
        (Color, "getColor", "(Ljava/lang/String;I)Ljava/awt/Color;") => Self::Property(1),
        (Color, "getColor", "(Ljava/lang/String;Ljava/awt/Color;)Ljava/awt/Color;") => Self::Property(2),
        (Color, "getHSBColor","(FFF)Ljava/awt/Color;") => Self::FromHsb(true),
        (Color, "HSBtoRGB","(FFF)I") => Self::FromHsb(false),
        (Color, "RGBtoHSB","(III[F)[F") => Self::ToHsb,
        (Color,"<init>","(Ljava/awt/color/ColorSpace;[FF)V") => Self::FromSpace,
        (Color, "getComponents" | "getColorComponents", FLOATS | "(Ljava/awt/color/ColorSpace;[F)[F") => Self::Native(descriptor!=FLOATS,name=="getComponents"),
        (Color, "getRGBComponents", FLOATS) => Self::Components(true),
        (Color, "getRGBColorComponents", FLOATS) => Self::Components(false),
        (Color, "getColorSpace", "()Ljava/awt/color/ColorSpace;") => Self::Space,
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::SystemReplace | Self::SystemResolve) {
            return crate::java::classfile::PRIVATE;
        }
        PUBLIC
            | if matches!(
                self,
                Self::Decode | Self::FromHsb(_) | Self::ToHsb | Self::Property(_)
            ) {
                STATIC
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Packed(with_alpha) => {
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::I32Const(OPAQUE),
                ]);
                if with_alpha {
                    code.extend([W::I32Const(0), W::LocalGet(2), W::I32Eqz, W::Select]);
                }
                code.extend([
                    W::I32Or,
                    W::StructSet {
                        struct_type_index: class,
                        field_index: VALUE,
                    },
                ]);
            }
            Self::Integers(alpha) => return construct(class, alpha, false, linker, code),
            Self::Floats(alpha) => return construct(class, alpha, true, linker, code),
            Self::Value => field(class, VALUE, code),
            Self::Channel(shift) => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(CLASS, "getRGB", ARGB, linker)?),
                ]);
                code.extend([W::I32Const(shift), W::I32ShrU, W::I32Const(255), W::I32And]);
            }
            Self::Equals => {
                let rgb = virtual_call(CLASS, "getRGB", ARGB, linker)?;
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(1),
                    W::Call(rgb),
                    W::LocalGet(0),
                    W::Call(rgb),
                    W::I32Eq,
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
            Self::Text => text(class, linker, code)?,
            Self::SystemReplace => {
                // SystemColor stores the palette index in Color.value on the wire.
                field(class, FIELDS.len() as u32, code);
                code.extend([
                    crate::wasm::bytecode::NIL,
                    crate::wasm::bytecode::NIL,
                    crate::wasm::bytecode::NIL,
                    W::F32Const(0.0f32.into()),
                    W::I32Const(0),
                    W::StructNew(class),
                ]);
            }
            Self::SystemResolve => {
                code.push(W::Call(linker.initialize(class)));
                for (index, name) in SYSTEM_NAMES.iter().enumerate() {
                    field(class, VALUE, code);
                    code.extend([
                        W::I32Const(index as i32),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::GlobalGet(linker.object_constant(SYSTEM, name).index),
                        W::Return,
                        W::End,
                    ]);
                }
                crate::wasm::bytecode::documents::throw(Builtin::ArrayIndexOutOfBoundsException, linker, code);
            }
            Self::SystemText => {
                code.push(literal("java.awt.SystemColor[i=", linker));
                field(class, FIELDS.len() as u32, code);
                code.extend([
                    W::Call(static_call(
                        class,
                        Builtin::String,
                        "valueOf",
                        "(I)Ljava/lang/String;",
                        linker,
                    )?),
                    literal("]", linker),
                    W::Call(linker.concatenate_strings(3)),
                ]);
            }
            Self::Brightness(brighter) => return brightness(class, brighter, linker, code),
            Self::Decode => {
                let integer = Builtin::Wrapper(Primitive::Int);
                let decode = static_call(
                    class,
                    integer,
                    "decode",
                    "(Ljava/lang/String;)Ljava/lang/Integer;",
                    linker,
                )?;
                let value = virtual_call(integer, "intValue", ARGB, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(decode),
                    W::Call(value),
                    W::I32Const(OPAQUE),
                    W::I32Or,
                ]);
                new_color(linker.builtin_instance(CLASS), code);
            }
            Self::Transparency => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(CLASS, "getAlpha", ARGB, linker)?),
                    W::LocalTee(1),
                    W::I32Const(255),
                    W::I32Eq,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(1),
                    W::Else,
                ]);
                code.extend([
                    W::I32Const(2),
                    W::I32Const(3),
                    W::LocalGet(1),
                    W::I32Eqz,
                    W::Select,
                    W::End,
                ]);
                return Ok(vec![ValType::I32]);
            }
            Self::Components(alpha) => return components(class, alpha, linker, code),
            Self::FromSpace => return space::construct(class, linker, code),
            Self::Native(convert, alpha) => {
                return space::components(class, convert, alpha, linker, code);
            }
            Self::Property(mode) => {
                use W::*;
                let int = Builtin::Wrapper(Primitive::Int);
                code.extend([
                    LocalGet(0),
                    Call(static_call(
                        class,
                        int,
                        "getInteger",
                        "(Ljava/lang/String;)Ljava/lang/Integer;",
                        linker,
                    )?),
                    LocalTee(0),
                    RefIsNull,
                    If(BlockType::Empty),
                ]);
                code.push(if mode == 0 {
                    crate::wasm::bytecode::NIL
                } else {
                    LocalGet(1)
                });
                if mode == 1 {
                    code.extend([I32Const(OPAQUE), I32Or]);
                    new_color(linker.builtin_instance(CLASS), code);
                }
                code.extend([
                    Return,
                    End,
                    LocalGet(0),
                    Call(virtual_call(int, "intValue", ARGB, linker)?),
                    I32Const(OPAQUE),
                    I32Or,
                ]);
                new_color(linker.builtin_instance(CLASS), code);
            }
            Self::FromHsb(object) => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(linker.import(Import::ColorFromHsb)),
                ]);
                if object {
                    new_color(linker.builtin_instance(CLASS), code);
                }
            }
            Self::ToHsb => {
                use W::*;
                let array = linker.classes.load("[F")?;
                code.extend([
                    LocalGet(3),
                    RefIsNull,
                    If(BlockType::Empty),
                    I32Const(3),
                    ArrayNewDefault(array),
                    LocalSet(3),
                    End,
                    LocalGet(0),
                    LocalGet(1),
                    LocalGet(2),
                    Call(linker.import(Import::ColorToHsb)),
                    LocalSet(6),
                    LocalSet(5),
                    LocalSet(4),
                ]);
                for i in 0..3 {
                    code.extend([
                        LocalGet(3),
                        cast(array),
                        ArrayLen,
                        I32Const(i),
                        I32LeU,
                        If(BlockType::Empty),
                    ]);
                    crate::wasm::bytecode::documents::throw(
                        Builtin::ArrayIndexOutOfBoundsException,
                        linker,
                        code,
                    );
                    code.extend([
                        End,
                        LocalGet(3),
                        cast(array),
                        I32Const(i),
                        LocalGet(4 + i as u32),
                        ArraySet(array),
                    ]);
                }
                code.push(LocalGet(3));
                return Ok(vec![ValType::F32; 3]);
            }
            Self::Space => {
                field(class, space::SPACE, code);
                code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                field(class, space::SPACE, code);
                code.extend([W::Return, W::End]);
                let get = static_call(
                    class,
                    color_space::SPACE,
                    "getInstance",
                    color_space::LOOKUP,
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(color_space::SRGB),
                    W::Call(get),
                    space::store(class, space::SPACE),
                ]);
                field(class, space::SPACE, code);
            }
        }
        Ok(Vec::new())
    }
}

fn field(class: u32, index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index: index,
        },
    ]);
}

fn new_color(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefNull(super::super::link::NULL_REF),
        crate::wasm::bytecode::NIL,
        crate::wasm::bytecode::NIL,
        W::F32Const(0.0f32.into()),
        W::StructNew(class),
    ]);
}

fn construct<R: Read + Seek>(
    class: u32,
    alpha: bool,
    floats: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let channels = if alpha { 4 } else { 3 };
    let first = channels + 1;
    let message = first + if floats { channels } else { 0 };
    let quantized = if floats { first } else { 1 };
    if floats {
        for index in 0..channels {
            code.extend([
                W::LocalGet(index + 1),
                W::F32Const(255.0f32.into()),
                W::F32Mul,
                W::F64PromoteF32,
                W::F64Const(0.5f64.into()),
                W::F64Add,
                W::I32TruncSatF64S,
                W::LocalSet(quantized + index),
            ]);
        }
    }
    check_range(channels, quantized, false, message, linker, code);
    if floats && !alpha {
        check_range(channels, 1, true, message, linker, code);
    }
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::I32Const(if alpha { 0 } else { OPAQUE }),
    ]);
    for (index, &(shift, _)) in CHANNELS[..channels as usize].iter().enumerate() {
        code.extend([
            W::LocalGet(quantized + index as u32),
            W::I32Const(shift),
            W::I32Shl,
            W::I32Or,
        ]);
    }
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: VALUE,
    });
    if floats {
        let array = linker.classes.load("[F")?;
        code.extend([W::LocalGet(0), cast(class)]);
        code.extend((1..=3).map(W::LocalGet));
        code.extend([
            W::ArrayNewFixed { array_type_index: array, array_size: 3 },
            space::store(class, COMPONENTS),
            W::LocalGet(0),
            cast(class),
        ]);
        // Float sRGB constructors share the RGB and native component arrays.
        field(class, COMPONENTS, code);
        code.extend([
            space::store(class, space::NATIVE),
            W::LocalGet(0),
            cast(class),
            if alpha { W::LocalGet(4) } else { W::F32Const(1.0f32.into()) },
            space::store(class, ALPHA),
        ]);
    }
    let mut locals = vec![ValType::I32; if floats { channels as usize } else { 0 }];
    locals.push(PAYLOAD);
    Ok(locals)
}

fn check_range<R: Read + Seek>(
    count: u32,
    first: u32,
    floats: bool,
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::RefNull(super::super::link::NULL_REF),
        W::LocalSet(message),
    ]);
    let append = linker.concatenate_strings(2);
    for (index, name) in [(3, " Alpha"), (0, " Red"), (1, " Green"), (2, " Blue")] {
        if index >= count {
            continue;
        }
        code.push(W::LocalGet(first + index));
        if floats {
            code.extend([
                W::F32Const(0.0f32.into()),
                W::F32Lt,
                W::LocalGet(first + index),
                W::F32Const(1.0f32.into()),
                W::F32Gt,
                W::I32Or,
            ]);
        } else {
            code.extend([W::I32Const(255), W::I32GtU]);
        }
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(message),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            literal("Color parameter outside of expected range:", linker),
            W::Else,
            W::LocalGet(message),
            W::End,
            literal(name, linker),
            W::Call(append),
            W::LocalSet(message),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(message),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(message),
        code,
    );
    code.push(W::End);
}

fn brightness<R: Read + Seek>(
    class: u32,
    brighter: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    for (index, &(_, name)) in CHANNELS.iter().enumerate() {
        let getter = virtual_call(CLASS, name, ARGB, linker)?;
        code.extend([
            W::LocalGet(0),
            W::Call(getter),
            W::LocalSet(index as u32 + 1),
        ]);
    }
    let (color, constructor) =
        super::super::collections::constructor(class, CLASS, "(IIII)V", linker)?;
    code.extend([W::StructNewDefault(color), W::LocalTee(5)]);
    if brighter {
        code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::I32Or,
            W::LocalGet(3),
            W::I32Or,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        for index in 1..=3 {
            code.extend([W::I32Const(3), W::LocalSet(index)]);
        }
        code.push(W::Else);
        for index in 1..=3 {
            code.extend([
                W::I32Const(3),
                W::LocalGet(index),
                W::LocalGet(index),
                W::I32Const(1),
                W::I32Sub,
                W::I32Const(2),
                W::I32LtU,
                W::Select,
                W::F64ConvertI32S,
                W::F64Const(0.7f64.into()),
                W::F64Div,
                W::I32TruncSatF64S,
                W::LocalTee(index),
                W::I32Const(255),
                W::LocalGet(index),
                W::I32Const(255),
                W::I32LeS,
                W::Select,
                W::LocalSet(index),
            ]);
        }
        code.push(W::End);
    } else {
        for index in 1..=3 {
            code.extend([
                W::LocalGet(index),
                W::F64ConvertI32S,
                W::F64Const(0.7f64.into()),
                W::F64Mul,
                W::I32TruncSatF64S,
                W::LocalTee(index),
                W::I32Const(0),
                W::LocalGet(index),
                W::I32Const(0),
                W::I32GeS,
                W::Select,
                W::LocalSet(index),
            ]);
        }
    }
    code.extend((1..=4).map(W::LocalGet));
    code.extend([W::Call(constructor), W::LocalGet(5)]);
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

fn text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let name = virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
    let number = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(linker.object_class_function()),
        W::Call(name),
    ]);
    for ((_, channel), prefix) in CHANNELS[..3].iter().zip(["[r=", ",g=", ",b="]) {
        code.extend([
            literal(prefix, linker),
            W::LocalGet(0),
            W::Call(virtual_call(CLASS, channel, ARGB, linker)?),
            W::Call(number),
        ]);
    }
    code.extend([literal("]", linker), W::Call(linker.concatenate_strings(8))]);
    Ok(())
}

fn components<R: Read + Seek>(
    class: u32,
    alpha: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[F")?;
    let count = if alpha { 4 } else { 3 };
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(count),
        W::ArrayNewDefault(array),
        W::LocalSet(1),
        W::End,
    ]);
    field(class, COMPONENTS, code);
    code.push(W::LocalSet(2));
    code.extend([W::LocalGet(1), cast(array), W::ArrayLen, W::LocalSet(3)]);
    for (index, &(_, accessor)) in CHANNELS[..count as usize].iter().enumerate() {
        code.extend([
            W::I32Const(index as i32),
            W::LocalTee(4),
            W::LocalGet(3),
            W::I32GeU,
            W::If(BlockType::Empty),
        ]);
        image::throw_array_index(4, 3, linker, code)?;
        code.extend([
            W::End,
            W::LocalGet(1),
            cast(array),
            W::LocalGet(4),
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::F32)),
            W::LocalGet(0),
            W::Call(virtual_call(CLASS, accessor, ARGB, linker)?),
            W::F32ConvertI32S,
            W::F32Const(255.0f32.into()),
            W::F32Div,
            W::Else,
        ]);
        if index == 3 {
            field(class, ALPHA, code);
        } else {
            code.extend([W::LocalGet(2), cast(array), W::LocalGet(4), W::ArrayGet(array)]);
        }
        code.extend([W::End, W::ArraySet(array)]);
    }
    code.push(W::LocalGet(1));
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}

/// Solid colors use the default packed ARGB model, independent of the
/// requested device model and of the origin of the paint tile.
pub(super) fn solid_context<R: Read + Seek>(
    class: u32,
    raster: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let model = Builtin::Desktop(ColorModel);
    code.push(W::Call(static_call(
        class,
        model,
        "getRGBdefault",
        "()Ljava/awt/image/ColorModel;",
        linker,
    )?));
    if !raster {
        return Ok(Vec::new());
    }
    code.extend([
        W::LocalGet(3),
        W::LocalGet(4),
        W::Call(virtual_call(
            model,
            "createCompatibleWritableRaster",
            "(II)Ljava/awt/image/WritableRaster;",
            linker,
        )?),
        W::LocalTee(5),
        W::I32Const(0),
        W::I32Const(0),
        W::LocalGet(3),
        W::LocalGet(4),
    ]);
    crate::wasm::bytecode::documents::field(class, 0, 0, code);
    code.extend([
        W::LocalGet(3),
        W::LocalGet(4),
        W::I32Mul,
        W::ArrayNew(linker.classes.load("[I")?),
        W::Call(virtual_call(
            Builtin::Desktop(WritableRaster),
            "setDataElements",
            "(IIIILjava/lang/Object;)V",
            linker,
        )?),
        W::LocalGet(5),
    ]);
    Ok(vec![PAYLOAD])
}
