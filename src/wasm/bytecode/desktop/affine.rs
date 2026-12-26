//! Java2D matrices live in WasmGC so cloning and local coordinate queries
//! require no host allocation.
use super::*;
use crate::wasm::{
    archive_runtime::{Import, affine::*},
    bytecode::documents::{cast, field, nonnull, throw},
};
// The cached type can retain a translation flag after preConcatenate.
pub(super) const FIELDS: &[ValType] = &[
    ValType::F64,
    ValType::F64,
    ValType::F64,
    ValType::F64,
    ValType::F64,
    ValType::F64,
    ValType::I32,
];
pub(in crate::wasm::bytecode) const CACHE: u32 = 6;
const TX: Builtin = Builtin::Desktop(AffineTransform);
const POINT: &str = "(Ljava/awt/geom/Point2D;Ljava/awt/geom/Point2D;)Ljava/awt/geom/Point2D;";
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Set(bool),
    Copy,
    Array(bool, bool),
    Get(u32),
    Determinant,
    Info(i32),
    Display,
    Equals,
    Identity,
    Clone,
    Factory(i32, u32),
    Reset(i32, u32),
    Append(i32, u32),
    Point(bool, bool),
    Points(bool, bool, bool, bool),
    PointArray,
}

impl Method {
    runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Self;
    (AffineTransform,"<init>" | "setToIdentity","()V")=>Self::Reset(COPY,0),
    (AffineTransform,"<init>" | "setTransform","(DDDDDD)V")=>Self::Set(false),
    (AffineTransform,"<init>","(FFFFFF)V")=>Self::Set(true),
    (AffineTransform,"<init>" | "setTransform","(Ljava/awt/geom/AffineTransform;)V")=>Self::Copy,
    (AffineTransform,"<init>","([D)V")=>Self::Array(false,false),
    (AffineTransform,"<init>","([F)V")=>Self::Array(false,true),
    (AffineTransform,"getMatrix","([D)V")=>Self::Array(true,false),
    (AffineTransform,"getScaleX","()D")=>Self::Get(0),
    (AffineTransform,"getShearY","()D")=>Self::Get(1),
    (AffineTransform,"getShearX","()D")=>Self::Get(2),
    (AffineTransform,"getScaleY","()D")=>Self::Get(3),
    (AffineTransform,"getTranslateX","()D")=>Self::Get(4),
    (AffineTransform,"getTranslateY","()D")=>Self::Get(5),
    (AffineTransform,"getDeterminant","()D")=>Self::Determinant,
    (AffineTransform,"getType","()I")=>Self::Info(TYPE),
    (AffineTransform,"hashCode","()I")=>Self::Info(HASH),
    (AffineTransform,"toString","()Ljava/lang/String;")=>Self::Display,
    (AffineTransform,"equals","(Ljava/lang/Object;)Z")=>Self::Equals,
    (AffineTransform,"isIdentity","()Z")=>Self::Identity,
    (AffineTransform,"clone","()Ljava/lang/Object;")=>Self::Clone,
    (AffineTransform,"concatenate","(Ljava/awt/geom/AffineTransform;)V")=>Self::Append(CONCAT,1),
    (AffineTransform,"preConcatenate","(Ljava/awt/geom/AffineTransform;)V")=>Self::Append(PRE,1),
    (AffineTransform,"invert","()V")=>Self::Append(INVERSE,0),
    (AffineTransform,"createInverse","()Ljava/awt/geom/AffineTransform;")=>Self::Factory(INVERSE,0),
    (AffineTransform,"transform","([DI[DII)V")=>Self::Points(false,false,false,false),
    (AffineTransform,"transform","([FI[DII)V")=>Self::Points(true,false,false,false),
    (AffineTransform,"transform","([DI[FII)V")=>Self::Points(false,true,false,false),
    (AffineTransform,"transform","([FI[FII)V")=>Self::Points(true,true,false,false),
    (AffineTransform,"deltaTransform","([DI[DII)V")=>Self::Points(false,false,true,false),
    (AffineTransform,"inverseTransform","([DI[DII)V")=>Self::Points(false,false,false,true),
    (AffineTransform,"transform","([Ljava/awt/geom/Point2D;I[Ljava/awt/geom/Point2D;II)V")=>Self::PointArray,
    (AffineTransform,"transform",POINT)=>Self::Point(false,false),
    (AffineTransform,"deltaTransform",POINT)=>Self::Point(true,false),
    (AffineTransform,"inverseTransform",POINT)=>Self::Point(false,true),
    (AffineTransform,"getTranslateInstance","(DD)Ljava/awt/geom/AffineTransform;")=>Self::Factory(TRANSLATE,2),
    (AffineTransform,"setToTranslation","(DD)V")=>Self::Reset(TRANSLATE,2),
    (AffineTransform,"translate","(DD)V")=>Self::Append(TRANSLATE,2),
    (AffineTransform,"getScaleInstance","(DD)Ljava/awt/geom/AffineTransform;")=>Self::Factory(SCALE,2),
    (AffineTransform,"setToScale","(DD)V")=>Self::Reset(SCALE,2),
    (AffineTransform,"scale","(DD)V")=>Self::Append(SCALE,2),
    (AffineTransform,"getShearInstance","(DD)Ljava/awt/geom/AffineTransform;")=>Self::Factory(SHEAR,2),
    (AffineTransform,"setToShear","(DD)V")=>Self::Reset(SHEAR,2),
    (AffineTransform,"shear","(DD)V")=>Self::Append(SHEAR,2),
    (AffineTransform,"getRotateInstance","(D)Ljava/awt/geom/AffineTransform;")=>Self::Factory(ROTATE,1),
    (AffineTransform,"setToRotation","(D)V")=>Self::Reset(ROTATE,1),
    (AffineTransform,"rotate","(D)V")=>Self::Append(ROTATE,1),
    (AffineTransform,"getRotateInstance","(DDD)Ljava/awt/geom/AffineTransform;")=>Self::Factory(ROTATE,3),
    (AffineTransform,"setToRotation","(DDD)V")=>Self::Reset(ROTATE,3),
    (AffineTransform,"rotate","(DDD)V")=>Self::Append(ROTATE,3),
    (AffineTransform,"getRotateInstance","(DD)Ljava/awt/geom/AffineTransform;")=>Self::Factory(VECTOR,2),
    (AffineTransform,"setToRotation","(DD)V")=>Self::Reset(VECTOR,2),
    (AffineTransform,"rotate","(DD)V")=>Self::Append(VECTOR,2),
    (AffineTransform,"getRotateInstance","(DDDD)Ljava/awt/geom/AffineTransform;")=>Self::Factory(VECTOR,4),
    (AffineTransform,"setToRotation","(DDDD)V")=>Self::Reset(VECTOR,4),
    (AffineTransform,"rotate","(DDDD)V")=>Self::Append(VECTOR,4),
    (AffineTransform,"getQuadrantRotateInstance","(I)Ljava/awt/geom/AffineTransform;")=>Self::Factory(QUADRANT,1),
    (AffineTransform,"setToQuadrantRotation","(I)V")=>Self::Reset(QUADRANT,1),
    (AffineTransform,"quadrantRotate","(I)V")=>Self::Append(QUADRANT,1),
    (AffineTransform,"getQuadrantRotateInstance","(IDD)Ljava/awt/geom/AffineTransform;")=>Self::Factory(QUADRANT,3),
    (AffineTransform,"setToQuadrantRotation","(IDD)V")=>Self::Reset(QUADRANT,3),
    (AffineTransform,"quadrantRotate","(IDD)V")=>Self::Append(QUADRANT,3),
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Factory(INVERSE, _) => PUBLIC,
            Self::Factory(..) => PUBLIC | STATIC,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        use self::Method::*;
        match self {
            Get(i) => field(class, i, 0, code),
            Display => {
                let number = static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(D)Ljava/lang/String;",
                    linker,
                )?;
                // The six fields are column-major. The JDK prints rows and
                // rounds each entry to 15 decimal places with ties to even.
                for (index, separator) in [
                    (0, "AffineTransform[["),
                    (2, ", "),
                    (4, ", "),
                    (1, "], ["),
                    (3, ", "),
                    (5, ", "),
                ] {
                    code.push(literal(separator, linker));
                    field(class, index, 0, code);
                    // Beyond this magnitude even one ulp exceeds the
                    // rounding precision. Scaling up could overflow.
                    code.extend([
                        W::F64Abs,
                        W::F64Const(16.0.into()),
                        W::F64Ge,
                        W::If(BlockType::Result(ValType::F64)),
                    ]);
                    field(class, index, 0, code);
                    code.push(W::Else);
                    field(class, index, 0, code);
                    code.extend([
                        W::F64Const(1e15.into()),
                        W::F64Mul,
                        W::F64Nearest,
                        W::F64Const(1e15.into()),
                        W::F64Div,
                        W::End,
                        W::Call(number),
                    ]);
                }
                code.extend([
                    literal("]]", linker),
                    W::Call(linker.concatenate_strings(13)),
                ]);
            }
            Determinant => {
                for [x, y] in [[0, 3], [1, 2]] {
                    field(class, x, 0, code);
                    field(class, y, 0, code);
                    code.push(W::F64Mul);
                }
                code.push(W::F64Sub);
            }
            Info(TYPE) => {
                field(class, CACHE, 0, code);
                code.extend([
                    W::I32Const(-1),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(TYPE),
                ]);
                matrix(class, 0, code);
                code.extend([
                    W::Call(linker.import(Import::AffineInfo)),
                    store(class, CACHE),
                    W::End,
                ]);
                field(class, CACHE, 0, code);
            }
            Info(op) => {
                let op = if linker.classes.target_release() < 21 {
                    HASH_SIGNED_ZERO
                } else {
                    op
                };
                code.push(W::I32Const(op));
                matrix(class, 0, code);
                code.push(W::Call(linker.import(Import::AffineInfo)));
            }
            Identity | Equals => {
                if matches!(self, Equals) {
                    code.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(class)),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                }
                for i in 0..6 {
                    field(class, i, 0, code);
                    if matches!(self, Equals) {
                        field(class, i, 1, code)
                    } else {
                        code.push(unit(i))
                    }
                    code.push(W::F64Eq);
                    if i > 0 {
                        code.push(W::I32And)
                    }
                }
            }
            Clone => {
                matrix(class, 0, code);
                field(class, CACHE, 0, code);
                code.push(W::StructNew(linker.builtin_instance(TX)))
            }
            Copy | Set(_) | Reset(COPY, 0) => {
                if matches!(self, Copy) {
                    nonnull(1, linker, code)
                }
                code.extend([W::LocalGet(0), cast(class)]);
                if matches!(self, Copy) {
                    field(class, CACHE, 1, code)
                } else {
                    code.push(W::I32Const(-1))
                }
                code.push(store(class, CACHE));
                for i in 0..6 {
                    code.extend([W::LocalGet(0), cast(class)]);
                    match self {
                        Copy => field(class, i, 1, code),
                        Set(float) => {
                            code.push(W::LocalGet(i + 1));
                            if float {
                                code.push(W::F64PromoteF32)
                            }
                        }
                        _ => code.push(unit(i)),
                    }
                    code.push(store(class, i));
                }
            }
            Array(read, float) => {
                nonnull(1, linker, code);
                if !read {
                    code.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::I32Const(-1),
                        store(class, CACHE),
                    ])
                }
                let array = linker.classes.load(if float { "[F" } else { "[D" })?;
                for i in 0..6 {
                    if i <= 4 {
                        code.extend([
                            W::LocalGet(1),
                            cast(array),
                            W::ArrayLen,
                            W::I32Const(if i == 4 { 6 } else { i as i32 + 1 }),
                            W::I32LtU,
                            W::If(BlockType::Empty),
                        ]);
                        if i == 4 {
                            code.push(W::Return)
                        } else {
                            throw(Builtin::ArrayIndexOutOfBoundsException, linker, code)
                        }
                        code.push(W::End);
                    }
                    if !read {
                        code.extend([W::LocalGet(0), cast(class)])
                    }
                    code.extend([W::LocalGet(1), cast(array), W::I32Const(i as i32)]);
                    if read {
                        field(class, i, 0, code);
                        code.push(W::ArraySet(array))
                    } else {
                        code.push(W::ArrayGet(array));
                        if float {
                            code.push(W::F64PromoteF32)
                        }
                        code.push(store(class, i))
                    }
                }
            }
            Factory(op, n) | Append(op, n) | Reset(op, n) => {
                let factory = matches!(self, Factory(..));
                let start = u32::from(!factory);
                code.push(W::I32Const(op));
                if matches!(self, Append(..)) || op == INVERSE {
                    matrix(class, 0, code)
                } else {
                    code.extend((0..6).map(unit))
                }
                if matches!(op, CONCAT | PRE) {
                    nonnull(1, linker, code);
                    matrix(class, 1, code)
                } else {
                    for i in 0..n {
                        code.push(W::LocalGet(i + start));
                        if i == 0 && op == QUADRANT {
                            code.push(W::F64ConvertI32S)
                        }
                    }
                    code.extend((n..6).map(|_| W::F64Const(0.0.into())));
                }
                apply(op, linker, code);
                if factory {
                    code.extend([W::I32Const(-1), W::StructNew(linker.builtin_instance(TX))])
                } else {
                    for i in (0..6).rev() {
                        code.push(W::LocalSet(n + 1 + i))
                    }
                    code.extend([W::LocalGet(0), cast(class)]);
                    if op == PRE {
                        code.push(W::I32Const(TYPE));
                        matrix(class, 1, code);
                        code.extend([
                            W::Call(linker.import(Import::AffineInfo)),
                            W::I32Const(1),
                            W::I32Eq,
                            W::If(BlockType::Result(ValType::I32)),
                        ]);
                        field(class, CACHE, 0, code);
                        code.extend([W::I32Const(1), W::I32Or, W::Else, W::I32Const(-1), W::End]);
                    } else {
                        code.push(W::I32Const(-1))
                    }
                    code.push(store(class, CACHE));
                    for i in 0..6 {
                        code.extend([
                            W::LocalGet(0),
                            cast(class),
                            W::LocalGet(n + 1 + i),
                            store(class, i),
                        ])
                    }
                    return Ok(vec![ValType::F64; 6]);
                }
            }
            PointArray => return point_array(class, linker, code),
            Points(src, dst, delta, inverse) => {
                if inverse {
                    invert_receiver(linker, code)
                }
                return points(class, src, dst, delta, linker, code);
            }
            Point(delta, inverse) => {
                nonnull(1, linker, code);
                if inverse {
                    invert_receiver(linker, code)
                }
                let point = Builtin::Desktop(Point2D);
                for (i, name) in [(3, "getX"), (4, "getY")] {
                    code.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(point, name, "()D", linker)?),
                        W::LocalSet(i),
                    ]);
                }
                code.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
                new_point(1, linker, code);
                code.extend([W::LocalSet(2), W::End, W::LocalGet(2)]);
                for i in 0..2 {
                    coordinate(class, i, 3, delta, code);
                }
                code.extend([
                    W::Call(virtual_call(point, "setLocation", "(DD)V", linker)?),
                    W::LocalGet(2),
                ]);
                return Ok(vec![ValType::F64; 2]);
            }
        }
        Ok(vec![])
    }
}
fn apply<R: Read + Seek>(op: i32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::Call(linker.import(Import::Affine)));
    if op == INVERSE {
        code.push(W::If(BlockType::Empty));
        throw(
            Builtin::Desktop(NoninvertibleTransformException),
            linker,
            code,
        );
        code.push(W::End)
    } else {
        code.push(W::Drop)
    }
}
fn store(class: u32, i: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: i,
    }
}
fn matrix(class: u32, local: u32, code: &mut Vec<W<'static>>) {
    for i in 0..6 {
        field(class, i, local, code)
    }
}
fn unit(i: u32) -> W<'static> {
    W::F64Const(if i == 0 || i == 3 { 1.0 } else { 0.0 }.into())
}
pub(super) fn identity<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend((0..6).map(unit));
    code.extend([W::I32Const(-1), W::StructNew(linker.builtin_instance(TX))]);
}

fn invert_receiver<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let class = linker.builtin_instance(TX);
    code.push(W::I32Const(INVERSE));
    matrix(class, 0, code);
    code.extend((0..6).map(|_| W::F64Const(0.0.into())));
    apply(INVERSE, linker, code);
    code.extend([
        W::I32Const(-1),
        W::StructNew(linker.builtin_instance(TX)),
        W::LocalSet(0),
    ]);
}

// Match the source precision when the caller leaves a destination slot empty.
fn new_point<R: Read + Seek>(source: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let double = linker.builtin_instance(Builtin::Desktop(Point2DDouble));
    let float = linker.builtin_instance(Builtin::Desktop(Point2DFloat));
    code.extend([
        W::LocalGet(source),
        W::RefTestNonNull(HeapType::Concrete(double)),
        W::If(BlockType::Result(PAYLOAD)),
        W::StructNewDefault(double),
        W::Else,
        W::StructNewDefault(float),
        W::End,
    ]);
}

fn load_point<R: Read + Seek>(
    array: u32,
    offset: u32,
    storage: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnull(array, linker, code);
    code.extend([
        W::LocalGet(offset),
        W::LocalGet(array),
        cast(storage),
        W::ArrayLen,
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::ArrayIndexOutOfBoundsException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(array),
        cast(storage),
        W::LocalGet(offset),
        W::ArrayGet(storage),
    ]);
}

// Java visits object arrays in forward order, even when the two ranges
// overlap. An earlier write must remain visible on a later bounds failure.
fn point_array<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::arrays::Helper as ArrayHelper;
    const SOURCE: u32 = 6;
    const DEST: u32 = 7;
    const X: u32 = 8;
    const SHEARED: u32 = 10;
    const SCALED: u32 = 11;
    const TRANSLATED: u32 = 12;
    const LINEAR: u32 = 13;
    linker.classes.load("[Ljava/awt/geom/Point2D;")?;
    let storage = linker.classes.reference_array().expect("Point2D[] storage");
    let point = Builtin::Desktop(Point2D);

    // Classify the linear part once. Avoid unused products like 0 * infinity
    // and preserve signed zero for transforms with no translation.
    for (flag, pair) in [(SHEARED, [1, 2]), (TRANSLATED, [4, 5]), (SCALED, [0, 3])] {
        for index in pair {
            field(class, index, 0, code);
            code.push(W::F64Const(0.0.into()));
            if flag == SCALED {
                code.extend([W::F64Const(1.0.into()), W::LocalGet(SHEARED), W::Select]);
            }
            code.push(W::F64Ne);
        }
        code.extend([W::I32Or, W::LocalSet(flag)]);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(5),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(5),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
    ]);
    load_point(1, 2, storage, linker, code);
    code.push(W::LocalSet(SOURCE));
    nonnull(SOURCE, linker, code);
    for (index, name) in [(X, "getX"), (X + 1, "getY")] {
        code.extend([
            W::LocalGet(SOURCE),
            W::Call(virtual_call(point, name, "()D", linker)?),
            W::LocalSet(index),
        ]);
    }
    load_point(3, 4, storage, linker, code);
    code.extend([W::LocalTee(DEST), W::RefIsNull, W::If(BlockType::Empty)]);
    new_point(SOURCE, linker, code);
    code.extend([
        W::LocalSet(DEST),
        W::LocalGet(3),
        W::LocalGet(DEST),
        W::Call(linker.array_helper(ArrayHelper::Store)),
        W::LocalGet(3),
        cast(storage),
        W::LocalGet(4),
        W::LocalGet(DEST),
        W::ArraySet(storage),
        W::End,
        W::LocalGet(DEST),
    ]);
    for axis in 0..2 {
        code.extend([
            W::LocalGet(SHEARED),
            W::If(BlockType::Result(ValType::F64)),
            W::LocalGet(SCALED),
            W::If(BlockType::Result(ValType::F64)),
        ]);
        coordinate(class, axis, X, true, code);
        code.extend([W::Else, W::LocalGet(X + 1 - axis)]);
        field(class, 2 - axis, 0, code);
        code.extend([
            W::F64Mul,
            W::End,
            W::Else,
            W::LocalGet(SCALED),
            W::If(BlockType::Result(ValType::F64)),
            W::LocalGet(X + axis),
        ]);
        field(class, 3 * axis, 0, code);
        code.extend([
            W::F64Mul,
            W::Else,
            W::LocalGet(X + axis),
            W::End,
            W::End,
            W::LocalSet(LINEAR),
            W::LocalGet(TRANSLATED),
            W::If(BlockType::Result(ValType::F64)),
            W::LocalGet(LINEAR),
        ]);
        field(class, 4 + axis, 0, code);
        code.extend([W::F64Add, W::Else, W::LocalGet(LINEAR), W::End]);
    }
    code.push(W::Call(virtual_call(
        point,
        "setLocation",
        "(DD)V",
        linker,
    )?));
    for offset in [2, 4] {
        code.extend([
            W::LocalGet(offset),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(offset),
        ]);
    }
    code.extend([W::Br(0), W::End, W::End]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::F64,
        ValType::F64,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::F64,
    ])
}

// Work directly on Java arrays. Traverse backwards for aliased output
// starting beyond the source so writes never clobber unread coordinates.
fn points<R: Read + Seek>(
    class: u32,
    src_float: bool,
    dst_float: bool,
    delta: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let src = linker.classes.load(if src_float { "[F" } else { "[D" })?;
    let dst = linker.classes.load(if dst_float { "[F" } else { "[D" })?;
    code.extend([
        W::LocalGet(5),
        W::I32Const(0),
        W::I32LeS,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    for (local, array) in [(1, src), (3, dst)] {
        nonnull(local, linker, code);
        code.extend([
            W::LocalGet(local + 1),
            W::I64ExtendI32U,
            W::LocalGet(5),
            W::I64ExtendI32U,
            W::I64Const(2),
            W::I64Mul,
            W::I64Add,
            W::LocalGet(local),
            cast(array),
            W::ArrayLen,
            W::I64ExtendI32U,
            W::I64GtU,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::ArrayIndexOutOfBoundsException, linker, code);
        code.push(W::End);
    }
    code.extend([W::I32Const(2), W::LocalSet(8)]);
    if src == dst {
        code.extend([
            W::LocalGet(1),
            W::LocalGet(3),
            W::RefEq,
            W::LocalGet(4),
            W::LocalGet(2),
            W::I32GtU,
            W::I32And,
            W::If(BlockType::Empty),
            W::I32Const(-2),
            W::LocalSet(8),
        ]);
        for i in [2, 4] {
            code.extend([
                W::LocalGet(i),
                W::LocalGet(5),
                W::I32Const(1),
                W::I32Sub,
                W::I32Const(2),
                W::I32Mul,
                W::I32Add,
                W::LocalSet(i),
            ])
        }
        code.push(W::End)
    }
    code.push(W::Loop(BlockType::Empty));
    for i in 0..2 {
        code.extend([
            W::LocalGet(1),
            cast(src),
            W::LocalGet(2),
            W::I32Const(i as i32),
            W::I32Add,
            W::ArrayGet(src),
        ]);
        if src_float {
            code.push(W::F64PromoteF32)
        }
        code.push(W::LocalSet(6 + i))
    }
    for i in 0..2 {
        code.extend([
            W::LocalGet(3),
            cast(dst),
            W::LocalGet(4),
            W::I32Const(i as i32),
            W::I32Add,
        ]);
        coordinate(class, i, 6, delta, code);
        if dst_float {
            code.push(W::F32DemoteF64)
        }
        code.push(W::ArraySet(dst))
    }
    for i in [2, 4] {
        code.extend([W::LocalGet(i), W::LocalGet(8), W::I32Add, W::LocalSet(i)])
    }
    code.extend([
        W::LocalGet(5),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(5),
        W::BrIf(0),
        W::End,
    ]);
    Ok(vec![ValType::F64, ValType::F64, ValType::I32])
}

fn coordinate(class: u32, i: u32, x: u32, delta: bool, code: &mut Vec<W<'static>>) {
    field(class, i, 0, code);
    code.extend([W::LocalGet(x), W::F64Mul]);
    field(class, i + 2, 0, code);
    code.extend([W::LocalGet(x + 1), W::F64Mul, W::F64Add]);
    if !delta {
        field(class, i + 4, 0, code);
        code.push(W::F64Add)
    }
}
