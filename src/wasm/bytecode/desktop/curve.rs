//! Mutable quadratic and cubic Bézier curves. All calculations use double
//! precision, including subdivision when a destination stores floats.
use super::*;
use crate::wasm::bytecode::{
    collections,
    documents::{cast, nonnull, throw},
};

const Q: &str = "(DDDDDD)V";
const C: &str = "(DDDDDDDD)V";
const POINT: &str = "()Ljava/awt/geom/Point2D;";
const QS: &str = "(Ljava/awt/geom/QuadCurve2D;Ljava/awt/geom/QuadCurve2D;)V";
const CS: &str = "(Ljava/awt/geom/CubicCurve2D;Ljava/awt/geom/CubicCurve2D;)V";
const ITER: &str = "(Ljava/awt/geom/AffineTransform;)Ljava/awt/geom/PathIterator;";
const FLAT: &str = "(Ljava/awt/geom/AffineTransform;D)Ljava/awt/geom/PathIterator;";
const SPLIT: &str = "([DI[DI[DI)V";
const QUAD: &[&str] = &["getX1", "getY1", "getCtrlX", "getCtrlY", "getX2", "getY2"];
const CUBIC: &[&str] = &[
    "getX1",
    "getY1",
    "getCtrlX1",
    "getCtrlY1",
    "getCtrlX2",
    "getCtrlY2",
    "getX2",
    "getY2",
];

pub(in crate::wasm::bytecode) fn slot(name: &str, cubic: bool) -> Option<u32> {
    let names: &[&str] = if cubic {
        &[
            "x1", "y1", "ctrlx1", "ctrly1", "ctrlx2", "ctrly2", "x2", "y2",
        ]
    } else {
        &["x1", "y1", "ctrlx", "ctrly", "x2", "y2"]
    };
    names.iter().position(|&s| s == name).map(|i| i as u32)
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Solve(bool, bool),
    Region {
        rect: bool,
        object: bool,
        intersects: bool,
    },
    Abstract,
    Empty,
    Set(bool),
    Read(&'static str),
    Point(u32),
    Copy,
    Points,
    Array(bool),
    Bounds,
    IntegerBounds,
    Clone,
    Flat(bool, bool, bool),
    Split(bool, bool),
    Iterator(bool),
    Winding,
    Done,
    Next,
    Segment(bool),
}
impl Method {
    runtime_methods! {
     [pub(super) fn] class,name,descriptor=>Self;
     (QuadCurve2D|CubicCurve2D,"contains","(DD)Z"|"(Ljava/awt/geom/Point2D;)Z")=>Self::Region{rect:false,object:descriptor.starts_with("(L"),intersects:false},
     (QuadCurve2D|CubicCurve2D,"contains"|"intersects","(DDDD)Z"|"(Ljava/awt/geom/Rectangle2D;)Z")=>Self::Region{rect:true,object:descriptor.starts_with("(L"),intersects:name=="intersects"},
     (QuadCurve2D,"solveQuadratic","([D)I"|"([D[D)I")=>Self::Solve(false,descriptor=="([D)I"),
     (CubicCurve2D,"solveCubic","([D)I"|"([D[D)I")=>Self::Solve(true,descriptor=="([D)I"),
     (QuadCurve2D|CubicCurve2D,"getX1"|"getY1"|"getX2"|"getY2","()D")=>Self::Abstract,
     (QuadCurve2D,"getCtrlX"|"getCtrlY","()D")=>Self::Abstract,
     (CubicCurve2D,"getCtrlX1"|"getCtrlY1"|"getCtrlX2"|"getCtrlY2","()D")=>Self::Abstract,
     (QuadCurve2D|CubicCurve2D,"getP1"|"getP2",POINT)=>Self::Abstract,
     (QuadCurve2D,"getCtrlPt",POINT)=>Self::Abstract,
     (CubicCurve2D,"getCtrlP1"|"getCtrlP2",POINT)=>Self::Abstract,
     (QuadCurve2D,"setCurve",Q)=>Self::Abstract,
     (CubicCurve2D,"setCurve",C)=>Self::Abstract,
     (QuadFloat|QuadDouble|CubicFloat|CubicDouble,"<init>","()V")=>Self::Empty,
     (QuadDouble,"<init>",Q)=>Self::Set(false),
     (CubicDouble,"<init>",C)=>Self::Set(false),
     (QuadDouble|QuadFloat,"setCurve",Q)=>Self::Set(false),
     (CubicDouble|CubicFloat,"setCurve",C)=>Self::Set(false),
     (QuadFloat,"<init>"|"setCurve","(FFFFFF)V")=>Self::Set(true),
     (CubicFloat,"<init>"|"setCurve","(FFFFFFFF)V")=>Self::Set(true),
     (QuadDouble|QuadFloat,"getX1"|"getY1"|"getCtrlX"|"getCtrlY"|"getX2"|"getY2","()D")=>Self::Read(*QUAD.iter().find(|&&s|s==name).unwrap()),
     (CubicDouble|CubicFloat,"getX1"|"getY1"|"getCtrlX1"|"getCtrlY1"|"getCtrlX2"|"getCtrlY2"|"getX2"|"getY2","()D")=>Self::Read(*CUBIC.iter().find(|&&s|s==name).unwrap()),
     (QuadDouble|QuadFloat|CubicDouble|CubicFloat,"getP1",POINT)=>Self::Point(0),
     (QuadDouble|QuadFloat,"getCtrlPt",POINT)=>Self::Point(2),
     (CubicDouble|CubicFloat,"getCtrlP1",POINT)=>Self::Point(2),
     (QuadDouble|QuadFloat,"getP2",POINT)=>Self::Point(4),
     (CubicDouble|CubicFloat,"getCtrlP2",POINT)=>Self::Point(4),
     (CubicDouble|CubicFloat,"getP2",POINT)=>Self::Point(6),
     (QuadCurve2D|CubicCurve2D|QuadDouble|QuadFloat|CubicDouble|CubicFloat,"getBounds2D","()Ljava/awt/geom/Rectangle2D;")=>Self::Bounds,
     (QuadCurve2D,"setCurve","(Ljava/awt/geom/QuadCurve2D;)V")=>Self::Copy,
     (CubicCurve2D,"setCurve","(Ljava/awt/geom/CubicCurve2D;)V")=>Self::Copy,
     (QuadCurve2D,"setCurve","(Ljava/awt/geom/Point2D;Ljava/awt/geom/Point2D;Ljava/awt/geom/Point2D;)V")=>Self::Points,
     (CubicCurve2D,"setCurve","(Ljava/awt/geom/Point2D;Ljava/awt/geom/Point2D;Ljava/awt/geom/Point2D;Ljava/awt/geom/Point2D;)V")=>Self::Points,
     (QuadCurve2D|CubicCurve2D,"setCurve","([DI)V"|"([Ljava/awt/geom/Point2D;I)V")=>Self::Array(descriptor!="([DI)V"),
     (QuadCurve2D|CubicCurve2D,"getBounds","()Ljava/awt/Rectangle;")=>Self::IntegerBounds,
     (QuadCurve2D|CubicCurve2D,"clone","()Ljava/lang/Object;")=>Self::Clone,
     (QuadCurve2D|CubicCurve2D,"getFlatnessSq"|"getFlatness","()D"|"([DI)D")=>Self::Flat(name.ends_with("Sq"),descriptor!="()D",descriptor!="()D"),
     (QuadCurve2D,"getFlatnessSq"|"getFlatness","(DDDDDD)D")=>Self::Flat(name.ends_with("Sq"),true,false),
     (CubicCurve2D,"getFlatnessSq"|"getFlatness","(DDDDDDDD)D")=>Self::Flat(name.ends_with("Sq"),true,false),
     (QuadCurve2D,"subdivide",QS)=>Self::Split(false,false),
     (CubicCurve2D,"subdivide",CS)=>Self::Split(false,false),
     (QuadCurve2D,"subdivide","(Ljava/awt/geom/QuadCurve2D;Ljava/awt/geom/QuadCurve2D;Ljava/awt/geom/QuadCurve2D;)V")=>Self::Split(true,false),
     (CubicCurve2D,"subdivide","(Ljava/awt/geom/CubicCurve2D;Ljava/awt/geom/CubicCurve2D;Ljava/awt/geom/CubicCurve2D;)V")=>Self::Split(true,false),
     (QuadCurve2D|CubicCurve2D,"subdivide",SPLIT)=>Self::Split(true,true),
     (QuadCurve2D|CubicCurve2D,"getPathIterator",ITER|FLAT)=>Self::Iterator(descriptor==FLAT),
     (QuadIterator|CubicIterator,"getWindingRule","()I")=>Self::Winding,
     (QuadIterator|CubicIterator,"isDone","()Z")=>Self::Done,
     (QuadIterator|CubicIterator,"next","()V")=>Self::Next,
     (QuadIterator|CubicIterator,"currentSegment","([D)I"|"([F)I")=>Self::Segment(descriptor=="([F)I"),
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Solve(..) | Self::Flat(_, true, _) | Self::Split(true, _) => STATIC,
                _ => 0,
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let kind = l.classes.builtin(class);
        let cubic = matches!(
            kind,
            Some(Builtin::Desktop(
                CubicCurve2D | CubicFloat | CubicDouble | CubicIterator
            ))
        );
        let float = matches!(kind, Some(Builtin::Desktop(QuadFloat | CubicFloat)));
        let (base, names, set) = if cubic {
            (Builtin::Desktop(CubicCurve2D), CUBIC, C)
        } else {
            (Builtin::Desktop(QuadCurve2D), QUAD, Q)
        };
        let n = names.len() as u32;
        let mut locals = vec![];
        match self {
            Self::Region {
                rect,
                object,
                intersects,
            } => {
                if object {
                    nonnull(1, l, c);
                }
                c.push(W::I32Const(
                    i32::from(cubic) + 2 * i32::from(rect) + 4 * i32::from(intersects),
                ));
                coordinates(base, names, cubic, l, c)?;
                let arg = Builtin::Desktop(if rect { Rectangle2D } else { Point2D });
                for (i, name) in ["getX", "getY", "getWidth", "getHeight"]
                    .into_iter()
                    .enumerate()
                {
                    if !rect && i >= 2 {
                        c.push(W::F64Const(0.0.into()));
                    } else if object {
                        c.extend([W::LocalGet(1), W::Call(virtual_call(arg, name, "()D", l)?)]);
                    } else {
                        c.push(W::LocalGet(i as u32 + 1));
                    }
                }
                c.push(W::Call(
                    l.import(crate::wasm::archive_runtime::Import::CurveRegion),
                ));
            }
            Self::Solve(is_cubic, inplace) => {
                return super::curve_roots::emit(is_cubic, inplace, l, c);
            }
            Self::Abstract => c.push(W::Unreachable),
            Self::Empty => {}
            Self::Set(single) => {
                for i in 0..n {
                    c.extend([W::LocalGet(0), cast(class), W::LocalGet(i + 1)]);
                    if float && !single {
                        c.push(W::F32DemoteF64);
                    }
                    c.push(W::StructSet {
                        struct_type_index: class,
                        field_index: i,
                    });
                }
            }
            Self::Read(name) => {
                rectangle::get(
                    class,
                    0,
                    names.iter().position(|&s| s == name).unwrap() as u32,
                    c,
                );
                if float {
                    c.push(W::F64PromoteF32);
                }
            }
            Self::Point(i) => {
                for j in i..i + 2 {
                    rectangle::get(class, 0, j, c);
                }
                c.push(W::StructNew(l.builtin_instance(if float {
                    point::FLOAT
                } else {
                    point::DOUBLE
                })));
            }
            Self::Copy | Self::Points | Self::Array(_) => {
                c.push(W::LocalGet(0));
                if matches!(self, Self::Copy | Self::Array(_)) {
                    nonnull(1, l, c);
                }
                for i in 0..n {
                    match self {
                        Self::Copy => c.extend([
                            W::LocalGet(1),
                            W::Call(virtual_call(base, names[i as usize], "()D", l)?),
                        ]),
                        Self::Array(false) => read_array(1, i, false, l, c)?,
                        _ => {
                            if matches!(self, Self::Array(true)) {
                                if locals.is_empty() {
                                    locals.push(PAYLOAD);
                                }
                                read_array(1, i / 2, true, l, c)?;
                                c.push(W::LocalSet(3));
                            }
                            let p = if locals.is_empty() { 1 + i / 2 } else { 3 };
                            nonnull(p, l, c);
                            c.extend([
                                W::LocalGet(p),
                                W::Call(virtual_call(
                                    Builtin::Desktop(Point2D),
                                    if i % 2 == 0 { "getX" } else { "getY" },
                                    "()D",
                                    l,
                                )?),
                            ]);
                        }
                    }
                }
                c.push(W::Call(virtual_call(base, "setCurve", set, l)?));
            }
            Self::Clone => point::clone_shape(class, l, c)?,
            Self::IntegerBounds => c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Desktop(Shape),
                    "getBounds2D",
                    "()Ljava/awt/geom/Rectangle2D;",
                    l,
                )?),
                W::Call(virtual_call(
                    Builtin::Desktop(Shape),
                    "getBounds",
                    "()Ljava/awt/Rectangle;",
                    l,
                )?),
            ]),
            Self::Bounds if l.classes.target_release() >= 21 || kind == Some(base) => {
                c.push(W::I32Const(i32::from(cubic)));
                coordinates(base, names, cubic, l, c)?;
                c.push(W::Call(
                    l.import(crate::wasm::archive_runtime::Import::CurveBounds),
                ));
                c.push(W::StructNew(l.builtin_instance(rectangle::DOUBLE)));
            }
            Self::Bounds => {
                for high in [false, true] {
                    for axis in 0..2 {
                        for max in (0..=high as u32).rev() {
                            for i in (axis..n).step_by(2) {
                                rectangle::get(class, 0, i, c);
                                if i > 1 {
                                    c.push(match (float, max) {
                                        (true, 0) => W::F32Min,
                                        (true, _) => W::F32Max,
                                        (false, 0) => W::F64Min,
                                        _ => W::F64Max,
                                    });
                                }
                            }
                        }
                        if high {
                            c.push(if float { W::F32Sub } else { W::F64Sub });
                        }
                    }
                }
                c.push(W::StructNew(l.builtin_instance(if float {
                    rectangle::FLOAT
                } else {
                    rectangle::DOUBLE
                })));
            }
            Self::Flat(sq, stat, array) => {
                if array {
                    nonnull(0, l, c);
                }
                let dist = static_call(
                    class,
                    Builtin::Desktop(Line2D),
                    "ptSegDistSq",
                    "(DDDDDD)D",
                    l,
                )?;
                for p in (2..n - 2).step_by(2) {
                    for i in [0, 1, n - 2, n - 1, p, p + 1] {
                        if array {
                            read_array(0, i, false, l, c)?;
                        } else if stat {
                            c.push(W::LocalGet(i));
                        } else {
                            c.extend([
                                W::LocalGet(0),
                                W::Call(virtual_call(base, names[i as usize], "()D", l)?),
                            ]);
                        }
                    }
                    c.push(W::Call(dist));
                    if p > 2 {
                        c.push(W::F64Max);
                    }
                }
                if !sq {
                    c.push(W::F64Sqrt);
                }
            }
            Self::Split(_, array) => {
                // Build de Casteljau's triangle before writing either destination:
                // input and both outputs may share the same object or array.
                let mut row = if array { 6 } else { 3 };
                nonnull(0, l, c);
                for i in 0..n {
                    if array {
                        read_array(0, i, false, l, c)?;
                    } else {
                        c.extend([
                            W::LocalGet(0),
                            W::Call(virtual_call(base, names[i as usize], "()D", l)?),
                        ]);
                    }
                    c.push(W::LocalSet(row + i));
                    locals.push(ValType::F64);
                }
                let mut left = vec![];
                let mut right = vec![];
                for count in (2..=n).rev().step_by(2) {
                    left.push(row);
                    right.push(row + count - 2);
                    for i in 0..count - 2 {
                        c.extend([
                            W::LocalGet(row + i),
                            W::LocalGet(row + i + 2),
                            W::F64Add,
                            W::F64Const(0.5.into()),
                            W::F64Mul,
                            W::LocalSet(row + count + i),
                        ]);
                        locals.push(ValType::F64);
                    }
                    row += count;
                }
                right.reverse();
                for (dst, points) in [
                    (if array { 2 } else { 1 }, left),
                    (if array { 4 } else { 2 }, right),
                ] {
                    c.extend([
                        W::LocalGet(dst),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    if !array {
                        c.push(W::LocalGet(dst));
                    }
                    for i in 0..n {
                        let src = points[(i / 2) as usize] + i % 2;
                        if array {
                            let arr = l.classes.load("[D")?;
                            array_slot(arr, dst, i, l, c);
                            c.extend([W::LocalGet(src), W::ArraySet(arr)]);
                        } else {
                            c.push(W::LocalGet(src));
                        }
                    }
                    if !array {
                        c.push(W::Call(virtual_call(base, "setCurve", set, l)?));
                    }
                    c.push(W::End);
                }
            }
            Self::Iterator(flat) => {
                if flat {
                    let (ty, ctor) = collections::constructor(
                        class,
                        Builtin::Desktop(FlatteningPathIterator),
                        "(Ljava/awt/geom/PathIterator;D)V",
                        l,
                    )?;
                    locals.push(PAYLOAD);
                    c.extend([
                        W::StructNewDefault(ty),
                        W::LocalTee(3),
                        W::LocalGet(0),
                        W::LocalGet(1),
                        W::Call(virtual_call(base, "getPathIterator", ITER, l)?),
                        W::LocalGet(2),
                        W::Call(ctor),
                        W::LocalGet(3),
                    ]);
                } else {
                    c.extend([
                        W::LocalGet(0),
                        W::LocalGet(1),
                        W::I32Const(0),
                        W::StructNew(l.builtin_instance(Builtin::Desktop(if cubic {
                            CubicIterator
                        } else {
                            QuadIterator
                        }))),
                    ]);
                }
            }
            Self::Winding => c.push(W::I32Const(1)),
            Self::Next => {
                c.extend([W::LocalGet(0), cast(class)]);
                rectangle::get(class, 0, 2, c);
                c.extend([
                    W::I32Const(1),
                    W::I32Add,
                    W::StructSet {
                        struct_type_index: class,
                        field_index: 2,
                    },
                ]);
            }
            Self::Done | Self::Segment(_) => {
                rectangle::get(class, 0, 2, c);
                c.extend([W::I32Const(1), W::I32GtS]);
                if let Self::Segment(single) = self {
                    c.push(W::If(BlockType::Empty));
                    throw(Builtin::NoSuchElementException, l, c);
                    c.push(W::End);
                    nonnull(1, l, c);
                    let a = l.classes.load(if single { "[F" } else { "[D" })?;
                    rectangle::get(class, 0, 2, c);
                    c.push(W::If(BlockType::Result(ValType::I32)));
                    for (start, count, kind) in [(2, n - 2, if cubic { 3 } else { 2 }), (0, 2, 0)] {
                        for i in 0..count {
                            c.extend([
                                W::LocalGet(1),
                                cast(a),
                                W::ArrayLen,
                                W::I32Const(i as i32),
                                W::I32LeU,
                                W::If(BlockType::Empty),
                            ]);
                            throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
                            c.extend([W::End, W::LocalGet(1), cast(a), W::I32Const(i as i32)]);
                            rectangle::get(class, 0, 0, c);
                            c.push(W::Call(virtual_call(
                                base,
                                names[(start + i) as usize],
                                "()D",
                                l,
                            )?));
                            if single {
                                c.push(W::F32DemoteF64);
                            }
                            c.push(W::ArraySet(a));
                        }
                        rectangle::get(class, 0, 1, c);
                        c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                        rectangle::get(class, 0, 1, c);
                        c.extend([
                            W::LocalGet(1),
                            W::I32Const(0),
                            W::LocalGet(1),
                            W::I32Const(0),
                            W::I32Const((count / 2) as i32),
                            W::Call(virtual_call(
                                Builtin::Desktop(AffineTransform),
                                "transform",
                                if single { "([FI[FII)V" } else { "([DI[DII)V" },
                                l,
                            )?),
                            W::End,
                            W::I32Const(kind),
                            if start == 2 { W::Else } else { W::End },
                        ]);
                    }
                }
            }
        }
        Ok(locals)
    }
}

fn array_slot<R: Read + Seek>(
    a: u32,
    obj: u32,
    index: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let position = || [W::LocalGet(obj + 1), W::I32Const(index as i32), W::I32Add];
    c.extend(position());
    c.extend([
        W::LocalGet(obj),
        cast(a),
        W::ArrayLen,
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
    c.extend([W::End, W::LocalGet(obj), cast(a)]);
    c.extend(position());
}
fn read_array<R: Read + Seek>(
    obj: u32,
    index: u32,
    points: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let a = l.classes.load(if points {
        "[Ljava/awt/geom/Point2D;"
    } else {
        "[D"
    })?;
    array_slot(a, obj, index, l, c);
    c.push(W::ArrayGet(a));
    Ok(())
}

fn coordinates<R: Read + Seek>(
    base: Builtin,
    names: &[&str],
    cubic: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    for (i, name) in names.iter().enumerate() {
        if !cubic && i == 4 {
            c.extend([W::F64Const(0.0.into()), W::F64Const(0.0.into())]);
        }
        c.extend([W::LocalGet(0), W::Call(virtual_call(base, name, "()D", l)?)]);
    }
    Ok(())
}
