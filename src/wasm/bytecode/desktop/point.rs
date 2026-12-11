//! Mutable integer coordinates for AWT geometry.

use super::*;
use crate::wasm::bytecode::{boxing::Primitive, documents::cast};

mod coordinates;
mod geometry;

pub(in crate::wasm::bytecode) use coordinates::{DOUBLE, FLOAT};
use geometry::{MEASURE_COORDINATES, MEASURE_PAIR, MEASURE_POINT, OBJECT};
pub(in crate::wasm::bytecode) const OWNER: Builtin = Builtin::Desktop(Point);
pub(super) const FIELDS: &[ValType] = &[ValType::I32, ValType::I32];
const XY: &str = "(II)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Empty,
    CopyFrom { initialize: bool },
    Set(bool),
    Coordinate(u32),
    Copy,
    Translate,
    Equals(bool),
    Hash,
    Text,
    Move,
    CopyLocation,
    Distance(geometry::Target, bool),
    Clone,
    Coordinates(coordinates::Method),
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::desktop) fn] class, name, descriptor => Self;
        (Point2D, "getX" | "getY", "()D") => Self::Abstract,
        (Point2D, "setLocation", "(DD)V") => Self::Abstract,
        (Point2D, "setLocation", OBJECT) => Self::CopyLocation,
        (Point2D, "distance", MEASURE_PAIR) => Self::Distance(geometry::Target::Pair, false),
        (Point2D, "distanceSq", MEASURE_PAIR) => Self::Distance(geometry::Target::Pair, true),
        (Point2D, "distance", MEASURE_COORDINATES) => Self::Distance(geometry::Target::Coordinates, false),
        (Point2D, "distanceSq", MEASURE_COORDINATES) => Self::Distance(geometry::Target::Coordinates, true),
        (Point2D, "distance", MEASURE_POINT) => Self::Distance(geometry::Target::Point, false),
        (Point2D, "distanceSq", MEASURE_POINT) => Self::Distance(geometry::Target::Point, true),
        (Point2D, "clone", "()Ljava/lang/Object;") => Self::Clone,
        (Point, "<init>", "()V") => Self::Empty,
        (Point, "<init>", "(Ljava/awt/Point;)V") => Self::CopyFrom { initialize: true },
        (Point, "setLocation", "(Ljava/awt/Point;)V") => Self::CopyFrom { initialize: false },
        (Point, "setLocation", XY) => Self::Move,
        (Point, "<init>" | "move", XY) => Self::Set(false),
        (Point, "setLocation", "(DD)V") => Self::Set(true),
        (Point, "getX", "()D") => Self::Coordinate(0),
        (Point, "getY", "()D") => Self::Coordinate(1),
        (Point, "getLocation", "()Ljava/awt/Point;") => Self::Copy,
        (Point, "translate", XY) => Self::Translate,
        (Point, "equals", "(Ljava/lang/Object;)Z") => Self::Equals(true),
        (Point2D, "equals", "(Ljava/lang/Object;)Z") => Self::Equals(false),
        (Point2D, "hashCode", "()I") => Self::Hash,
        (Point, "toString", "()Ljava/lang/String;") => Self::Text,
        (Point2DFloat | Point2DDouble, "<init>", "()V") => Self::Coordinates(coordinates::Method::Empty),
        (Point2DFloat, "<init>" | "setLocation", "(FF)V") => Self::Coordinates(coordinates::Method::Set { narrow: false }),
        (Point2DFloat, "setLocation", "(DD)V") => Self::Coordinates(coordinates::Method::Set { narrow: true }),
        (Point2DDouble, "<init>" | "setLocation", "(DD)V") => Self::Coordinates(coordinates::Method::Set { narrow: false }),
        (Point2DFloat | Point2DDouble, "getX", "()D") => Self::Coordinates(coordinates::Method::Get(0)),
        (Point2DFloat | Point2DDouble, "getY", "()D") => Self::Coordinates(coordinates::Method::Get(1)),
        (Point2DFloat | Point2DDouble, "toString", "()Ljava/lang/String;") => Self::Coordinates(coordinates::Method::Display),
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Distance(geometry::Target::Pair, _) => STATIC,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        owner: Class,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::Empty => {}
            Self::CopyFrom { initialize: true } => {
                require_point(r#"read field "x""#, "p", linker, code);
                for index in [0, 1] {
                    code.extend([W::LocalGet(0), cast(class)]);
                    get(class, 1, index, code);
                    set(class, index, code);
                }
            }
            Self::CopyFrom { initialize: false } => {
                require_point(r#"read field "x""#, "p", linker, code);
                let setter = virtual_call(OWNER, "setLocation", XY, linker)?;
                code.push(W::LocalGet(0));
                get(class, 1, 0, code);
                get(class, 1, 1, code);
                code.push(W::Call(setter));
            }
            Self::Move => {
                let movement = virtual_call(OWNER, "move", XY, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(movement),
                ]);
            }
            Self::Set(rounded) => {
                for index in [0, 1] {
                    code.extend([W::LocalGet(0), cast(class), W::LocalGet(index + 1)]);
                    if rounded {
                        code.extend([
                            W::F64Const(0.5f64.into()),
                            W::F64Add,
                            W::F64Floor,
                            W::I32TruncSatF64S,
                        ]);
                    }
                    set(class, index, code);
                }
            }
            Self::Coordinate(index) => {
                get(class, 0, index, code);
                code.push(W::F64ConvertI32S);
            }
            Self::Copy => {
                get(class, 0, 0, code);
                get(class, 0, 1, code);
                code.push(W::StructNew(linker.builtin_instance(OWNER)));
            }
            Self::Translate => {
                for index in [0, 1] {
                    code.extend([W::LocalGet(0), cast(class)]);
                    get(class, 0, index, code);
                    code.extend([W::LocalGet(index + 1), W::I32Add]);
                    set(class, index, code);
                }
            }
            Self::Equals(raw) => equals(class, raw, linker, code)?,
            Self::Hash => return hash(class, linker, code),
            Self::Text => text(class, linker, code)?,
            Self::CopyLocation => geometry::copy_location(linker, code)?,
            Self::Distance(target, squared) => {
                return geometry::distance(target, squared, linker, code);
            }
            Self::Clone => geometry::clone(class, linker, code)?,
            Self::Coordinates(method) => {
                method.emit(Builtin::Desktop(owner), class, linker, code)?
            }
        }
        Ok(Vec::new())
    }
}

pub(in crate::wasm::bytecode) fn slot(name: &str) -> Option<u32> {
    match name {
        "x" => Some(0),
        "y" => Some(1),
        _ => None,
    }
}

fn require_point<R: Read + Seek>(
    access: &str,
    parameter: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    let exception = linker.exception(Builtin::NullPointerException);
    let release = linker.classes.target_release();
    if release < 17 {
        code.extend(exceptions::throw_new(exception));
    } else {
        let name = if release >= 25 {
            parameter
        } else {
            "<parameter1>"
        };
        let message = format!(r#"Cannot {access} because "{name}" is null"#);
        exceptions::throw_new_with_message(exception, literal(&message, linker), code);
    }
    code.push(W::End);
}

fn get(class: u32, object: u32, field_index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(object),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

fn set(class: u32, field_index: u32, code: &mut Vec<W<'static>>) {
    code.push(W::StructSet {
        struct_type_index: class,
        field_index,
    });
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
    for (index, separator) in [(0, "[x="), (1, ",y=")] {
        code.push(literal(separator, linker));
        get(class, 0, index, code);
        code.push(W::Call(number));
    }
    code.extend([literal("]", linker), W::Call(linker.concatenate_strings(6))]);
    Ok(())
}

fn equals<R: Read + Seek>(
    class: u32,
    raw: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if raw {
        code.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::If(BlockType::Empty),
        ]);
        get(class, 0, 0, code);
        get(class, 1, 0, code);
        code.push(W::I32Eq);
        get(class, 0, 1, code);
        get(class, 1, 1, code);
        code.extend([W::I32Eq, W::I32And, W::Return, W::End]);
    }
    let point = Builtin::Desktop(Point2D);
    let base = linker.classes.load_builtin(point);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(base)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    for coordinate in ["getX", "getY"] {
        let getter = virtual_call(point, coordinate, "()D", linker)?;
        code.extend([
            W::LocalGet(0),
            W::Call(getter),
            W::LocalGet(1),
            W::Call(getter),
            W::F64Eq,
        ]);
        if coordinate == "getX" {
            code.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
        }
    }
    Ok(())
}

fn hash<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bits = static_call(
        class,
        Builtin::Wrapper(Primitive::Double),
        "doubleToLongBits",
        "(D)J",
        linker,
    )?;
    for coordinate in ["getX", "getY"] {
        let getter = virtual_call(Builtin::Desktop(Point2D), coordinate, "()D", linker)?;
        code.extend([W::LocalGet(0), W::Call(getter), W::Call(bits)]);
    }
    code.extend([
        W::I64Const(31),
        W::I64Mul,
        W::I64Xor,
        W::LocalTee(1),
        W::I64Const(32),
        W::I64ShrU,
        W::LocalGet(1),
        W::I64Xor,
        W::I32WrapI64,
    ]);
    Ok(vec![ValType::I64])
}
