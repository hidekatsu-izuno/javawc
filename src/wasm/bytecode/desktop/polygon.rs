//! Mutable integer vertices are authoritative. Shape queries build an
//! even-odd path snapshot; only the Java-visible bounds are cached.
use super::*;
use crate::wasm::bytecode::{
    NIL, collections,
    documents::{cast, field, nonnull, throw},
};
use wasm_encoder::Instruction::*;
const COUNT: u32 = 0;
const BOUNDS: u32 = 3;
const RECT: &str = "()Ljava/awt/Rectangle;";
const ITER: &str = "(Ljava/awt/geom/AffineTransform;)Ljava/awt/geom/PathIterator;";
const PATH: Builtin = Builtin::Desktop(PathDouble);
const OWNER: Builtin = Builtin::Desktop(Polygon);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Reset(bool),
    Add,
    Translate,
    Bounds,
    ForwardBounds(&'static str),
    IntPoint(bool),
    Query(&'static str, &'static str, u32),
    Iterator(bool),
    Winding,
    Done,
    Next,
    Segment(bool),
}
fn store(class: u32, slot: u32) -> W<'static> {
    StructSet {
        struct_type_index: class,
        field_index: slot,
    }
}
fn target(class: u32, c: &mut Vec<W<'static>>) {
    c.extend([LocalGet(0), cast(class)]);
}
fn array(class: u32, slot: u32, ints: u32, c: &mut Vec<W<'static>>) {
    field(class, slot, 0, c);
    c.push(cast(ints));
}
fn check_arrays<R: Read + Seek>(class: u32, ints: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    for slot in 1..=2 {
        field(class, slot, 0, c);
        c.extend([RefIsNull, If(BlockType::Empty)]);
        throw(Builtin::NullPointerException, l, c);
        c.push(End);
        field(class, COUNT, 0, c);
        array(class, slot, ints, c);
        c.extend([ArrayLen, I32GtU, If(BlockType::Empty)]);
        throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
        c.push(End);
    }
}
fn each(class: u32, i: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        I32Const(0),
        LocalSet(i),
        Block(BlockType::Empty),
        Loop(BlockType::Empty),
        LocalGet(i),
    ]);
    field(class, COUNT, 0, c);
    c.extend([I32GeS, BrIf(1)]);
}
fn next(i: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        LocalGet(i),
        I32Const(1),
        I32Add,
        LocalSet(i),
        Br(0),
        End,
        End,
    ]);
}
fn snapshot<R: Read + Seek>(
    class: u32,
    ints: u32,
    path: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    check_arrays(class, ints, l, c);
    let (ty, init) = collections::constructor(class, PATH, "(I)V", l)?;
    c.extend([
        StructNewDefault(ty),
        LocalTee(path),
        I32Const(0),
        Call(init),
    ]);
    let i = path + 1;
    each(class, i, c);
    c.extend([LocalGet(i), I32Eqz, If(BlockType::Empty)]);
    for name in ["moveTo", "lineTo"] {
        if name == "lineTo" {
            c.push(Else);
        }
        c.push(LocalGet(path));
        for slot in 1..=2 {
            array(class, slot, ints, c);
            c.extend([LocalGet(i), ArrayGet(ints), F64ConvertI32S]);
        }
        c.push(Call(virtual_call(PATH, name, "(DD)V", l)?));
    }
    c.push(End);
    next(i, c);
    c.extend([
        LocalGet(i),
        If(BlockType::Empty),
        LocalGet(path),
        Call(virtual_call(PATH, "closePath", "()V", l)?),
        End,
        LocalGet(path),
    ]);
    Ok(())
}

impl Method {
    runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Self;
    (Polygon,"<init>","()V")=>Self::Init(false),
    (Polygon,"<init>","([I[II)V")=>Self::Init(true),
    (Polygon,"invalidate"|"reset","()V")=>Self::Reset(name=="reset"),
    (Polygon,"translate","(II)V")=>Self::Translate,
    (Polygon,"addPoint","(II)V")=>Self::Add,
    (Polygon,"getBoundingBox",RECT)=>Self::Bounds,
    (Polygon,"getBounds",RECT)=>Self::ForwardBounds("getBoundingBox"),
    (Polygon,"getBounds2D","()Ljava/awt/geom/Rectangle2D;")=>Self::ForwardBounds("getBounds"),
    (Polygon,"contains","(Ljava/awt/Point;)Z")=>Self::IntPoint(true),
    (Polygon,"contains"|"inside","(II)Z")=>Self::IntPoint(false),
    (Polygon,"contains","(DD)Z")=>Self::Query("contains","(DD)Z",2),
    (Polygon,"contains","(Ljava/awt/geom/Point2D;)Z")=>Self::Query("contains","(Ljava/awt/geom/Point2D;)Z",1),
    (Polygon,"contains"|"intersects","(DDDD)Z")=>Self::Query(if name=="contains"{"contains"}else{"intersects"},"(DDDD)Z",4),
    (Polygon,"contains"|"intersects","(Ljava/awt/geom/Rectangle2D;)Z")=>Self::Query(if name=="contains"{"contains"}else{"intersects"},"(Ljava/awt/geom/Rectangle2D;)Z",1),
    (PolygonIterator,"getWindingRule","()I")=>Self::Winding,
    (PolygonIterator,"isDone","()Z")=>Self::Done,
    (PolygonIterator,"next","()V")=>Self::Next,
    (PolygonIterator,"currentSegment","([F)I"|"([D)I")=>Self::Segment(descriptor=="([F)I"),
    (Polygon,"getPathIterator",ITER)=>Self::Iterator(false),
    (Polygon,"getPathIterator","(Ljava/awt/geom/AffineTransform;D)Ljava/awt/geom/PathIterator;")=>Self::Iterator(true),
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let ints = l.classes.load("[I")?;
        let mut locals = vec![];
        match self {
            Self::Init(copy) => {
                if copy {
                    for slot in 1..=2 {
                        nonnull(slot, l, c);
                        c.extend([
                            LocalGet(3),
                            LocalGet(slot),
                            cast(ints),
                            ArrayLen,
                            I32GtS,
                            If(BlockType::Empty),
                        ]);
                        exceptions::throw_new_with_message(
                            l.exception(Builtin::IndexOutOfBoundsException),
                            literal("npoints > xpoints.length || npoints > ypoints.length", l),
                            c,
                        );
                        c.push(End);
                    }
                    c.extend([LocalGet(3), I32Const(0), I32LtS, If(BlockType::Empty)]);
                    exceptions::throw_new_with_message(
                        l.exception(Builtin::NegativeArraySizeException),
                        literal("npoints < 0", l),
                        c,
                    );
                    c.push(End);
                    target(class, c);
                    c.extend([LocalGet(3), store(class, COUNT)]);
                }
                for slot in 1..=2 {
                    target(class, c);
                    c.extend([
                        if copy { LocalGet(3) } else { I32Const(4) },
                        ArrayNewDefault(ints),
                        store(class, slot),
                    ]);
                    if copy {
                        array(class, slot, ints, c);
                        c.extend([
                            I32Const(0),
                            LocalGet(slot),
                            cast(ints),
                            I32Const(0),
                            LocalGet(3),
                            ArrayCopy {
                                array_type_index_src: ints,
                                array_type_index_dst: ints,
                            },
                        ]);
                    }
                }
            }
            Self::Reset(reset) => {
                if reset {
                    target(class, c);
                    c.extend([I32Const(0), store(class, COUNT)]);
                }
                target(class, c);
                c.extend([NIL, store(class, BOUNDS)]);
            }
            Self::Translate => {
                check_arrays(class, ints, l, c);
                locals.push(ValType::I32);
                each(class, 3, c);
                for slot in 1..=2 {
                    array(class, slot, ints, c);
                    c.push(LocalGet(3));
                    array(class, slot, ints, c);
                    c.extend([
                        LocalGet(3),
                        ArrayGet(ints),
                        LocalGet(slot),
                        I32Add,
                        ArraySet(ints),
                    ]);
                }
                next(3, c);
                field(class, BOUNDS, 0, c);
                c.extend([RefIsNull, I32Eqz, If(BlockType::Empty)]);
                field(class, BOUNDS, 0, c);
                c.extend([
                    LocalGet(1),
                    LocalGet(2),
                    Call(virtual_call(rectangle::OWNER, "translate", "(II)V", l)?),
                    End,
                ]);
            }
            Self::Add => {
                check_arrays(class, ints, l, c);
                locals.extend([ValType::I32, ValType::I32, PAYLOAD]);
                field(class, COUNT, 0, c);
                c.push(LocalSet(3));
                for slot in 1..=2 {
                    c.push(LocalGet(3));
                    array(class, slot, ints, c);
                    c.extend([ArrayLen, I32Eq]);
                }
                c.extend([
                    I32Or,
                    If(BlockType::Empty),
                    LocalGet(3),
                    I32Const(2),
                    I32LtS,
                    If(BlockType::Result(ValType::I32)),
                    I32Const(4),
                    Else,
                    I32Const(1),
                    I32Const(32),
                    LocalGet(3),
                    I32Clz,
                    I32Sub,
                    I32Shl,
                    End,
                    LocalSet(4),
                ]);
                for slot in 1..=2 {
                    c.extend([
                        LocalGet(4),
                        ArrayNewDefault(ints),
                        LocalTee(5),
                        cast(ints),
                        I32Const(0),
                    ]);
                    array(class, slot, ints, c);
                    c.extend([
                        I32Const(0),
                        LocalGet(3),
                        ArrayCopy {
                            array_type_index_src: ints,
                            array_type_index_dst: ints,
                        },
                    ]);
                    target(class, c);
                    c.extend([LocalGet(5), store(class, slot)]);
                }
                c.push(End);
                for slot in 1..=2 {
                    array(class, slot, ints, c);
                    c.extend([LocalGet(3), LocalGet(slot), ArraySet(ints)]);
                }
                target(class, c);
                c.extend([LocalGet(3), I32Const(1), I32Add, store(class, COUNT)]);
                field(class, BOUNDS, 0, c);
                c.extend([RefIsNull, I32Eqz, If(BlockType::Empty)]);
                field(class, BOUNDS, 0, c);
                c.extend([
                    LocalGet(1),
                    F64ConvertI32S,
                    LocalGet(2),
                    F64ConvertI32S,
                    Call(virtual_call(rectangle::OWNER, "add", "(DD)V", l)?),
                    End,
                ]);
            }
            Self::ForwardBounds(name) => {
                c.extend([LocalGet(0), Call(virtual_call(OWNER, name, RECT, l)?)])
            }
            Self::Bounds => {
                locals.extend([ValType::I32; 6]);
                field(class, COUNT, 0, c);
                c.extend([
                    I32Eqz,
                    If(BlockType::Empty),
                    StructNewDefault(l.builtin_instance(rectangle::OWNER)),
                    Return,
                    End,
                ]);
                field(class, BOUNDS, 0, c);
                c.extend([RefIsNull, If(BlockType::Empty)]);
                check_arrays(class, ints, l, c);
                for axis in 0..2 {
                    c.extend([
                        I32Const(i32::MAX),
                        LocalSet(2 + axis),
                        I32Const(i32::MIN),
                        LocalSet(4 + axis),
                    ]);
                }
                each(class, 1, c);
                for axis in 0..2 {
                    array(class, 1 + axis, ints, c);
                    c.extend([LocalGet(1), ArrayGet(ints), LocalSet(6)]);
                    for (slot, cmp) in [(2 + axis, I32LtS), (4 + axis, I32GtS)] {
                        c.extend([
                            LocalGet(6),
                            LocalGet(slot),
                            cmp,
                            If(BlockType::Empty),
                            LocalGet(6),
                            LocalSet(slot),
                            End,
                        ]);
                    }
                }
                next(1, c);
                target(class, c);
                c.extend([
                    LocalGet(2),
                    LocalGet(3),
                    LocalGet(4),
                    LocalGet(2),
                    I32Sub,
                    LocalGet(5),
                    LocalGet(3),
                    I32Sub,
                    StructNew(l.builtin_instance(rectangle::OWNER)),
                    store(class, BOUNDS),
                    End,
                ]);
                field(class, BOUNDS, 0, c);
                c.push(Call(virtual_call(rectangle::OWNER, "getBounds", RECT, l)?));
            }
            Self::IntPoint(true) => {
                nonnull(1, l, c);
                c.push(LocalGet(0));
                for axis in 0..2 {
                    field(l.classes.load_builtin(point::OWNER), axis, 1, c);
                }
                c.push(Call(virtual_call(OWNER, "contains", "(II)Z", l)?));
            }
            Self::IntPoint(false) => c.extend([
                LocalGet(0),
                LocalGet(1),
                F64ConvertI32S,
                LocalGet(2),
                F64ConvertI32S,
                Call(virtual_call(OWNER, "contains", "(DD)Z", l)?),
            ]),
            Self::Query(name, desc, 1) => {
                nonnull(1, l, c);
                c.push(LocalGet(0));
                let point = desc.contains("Point2D");
                let owner = Builtin::Desktop(if point { Point2D } else { Rectangle2D });
                for getter in ["getX", "getY", "getWidth", "getHeight"]
                    .into_iter()
                    .take(if point { 2 } else { 4 })
                {
                    c.extend([LocalGet(1), Call(virtual_call(owner, getter, "()D", l)?)]);
                }
                c.push(Call(virtual_call(
                    OWNER,
                    name,
                    if point { "(DD)Z" } else { "(DDDD)Z" },
                    l,
                )?));
            }
            Self::Query(name, desc, n) => {
                // A direct edit to a public coordinate array does not update
                // the cached bounding box until the caller invalidates it.
                field(class, COUNT, 0, c);
                c.extend([
                    I32Const(if n == 2 { 2 } else { 0 }),
                    I32LeS,
                    If(BlockType::Empty),
                    I32Const(0),
                    Return,
                    End,
                ]);
                c.extend([
                    LocalGet(0),
                    Call(virtual_call(OWNER, "getBoundingBox", RECT, l)?),
                ]);
                c.extend((1..=n).map(LocalGet));
                let test = if n == 2 { "contains" } else { "intersects" };
                c.extend([
                    Call(virtual_call(rectangle::OWNER, test, desc, l)?),
                    I32Eqz,
                    If(BlockType::Empty),
                    I32Const(0),
                    Return,
                    End,
                ]);
                locals.extend([PAYLOAD, ValType::I32]);
                snapshot(class, ints, n + 1, l, c)?;
                c.extend((1..=n).map(LocalGet));
                c.push(Call(virtual_call(PATH, name, desc, l)?));
            }
            Self::Iterator(true) => c.extend([
                LocalGet(0),
                LocalGet(1),
                Call(virtual_call(OWNER, "getPathIterator", ITER, l)?),
            ]),
            Self::Iterator(false) => {
                c.extend([LocalGet(0), LocalGet(1)]);
                field(class, COUNT, 0, c);
                // Skip the closing segment when the polygon starts empty.
                c.extend([
                    I32Eqz,
                    StructNew(l.builtin_instance(Builtin::Desktop(PolygonIterator))),
                ]);
            }
            Self::Winding => c.push(I32Const(0)),
            Self::Next => {
                target(class, c);
                field(class, 2, 0, c);
                c.extend([I32Const(1), I32Add, store(class, 2)]);
            }
            Self::Done => {
                field(class, 2, 0, c);
                field(class, 0, 0, c);
                let poly = l.classes.load_builtin(OWNER);
                c.extend([
                    cast(poly),
                    StructGet {
                        struct_type_index: poly,
                        field_index: COUNT,
                    },
                    I32GtS,
                ]);
            }
            Self::Segment(float) => {
                locals.extend([PAYLOAD, ValType::I32, PAYLOAD]);
                let poly = l.classes.load_builtin(OWNER);
                let coords = l.classes.load(if float { "[F" } else { "[D" })?;
                field(class, 0, 0, c);
                c.push(LocalSet(2));
                field(class, 2, 0, c);
                c.push(LocalTee(3));
                field(poly, COUNT, 2, c);
                c.extend([I32GeS, If(BlockType::Empty), I32Const(4), Return, End]);
                for axis in 0..2 {
                    field(poly, axis + 1, 2, c);
                    c.push(LocalSet(4));
                    nonnull(4, l, c);
                    c.extend([
                        LocalGet(3),
                        LocalGet(4),
                        cast(ints),
                        ArrayLen,
                        I32GeU,
                        If(BlockType::Empty),
                    ]);
                    throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
                    c.push(End);
                    nonnull(1, l, c);
                    c.extend([
                        LocalGet(1),
                        cast(coords),
                        ArrayLen,
                        I32Const(axis as i32),
                        I32LeU,
                        If(BlockType::Empty),
                    ]);
                    throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
                    c.extend([
                        End,
                        LocalGet(1),
                        cast(coords),
                        I32Const(axis as i32),
                        LocalGet(4),
                        cast(ints),
                        LocalGet(3),
                        ArrayGet(ints),
                        if float {
                            F32ConvertI32S
                        } else {
                            F64ConvertI32S
                        },
                        ArraySet(coords),
                    ]);
                }
                line::transform_pair(class, float, l, c)?;
                c.extend([LocalGet(3), I32Const(0), I32Ne]);
            }
        }
        Ok(locals)
    }
}
