//! Arc closure is stored on the abstract base. Coordinate precision is
//! determined by the concrete subclass, including the bounds it creates.
use super::*;
use crate::wasm::{
    archive_runtime::{Import, arc as op},
    bytecode::documents::{cast, nonnull, throw, virtual_call_from},
};

const ARC: Builtin = Builtin::Desktop(Arc2D);
pub(in crate::wasm::bytecode) const FLOAT: Builtin = Builtin::Desktop(ArcFloat);
pub(in crate::wasm::bytecode) const DOUBLE: Builtin = Builtin::Desktop(ArcDouble);
const SET: &str = "(DDDDDDI)V";
const RECT: &str = "(Ljava/awt/geom/Rectangle2D;DDI)V";
const BOUNDS: &str = "(DDDD)Ljava/awt/geom/Rectangle2D;";
const NAMES: [&str; 6] = [
    "getX",
    "getY",
    "getWidth",
    "getHeight",
    "getAngleStart",
    "getAngleExtent",
];
pub(in crate::wasm::bytecode) fn slot(name: &str) -> Option<u32> {
    ["x", "y", "width", "height", "start", "extent"]
        .iter()
        .position(|&n| n == name)
        .map(|n| n as u32 + 1)
}
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Empty,
    BaseEmpty,
    BaseType,
    BaseBounds,
    Abstract,
    SetType,
    GetType,
    Set(bool),
    Read(u32),
    Angle(u32),
    IsEmpty,
    Frame,
    Copy,
    FromRect(bool),
    FromPoint,
    Center,
    Tangent,
    MakeBounds,
    Geometry(i32, bool),
    Path,
    Rule,
    Done,
    Next,
    Segment(bool),
    Equals,
    Hash,
}
impl Method {
    runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Self;
    (Arc2D,"<init>","()V")=>Self::BaseEmpty,
    (ArcFloat|ArcDouble,"<init>","()V")=>Self::Empty,
    (Arc2D,"<init>","(I)V")=>Self::BaseType,
    (ArcFloat|ArcDouble,"<init>","(I)V")=>Self::SetType,
    (Arc2D,"setArcType","(I)V")=>Self::SetType,
    (Arc2D,"getArcType","()I")=>Self::GetType,
    (Arc2D,"getAngleStart"|"getAngleExtent","()D")=>Self::Abstract,
    (Arc2D,"setAngleStart"|"setAngleExtent","(D)V")=>Self::Abstract,
    (Arc2D,"setArc",SET)=>Self::Abstract,
    (ArcFloat|ArcDouble,"setArc",SET)=>Self::Set(false),
    (ArcFloat,"<init>","(FFFFFFI)V")=>Self::Set(true),
    (ArcDouble,"<init>",SET)=>Self::Set(false),
    (ArcFloat|ArcDouble,"getX"|"getY"|"getWidth"|"getHeight"|"getAngleStart"|"getAngleExtent","()D")=>Self::Read(NAMES.iter().position(|&s|s==name).unwrap() as u32+1),
    (ArcFloat|ArcDouble,"setAngleStart"|"setAngleExtent","(D)V")=>Self::Angle(if name=="setAngleStart"{5}else{6}),
    (ArcFloat|ArcDouble,"isEmpty","()Z")=>Self::IsEmpty,
    (Arc2D,"setFrame","(DDDD)V")=>Self::Frame,
    (Arc2D,"setArc","(Ljava/awt/geom/Arc2D;)V")=>Self::Copy,
    (Arc2D,"setArc",RECT)=>Self::FromRect(false),
    (ArcDouble,"<init>",RECT)=>Self::FromRect(false),
    (ArcFloat,"<init>","(Ljava/awt/geom/Rectangle2D;FFI)V")=>Self::FromRect(true),
    (Arc2D,"setArc","(Ljava/awt/geom/Point2D;Ljava/awt/geom/Dimension2D;DDI)V")=>Self::FromPoint,
    (Arc2D,"setArcByTangent","(Ljava/awt/geom/Point2D;Ljava/awt/geom/Point2D;Ljava/awt/geom/Point2D;D)V")=>Self::Tangent,
    (Arc2D,"setArcByCenter","(DDDDDI)V")=>Self::Center,
    (Arc2D,"makeBounds",BOUNDS)=>Self::BaseBounds,
    (ArcFloat|ArcDouble,"makeBounds",BOUNDS)=>Self::MakeBounds,
    (Arc2D,"getBounds2D","()Ljava/awt/geom/Rectangle2D;")=>Self::Geometry(op::BOUNDS,false),
    (Arc2D,"getStartPoint"|"getEndPoint","()Ljava/awt/geom/Point2D;")=>Self::Geometry(if name=="getStartPoint"{op::START}else{op::END},false),
    (Arc2D,"containsAngle","(D)Z")=>Self::Geometry(op::ANGLE,false),
    (Arc2D,"getPathIterator","(Ljava/awt/geom/AffineTransform;)Ljava/awt/geom/PathIterator;")=>Self::Path,
    (ArcIterator,"getWindingRule","()I")=>Self::Rule,
    (ArcIterator,"isDone","()Z")=>Self::Done,
    (ArcIterator,"next","()V")=>Self::Next,
    (ArcIterator,"currentSegment","([F)I"|"([D)I")=>Self::Segment(descriptor=="([F)I"),
    (Arc2D,"contains","(DDDD)Z")=>Self::Geometry(op::CONTAINS,false),
    (Arc2D,"intersects","(DDDD)Z")=>Self::Geometry(op::INTERSECTS,false),
    (Arc2D,"contains","(DD)Z")=>Self::Geometry(op::POINT,false),
    (Arc2D,"setAngleStart","(Ljava/awt/geom/Point2D;)V")=>Self::Geometry(op::SET_START,true),
    (Arc2D,"setAngles","(DDDD)V"|"(Ljava/awt/geom/Point2D;Ljava/awt/geom/Point2D;)V")=>Self::Geometry(op::SET_ANGLES,descriptor!="(DDDD)V"),
    (Arc2D,"equals","(Ljava/lang/Object;)Z")=>Self::Equals,
    (Arc2D,"hashCode","()I")=>Self::Hash,
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::MakeBounds | Self::BaseEmpty | Self::BaseType => PROTECTED,
            Self::BaseBounds => PROTECTED | ABSTRACT,
            Self::Abstract => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let float = l.classes.builtin(class) == Some(FLOAT);
        let get = |i: u32, c: &mut Vec<W<'static>>| {
            rectangle::get(class, 0, i, c);
            if float {
                c.push(W::F64PromoteF32);
            }
        };
        let put = |i: u32, arg: u32, demote: bool, c: &mut Vec<W<'static>>| {
            c.extend([W::LocalGet(0), cast(class), W::LocalGet(arg)]);
            if demote {
                c.push(W::F32DemoteF64);
            }
            c.push(W::StructSet {
                struct_type_index: class,
                field_index: i,
            });
        };
        let coord =
            |obj: u32, name: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>| -> Result<()> {
                c.extend([
                    W::LocalGet(obj),
                    W::Call(virtual_call(ARC, name, "()D", l)?),
                ]);
                Ok(())
            };
        match self {
            Self::Empty | Self::BaseEmpty => {}
            Self::Abstract | Self::BaseBounds => c.push(W::Unreachable),
            Self::SetType | Self::BaseType | Self::Set(_) => {
                let t = if matches!(self, Self::SetType | Self::BaseType) {
                    1
                } else {
                    7
                };
                c.extend([
                    W::LocalGet(t),
                    W::I32Const(2),
                    W::I32GtU,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::IllegalArgumentException, l, c);
                c.push(W::End);
                put(0, t, false, c);
                if let Self::Set(single) = self {
                    for i in 1..=6 {
                        put(i, i, float && !single, c);
                    }
                }
            }
            Self::GetType => rectangle::get(class, 0, 0, c),
            Self::Read(i) => get(i, c),
            Self::Angle(i) => put(i, 1, float, c),
            Self::IsEmpty => {
                for i in [3, 4] {
                    get(i, c);
                    c.extend([W::F64Const(0.0.into()), W::F64Le]);
                }
                c.push(W::I32Or);
            }
            Self::MakeBounds => {
                for i in 1..5 {
                    c.push(W::LocalGet(i));
                    if float {
                        c.push(W::F32DemoteF64);
                    }
                }
                c.push(W::StructNew(l.builtin_instance(if float {
                    rectangle::FLOAT
                } else {
                    rectangle::DOUBLE
                })));
            }
            Self::Copy | Self::Frame | Self::Center | Self::FromPoint | Self::FromRect(_) => {
                c.push(W::LocalGet(0));
                match self {
                    Self::Copy | Self::Frame => {
                        let obj = if matches!(self, Self::Copy) {
                            nonnull(1, l, c);
                            1
                        } else {
                            0
                        };
                        for (i, name) in NAMES.iter().enumerate() {
                            if obj == 0 && i < 4 {
                                c.push(W::LocalGet(i as u32 + 1));
                            } else {
                                coord(obj, name, l, c)?;
                            }
                        }
                        c.extend([
                            W::LocalGet(obj),
                            W::Call(virtual_call(ARC, "getArcType", "()I", l)?),
                        ]);
                    }
                    Self::Center => {
                        for i in 1..=2 {
                            c.extend([W::LocalGet(i), W::LocalGet(3), W::F64Sub]);
                        }
                        for _ in 0..2 {
                            c.extend([W::LocalGet(3), W::LocalGet(3), W::F64Add]);
                        }
                        c.extend((4..=6).map(W::LocalGet));
                    }
                    _ => {
                        let pair = matches!(self, Self::FromPoint);
                        nonnull(1, l, c);
                        if pair {
                            nonnull(2, l, c);
                        }
                        for (i, name) in NAMES[..4].iter().enumerate() {
                            let (obj, owner) = if !pair {
                                (1, Rectangle2D)
                            } else if i < 2 {
                                (1, Point2D)
                            } else {
                                (2, Dimension2D)
                            };
                            c.extend([
                                W::LocalGet(obj),
                                W::Call(virtual_call(Builtin::Desktop(owner), name, "()D", l)?),
                            ]);
                        }
                        let start = if pair { 3 } else { 2 };
                        for i in start..start + 2 {
                            c.push(W::LocalGet(i));
                            if matches!(self, Self::FromRect(true)) {
                                c.push(W::F64PromoteF32);
                            }
                        }
                        c.push(W::LocalGet(start + 2));
                    }
                }
                c.push(W::Call(virtual_call(ARC, "setArc", SET, l)?));
            }
            Self::Tangent => {
                c.extend([W::LocalGet(0), W::I32Const(op::TANGENT), W::I32Const(0)]);
                for index in 1..=3 {
                    nonnull(index, l, c);
                    for name in ["getX", "getY"] {
                        c.extend([
                            W::LocalGet(index),
                            W::Call(virtual_call(Builtin::Desktop(Point2D), name, "()D", l)?),
                        ]);
                    }
                }
                c.extend([
                    W::LocalGet(4),
                    W::F64Const(0.0.into()),
                    W::F64Const(0.0.into()),
                    W::F64Const(0.0.into()),
                    W::Call(l.import(Import::ArcGeometry)),
                    W::LocalSet(6),
                    W::LocalSet(5),
                    W::LocalGet(4),
                    W::LocalGet(5),
                    W::LocalGet(6),
                    W::LocalGet(0),
                    W::Call(virtual_call(ARC, "getArcType", "()I", l)?),
                    W::Call(virtual_call(ARC, "setArcByCenter", "(DDDDDI)V", l)?),
                ]);
                return Ok(vec![ValType::F64; 2]);
            }
            Self::Path => {
                // Keep the transform live and snapshot the geometry at construction.
                for name in NAMES {
                    coord(0, name, l, c)?;
                }
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(ARC, "getArcType", "()I", l)?),
                    W::I32Const(0),
                    W::LocalGet(1),
                    W::StructNew(l.builtin_instance(Builtin::Desktop(ArcIterator))),
                ]);
            }
            Self::Rule => c.push(W::I32Const(1)),
            Self::Next => {
                c.extend([W::LocalGet(0), cast(class)]);
                rectangle::get(class, 0, INDEX, c);
                c.extend([
                    W::I32Const(1),
                    W::I32Add,
                    W::StructSet {
                        struct_type_index: class,
                        field_index: INDEX,
                    },
                ]);
            }
            Self::Done => {
                segment(class, l, c);
                for _ in 0..6 {
                    c.push(W::Drop);
                }
                c.extend([W::I32Const(0), W::I32LtS]);
            }
            Self::Segment(single) => return read_segment(class, single, l, c),
            Self::Geometry(mode, objects) => {
                if objects {
                    nonnull(1, l, c);
                    if mode == op::SET_ANGLES {
                        nonnull(2, l, c);
                    }
                }
                if mode == op::BOUNDS {
                    c.push(W::LocalGet(0));
                }
                c.extend([
                    W::I32Const(mode),
                    W::LocalGet(0),
                    W::Call(virtual_call(ARC, "getArcType", "()I", l)?),
                ]);
                for name in NAMES {
                    coord(0, name, l, c)?;
                }
                let count = match mode {
                    op::ANGLE => 1,
                    op::POINT | op::SET_START => 2,
                    op::SET_ANGLES | op::CONTAINS | op::INTERSECTS => 4,
                    _ => 0,
                };
                for i in 0..4 {
                    if i >= count {
                        c.push(W::F64Const(0.0.into()));
                    } else if objects {
                        c.extend([
                            W::LocalGet(1 + i / 2),
                            W::Call(virtual_call(
                                Builtin::Desktop(Point2D),
                                NAMES[(i % 2) as usize],
                                "()D",
                                l,
                            )?),
                        ]);
                    } else {
                        c.push(W::LocalGet(1 + i));
                    }
                }
                c.push(W::Call(l.import(Import::ArcGeometry)));
                match mode {
                    op::BOUNDS => c.push(W::Call(virtual_call_from(
                        class,
                        ARC,
                        "makeBounds",
                        BOUNDS,
                        l,
                    )?)),
                    op::START | op::END => c.extend([
                        W::Drop,
                        W::Drop,
                        W::StructNew(l.builtin_instance(point::DOUBLE)),
                    ]),
                    op::SET_START | op::SET_ANGLES => {
                        let first = if mode == op::SET_START {
                            2
                        } else if objects {
                            3
                        } else {
                            5
                        };
                        c.extend([W::Drop, W::Drop, W::LocalSet(first + 1), W::LocalSet(first)]);
                        for (i, name) in ["setAngleStart", "setAngleExtent"].iter().enumerate() {
                            c.extend([
                                W::LocalGet(0),
                                W::LocalGet(first + i as u32),
                                W::Call(virtual_call(ARC, name, "(D)V", l)?),
                            ]);
                            if mode == op::SET_START {
                                break;
                            }
                        }
                        return Ok(vec![ValType::F64; 2]);
                    }
                    _ => c.extend([W::Drop, W::Drop, W::Drop, W::I32TruncF64S]),
                }
            }
            Self::Equals => {
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                for obj in 0..2 {
                    rectangle::get(class, obj, 0, c);
                }
                c.push(W::I32Eq);
                for name in NAMES {
                    for obj in 0..2 {
                        coord(obj, name, l, c)?;
                    }
                    c.extend([W::F64Eq, W::I32And]);
                }
            }
            Self::Hash => {
                let bits = static_call(
                    class,
                    Builtin::Wrapper(crate::wasm::bytecode::boxing::Primitive::Double),
                    "doubleToLongBits",
                    "(D)J",
                    l,
                )?;
                for (name, w) in NAMES.into_iter().zip([1, 37, 43, 47, 53, 59]) {
                    coord(0, name, l, c)?;
                    c.push(W::Call(bits));
                    if w > 1 {
                        c.extend([W::I64Const(w), W::I64Mul, W::I64Add]);
                    }
                }
                rectangle::get(class, 0, 0, c);
                c.extend([
                    W::I64ExtendI32S,
                    W::I64Const(61),
                    W::I64Mul,
                    W::I64Add,
                    W::LocalTee(1),
                    W::LocalGet(1),
                    W::I64Const(32),
                    W::I64ShrU,
                    W::I64Xor,
                    W::I32WrapI64,
                ]);
                return Ok(vec![ValType::I64]);
            }
        }
        Ok(vec![])
    }
}

const INDEX: u32 = 7;
const TRANSFORM: u32 = 8;

fn segment<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    for slot in 0..=INDEX {
        rectangle::get(class, 0, slot, c);
    }
    c.push(W::Call(l.import(Import::ArcSegment)));
}

fn read_segment<R: Read + Seek>(
    class: u32,
    single: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = l.classes.load(if single { "[F" } else { "[D" })?;
    let descriptor = if single { "([FI[FII)V" } else { "([DI[DII)V" };
    const TAG: u32 = 2;
    const FIRST: u32 = 3;
    segment(class, l, c);
    for i in (0..6).rev() {
        c.push(W::LocalSet(FIRST + i));
    }
    c.extend([
        W::LocalTee(TAG),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::NoSuchElementException),
        literal("arc iterator out of bounds", l),
        c,
    );
    c.extend([
        W::End,
        W::LocalGet(TAG),
        W::I32Const(4),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(4),
        W::Return,
        W::End,
    ]);
    nonnull(1, l, c);
    for i in 0..6 {
        if i == 2 {
            c.extend([
                W::LocalGet(TAG),
                W::I32Const(3),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
        }
        c.extend([
            W::LocalGet(1),
            cast(array),
            W::ArrayLen,
            W::I32Const(i),
            W::I32LeU,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
        c.extend([
            W::End,
            W::LocalGet(1),
            cast(array),
            W::I32Const(i),
            W::LocalGet(FIRST + i as u32),
        ]);
        if single {
            c.push(W::F32DemoteF64);
        }
        c.push(W::ArraySet(array));
    }
    c.push(W::End);
    rectangle::get(class, 0, TRANSFORM, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    rectangle::get(class, 0, TRANSFORM, c);
    c.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::LocalGet(1),
        W::I32Const(0),
        W::I32Const(3),
        W::I32Const(1),
        W::LocalGet(TAG),
        W::I32Const(3),
        W::I32Eq,
        W::Select,
        W::Call(virtual_call(
            Builtin::Desktop(AffineTransform),
            "transform",
            descriptor,
            l,
        )?),
        W::End,
        W::LocalGet(TAG),
    ]);
    let mut locals = vec![ValType::I32];
    locals.extend([ValType::F64; 6]);
    Ok(locals)
}
