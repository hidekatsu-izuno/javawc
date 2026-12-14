//! Device-space rectangle clips and user-space bounds.

use super::*;
use crate::wasm::archive_runtime::Import;
use wasm_encoder::RefType;
pub(in crate::wasm::bytecode::desktop) const HANDLE: u32 = 4;
pub(in crate::wasm::bytecode::desktop) const COMPLEX: u32 = 5;

const RECT: &str = "()Ljava/awt/Rectangle;";
const INTO: &str = "(Ljava/awt/Rectangle;)Ljava/awt/Rectangle;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Viewport,
    Current(bool),
    Alias,
    Hit(bool),
    Bounds,
    Contains,
    Transformed,
    Into,
    Resize(bool),
    Shape(bool),
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::desktop) fn] class, name, descriptor => Self;
        (AffineTransform,"createTransformedShape","(Ljava/awt/Shape;)Ljava/awt/Shape;")=>Self::Transformed,
        (Shape,"contains","(DD)Z")=>Self::Abstract,
        (ClipShape,"contains","(DD)Z")=>Self::Contains,
        (ClipShape,"getBounds",RECT)=>Self::Bounds,
        (ClipShape,"getBounds2D","()Ljava/awt/geom/Rectangle2D;")=>Self::Bounds,
        (Graphics,"getClipRect",RECT)=>Self::Alias,
        (Graphics,"hitClip","(IIII)Z")=>Self::Hit(false),
        (SunGraphics2D,"hitClip","(IIII)Z")=>Self::Hit(true),
        (Graphics, "create", "(IIII)Ljava/awt/Graphics;") => Self::Viewport,
        (Graphics, "getClip", "()Ljava/awt/Shape;") => Self::Abstract,
        (Graphics, "getClipBounds", RECT) => Self::Abstract,
        (SunGraphics2D, "getClipBounds", RECT) => Self::Current(false),
        (SunGraphics2D, "getClip", "()Ljava/awt/Shape;") => Self::Current(true),
        (Graphics | SunGraphics2D, "getClipBounds", INTO) => Self::Into,
        (Graphics, "setClip" | "clipRect", "(IIII)V") => Self::Abstract,
        (SunGraphics2D, "setClip", "(IIII)V") => Self::Resize(false),
        (SunGraphics2D, "clipRect", "(IIII)V") => Self::Resize(true),
        (Graphics, "setClip", "(Ljava/awt/Shape;)V") => Self::Abstract,
        (SunGraphics2D, "setClip", "(Ljava/awt/Shape;)V") => Self::Shape(false),
        (Graphics2D,"clip","(Ljava/awt/Shape;)V")=>Self::Abstract,
        (SunGraphics2D,"clip","(Ljava/awt/Shape;)V")=>Self::Shape(true),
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
            Self::Alias => code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(GRAPHICS, "getClipBounds", RECT, linker)?),
            ]),
            Self::Hit(surface) => return hit(class, surface, linker, code),
            Self::Viewport => return viewport(linker, code),
            Self::Current(shape) => return Ok(current(class, shape, linker, code)),
            Self::Bounds => {
                for i in 0..4 {
                    rectangle::get(class, 0, i, code)
                }
                code.push(W::StructNew(linker.builtin_instance(rectangle::OWNER)));
            }
            Self::Transformed => return Ok(transformed(class, linker, code)),
            Self::Contains => {
                rectangle::get(class, 0, HANDLE, code);
                code.extend([
                    W::RefAsNonNull,
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(linker.import(Import::GraphicsContains)),
                ]);
            }
            Self::Into => return into(linker, code),
            Self::Resize(intersect) => return resize(class, intersect, linker, code),
            Self::Shape(intersect) => shape(class, intersect, linker, code),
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
    shape: bool,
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
    let clip = linker.classes.load_builtin(Builtin::Desktop(DeviceClip));
    if shape {
        // Preserve the actual path when the returned shape is passed back to setClip.
        rectangle::get(clip, 1, COMPLEX, code);
        get(class, RASTER_TRANSFORM, code);
        code.extend([
            W::RefIsNull,
            W::I32Eqz,
            W::I32Or,
            W::If(BlockType::Empty),
            W::RefNull(RefType::EXTERNREF.heap_type),
        ]);
        rectangle::get(clip, 1, HANDLE, code);
        code.push(W::RefAsNonNull);
        transform(class, code);
        code.extend([
            W::I32Const(1),
            W::Call(linker.import(Import::GraphicsClipPath)),
            W::StructNew(linker.builtin_instance(Builtin::Desktop(ClipShape))),
            W::Return,
            W::End,
        ]);
    }
    rectangle::get(clip, 1, HANDLE, code);
    code.push(W::RefAsNonNull);
    transform(class, code);
    code.extend([
        W::Call(linker.import(Import::GraphicsClipBounds)),
        W::StructNew(rect),
    ]);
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
        let message = r#"Cannot invoke "java.awt.Rectangle.setBounds(java.awt.Rectangle)" because "r" is null"#;
        exceptions::throw_new_with_message(error, literal(message, linker), code);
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
    update(class, intersect, false, linker, code);
    Ok(vec![])
}

fn shape<R: Read + Seek>(
    class: u32,
    intersect: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    if !intersect {
        set(class, CLIP, [W::LocalGet(1)], code);
    }
    code.extend([W::Return, W::End]);
    update(class, intersect, true, linker, code);
}

fn transform(class: u32, code: &mut Vec<W<'static>>) {
    for i in [RASTER_TRANSFORM, TRANSLATE_X, TRANSLATE_Y] {
        get(class, i, code)
    }
}

fn update<R: Read + Seek>(
    class: u32,
    intersect: bool,
    object: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let clip = linker.builtin_instance(Builtin::Desktop(DeviceClip));
    let rect = linker.classes.load_builtin(rectangle::OWNER);
    let mut value = Vec::new();
    if intersect {
        get(class, CLIP, &mut value);
        value.extend([
            W::RefIsNull,
            W::If(BlockType::Result(ValType::Ref(RefType::EXTERNREF))),
            W::RefNull(RefType::EXTERNREF.heap_type),
            W::Else,
        ]);
        get(class, CLIP, &mut value);
        value.extend([
            W::RefCastNonNull(HeapType::Concrete(clip)),
            W::StructGet {
                struct_type_index: clip,
                field_index: HANDLE,
            },
            W::End,
        ]);
    } else {
        value.push(W::RefNull(RefType::EXTERNREF.heap_type))
    }
    if object {
        let path = linker.classes.load_builtin(Builtin::Desktop(ClipShape));
        let old = std::mem::take(&mut value);
        value.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(path)),
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        value.extend(old.iter().cloned());
        rectangle::get(path, 1, HANDLE, &mut value);
        value.push(W::RefAsNonNull);
        transform(class, &mut value);
        value.extend([
            W::I32Const(0),
            W::Call(linker.import(Import::GraphicsClipPath)),
            W::StructNew(clip),
            W::Else,
        ]);
        require_rectangle(rect, linker, &mut value);
        value.extend(old);
    }
    transform(class, &mut value);
    for i in 0..4 {
        if object {
            rectangle::get(rect, 1, i, &mut value)
        } else {
            value.push(W::LocalGet(i + 1))
        }
    }
    value.extend([
        W::Call(linker.import(Import::GraphicsClip)),
        W::StructNew(clip),
    ]);
    if object {
        value.push(W::End)
    }
    set(class, CLIP, value, code);
}

pub(super) fn require_rectangle<R: Read + Seek>(
    rect: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(rect)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::UnsupportedOperationException),
    ));
    code.push(W::End);
}

fn transformed<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let path = linker.builtin_instance(Builtin::Desktop(ClipShape));
    let rect = linker.classes.load_builtin(rectangle::OWNER);
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
    ]);
    for i in 0..6 {
        rectangle::get(class, 0, i, code)
    }
    code.extend([
        W::Call(linker.import(Import::GraphicsTransform)),
        W::LocalSet(4),
        W::LocalSet(3),
        W::LocalSet(2),
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(path)),
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(RefType::EXTERNREF.heap_type),
    ]);
    rectangle::get(path, 1, HANDLE, code);
    code.extend([
        W::RefAsNonNull,
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(4),
        W::I32Const(0),
        W::Call(linker.import(Import::GraphicsClipPath)),
        W::StructNew(path),
        W::Else,
    ]);
    require_rectangle(rect, linker, code);
    code.extend([
        W::RefNull(RefType::EXTERNREF.heap_type),
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(4),
    ]);
    for i in 0..4 {
        rectangle::get(rect, 1, i, code)
    }
    code.extend([
        W::Call(linker.import(Import::GraphicsClip)),
        W::StructNew(path),
        W::End,
    ]);
    vec![ValType::Ref(RefType::EXTERNREF), ValType::I32, ValType::I32]
}

// SunGraphics2D uses a conservative bounds test against the drawable
// surface, even when the actual clip is a polygon.
fn hit<R: Read + Seek>(
    class: u32,
    surface: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let rect = linker.builtin_instance(rectangle::OWNER);
    let intersects = virtual_call(
        rectangle::OWNER,
        "intersects",
        "(Ljava/awt/Rectangle;)Z",
        linker,
    )?;
    if !surface {
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(GRAPHICS, "getClipBounds", RECT, linker)?),
            W::LocalTee(5),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::Return,
            W::End,
            W::LocalGet(5),
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(3),
            W::LocalGet(4),
            W::StructNew(rect),
            W::Call(intersects),
        ]);
        return Ok(vec![PAYLOAD]);
    }
    get(class, TARGET, code);
    code.extend([
        W::LocalTee(5),
        W::RefIsNull,
        W::LocalGet(3),
        W::I32Const(0),
        W::I32LeS,
        W::I32Or,
        W::LocalGet(4),
        W::I32Const(0),
        W::I32LeS,
        W::I32Or,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    let image = linker.classes.load_builtin(Builtin::Desktop(BufferedImage));
    code.extend([W::I32Const(0), W::I32Const(0)]);
    for axis in 0..2 {
        rectangle::get(image, 5, axis, code)
    }
    code.extend([W::StructNew(rect), W::LocalSet(5)]);
    get(class, CLIP, code);
    code.extend([
        W::LocalTee(6),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(5),
        W::LocalGet(6),
        W::Call(virtual_call(
            rectangle::OWNER,
            "intersection",
            rectangle::INTERSECTION,
            linker,
        )?),
        W::LocalSet(5),
        W::End,
        W::LocalGet(5),
    ]);
    get(class, RASTER_TRANSFORM, code);
    code.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
    for (local, offset) in [(1, TRANSLATE_X), (2, TRANSLATE_Y)] {
        code.push(W::LocalGet(local));
        get(class, offset, code);
        code.push(W::I32Add);
    }
    code.extend([W::LocalGet(3), W::LocalGet(4), W::StructNew(rect), W::Else]);
    get(class, RASTER_TRANSFORM, code);
    code.extend([
        W::RefAsNonNull,
        W::I32Const(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(4),
        W::Call(linker.import(Import::GraphicsBounds)),
        W::StructNew(rect),
        W::End,
        W::Call(intersects),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}
