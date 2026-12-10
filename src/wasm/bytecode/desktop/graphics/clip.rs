//! Device-space rectangle clips for translated headless graphics.

use super::*;

const RECT: &str = "()Ljava/awt/Rectangle;";
const INTO: &str = "(Ljava/awt/Rectangle;)Ljava/awt/Rectangle;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Viewport,
    Current,
    Into,
    Resize(bool),
    Shape,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::desktop) fn] class, name, descriptor => Self;
        (Graphics, "create", "(IIII)Ljava/awt/Graphics;") => Self::Viewport,
        (Graphics, "getClip", "()Ljava/awt/Shape;") => Self::Abstract,
        (Graphics, "getClipBounds", RECT) => Self::Abstract,
        (SunGraphics2D, "getClipBounds", RECT) => Self::Current,
        (SunGraphics2D, "getClip", "()Ljava/awt/Shape;") => Self::Current,
        (Graphics | SunGraphics2D, "getClipBounds", INTO) => Self::Into,
        (Graphics, "setClip" | "clipRect", "(IIII)V") => Self::Abstract,
        (SunGraphics2D, "setClip", "(IIII)V") => Self::Resize(false),
        (SunGraphics2D, "clipRect", "(IIII)V") => Self::Resize(true),
        (Graphics, "setClip", "(Ljava/awt/Shape;)V") => Self::Abstract,
        (SunGraphics2D, "setClip", "(Ljava/awt/Shape;)V") => Self::Shape,
    }

    pub(in crate::wasm::bytecode::desktop) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Abstract) {
                ABSTRACT
            } else {
                0
            }
    }

    pub(in crate::wasm::bytecode::desktop) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::Viewport => return viewport(linker, code),
            Self::Current => return Ok(current(class, linker, code)),
            Self::Into => return into(linker, code),
            Self::Resize(intersect) => return resize(class, intersect, linker, code),
            Self::Shape => shape(class, linker, code),
        }
        Ok(Vec::new())
    }
}

fn viewport<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let create = virtual_call(GRAPHICS, "create", CREATE, linker)?;
    let translate = virtual_call(GRAPHICS, "translate", "(II)V", linker)?;
    let clip = virtual_call(GRAPHICS, "clipRect", "(IIII)V", linker)?;
    code.extend([
        W::LocalGet(0),
        W::Call(create),
        W::LocalTee(5),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(5),
        W::Return,
        W::End,
        W::LocalGet(5),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(translate),
        W::LocalGet(5),
        W::I32Const(0),
        W::I32Const(0),
        W::LocalGet(3),
        W::LocalGet(4),
        W::Call(clip),
        W::LocalGet(5),
    ]);
    Ok(vec![PAYLOAD])
}

fn current<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let rect = linker.builtin_instance(rectangle::OWNER);
    get(class, CLIP, code);
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
    ]);
    for (axis, offset) in [(rectangle::X, TRANSLATE_X), (rectangle::Y, TRANSLATE_Y)] {
        rectangle::get(rect, 1, axis, code);
        get(class, offset, code);
        code.push(W::I32Sub);
    }
    rectangle::get(rect, 1, rectangle::WIDTH, code);
    rectangle::get(rect, 1, rectangle::HEIGHT, code);
    code.push(W::StructNew(rect));
    vec![PAYLOAD]
}

fn into<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let get_clip = virtual_call(GRAPHICS, "getClipBounds", RECT, linker)?;
    let set_bounds = virtual_call(rectangle::OWNER, "setBounds", rectangle::COPY_INTO, linker)?;
    code.extend([W::LocalGet(0), W::Call(get_clip), W::LocalSet(2)]);
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    let error = linker.exception(Builtin::NullPointerException);
    code.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(error, literal("null rectangle parameter", linker), code);
    code.push(W::End);
    let release = linker.classes.target_release();
    if release >= 17 {
        let parameter = if release >= 25 { "r" } else { "<parameter1>" };
        let message = format!(
            r#"Cannot invoke "java.awt.Rectangle.setBounds(java.awt.Rectangle)" because "{parameter}" is null"#
        );
        exceptions::throw_new_with_message(error, literal(&message, linker), code);
    } else {
        code.extend(exceptions::throw_new(error));
    }
    code.extend([
        W::End,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(set_bounds),
        W::End,
        W::LocalGet(1),
    ]);
    Ok(vec![PAYLOAD])
}

fn resize<R: Read + Seek>(
    class: u32,
    intersect: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let rect = linker.builtin_instance(rectangle::OWNER);
    code.push(W::LocalGet(1));
    get(class, TRANSLATE_X, code);
    code.extend([W::I32Add, W::LocalGet(2)]);
    get(class, TRANSLATE_Y, code);
    code.extend([
        W::I32Add,
        W::LocalGet(3),
        W::LocalGet(4),
        W::StructNew(rect),
        W::LocalSet(5),
    ]);
    if intersect {
        let intersection = virtual_call(
            rectangle::OWNER,
            "intersection",
            rectangle::INTERSECTION,
            linker,
        )?;
        get(class, CLIP, code);
        code.extend([
            W::LocalTee(6),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(6),
            W::LocalGet(5),
            W::Call(intersection),
            W::LocalSet(5),
            W::End,
        ]);
    }
    set(class, CLIP, [W::LocalGet(5)], code);
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn shape<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let rect = linker.builtin_instance(rectangle::OWNER);
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    set(class, CLIP, [W::LocalGet(1)], code);
    code.extend([
        W::Return,
        W::End,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(rect)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::UnsupportedOperationException),
        literal(
            "Only rectangle clips are available on headless image surfaces",
            linker,
        ),
        code,
    );
    code.push(W::End);
    let mut clip = Vec::new();
    for (axis, offset) in [(rectangle::X, TRANSLATE_X), (rectangle::Y, TRANSLATE_Y)] {
        rectangle::get(rect, 1, axis, &mut clip);
        get(class, offset, &mut clip);
        clip.push(W::I32Add);
    }
    rectangle::get(rect, 1, rectangle::WIDTH, &mut clip);
    rectangle::get(rect, 1, rectangle::HEIGHT, &mut clip);
    clip.push(W::StructNew(rect));
    set(class, CLIP, clip, code);
}
