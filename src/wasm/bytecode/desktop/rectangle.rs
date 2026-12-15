//! Mutable integer rectangles used for raster and graphics bounds.

use super::*;
use crate::wasm::bytecode::documents::cast;

pub(in crate::wasm::bytecode) const OWNER: Builtin = Builtin::Desktop(Rectangle);
pub(in crate::wasm::bytecode) const FLOAT: Builtin = Builtin::Desktop(RectangleFloat);
pub(in crate::wasm::bytecode) const DOUBLE: Builtin = Builtin::Desktop(RectangleDouble);
pub(super) const FIELDS: &[ValType] = &[ValType::I32; 4];
pub(super) const X: u32 = 0;
pub(super) const Y: u32 = 1;
pub(super) const WIDTH: u32 = 2;
pub(super) const HEIGHT: u32 = 3;
const RECTANGLE: &str = "()Ljava/awt/Rectangle;";
pub(super) const COPY_INTO: &str = "(Ljava/awt/Rectangle;)V";
pub(super) const INTERSECTION: &str = "(Ljava/awt/Rectangle;)Ljava/awt/Rectangle;";

pub(in crate::wasm::bytecode) fn slot(name: &str) -> Option<u32> {
    ["x", "y", "width", "height"]
        .iter()
        .position(|&field| field == name)
        .map(|slot| slot as u32)
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    RealSet(bool),
    DefaultReal,
    RealGet(u32),
    RealCopy,
    RealBounds,
    RealEmpty,
    RealContains,
    Init(u8),
    Bounds,
    Coordinate(u32),
    Empty,
    Contains(bool),
    Intersects,
    Intersection,
    SetBounds(bool),
    Text,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::desktop) fn] class, name, descriptor => Self;
        (RectangleFloat | RectangleDouble, "<init>", "()V") => Self::DefaultReal,
        (RectangleFloat, "<init>" | "setRect", "(FFFF)V") => Self::RealSet(true),
        (RectangleDouble, "<init>", "(DDDD)V") => Self::RealSet(false),
        (RectangleDouble | RectangleFloat, "setRect" | "setFrame", "(DDDD)V") => Self::RealSet(false),
        (Rectangle2D, "setRect", "(DDDD)V") => Self::Abstract,
        (RectangularShape, "setFrame", "(DDDD)V") => Self::Abstract,
        (RectangleDouble | RectangleFloat, "getX", "()D") => Self::RealGet(X),
        (RectangleDouble | RectangleFloat, "getY", "()D") => Self::RealGet(Y),
        (RectangleDouble | RectangleFloat, "getWidth", "()D") => Self::RealGet(WIDTH),
        (RectangleDouble | RectangleFloat, "getHeight", "()D") => Self::RealGet(HEIGHT),
        (RectangleDouble | RectangleFloat, "getBounds2D", "()Ljava/awt/geom/Rectangle2D;") => Self::RealCopy,
        (RectangleDouble | RectangleFloat, "getBounds", RECTANGLE) => Self::RealBounds,
        (RectangleDouble | RectangleFloat, "isEmpty", "()Z") => Self::RealEmpty,
        (RectangleDouble | RectangleFloat, "contains", "(DD)Z") => Self::RealContains,
        (Rectangle, "<init>", "()V") => Self::Init(0),
        (Rectangle, "<init>", "(II)V") => Self::Init(2),
        (Rectangle, "<init>" | "reshape", "(IIII)V") => Self::Init(4),
        (Rectangle, "<init>", COPY_INTO) => Self::Init(1),
        (Rectangle, "setBounds", "(IIII)V") => Self::SetBounds(false),
        (Rectangle, "setBounds", COPY_INTO) => Self::SetBounds(true),
        (Shape, "getBounds", RECTANGLE) => Self::Abstract,
        (Rectangle, "getBounds", RECTANGLE) => Self::Bounds,
        (Shape | Rectangle2D, "getBounds2D", "()Ljava/awt/geom/Rectangle2D;") => Self::Abstract,
        (Rectangle, "getBounds2D", "()Ljava/awt/geom/Rectangle2D;") => Self::Bounds,
        (RectangularShape, "getX" | "getY" | "getWidth" | "getHeight", "()D") => Self::Abstract,
        (Rectangle, "getX", "()D") => Self::Coordinate(X),
        (Rectangle, "getY", "()D") => Self::Coordinate(Y),
        (Rectangle, "getWidth", "()D") => Self::Coordinate(WIDTH),
        (Rectangle, "getHeight", "()D") => Self::Coordinate(HEIGHT),
        (RectangularShape, "isEmpty", "()Z") => Self::Abstract,
        (Rectangle, "isEmpty", "()Z") => Self::Empty,
        (Rectangle, "contains" | "inside", "(II)Z") => Self::Contains(false),
        (Rectangle2D, "contains", "(DD)Z") => Self::Abstract,
        (Rectangle, "contains", "(DD)Z") => Self::Contains(true),
        (Rectangle, "intersects", "(Ljava/awt/Rectangle;)Z") => Self::Intersects,
        (Rectangle, "intersection", INTERSECTION) => Self::Intersection,
        (Rectangle, "toString", "()Ljava/lang/String;") => Self::Text,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Abstract) {
                ABSTRACT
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
        let float = linker.classes.builtin(class) == Some(FLOAT);
        let coordinate = |i, code: &mut Vec<W<'static>>| {
            get(class, 0, i, code);
            if float {
                code.push(W::F64PromoteF32);
            }
        };
        match self {
            Self::DefaultReal => {}
            Self::RealSet(single) => {
                for i in 0..4 {
                    code.extend([W::LocalGet(0), cast(class), W::LocalGet(i + 1)]);
                    if float && !single {
                        code.push(W::F32DemoteF64);
                    }
                    code.push(W::StructSet {
                        struct_type_index: class,
                        field_index: i,
                    });
                }
            }
            Self::RealGet(i) => coordinate(i, code),
            Self::RealCopy => {
                for i in 0..4 {
                    get(class, 0, i, code);
                }
                code.push(W::StructNew(class));
            }
            Self::RealBounds | Self::RealEmpty => {
                let bounds = matches!(self, Self::RealBounds);
                for i in [WIDTH, HEIGHT] {
                    coordinate(i, code);
                    code.extend([
                        W::F64Const(0.0.into()),
                        if bounds { W::F64Lt } else { W::F64Le },
                    ]);
                }
                code.push(W::I32Or);
                if bounds {
                    let rect = linker.builtin_instance(OWNER);
                    code.extend([
                        W::If(BlockType::Empty),
                        W::StructNewDefault(rect),
                        W::Return,
                        W::End,
                    ]);
                    for origin in [X, Y] {
                        coordinate(origin, code);
                        code.extend([W::F64Floor, W::I32TruncSatF64S]);
                    }
                    for origin in [X, Y] {
                        coordinate(origin, code);
                        coordinate(origin + 2, code);
                        code.extend([W::F64Add, W::F64Ceil]);
                        coordinate(origin, code);
                        code.extend([W::F64Floor, W::F64Sub, W::I32TruncSatF64S]);
                    }
                    code.push(W::StructNew(rect));
                }
            }
            Self::RealContains => {
                for origin in [X, Y] {
                    code.push(W::LocalGet(origin + 1));
                    coordinate(origin, code);
                    code.extend([W::F64Ge, W::LocalGet(origin + 1)]);
                    coordinate(origin, code);
                    coordinate(origin + 2, code);
                    code.extend([W::F64Add, W::F64Lt, W::I32And]);
                }
                code.push(W::I32And);
            }
            Self::Abstract => code.push(W::Unreachable),
            Self::Init(mode) => initialize(class, mode, linker, code),
            Self::Bounds => {
                for index in 0..4 {
                    get(class, 0, index, code);
                }
                code.push(W::StructNew(linker.builtin_instance(OWNER)));
            }
            Self::Coordinate(index) => {
                get(class, 0, index, code);
                code.push(W::F64ConvertI32S);
            }
            Self::Empty => empty(class, 0, code),
            Self::Contains(precise) => contains(class, precise, code),
            Self::Intersects => intersects(class, linker, code),
            Self::Intersection => return Ok(intersection(class, linker, code)),
            Self::SetBounds(object) => set_bounds(class, object, linker, code)?,
            Self::Text => text(class, linker, code)?,
        }
        Ok(Vec::new())
    }
}

pub(super) fn get(class: u32, object: u32, field_index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(object),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

fn initialize<R: Read + Seek>(
    class: u32,
    mode: u8,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if mode == 1 {
        require_rect(1, linker, code);
    }
    for field_index in 0..4 {
        code.extend([W::LocalGet(0), cast(class)]);
        match mode {
            1 => get(class, 1, field_index, code),
            2 if field_index >= WIDTH => code.push(W::LocalGet(field_index - 1)),
            4 => code.push(W::LocalGet(field_index + 1)),
            _ => code.push(W::I32Const(0)),
        }
        code.push(W::StructSet {
            struct_type_index: class,
            field_index,
        });
    }
}

fn require_rect<R: Read + Seek>(object: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(object), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NullPointerException),
    ));
    code.push(W::End);
}

fn set_bounds<R: Read + Seek>(
    class: u32,
    object: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::LocalGet(0));
    if object {
        require_rect(1, linker, code);
        for index in 0..4 {
            get(class, 1, index, code);
        }
    } else {
        code.extend((1..=4).map(W::LocalGet));
    }
    let operation = if object { "setBounds" } else { "reshape" };
    code.push(W::Call(virtual_call(OWNER, operation, "(IIII)V", linker)?));
    Ok(())
}

fn empty(class: u32, object: u32, code: &mut Vec<W<'static>>) {
    for index in [WIDTH, HEIGHT] {
        get(class, object, index, code);
        code.extend([W::I32Const(0), W::I32LeS]);
    }
    code.push(W::I32Or);
}

fn contains(class: u32, precise: bool, code: &mut Vec<W<'static>>) {
    empty(class, 0, code);
    code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
    for (dimension, (coordinate, origin, extent)) in
        [(1, X, WIDTH), (2, Y, HEIGHT)].into_iter().enumerate()
    {
        code.push(W::LocalGet(coordinate));
        if !precise {
            code.push(W::I64ExtendI32S);
        }
        get(class, 0, origin, code);
        code.extend(if precise {
            [W::F64ConvertI32S, W::F64Ge]
        } else {
            [W::I64ExtendI32S, W::I64GeS]
        });
        code.push(W::LocalGet(coordinate));
        if !precise {
            code.push(W::I64ExtendI32S);
        }
        bound(class, 0, origin, extent, precise, code);
        code.extend([if precise { W::F64Lt } else { W::I64LtS }, W::I32And]);
        if dimension != 0 {
            code.push(W::I32And);
        }
    }
}

fn bound(
    class: u32,
    object: u32,
    origin: u32,
    extent: u32,
    precise: bool,
    code: &mut Vec<W<'static>>,
) {
    let widen = if precise {
        W::F64ConvertI32S
    } else {
        W::I64ExtendI32S
    };
    get(class, object, origin, code);
    code.push(widen.clone());
    get(class, object, extent, code);
    code.extend([widen, if precise { W::F64Add } else { W::I64Add }]);
}

fn intersects<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    require_rect(1, linker, code);
    empty(class, 0, code);
    empty(class, 1, code);
    code.extend([
        W::I32Or,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    code.push(W::I32Const(1));
    for (origin, extent) in [(X, WIDTH), (Y, HEIGHT)] {
        for object in [0, 1] {
            get(class, object, origin, code);
            code.push(W::I64ExtendI32S);
            bound(class, 1 - object, origin, extent, false, code);
            code.extend([W::I64LtS, W::I32And]);
        }
    }
}

fn intersection<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const TOP_LEFT: [u32; 2] = [2, 3];
    const EXTENT: [u32; 2] = [4, 5];
    const END: u32 = 6;
    require_rect(1, linker, code);
    for ((axis, size), (start, span)) in [(X, WIDTH), (Y, HEIGHT)]
        .into_iter()
        .zip(TOP_LEFT.into_iter().zip(EXTENT))
    {
        get(class, 0, axis, code);
        code.push(W::LocalTee(start));
        get(class, 1, axis, code);
        code.extend([
            W::LocalTee(span),
            W::LocalGet(start),
            W::LocalGet(span),
            W::I32GeS,
            W::Select,
            W::LocalSet(start),
        ]);
        bound(class, 0, axis, size, false, code);
        code.push(W::LocalSet(END));
        bound(class, 1, axis, size, false, code);
        code.extend([
            W::LocalTee(END + 1),
            W::LocalGet(END),
            W::LocalGet(END + 1),
            W::LocalGet(END),
            W::I64LeS,
            W::Select,
            W::LocalGet(start),
            W::I64ExtendI32S,
            W::I64Sub,
            W::LocalSet(END),
            W::I64Const(i64::from(i32::MIN)),
            W::LocalGet(END),
            W::LocalGet(END),
            W::I64Const(i64::from(i32::MIN)),
            W::I64LtS,
            W::Select,
            W::I32WrapI64,
            W::LocalSet(span),
        ]);
    }
    code.extend([
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(4),
        W::LocalGet(5),
        W::StructNew(linker.builtin_instance(OWNER)),
    ]);
    vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I64,
        ValType::I64,
    ]
}

fn text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class_name = virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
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
        W::Call(class_name),
    ]);
    for (index, prefix) in ["[x=", ",y=", ",width=", ",height="]
        .into_iter()
        .enumerate()
    {
        code.push(literal(prefix, linker));
        get(class, 0, index as u32, code);
        code.push(W::Call(number));
    }
    code.extend([
        literal("]", linker),
        W::Call(linker.concatenate_strings(10)),
    ]);
    Ok(())
}
