//! Path2D and GeneralPath. The guest owns a mutable path via an externref.
//! Java iterators are consumed through virtual calls, including user-defined ones.
use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        collections,
        documents::{cast, nonnull, throw},
        link::NULL_REF,
    },
};
use wasm_encoder::RefType;
const PATH: Builtin = Builtin::Desktop(Path2D);
const ITER: Builtin = Builtin::Desktop(PathIterator);
const ITERATE: &str = "(Ljava/awt/geom/AffineTransform;)Ljava/awt/geom/PathIterator;";
const APPEND: &str = "(Ljava/awt/geom/PathIterator;Z)V";
const COPY: &str = "(Ljava/awt/Shape;)V";
const TRANSFORM: &str = "(Ljava/awt/geom/AffineTransform;)V";
const HANDLE: ValType = ValType::Ref(RefType::EXTERNREF);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    AreaOp(i32),
    TransformedArea,
    New(u32),
    FromShape(bool),
    Push(i32, bool),
    Reset,
    Trim,
    SetRule,
    Rule,
    Current,
    Bounds,
    IntegerBounds,
    Iterator,
    Transform,
    Clone,
    Transformed,
    Append(bool),
    Query(i32, bool, bool),
}
impl Method {
    runtime_methods! {
     [pub(super) fn] class,name,descriptor=>Self;
     (Area,"add","(Ljava/awt/geom/Area;)V")=>Self::AreaOp(1),
     (Area,"subtract","(Ljava/awt/geom/Area;)V")=>Self::AreaOp(2),
     (Area,"intersect","(Ljava/awt/geom/Area;)V")=>Self::AreaOp(3),
     (Area,"exclusiveOr","(Ljava/awt/geom/Area;)V")=>Self::AreaOp(4),
     (Area,"equals","(Ljava/awt/geom/Area;)Z")=>Self::AreaOp(5),
     (Area,"isEmpty","()Z")=>Self::AreaOp(6),
     (Area,"isPolygonal","()Z")=>Self::AreaOp(7),
     (Area,"isRectangular","()Z")=>Self::AreaOp(8),
     (Area,"isSingular","()Z")=>Self::AreaOp(9),
     (Area,"createTransformedArea","(Ljava/awt/geom/AffineTransform;)Ljava/awt/geom/Area;")=>Self::TransformedArea,
     (Area|PathFloat|PathDouble|GeneralPath,"<init>","()V")=>Self::New(0),
     (PathFloat|PathDouble|GeneralPath,"<init>","(I)V")=>Self::New(1),
     (PathFloat|PathDouble|GeneralPath,"<init>","(II)V")=>Self::New(2),
     (Area|PathFloat|PathDouble|GeneralPath,"<init>",COPY)=>Self::FromShape(false),
     (PathFloat|PathDouble,"<init>","(Ljava/awt/Shape;Ljava/awt/geom/AffineTransform;)V")=>Self::FromShape(true),
     (Path2D,"moveTo"|"lineTo","(DD)V")=>Self::Abstract,
     (Path2D,"quadTo","(DDDD)V")=>Self::Abstract,
     (Path2D,"curveTo","(DDDDDD)V")=>Self::Abstract,
     (Path2D,"append",APPEND)=>Self::Abstract,
     (Path2D,"transform",TRANSFORM)=>Self::Abstract,
     (Path2D,"clone","()Ljava/lang/Object;")=>Self::Abstract,
     (Path2D,"trimToSize","()V")=>Self::Abstract,
     (PathFloat|PathDouble,"moveTo"|"lineTo","(DD)V")=>Self::Push(i32::from(name=="lineTo"),false),
     (PathFloat,"moveTo"|"lineTo","(FF)V")=>Self::Push(i32::from(name=="lineTo"),true),
     (PathFloat|PathDouble,"quadTo","(DDDD)V")=>Self::Push(2,false),
     (PathFloat,"quadTo","(FFFF)V")=>Self::Push(2,true),
     (PathFloat|PathDouble,"curveTo","(DDDDDD)V")=>Self::Push(3,false),
     (PathFloat,"curveTo","(FFFFFF)V")=>Self::Push(3,true),
     (PathFloat|PathDouble,"append",APPEND)=>Self::Append(false),
     (Area|PathFloat|PathDouble,"transform",TRANSFORM)=>Self::Transform,
     (Area|PathFloat|PathDouble,"clone","()Ljava/lang/Object;")=>Self::Clone,
     (PathFloat|PathDouble,"trimToSize","()V")=>Self::Trim,
     (Area|PathFloat|PathDouble,"getBounds2D","()Ljava/awt/geom/Rectangle2D;")=>Self::Bounds,
     (Area|PathFloat|PathDouble,"getPathIterator",ITERATE)=>Self::Iterator,
     (Path2D,"append","(Ljava/awt/Shape;Z)V")=>Self::Append(true),
     (Path2D,"closePath","()V")=>Self::Push(4,false),
     (Area|Path2D,"reset","()V")=>Self::Reset,
     (Path2D,"getCurrentPoint","()Ljava/awt/geom/Point2D;")=>Self::Current,
     (Area|Path2D,"getBounds","()Ljava/awt/Rectangle;")=>Self::IntegerBounds,
     (Path2D,"getWindingRule","()I")=>Self::Rule,
     (Path2D,"setWindingRule","(I)V")=>Self::SetRule,
     (Path2D,"createTransformedShape","(Ljava/awt/geom/AffineTransform;)Ljava/awt/Shape;")=>Self::Transformed,
     (Area|Path2D,"contains","(DD)Z")=>Self::Query(0,false,false),
     (Area|Path2D,"contains","(Ljava/awt/geom/Point2D;)Z")=>Self::Query(0,true,false),
     (Area|Path2D,"contains"|"intersects","(DDDD)Z")=>Self::Query(if name=="contains"{1}else{2},false,false),
     (Area|Path2D,"contains"|"intersects","(Ljava/awt/geom/Rectangle2D;)Z")=>Self::Query(if name=="contains"{1}else{2},true,false),
     (Path2D,"contains","(Ljava/awt/geom/PathIterator;DD)Z")=>Self::Query(0,false,true),
     (Path2D,"contains","(Ljava/awt/geom/PathIterator;Ljava/awt/geom/Point2D;)Z")=>Self::Query(0,true,true),
     (Path2D,"contains"|"intersects","(Ljava/awt/geom/PathIterator;DDDD)Z")=>Self::Query(if name=="contains"{1}else{2},false,true),
     (Path2D,"contains"|"intersects","(Ljava/awt/geom/PathIterator;Ljava/awt/geom/Rectangle2D;)Z")=>Self::Query(if name=="contains"{1}else{2},true,true),
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::New(_) | Self::FromShape(_) => 0,
                Self::Query(_, _, true) => STATIC,
                _ => FINAL,
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let single = matches!(
            l.classes.builtin(class),
            Some(Builtin::Desktop(PathFloat | GeneralPath))
        );
        let area = l.classes.builtin(class) == Some(Builtin::Desktop(Area));
        let tight = i32::from(area || l.classes.target_release() >= 21);
        let mut locals = vec![];
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::AreaOp(op) => {
                if op == 5 {
                    c.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                } else if op < 5 {
                    nonnull(1, l, c);
                }
                area_op(class, op, l, c);
            }
            Self::TransformedArea => {
                nonnull(1, l, c);
                let (target, init) =
                    collections::constructor(class, Builtin::Desktop(Area), COPY, l)?;
                c.extend([
                    W::StructNewDefault(target),
                    W::LocalTee(2),
                    W::LocalGet(0),
                    W::Call(init),
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Desktop(Area),
                        "transform",
                        TRANSFORM,
                        l,
                    )?),
                    W::LocalGet(2),
                ]);
                locals.push(PAYLOAD);
            }
            Self::New(argc) => {
                if argc > 0 {
                    check_rule(1, l, c);
                }
                if argc == 2 {
                    c.extend([
                        W::LocalGet(2),
                        W::I32Const(0),
                        W::I32LtS,
                        W::If(BlockType::Empty),
                    ]);
                    throw(Builtin::NegativeArraySizeException, l, c);
                    c.push(W::End);
                }
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    if argc == 0 {
                        W::I32Const(1)
                    } else {
                        W::LocalGet(1)
                    },
                    W::I32Const(tight),
                    W::Call(l.import(Import::GraphicsBeginPath)),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: 0,
                    },
                ]);
            }
            Self::FromShape(tx) | Self::Append(tx) => {
                let init = matches!(self, Self::FromShape(_));
                let cursor = if init && !tx { 2 } else { 3 };
                nonnull(1, l, c);
                c.push(W::LocalGet(1));
                if init || tx {
                    c.extend([
                        if init && tx {
                            W::LocalGet(2)
                        } else {
                            W::RefNull(NULL_REF)
                        },
                        W::Call(virtual_call(
                            Builtin::Desktop(Shape),
                            "getPathIterator",
                            ITERATE,
                            l,
                        )?),
                    ]);
                }
                c.push(W::LocalSet(cursor));
                if init {
                    c.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(cursor),
                        W::Call(virtual_call(ITER, "getWindingRule", "()I", l)?),
                        W::I32Const(tight),
                        W::Call(l.import(Import::GraphicsBeginPath)),
                        W::StructSet {
                            struct_type_index: class,
                            field_index: 0,
                        },
                    ]);
                }
                if area {
                    handle(class, c);
                    c.push(W::LocalSet(3));
                    consume(cursor, 3, 4, false, false, l, c)?;
                    area_op(class, 0, l, c);
                    locals.extend([PAYLOAD, HANDLE, PAYLOAD]);
                } else if init || tx {
                    c.extend([
                        W::LocalGet(0),
                        W::LocalGet(cursor),
                        if init { W::I32Const(0) } else { W::LocalGet(2) },
                        W::Call(virtual_call(PATH, "append", APPEND, l)?),
                    ]);
                    locals.push(PAYLOAD);
                } else {
                    handle(class, c);
                    c.push(W::LocalSet(4));
                    consume(cursor, 4, 5, single, true, l, c)?;
                    locals.extend([PAYLOAD, HANDLE, PAYLOAD]);
                }
            }
            Self::Push(_, _) | Self::Reset | Self::Trim | Self::SetRule | Self::Transform => {
                if matches!(self, Self::SetRule) {
                    check_rule(1, l, c);
                }
                if matches!(self, Self::Transform) {
                    nonnull(1, l, c);
                }
                let op = match self {
                    Self::Push(op, _) => op,
                    Self::Reset => 5,
                    Self::SetRule => 6,
                    Self::Trim => 7,
                    _ => 8,
                };
                handle(class, c);
                c.extend([
                    W::I32Const(op),
                    if op == 6 {
                        W::LocalGet(1)
                    } else {
                        W::I32Const(i32::from(single))
                    },
                ]);
                if op == 8 {
                    matrix(l, c);
                } else {
                    let count = match op {
                        0 | 1 => 2,
                        2 => 4,
                        3 => 6,
                        _ => 0,
                    };
                    for i in 0..6 {
                        if i < count {
                            c.push(W::LocalGet(1 + i));
                            if matches!(self, Self::Push(_, true)) {
                                c.push(W::F64PromoteF32);
                            }
                        } else {
                            c.push(W::F64Const(0.0.into()));
                        }
                    }
                }
                edit(l, c);
                if area && op == 8 {
                    area_op(class, 0, l, c);
                }
            }
            Self::Rule | Self::Bounds | Self::Current => {
                handle(class, c);
                let op = match self {
                    Self::Rule => 0,
                    Self::Current => 1,
                    _ => 2,
                };
                c.extend([W::I32Const(op), W::Call(l.import(Import::PathInfo))]);
                if op == 0 {
                    c.extend([W::Drop, W::Drop, W::Drop, W::I32TruncF64S]);
                } else if op == 1 {
                    let float = l.classes.load_builtin(Builtin::Desktop(PathFloat));
                    c.extend([
                        W::Drop,
                        W::F64Const(0.0.into()),
                        W::F64Eq,
                        W::If(BlockType::Empty),
                        W::RefNull(NULL_REF),
                        W::Return,
                        W::End,
                        W::LocalSet(2),
                        W::LocalSet(1),
                        W::LocalGet(0),
                        W::RefTestNonNull(HeapType::Concrete(float)),
                        W::If(BlockType::Result(PAYLOAD)),
                        W::LocalGet(1),
                        W::F32DemoteF64,
                        W::LocalGet(2),
                        W::F32DemoteF64,
                        W::StructNew(l.builtin_instance(point::FLOAT)),
                        W::Else,
                        W::LocalGet(1),
                        W::LocalGet(2),
                        W::StructNew(l.builtin_instance(point::DOUBLE)),
                        W::End,
                    ]);
                    locals.extend([ValType::F64; 2]);
                } else if single && tight == 0 {
                    for i in (1..=4).rev() {
                        c.push(W::LocalSet(i));
                    }
                    for i in 1..=4 {
                        c.extend([W::LocalGet(i), W::F32DemoteF64]);
                    }
                    c.push(W::StructNew(l.builtin_instance(rectangle::FLOAT)));
                    locals.extend([ValType::F64; 4]);
                } else {
                    c.push(W::StructNew(l.builtin_instance(rectangle::DOUBLE)));
                }
            }
            Self::IntegerBounds => c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Desktop(Shape),
                    "getBounds2D",
                    "()Ljava/awt/geom/Rectangle2D;",
                    l,
                )?),
                W::Call(virtual_call(
                    Builtin::Desktop(RectangularShape),
                    "getBounds",
                    "()Ljava/awt/Rectangle;",
                    l,
                )?),
            ]),
            Self::Iterator => {
                handle(class, c);
                c.extend([
                    W::Call(l.import(Import::PathCursor)),
                    W::I32Const(0),
                    W::LocalGet(1),
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                    W::I32Const(6),
                    W::ArrayNewDefault(l.classes.load("[D")?),
                    W::End,
                    W::StructNew(l.builtin_instance(Builtin::Desktop(PathCursor))),
                ]);
            }
            Self::Clone => {
                if single {
                    let general = l.classes.load_builtin(Builtin::Desktop(GeneralPath));
                    c.extend([
                        W::LocalGet(0),
                        W::RefTestNonNull(HeapType::Concrete(general)),
                        W::If(BlockType::Result(PAYLOAD)),
                    ]);
                    copy(class, GeneralPath, l, c)?;
                    c.push(W::Else);
                }
                copy(
                    class,
                    if area {
                        Area
                    } else if single {
                        PathFloat
                    } else {
                        PathDouble
                    },
                    l,
                    c,
                )?;
                if single {
                    c.push(W::End);
                }
                locals.push(PAYLOAD);
            }
            Self::Transformed => {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(PATH, "clone", "()Ljava/lang/Object;", l)?),
                    W::LocalSet(2),
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(virtual_call(PATH, "transform", TRANSFORM, l)?),
                    W::End,
                    W::LocalGet(2),
                ]);
                locals.push(PAYLOAD);
            }
            Self::Query(op, object, static_call) => {
                if object {
                    nonnull(1, l, c);
                }
                let count = if op == 0 { 2 } else { 4 };
                if static_call {
                    nonnull(0, l, c);
                    let dest = if object { 2 } else { count + 1 };
                    c.extend([
                        W::LocalGet(0),
                        W::Call(virtual_call(ITER, "getWindingRule", "()I", l)?),
                        W::I32Const(tight),
                        W::Call(l.import(Import::GraphicsBeginPath)),
                        W::LocalSet(dest),
                    ]);
                    consume(0, dest, dest + 1, false, false, l, c)?;
                    c.extend([W::LocalGet(dest), W::RefAsNonNull]);
                    locals.extend([HANDLE, PAYLOAD]);
                } else {
                    handle(class, c);
                }
                c.push(W::I32Const(op));
                for (i, name) in ["getX", "getY", "getWidth", "getHeight"]
                    .into_iter()
                    .enumerate()
                {
                    if i >= count as usize {
                        c.push(W::F64Const(0.0.into()));
                    } else if object {
                        c.extend([
                            W::LocalGet(1),
                            W::Call(virtual_call(
                                Builtin::Desktop(if op == 0 { Point2D } else { Rectangle2D }),
                                name,
                                "()D",
                                l,
                            )?),
                        ]);
                    } else {
                        c.push(W::LocalGet(1 + i as u32));
                    }
                }
                c.push(W::Call(l.import(Import::PathQuery)));
            }
        }
        Ok(locals)
    }
}

fn handle(class: u32, c: &mut Vec<W<'static>>) {
    rectangle::get(class, 0, 0, c);
    c.push(W::RefAsNonNull);
}
fn check_rule<R: Read + Seek>(slot: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(slot),
        W::I32Const(1),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        literal("winding rule must be WIND_EVEN_ODD or WIND_NON_ZERO", l),
        c,
    );
    c.push(W::End);
}
fn edit<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::Call(l.import(Import::PathEdit)), W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::Desktop(IllegalPathStateException)),
        literal("missing initial moveto in path definition", l),
        c,
    );
    c.push(W::End);
}
fn copy<R: Read + Seek>(
    class: u32,
    target: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(class, Builtin::Desktop(target), COPY, l)?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(1),
        W::LocalGet(0),
        W::Call(init),
        W::LocalGet(1),
    ]);
    Ok(())
}
fn matrix<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let tx = l.classes.load_builtin(Builtin::Desktop(AffineTransform));
    for i in 0..6 {
        c.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::F64)),
            W::F64Const(if i == 0 || i == 3 { 1.0 } else { 0.0 }.into()),
            W::Else,
        ]);
        rectangle::get(tx, 1, i, c);
        c.push(W::End);
    }
}
fn consume<R: Read + Seek>(
    cursor: u32,
    dest: u32,
    buffer: u32,
    single: bool,
    connect: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = l.classes.load(if single { "[F" } else { "[D" })?;
    c.extend([
        W::I32Const(6),
        W::ArrayNewDefault(array),
        W::LocalSet(buffer),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::Call(virtual_call(ITER, "isDone", "()Z", l)?),
        W::BrIf(1),
        W::LocalGet(dest),
        W::RefAsNonNull,
        W::LocalGet(cursor),
        W::LocalGet(buffer),
        W::Call(virtual_call(
            ITER,
            "currentSegment",
            if single { "([F)I" } else { "([D)I" },
            l,
        )?),
        W::I32Const(i32::from(single)),
    ]);
    if connect {
        c.extend([
            W::LocalGet(2),
            W::I32Const(1),
            W::I32Shl,
            W::I32Or,
            W::I32Const(0),
            W::LocalSet(2),
        ]);
    }
    for i in 0..6 {
        c.extend([
            W::LocalGet(buffer),
            cast(array),
            W::I32Const(i),
            W::ArrayGet(array),
        ]);
        if single {
            c.push(W::F64PromoteF32);
        }
    }
    edit(l, c);
    c.extend([
        W::LocalGet(cursor),
        W::Call(virtual_call(ITER, "next", "()V", l)?),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn area_op<R: Read + Seek>(class: u32, op: i32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    handle(class, c);
    if (1..=5).contains(&op) {
        rectangle::get(class, 1, 0, c);
    } else {
        c.push(W::RefNull(RefType::EXTERNREF.heap_type));
    }
    c.extend([W::I32Const(op), W::Call(l.import(Import::AreaOperation))]);
    if op < 5 {
        c.push(W::Drop);
    }
}
