//! Line2D and its two mutable endpoint representations.
use super::*;
use crate::wasm::bytecode::documents::{cast, nonnull, throw};

pub(in crate::wasm::bytecode) const FLOAT: Builtin = Builtin::Desktop(LineFloat);
pub(in crate::wasm::bytecode) const DOUBLE: Builtin = Builtin::Desktop(LineDouble);
const LINE: Builtin = Builtin::Desktop(Line2D);
const RECT: Builtin = Builtin::Desktop(Rectangle2D);
const POINTS: &str = "(Ljava/awt/geom/Point2D;Ljava/awt/geom/Point2D;)V";
const POINT: &str = "(Ljava/awt/geom/Point2D;)D";
const SET: &str = "(DDDD)V";
const HIT: &str = "(DDDD)Z";
const TEST: &str = "(Ljava/awt/geom/Line2D;)Z";
const DIST: &str = "(DDDDDD)D";
const SIDE: &str = "(DDDDDD)I";
const CROSS: &str = "(DDDDDDDD)Z";
const GETTERS: [&str; 4] = ["getX1", "getY1", "getX2", "getY2"];

pub(in crate::wasm::bytecode) fn slot(name: &str) -> Option<u32> {
    ["x1", "y1", "x2", "y2"]
        .iter()
        .position(|&n| n == name)
        .map(|i| i as u32)
}
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Empty,
    Set(bool),
    SetPoints,
    Copy,
    Coord(u32),
    Endpoint(u32),
    Bounds,
    IntegerBounds,
    Contains,
    Intersect(bool),
    IntersectLine(bool),
    RectLine,
    Clone,
    Side,
    Cross,
    Distance(bool, bool),
    Measure(bool, bool, bool, bool),
    Iterator,
    Winding,
    Next,
    Done,
    Read(bool),
}
impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::desktop) fn] class,name,descriptor=>Self;
        (Line2D,"getX1"|"getY1"|"getX2"|"getY2","()D")=>Self::Abstract,
        (Line2D,"getP1"|"getP2","()Ljava/awt/geom/Point2D;")=>Self::Abstract,
        (Line2D,"setLine",SET)=>Self::Abstract,
        (LineDouble|LineFloat,"<init>","()V")=>Self::Empty,
        (LineDouble,"<init>",SET)=>Self::Set(false),
        (LineDouble|LineFloat,"setLine",SET)=>Self::Set(false),
        (LineFloat,"<init>"|"setLine","(FFFF)V")=>Self::Set(true),
        (LineDouble|LineFloat,"<init>",POINTS)=>Self::SetPoints,
        (Line2D,"setLine",POINTS)=>Self::SetPoints,
        (Line2D,"setLine","(Ljava/awt/geom/Line2D;)V")=>Self::Copy,
        (LineDouble|LineFloat,"getX1"|"getY1"|"getX2"|"getY2","()D")=>Self::Coord(GETTERS.iter().position(|&n|n==name).unwrap() as u32),
        (LineDouble|LineFloat,"getP1"|"getP2","()Ljava/awt/geom/Point2D;")=>Self::Endpoint(if name=="getP1"{0}else{2}),
        (LineDouble|LineFloat,"getBounds2D","()Ljava/awt/geom/Rectangle2D;")=>Self::Bounds,
        (Line2D,"getBounds","()Ljava/awt/Rectangle;")=>Self::IntegerBounds,
        (Line2D,"clone","()Ljava/lang/Object;")=>Self::Clone,
        (Line2D,"contains",HIT|"(DD)Z"|"(Ljava/awt/geom/Point2D;)Z"|"(Ljava/awt/geom/Rectangle2D;)Z")=>Self::Contains,
        (Line2D,"intersects",HIT|"(Ljava/awt/geom/Rectangle2D;)Z")=>Self::Intersect(descriptor==HIT),
        (Line2D,"intersectsLine",HIT|TEST)=>Self::IntersectLine(descriptor==HIT),
        (Rectangle2D,"intersectsLine",TEST)=>Self::RectLine,
        (Line2D,"relativeCCW",SIDE)=>Self::Side,
        (Line2D,"linesIntersect",CROSS)=>Self::Cross,
        (Line2D,"ptSegDist"|"ptSegDistSq"|"ptLineDist"|"ptLineDistSq",DIST)=>Self::Distance(name.starts_with("ptSeg"),name.ends_with("Sq")),
        (Line2D,"ptSegDist"|"ptSegDistSq"|"ptLineDist"|"ptLineDistSq","(DD)D"|POINT)=>Self::Measure(descriptor==POINT,false,name.starts_with("ptSeg"),name.ends_with("Sq")),
        (Line2D,"relativeCCW","(DD)I"|"(Ljava/awt/geom/Point2D;)I")=>Self::Measure(descriptor!="(DD)I",true,false,false),
        (Line2D,"getPathIterator","(Ljava/awt/geom/AffineTransform;)Ljava/awt/geom/PathIterator;"|"(Ljava/awt/geom/AffineTransform;D)Ljava/awt/geom/PathIterator;")=>Self::Iterator,
        (LineIterator,"isDone","()Z")=>Self::Done,
        (LineIterator,"getWindingRule","()I")=>Self::Winding,
        (LineIterator,"next","()V")=>Self::Next,
        (LineIterator,"currentSegment","([F)I"|"([D)I")=>Self::Read(descriptor=="([F)I"),
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Side | Self::Cross | Self::Distance(..) => STATIC,
                _ => 0,
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let float = l.classes.builtin(class) == Some(FLOAT);
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Empty => {}
            Self::Set(single) => {
                for i in 0..4 {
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
            Self::Copy | Self::SetPoints => {
                c.push(W::LocalGet(0));
                if matches!(self, Self::Copy) {
                    endpoints(1, l, c)?;
                } else {
                    point_xy(1, l, c)?;
                    point_xy(2, l, c)?;
                }
                c.push(W::Call(virtual_call(LINE, "setLine", SET, l)?));
            }
            Self::Coord(i) => {
                rectangle::get(class, 0, i, c);
                if float {
                    c.push(W::F64PromoteF32);
                }
            }
            Self::Endpoint(i) => {
                for j in [i, i + 1] {
                    rectangle::get(class, 0, j, c);
                }
                c.push(W::StructNew(l.builtin_instance(if float {
                    point::FLOAT
                } else {
                    point::DOUBLE
                })));
            }
            Self::Bounds => {
                // Select the second endpoint on ties, including signed
                // zeros. A NaN first coordinate must not replace a finite second.
                let scalar = if float { ValType::F32 } else { ValType::F64 };
                for span in [false, true] {
                    for axis in 0..2 {
                        rectangle::get(class, 0, axis, c);
                        rectangle::get(class, 0, axis + 2, c);
                        c.push(if float { W::F32Lt } else { W::F64Lt });
                        c.push(W::If(BlockType::Result(scalar)));
                        for (lo, hi) in [(axis, axis + 2), (axis + 2, axis)] {
                            if span {
                                rectangle::get(class, 0, hi, c);
                            }
                            rectangle::get(class, 0, lo, c);
                            if span {
                                c.push(if float { W::F32Sub } else { W::F64Sub });
                            }
                            c.push(if lo == axis { W::Else } else { W::End });
                        }
                    }
                }
                c.push(W::StructNew(l.builtin_instance(if float {
                    rectangle::FLOAT
                } else {
                    rectangle::DOUBLE
                })));
            }
            Self::IntegerBounds => {
                c.extend([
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
                ]);
            }
            Self::Contains => c.push(W::I32Const(0)),
            Self::Clone => point::clone_shape(class, l, c)?,
            Self::Intersect(coords) => {
                if coords {
                    c.extend((1..=4).map(W::LocalGet));
                    c.push(W::StructNew(l.builtin_instance(rectangle::DOUBLE)));
                } else {
                    nonnull(1, l, c);
                    c.push(W::LocalGet(1));
                }
                endpoints(0, l, c)?;
                c.push(W::Call(virtual_call(RECT, "intersectsLine", HIT, l)?));
            }
            Self::RectLine => {
                c.push(W::LocalGet(0));
                endpoints(1, l, c)?;
                c.push(W::Call(virtual_call(RECT, "intersectsLine", HIT, l)?));
            }
            Self::IntersectLine(coords) => {
                endpoints(0, l, c)?;
                if coords {
                    c.extend((1..=4).map(W::LocalGet));
                } else {
                    endpoints(1, l, c)?;
                }
                c.push(W::Call(static_call(
                    class,
                    LINE,
                    "linesIntersect",
                    CROSS,
                    l,
                )?));
            }
            Self::Measure(point, side, seg, sq) => {
                endpoints(0, l, c)?;
                if point {
                    point_xy(1, l, c)?;
                } else {
                    c.extend([W::LocalGet(1), W::LocalGet(2)]);
                }
                let (name, desc) = if side {
                    ("relativeCCW", SIDE)
                } else {
                    (distance_name(seg, sq), DIST)
                };
                c.push(W::Call(static_call(class, LINE, name, desc, l)?));
            }
            Self::Side => {
                side(c);
                return Ok(vec![ValType::F64]);
            }
            Self::Cross => {
                // Disjoint projections rule out intersection even when the
                // orientation products round to zero or both segments are points.
                for axis in [0, 1] {
                    for (a, b) in [(axis, axis + 4), (axis + 4, axis)] {
                        c.extend([
                            W::LocalGet(a),
                            W::LocalGet(a + 2),
                            W::F64Max,
                            W::LocalGet(b),
                            W::LocalGet(b + 2),
                            W::F64Min,
                            W::F64Lt,
                            W::If(BlockType::Empty),
                            W::I32Const(0),
                            W::Return,
                            W::End,
                        ]);
                    }
                }
                let orient = static_call(class, LINE, "relativeCCW", SIDE, l)?;
                for (base, other) in [(0, 4), (4, 0)] {
                    for p in [other, other + 2] {
                        c.extend((base..base + 4).map(W::LocalGet));
                        c.extend([W::LocalGet(p), W::LocalGet(p + 1), W::Call(orient)]);
                    }
                    c.extend([W::I32Mul, W::I32Const(0), W::I32LeS]);
                }
                c.push(W::I32And);
            }
            Self::Distance(seg, true) => {
                distance(seg, c);
                return Ok(vec![ValType::F64]);
            }
            Self::Distance(seg, false) => {
                c.extend((0..6).map(W::LocalGet));
                c.extend([
                    W::Call(static_call(class, LINE, distance_name(seg, true), DIST, l)?),
                    W::F64Sqrt,
                ]);
            }
            Self::Iterator => c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::I32Const(0),
                W::StructNew(l.builtin_instance(Builtin::Desktop(LineIterator))),
            ]),
            Self::Winding => c.push(W::I32Const(1)),
            Self::Done => done(class, c),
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
            Self::Read(single) => read(class, single, l, c)?,
        }
        Ok(vec![])
    }
}
fn point_xy<R: Read + Seek>(p: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    nonnull(p, l, c);
    for name in ["getX", "getY"] {
        c.extend([
            W::LocalGet(p),
            W::Call(virtual_call(Builtin::Desktop(Point2D), name, "()D", l)?),
        ]);
    }
    Ok(())
}
fn endpoints<R: Read + Seek>(obj: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    if obj != 0 {
        nonnull(obj, l, c);
    }
    for name in GETTERS {
        c.extend([
            W::LocalGet(obj),
            W::Call(virtual_call(LINE, name, "()D", l)?),
        ]);
    }
    Ok(())
}
fn distance_name(seg: bool, sq: bool) -> &'static str {
    match (seg, sq) {
        (true, true) => "ptSegDistSq",
        (true, false) => "ptSegDist",
        (false, true) => "ptLineDistSq",
        (false, false) => "ptLineDist",
    }
}
// Static operations use slots 2,3 for the direction and 4,5 for
// the query point relative to the segment start. Slot 6 holds a scalar.
fn vectors(c: &mut Vec<W<'static>>) {
    for i in 2..6 {
        c.extend([
            W::LocalGet(i),
            W::LocalGet(i % 2),
            W::F64Sub,
            W::LocalSet(i),
        ]);
    }
}
fn dot(a: u32, b: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(a),
        W::LocalGet(b),
        W::F64Mul,
        W::LocalGet(a + 1),
        W::LocalGet(b + 1),
        W::F64Mul,
        W::F64Add,
    ]);
}
fn side(c: &mut Vec<W<'static>>) {
    vectors(c);
    c.extend([
        W::LocalGet(4),
        W::LocalGet(3),
        W::F64Mul,
        W::LocalGet(5),
        W::LocalGet(2),
        W::F64Mul,
        W::F64Sub,
        W::LocalTee(6),
        W::F64Const(0.0.into()),
        W::F64Eq,
        W::If(BlockType::Empty),
    ]);
    // Collinear points before or after the segment have opposite signs.
    dot(4, 2, c);
    c.extend([
        W::LocalTee(6),
        W::F64Const(0.0.into()),
        W::F64Gt,
        W::If(BlockType::Empty),
    ]);
    for i in 4..6 {
        c.extend([
            W::LocalGet(i),
            W::LocalGet(i - 2),
            W::F64Sub,
            W::LocalSet(i),
        ]);
    }
    dot(4, 2, c);
    c.extend([
        W::F64Const(0.0.into()),
        W::F64Max,
        W::LocalSet(6),
        W::End,
        W::End,
        W::LocalGet(6),
        W::F64Const(0.0.into()),
        W::F64Gt,
        W::LocalGet(6),
        W::F64Const(0.0.into()),
        W::F64Lt,
        W::I32Sub,
    ]);
}
fn distance(segment: bool, c: &mut Vec<W<'static>>) {
    vectors(c);
    dot(4, 2, c);
    c.push(W::LocalSet(6));
    if segment {
        // Outside either endpoint the distance is simply the length
        // of the point vector relative to the nearest endpoint.
        for reverse in [false, true] {
            if reverse {
                for i in 4..6 {
                    c.extend([
                        W::LocalGet(i - 2),
                        W::LocalGet(i),
                        W::F64Sub,
                        W::LocalSet(i),
                    ]);
                }
                dot(4, 2, c);
                c.push(W::LocalSet(6));
            }
            c.extend([
                W::LocalGet(6),
                W::F64Const(0.0.into()),
                W::F64Le,
                W::If(BlockType::Empty),
            ]);
            dot(4, 4, c);
            c.extend([W::Return, W::End]);
        }
    }
    dot(4, 4, c);
    c.extend([W::LocalGet(6), W::LocalGet(6), W::F64Mul]);
    dot(2, 2, c);
    c.extend([W::F64Div, W::F64Sub, W::F64Const(0.0.into()), W::F64Max]);
}
fn done(class: u32, c: &mut Vec<W<'static>>) {
    rectangle::get(class, 0, 2, c);
    c.extend([W::I32Const(1), W::I32GtS]);
}
fn read<R: Read + Seek>(
    class: u32,
    float: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = l.classes.load(if float { "[F" } else { "[D" })?;
    done(class, c);
    c.push(W::If(BlockType::Empty));
    throw(Builtin::NoSuchElementException, l, c);
    c.push(W::End);
    nonnull(1, l, c);
    for i in 0..2 {
        c.extend([
            W::LocalGet(1),
            cast(array),
            W::ArrayLen,
            W::I32Const(i),
            W::I32LeU,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
        c.extend([W::End, W::LocalGet(1), cast(array), W::I32Const(i)]);
        rectangle::get(class, 0, 2, c);
        c.push(W::If(BlockType::Result(ValType::F64)));
        for offset in [2, 0] {
            rectangle::get(class, 0, 0, c);
            c.push(W::Call(virtual_call(
                LINE,
                GETTERS[(i + offset) as usize],
                "()D",
                l,
            )?));
            c.push(if offset == 2 { W::Else } else { W::End });
        }
        if float {
            c.push(W::F32DemoteF64);
        }
        c.push(W::ArraySet(array));
    }
    transform_pair(class, float, l, c)?;
    rectangle::get(class, 0, 2, c);
    Ok(())
}

// Line and polygon iterators both retain their transform in slot 1.
pub(super) fn transform_pair<R: Read + Seek>(
    class: u32,
    float: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    rectangle::get(class, 0, 1, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    rectangle::get(class, 0, 1, c);
    let desc = if float { "([FI[FII)V" } else { "([DI[DII)V" };
    c.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::LocalGet(1),
        W::I32Const(0),
        W::I32Const(1),
        W::Call(virtual_call(
            Builtin::Desktop(AffineTransform),
            "transform",
            desc,
            l,
        )?),
        W::End,
    ]);
    Ok(())
}
