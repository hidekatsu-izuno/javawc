//! A graphics context backed by a headless BufferedImage.

use super::*;

pub(super) mod clip;

pub(super) fn clip_signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
    clip::Method::operation_signatures(class)
}

const TARGET: u32 = 0;
const FOREGROUND: u32 = 1;
const BACKGROUND: u32 = 2;
const TRANSLATE_X: u32 = 3;
const TRANSLATE_Y: u32 = 4;
const CLIP: u32 = 5;
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
];

const GRAPHICS: Builtin = Builtin::Desktop(Graphics);
const SURFACE: Builtin = Builtin::Desktop(SunGraphics2D);
const CREATE: &str = "()Ljava/awt/Graphics;";
const CREATE_2D: &str = "()Ljava/awt/Graphics2D;";
const COLOR: &str = "()Ljava/awt/Color;";
const SET_COLOR: &str = "(Ljava/awt/Color;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Constructor,
    Abstract,
    CreateImage,
    GetImageGraphics,
    Copy,
    Color(u32),
    SetColor(u32),
    Translate,
    Fill(bool),
    Line,
    Outline,
    Dispose,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::desktop) fn] class, name, descriptor => Self;
        (Graphics | Graphics2D, "<init>", "()V") => Self::Constructor,
        (Image, "getGraphics", CREATE) => Self::Abstract,
        (BufferedImage, "getGraphics", CREATE) => Self::GetImageGraphics,
        (BufferedImage, "createGraphics", CREATE_2D) => Self::CreateImage,
        (Graphics, "create", CREATE) => Self::Abstract,
        (SunGraphics2D, "create", CREATE) => Self::Copy,
        (Graphics, "getColor", COLOR) => Self::Abstract,
        (Graphics2D, "getBackground", COLOR) => Self::Abstract,
        (SunGraphics2D, "getColor", COLOR) => Self::Color(FOREGROUND),
        (SunGraphics2D, "getBackground", COLOR) => Self::Color(BACKGROUND),
        (Graphics, "setColor", SET_COLOR) => Self::Abstract,
        (Graphics2D, "setBackground", SET_COLOR) => Self::Abstract,
        (SunGraphics2D, "setColor", SET_COLOR) => Self::SetColor(FOREGROUND),
        (SunGraphics2D, "setBackground", SET_COLOR) => Self::SetColor(BACKGROUND),
        (Graphics, "translate", "(II)V") => Self::Abstract,
        (SunGraphics2D, "translate", "(II)V") => Self::Translate,
        (Graphics, "fillRect" | "clearRect", "(IIII)V") => Self::Abstract,
        (SunGraphics2D, "fillRect", "(IIII)V") => Self::Fill(false),
        (SunGraphics2D, "clearRect", "(IIII)V") => Self::Fill(true),
        (Graphics, "drawLine", "(IIII)V") => Self::Abstract,
        (SunGraphics2D, "drawLine", "(IIII)V") => Self::Line,
        (Graphics | SunGraphics2D, "drawRect", "(IIII)V") => Self::Outline,
        (Graphics, "dispose", "()V") => Self::Abstract,
        (SunGraphics2D, "dispose", "()V") => Self::Dispose,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Constructor => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Constructor => {}
            Self::Abstract => code.push(W::Unreachable),
            Self::CreateImage => create_from_image(linker, code),
            Self::GetImageGraphics => {
                let create = virtual_call(
                    Builtin::Desktop(BufferedImage),
                    "createGraphics",
                    CREATE_2D,
                    linker,
                )?;
                code.extend([W::LocalGet(0), W::Call(create)]);
            }
            Self::Copy => {
                for index in 0..FIELDS.len() as u32 {
                    get(class, index, code);
                }
                code.push(W::StructNew(class));
            }
            Self::Color(field) => get(class, field, code),
            Self::SetColor(field) => {
                if field == FOREGROUND {
                    code.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        W::Return,
                        W::End,
                    ]);
                }
                set(class, field, [W::LocalGet(1)], code);
            }
            Self::Translate => {
                for (index, change) in [(TRANSLATE_X, 1), (TRANSLATE_Y, 2)] {
                    let mut value = Vec::new();
                    get(class, index, &mut value);
                    value.extend([W::LocalGet(change), W::I32Add]);
                    set(class, index, value, code);
                }
            }
            Self::Fill(clear) => return fill(class, clear, linker, code),
            Self::Line => return line(class, linker, code),
            Self::Outline => return outline(class, linker, code),
            Self::Dispose => set(
                class,
                TARGET,
                [W::RefNull(super::super::link::NULL_REF)],
                code,
            ),
        }
        Ok(Vec::new())
    }
}

fn create_from_image<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let color = linker.classes.load_builtin(color::CLASS);
    let create = linker.initialize(color);
    let white = linker.object_constant(color::CLASS, "white").index;
    let black = linker.object_constant(color::CLASS, "black").index;
    code.extend([
        W::Call(create),
        W::LocalGet(0),
        W::GlobalGet(white),
        W::GlobalGet(black),
        W::I32Const(0),
        W::I32Const(0),
        W::RefNull(super::super::link::NULL_REF),
        W::StructNew(linker.builtin_instance(SURFACE)),
    ]);
}

fn get(class: u32, field_index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

fn set(
    class: u32,
    field_index: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))]);
    code.extend(value);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index,
    });
}

fn fill<R: Read + Seek>(
    class: u32,
    clear: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const IMAGE: u32 = 5;
    const PAINT: u32 = 6;
    let get_rgb = virtual_call(color::CLASS, "getRGB", "()I", linker)?;
    let draw = static_call(
        class,
        image::GRAPHICS_OPERATIONS,
        image::DRAW_RECTANGLE,
        image::RECTANGLE_ARGS,
        linker,
    )?;
    get(class, TARGET, code);
    code.extend([
        W::LocalTee(IMAGE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    if clear {
        get(class, BACKGROUND, code);
        code.extend([
            W::LocalTee(PAINT),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        get(class, FOREGROUND, code);
        code.extend([W::Else, W::LocalGet(PAINT), W::End]);
    } else {
        get(class, FOREGROUND, code);
    }
    code.push(W::LocalSet(PAINT));
    code.extend([W::LocalGet(IMAGE), W::LocalGet(1)]);
    get(class, TRANSLATE_X, code);
    code.extend([W::I32Add, W::LocalGet(2)]);
    get(class, TRANSLATE_Y, code);
    code.extend([
        W::I32Add,
        W::LocalGet(3),
        W::LocalGet(4),
        W::LocalGet(PAINT),
        W::Call(get_rgb),
        W::I32Const(i32::from(clear)),
    ]);
    get(class, CLIP, code);
    code.push(W::Call(draw));
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn line<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let rgb = virtual_call(color::CLASS, "getRGB", "()I", linker)?;
    let draw = static_call(
        class,
        image::GRAPHICS_OPERATIONS,
        image::DRAW_LINE,
        image::LINE_ARGS,
        linker,
    )?;
    get(class, TARGET, code);
    code.extend([
        W::LocalTee(5),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(5),
    ]);
    for (axis, translation) in [
        (1, TRANSLATE_X),
        (2, TRANSLATE_Y),
        (3, TRANSLATE_X),
        (4, TRANSLATE_Y),
    ] {
        code.push(W::LocalGet(axis));
        get(class, translation, code);
        code.push(W::I32Add);
    }
    get(class, FOREGROUND, code);
    code.push(W::Call(rgb));
    get(class, CLIP, code);
    code.push(W::Call(draw));
    Ok(vec![PAYLOAD])
}

fn outline<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let draw = virtual_call(GRAPHICS, "drawLine", "(IIII)V", linker)?;
    code.extend([
        W::LocalGet(3),
        W::LocalGet(4),
        W::I32Or,
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::LocalGet(3),
        W::I32Add,
        W::LocalSet(5),
        W::LocalGet(2),
        W::LocalGet(4),
        W::I32Add,
        W::LocalSet(6),
        W::LocalGet(3),
        W::I32Eqz,
        W::LocalGet(4),
        W::I32Eqz,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    if class == linker.classes.load_builtin(SURFACE) {
        let rgb = virtual_call(color::CLASS, "getRGB", "()I", linker)?;
        get(class, FOREGROUND, code);
        code.extend([
            W::Call(rgb),
            W::I32Const(0xff00_0000u32 as i32),
            W::I32And,
            W::I32Const(0xff00_0000u32 as i32),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        closed_degenerate_outline(linker.classes.target_release() >= 21, code);
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(5),
        W::LocalGet(6),
        W::Call(draw),
        W::Return,
        W::End,
    ]);
    for edge in [
        [(1, 0), (2, 0), (5, -1), (2, 0)],
        [(5, 0), (2, 0), (5, 0), (6, -1)],
        [(5, 0), (6, 0), (1, 1), (6, 0)],
        [(1, 0), (6, 0), (1, 0), (2, 1)],
    ] {
        code.push(W::LocalGet(0));
        for (coordinate, delta) in edge {
            code.push(W::LocalGet(coordinate));
            if delta != 0 {
                code.extend([W::I32Const(delta), W::I32Add]);
            }
        }
        code.push(W::Call(draw));
    }
    Ok(vec![ValType::I32; 2])
}

fn closed_degenerate_outline(omit_vertical_endpoint: bool, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(3),
        W::LocalGet(4),
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    omit_outline_endpoint(3, 5, code);
    if omit_vertical_endpoint {
        omit_outline_endpoint(4, 6, code);
    }
}

fn omit_outline_endpoint(dimension: u32, endpoint: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(endpoint),
        W::LocalGet(dimension),
        W::I32Const(0),
        W::I32GtS,
        W::I32Sub,
        W::LocalSet(endpoint),
    ]);
}
