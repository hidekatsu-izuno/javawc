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
    IntPoint(bool),
    Query(&'static str, &'static str, u32),
    Iterator(bool),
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
    (Polygon,"getBounds"|"getBoundingBox",RECT)=>Self::Bounds,
    (Polygon,"getBounds2D","()Ljava/awt/geom/Rectangle2D;")=>Self::Bounds,
    (Polygon,"contains","(Ljava/awt/Point;)Z")=>Self::IntPoint(true),
    (Polygon,"contains"|"inside","(II)Z")=>Self::IntPoint(false),
    (Polygon,"contains","(DD)Z")=>Self::Query("contains","(DD)Z",2),
    (Polygon,"contains","(Ljava/awt/geom/Point2D;)Z")=>Self::Query("contains","(Ljava/awt/geom/Point2D;)Z",1),
    (Polygon,"contains"|"intersects","(DDDD)Z")=>Self::Query(if name=="contains"{"contains"}else{"intersects"},"(DDDD)Z",4),
    (Polygon,"contains"|"intersects","(Ljava/awt/geom/Rectangle2D;)Z")=>Self::Query(if name=="contains"{"contains"}else{"intersects"},"(Ljava/awt/geom/Rectangle2D;)Z",1),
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
        let rect = l.classes.load_builtin(rectangle::OWNER);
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
                for axis in 0..2 {
                    field(class, BOUNDS, 0, c);
                    c.push(cast(rect));
                    field(class, BOUNDS, 0, c);
                    c.extend([
                        cast(rect),
                        StructGet {
                            struct_type_index: rect,
                            field_index: axis,
                        },
                        LocalGet(axis + 1),
                        I32Add,
                        store(rect, axis),
                    ]);
                }
                c.push(End);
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
            Self::IntPoint(object) => {
                c.push(LocalGet(0));
                if object {
                    nonnull(1, l, c);
                }
                for axis in 0..2 {
                    if object {
                        field(l.classes.load_builtin(point::OWNER), axis, 1, c);
                    } else {
                        c.push(LocalGet(axis + 1));
                    }
                    c.push(F64ConvertI32S);
                }
                c.push(Call(virtual_call(OWNER, "contains", "(DD)Z", l)?));
            }
            Self::Query(name, desc, n) => {
                locals.extend([PAYLOAD, ValType::I32]);
                snapshot(class, ints, n + 1, l, c)?;
                for i in 1..=n {
                    c.push(LocalGet(i));
                }
                c.push(Call(virtual_call(PATH, name, desc, l)?));
            }
            Self::Iterator(flat) => {
                locals.extend([PAYLOAD, ValType::I32]);
                snapshot(class, ints, if flat { 3 } else { 2 }, l, c)?;
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(PATH, "getPathIterator", ITER, l)?),
                ]);
            }
        }
        Ok(locals)
    }
}
