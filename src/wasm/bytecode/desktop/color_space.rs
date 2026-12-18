//! Metadata for the built-in ICC color spaces used by headless images.

use super::*;

pub(super) const SPACE: Builtin = Builtin::Desktop(ColorSpace);
pub(super) const LOOKUP: &str = "(I)Ljava/awt/color/ColorSpace;";
pub(super) const SRGB: i32 = 1000;
const XYZ: i32 = 1001;
const PHOTO_YCC: i32 = 1002;
pub(super) const GRAY: i32 = 1003;
const LINEAR_RGB: i32 = 1004;
const ID: u32 = 0;
const CMYK: i32 = -1;

pub(super) fn cmyk<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let cache = linker.object_constant(SPACE, "SimpleCMYK").index;
    code.extend([
        W::GlobalGet(cache),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(CMYK),
        W::StructNew(linker.builtin_instance(Builtin::Desktop(SimpleCmykColorSpace))),
        W::GlobalSet(cache),
        W::End,
        W::GlobalGet(cache),
    ]);
}

#[derive(Clone, Copy)]
struct Layout {
    id: i32,
    name: &'static str,
    kind: i32,
    channels: &'static [&'static str],
}

const RGB_CHANNELS: &[&str] = &["Red", "Green", "Blue"];
const SPACES: &[Layout] = &[
    Layout {
        id: CMYK,
        name: "SimpleCMYK",
        kind: 9,
        channels: &["Cyan", "Magenta", "Yellow", "Black"],
    },
    Layout {
        id: SRGB,
        name: "sRGB",
        kind: 5,
        channels: RGB_CHANNELS,
    },
    Layout {
        id: XYZ,
        name: "CIEXYZ",
        kind: 0,
        channels: &["X", "Y", "Z"],
    },
    Layout {
        id: PHOTO_YCC,
        name: "PYCC",
        kind: 13,
        channels: &[
            "Unnamed color component(0)",
            "Unnamed color component(1)",
            "Unnamed color component(2)",
        ],
    },
    Layout {
        id: GRAY,
        name: "GRAY",
        kind: 6,
        channels: &["Gray"],
    },
    Layout {
        id: LINEAR_RGB,
        name: "LINEAR_RGB",
        kind: 5,
        channels: RGB_CHANNELS,
    },
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Instance,
    IsSrgb,
    Kind,
    Channels,
    Name,
    Limit(bool),
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::desktop) fn] class, name, descriptor => Self;
        (ColorSpace, "getInstance", LOOKUP) => Self::Instance,
        (ColorSpace, "isCS_sRGB", "()Z") => Self::IsSrgb,
        (ColorSpace, "getType", "()I") => Self::Kind,
        (ColorSpace, "getNumComponents", "()I") => Self::Channels,
        (ColorSpace, "getName", "(I)Ljava/lang/String;") => Self::Name,
        (ColorSpace | IccColorSpace, "getMinValue", "(I)F") => Self::Limit(false),
        (ColorSpace | IccColorSpace, "getMaxValue", "(I)F") => Self::Limit(true),
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Instance) {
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
            Self::Instance => instance(linker, code),
            Self::IsSrgb => {
                identity(class, code);
                code.extend([W::I32Const(SRGB), W::I32Eq]);
            }
            Self::Kind => {
                for &space in SPACES {
                    when_space(class, space.id, code);
                    code.extend([W::I32Const(space.kind), W::Return, W::End]);
                }
                code.push(W::Unreachable);
            }
            Self::Channels => channels(class, code),
            Self::Name => {
                check_component(class, linker, code)?;
                for &space in SPACES {
                    when_space(class, space.id, code);
                    for (index, name) in space.channels.iter().enumerate() {
                        code.extend([
                            W::LocalGet(1),
                            W::I32Const(index as i32),
                            W::I32Eq,
                            W::If(BlockType::Empty),
                            literal(name, linker),
                            W::Return,
                            W::End,
                        ]);
                    }
                    code.push(W::End);
                }
                code.push(W::Unreachable);
                return Ok(vec![PAYLOAD]);
            }
            Self::Limit(maximum) => {
                check_component(class, linker, code)?;
                if maximum {
                    code.extend([
                        W::F32Const((65_535.0f32 / 32_768.0).into()),
                        W::F32Const(1.0f32.into()),
                    ]);
                    identity(class, code);
                    code.extend([W::I32Const(XYZ), W::I32Eq, W::Select]);
                } else {
                    code.push(W::F32Const(0.0f32.into()));
                }
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(Vec::new())
    }
}

fn identity(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::StructGet {
            struct_type_index: class,
            field_index: ID,
        },
    ]);
}

fn when_space(class: u32, id: i32, code: &mut Vec<W<'static>>) {
    identity(class, code);
    code.extend([W::I32Const(id), W::I32Eq, W::If(BlockType::Empty)]);
}

fn channels(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::I32Const(4), W::I32Const(1), W::I32Const(3)]);
    identity(class, code);
    code.extend([W::I32Const(GRAY), W::I32Eq, W::Select]);
    identity(class, code);
    code.extend([W::I32Const(CMYK), W::I32Eq, W::Select]);
}

fn instance<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let class = linker.builtin_instance(Builtin::Desktop(IccColorSpace));
    for &space in SPACES.iter().filter(|s| s.id != CMYK) {
        let cache = linker.object_constant(SPACE, space.name).index;
        code.extend([
            W::LocalGet(0),
            W::I32Const(space.id),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::GlobalGet(cache),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(space.id),
            W::StructNew(class),
            W::GlobalSet(cache),
            W::End,
            W::GlobalGet(cache),
            W::Return,
            W::End,
        ]);
    }
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        literal("Unknown color space", linker),
        code,
    );
}

fn check_component<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::LocalGet(1));
    channels(class, code);
    code.extend([W::I32GeU, W::If(BlockType::Empty)]);
    let string = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        literal("Component index out of range: ", linker),
        W::LocalGet(1),
        W::Call(string),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(2),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(2),
        code,
    );
    code.push(W::End);
    Ok(())
}
