//! Immutable multi-stop paints. Coordinates are stored in gradient space.
use super::*;
use crate::wasm::bytecode::{
    crypto::clone_array,
    documents::{cast, field, nonnull, throw},
    enums,
};
use W::*;
const TX: Builtin = Builtin::Desktop(AffineTransform);
const BASE: Builtin = Builtin::Desktop(MultipleGradientPaint);
const COLORS: &str = "[Ljava/awt/Color;";
const POINT: &str = "()Ljava/awt/geom/Point2D;";
const EMPTY: BlockType = BlockType::Empty;
const FRACTIONS: u32 = 0;
const PALETTE: u32 = 1;
const CYCLE: u32 = 2;
const SPACE: u32 = 3;
const MATRIX: u32 = 4;
const ARGB: u32 = 5;
const TRANSPARENCY: u32 = 6;
const START: u32 = 7;
const END: u32 = 9;
const RADIUS: u32 = 11;
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::F64,
    ValType::F64,
    ValType::F64,
    ValType::F64,
    ValType::F64,
];

#[derive(Clone, Copy, PartialEq)]
pub(in crate::wasm::bytecode) enum Form {
    Line,
    Points,
    Circle,
    Center,
    Focal,
    FocusPoints,
    Bounds,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(Form, u32, u32),
    Get(u32),
    Point(u32),
    Array(u32),
    Transform,
    Radius,
    Enum(Class, bool),
    Context,
    Raster,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (LinearGradientPaint,"<init>","(FFFF[F[Ljava/awt/Color;)V")=>Self::Init(Form::Line,5,0),
        (LinearGradientPaint,"<init>","(FFFF[F[Ljava/awt/Color;Ljava/awt/MultipleGradientPaint$CycleMethod;)V")=>Self::Init(Form::Line,5,1),
        (LinearGradientPaint,"<init>","(Ljava/awt/geom/Point2D;Ljava/awt/geom/Point2D;[F[Ljava/awt/Color;)V")=>Self::Init(Form::Points,3,0),
        (LinearGradientPaint,"<init>","(Ljava/awt/geom/Point2D;Ljava/awt/geom/Point2D;[F[Ljava/awt/Color;Ljava/awt/MultipleGradientPaint$CycleMethod;)V")=>Self::Init(Form::Points,3,1),
        (LinearGradientPaint,"<init>","(Ljava/awt/geom/Point2D;Ljava/awt/geom/Point2D;[F[Ljava/awt/Color;Ljava/awt/MultipleGradientPaint$CycleMethod;Ljava/awt/MultipleGradientPaint$ColorSpaceType;Ljava/awt/geom/AffineTransform;)V")=>Self::Init(Form::Points,3,3),
        (RadialGradientPaint,"<init>","(FFF[F[Ljava/awt/Color;)V")=>Self::Init(Form::Circle,4,0),
        (RadialGradientPaint,"<init>","(FFF[F[Ljava/awt/Color;Ljava/awt/MultipleGradientPaint$CycleMethod;)V")=>Self::Init(Form::Circle,4,1),
        (RadialGradientPaint,"<init>","(Ljava/awt/geom/Point2D;F[F[Ljava/awt/Color;)V")=>Self::Init(Form::Center,3,0),
        (RadialGradientPaint,"<init>","(Ljava/awt/geom/Point2D;F[F[Ljava/awt/Color;Ljava/awt/MultipleGradientPaint$CycleMethod;)V")=>Self::Init(Form::Center,3,1),
        (RadialGradientPaint,"<init>","(FFFFF[F[Ljava/awt/Color;Ljava/awt/MultipleGradientPaint$CycleMethod;)V")=>Self::Init(Form::Focal,6,1),
        (RadialGradientPaint,"<init>","(Ljava/awt/geom/Point2D;FLjava/awt/geom/Point2D;[F[Ljava/awt/Color;Ljava/awt/MultipleGradientPaint$CycleMethod;)V")=>Self::Init(Form::FocusPoints,4,1),
        (RadialGradientPaint,"<init>","(Ljava/awt/geom/Point2D;FLjava/awt/geom/Point2D;[F[Ljava/awt/Color;Ljava/awt/MultipleGradientPaint$CycleMethod;Ljava/awt/MultipleGradientPaint$ColorSpaceType;Ljava/awt/geom/AffineTransform;)V")=>Self::Init(Form::FocusPoints,4,3),
        (RadialGradientPaint,"<init>","(Ljava/awt/geom/Rectangle2D;[F[Ljava/awt/Color;Ljava/awt/MultipleGradientPaint$CycleMethod;)V")=>Self::Init(Form::Bounds,2,1),
        (GradientCycle,"values","()[Ljava/awt/MultipleGradientPaint$CycleMethod;")=>Self::Enum(class,false),
        (GradientCycle,"valueOf","(Ljava/lang/String;)Ljava/awt/MultipleGradientPaint$CycleMethod;")=>Self::Enum(class,true),
        (GradientSpace,"values","()[Ljava/awt/MultipleGradientPaint$ColorSpaceType;")=>Self::Enum(class,false),
        (GradientSpace,"valueOf","(Ljava/lang/String;)Ljava/awt/MultipleGradientPaint$ColorSpaceType;")=>Self::Enum(class,true),
        (MultipleGradientPaint,"getFractions","()[F")=>Self::Array(FRACTIONS),
        (MultipleGradientPaint,"getColors","()[Ljava/awt/Color;")=>Self::Array(PALETTE),
        (MultipleGradientPaint,"getCycleMethod","()Ljava/awt/MultipleGradientPaint$CycleMethod;")=>Self::Get(CYCLE),
        (MultipleGradientPaint,"getColorSpace","()Ljava/awt/MultipleGradientPaint$ColorSpaceType;")=>Self::Get(SPACE),
        (MultipleGradientPaint,"getTransparency","()I")=>Self::Get(TRANSPARENCY),
        (MultipleGradientPaint,"getTransform","()Ljava/awt/geom/AffineTransform;")=>Self::Transform,
        (LinearGradientPaint,"getStartPoint",POINT)=>Self::Point(START),
        (LinearGradientPaint,"getEndPoint",POINT)=>Self::Point(END),
        (RadialGradientPaint,"getCenterPoint",POINT)=>Self::Point(START),
        (RadialGradientPaint,"getFocusPoint",POINT)=>Self::Point(END),
        (RadialGradientPaint,"getRadius","()F")=>Self::Radius,
        (LinearGradientPaint|RadialGradientPaint,"createContext",PAINT_CONTEXT)=>Self::Context,
        (MultiContext,"getRaster","(IIII)Ljava/awt/image/Raster;")=>Self::Raster,
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Enum(..) => STATIC,
                Self::Array(_) | Self::Transform | Self::Get(_) => FINAL,
                _ => 0,
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Enum(kind, true) => enums::value_of(Builtin::Desktop(kind), l, c),
            Self::Enum(kind, false) => enums::values(Builtin::Desktop(kind), l, c)?,
            Self::Get(slot) => field(class, slot, 0, c),
            Self::Point(slot) => {
                field(class, slot, 0, c);
                field(class, slot + 1, 0, c);
                c.push(StructNew(
                    l.builtin_instance(Builtin::Desktop(Point2DDouble)),
                ));
            }
            Self::Radius => {
                field(class, RADIUS, 0, c);
                c.push(F32DemoteF64);
            }
            Self::Array(slot) => {
                field(class, slot, 0, c);
                c.push(LocalSet(1));
                clone_array(
                    l.classes
                        .load(if slot == FRACTIONS { "[F" } else { COLORS })?,
                    1,
                    2,
                    3,
                    false,
                    c,
                );
                c.push(LocalGet(2));
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::Transform => {
                field(class, MATRIX, 0, c);
                c.push(Call(virtual_call(TX, "clone", "()Ljava/lang/Object;", l)?));
            }
            Self::Context => {
                nonnull(4, l, c);
                c.extend([
                    LocalGet(4),
                    Call(virtual_call(TX, "clone", "()Ljava/lang/Object;", l)?),
                    LocalTee(6),
                ]);
                field(class, MATRIX, 0, c);
                c.extend([
                    Call(virtual_call(
                        TX,
                        "concatenate",
                        "(Ljava/awt/geom/AffineTransform;)V",
                        l,
                    )?),
                    LocalGet(0),
                    LocalGet(6),
                    StructNew(l.builtin_instance(Builtin::Desktop(MultiContext))),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Raster => return raster(class, l, c),
            Self::Init(form, first, options) => return init(class, form, first, options, l, c),
        }
        Ok(vec![])
    }
}

fn target(class: u32, c: &mut Vec<W<'static>>) {
    c.extend([LocalGet(0), cast(class)]);
}
fn set(class: u32, field_index: u32) -> W<'static> {
    StructSet {
        struct_type_index: class,
        field_index,
    }
}
fn invalid<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(If(EMPTY));
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(End);
}
fn num(v: f64) -> W<'static> {
    F64Const(v.into())
}

fn init<R: Read + Seek>(
    class: u32,
    form: Form,
    first: u32,
    options: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let floats = l.classes.load("[F")?;
    let colors = l.classes.load(COLORS)?;
    let ints = l.classes.load("[I")?;
    let n = first + 2 + options;
    let pad = n + 1;
    let size = n + 2;
    let i = n + 3;
    let from = n + 4;
    let color = n + 5;
    let fraction = n + 6;
    for arg in first..n {
        nonnull(arg, l, c);
    }
    c.extend([
        LocalGet(first),
        cast(floats),
        ArrayLen,
        LocalTee(n),
        I32Const(2),
        I32LtU,
        LocalGet(first + 1),
        cast(colors),
        ArrayLen,
        LocalGet(n),
        I32Ne,
        I32Or,
    ]);
    invalid(l, c);
    // Extend a missing first or last stop by repeating the nearest colour.
    c.extend([
        LocalGet(first),
        cast(floats),
        I32Const(0),
        ArrayGet(floats),
        F32Const(0f32.into()),
        F32Ne,
        LocalTee(pad),
        LocalGet(n),
        I32Add,
        LocalGet(first),
        cast(floats),
        LocalGet(n),
        I32Const(1),
        I32Sub,
        ArrayGet(floats),
        F32Const(1f32.into()),
        F32Ne,
        I32Add,
        LocalSet(size),
    ]);
    for (slot, ty) in [(FRACTIONS, floats), (PALETTE, colors), (ARGB, ints)] {
        target(class, c);
        c.extend([LocalGet(size), l.new_array(ty), set(class, slot)]);
    }
    target(class, c);
    c.extend([I32Const(1), set(class, TRANSPARENCY)]);
    c.extend([
        Loop(EMPTY),
        LocalGet(i),
        LocalGet(pad),
        I32Sub,
        LocalSet(from),
        LocalGet(from),
        I32Const(0),
        I32LtS,
        If(EMPTY),
        I32Const(0),
        LocalSet(from),
        F32Const(0f32.into()),
        LocalSet(fraction),
        Else,
        LocalGet(from),
        LocalGet(n),
        I32Eq,
        If(EMPTY),
        LocalGet(n),
        I32Const(1),
        I32Sub,
        LocalSet(from),
        F32Const(1f32.into()),
        LocalSet(fraction),
        Else,
        LocalGet(first),
        cast(floats),
        LocalGet(from),
        ArrayGet(floats),
        LocalSet(fraction),
        End,
        End,
        LocalGet(fraction),
        F32Const(0f32.into()),
        F32Lt,
        LocalGet(fraction),
        F32Const(1f32.into()),
        F32Gt,
        I32Or,
    ]);
    invalid(l, c);
    c.extend([LocalGet(i), If(EMPTY), LocalGet(fraction)]);
    field(class, FRACTIONS, 0, c);
    c.extend([
        cast(floats),
        LocalGet(i),
        I32Const(1),
        I32Sub,
        ArrayGet(floats),
        F32Le,
    ]);
    invalid(l, c);
    c.extend([
        End,
        LocalGet(first + 1),
        cast(colors),
        LocalGet(from),
        ArrayGet(colors),
        LocalSet(color),
    ]);
    nonnull(color, l, c);
    for (slot, ty, local) in [
        (FRACTIONS, floats, fraction),
        (PALETTE, colors, color),
        (ARGB, ints, color),
    ] {
        field(class, slot, 0, c);
        c.extend([cast(ty), LocalGet(i), LocalGet(local)]);
        if slot == ARGB {
            c.push(Call(virtual_call(color::CLASS, "getRGB", "()I", l)?));
        }
        c.push(ArraySet(ty));
    }
    c.extend([
        LocalGet(color),
        Call(virtual_call(color::CLASS, "getAlpha", "()I", l)?),
        I32Const(255),
        I32Ne,
        If(EMPTY),
    ]);
    target(class, c);
    c.extend([
        I32Const(3),
        set(class, TRANSPARENCY),
        End,
        LocalGet(i),
        I32Const(1),
        I32Add,
        LocalTee(i),
        LocalGet(size),
        I32LtU,
        BrIf(0),
        End,
    ]);
    for (slot, kind, name) in [
        (CYCLE, GradientCycle, "NO_CYCLE"),
        (SPACE, GradientSpace, "SRGB"),
    ] {
        target(class, c);
        if options > slot - CYCLE {
            c.push(LocalGet(first + slot));
        } else {
            let b = Builtin::Desktop(kind);
            let ty = l.classes.load_builtin(b);
            c.extend([
                Call(l.initialize(ty)),
                GlobalGet(l.object_constant(b, name).index),
            ]);
        }
        c.push(set(class, slot));
    }
    target(class, c);
    if options == 3 {
        c.extend([
            LocalGet(first + 4),
            Call(virtual_call(TX, "clone", "()Ljava/lang/Object;", l)?),
        ]);
    } else {
        affine::identity(l, c);
    }
    c.push(set(class, MATRIX));
    geometry(class, form, l, c)?;
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::F32,
    ])
}

fn geometry<R: Read + Seek>(
    class: u32,
    form: Form,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use Form::*;
    let rect = Builtin::Desktop(RectangularShape);
    for end in 0..2 {
        for axis in 0..2 {
            target(class, c);
            match form {
                Circle | Focal | Line => {
                    let base = match form {
                        Circle => 1,
                        Focal => 1 + end * 3,
                        _ => 1 + end * 2,
                    };
                    c.extend([LocalGet(base + axis), F64PromoteF32]);
                }
                Bounds => {
                    nonnull(1, l, c);
                    c.extend([
                        LocalGet(1),
                        Call(virtual_call(
                            rect,
                            if axis == 0 {
                                "getCenterX"
                            } else {
                                "getCenterY"
                            },
                            "()D",
                            l,
                        )?),
                    ]);
                }
                Points | Center | FocusPoints => {
                    let base = match form {
                        Center => 1,
                        FocusPoints => 1 + end * 2,
                        _ => 1 + end,
                    };
                    nonnull(base, l, c);
                    c.extend([
                        LocalGet(base),
                        Call(virtual_call(
                            Builtin::Desktop(Point2D),
                            if axis == 0 { "getX" } else { "getY" },
                            "()D",
                            l,
                        )?),
                    ]);
                }
            }
            c.push(set(class, START + end * 2 + axis));
        }
    }
    if matches!(form, Line | Points) {
        for axis in 0..2 {
            field(class, START + axis, 0, c);
            field(class, END + axis, 0, c);
            c.push(F64Eq);
        }
        c.push(I32And);
        invalid(l, c);
    } else {
        target(class, c);
        if form == Bounds {
            c.push(num(1.));
        } else {
            c.extend([
                LocalGet(if matches!(form, Circle | Focal) { 3 } else { 2 }),
                F64PromoteF32,
            ]);
        }
        c.push(set(class, RADIUS));
        field(class, RADIUS, 0, c);
        c.extend([num(0.), F64Le]);
        invalid(l, c);
    }
    if form == Bounds {
        c.extend([LocalGet(1), Call(virtual_call(rect, "isEmpty", "()Z", l)?)]);
        invalid(l, c);
        for op in 0..3 {
            field(class, MATRIX, 0, c);
            for axis in 0..2 {
                if op == 1 {
                    c.extend([
                        LocalGet(1),
                        Call(virtual_call(
                            rect,
                            if axis == 0 { "getWidth" } else { "getHeight" },
                            "()D",
                            l,
                        )?),
                        num(0.5),
                        F64Mul,
                    ]);
                } else {
                    field(class, START + axis, 0, c);
                    if op == 2 {
                        c.push(F64Neg);
                    }
                }
            }
            c.push(Call(virtual_call(
                TX,
                if op == 1 { "scale" } else { "translate" },
                "(DD)V",
                l,
            )?));
        }
    }
    Ok(())
}

// Append the same geometry and immutable stop arrays used by the software
// rasterizer. The browser host consumes the arrays directly, without
// converting each color and fraction to a guest String.
pub(super) fn caption<R: Read + Seek>(
    paint: u32,
    scratch: u32,
    number: u32,
    to_chars: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::arrays::ARRAY_HEAP;
    let class = l.classes.load_builtin(BASE);
    let matrix = l.classes.load_builtin(TX);
    let coordinate = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(D)Ljava/lang/String;",
        l,
    )?;
    for slot in [CYCLE, SPACE] {
        c.push(literal("\t", l));
        field(class, slot, paint, c);
        c.extend([
            Call(virtual_call(Builtin::Enum, "ordinal", "()I", l)?),
            Call(number),
        ]);
    }
    field(class, MATRIX, paint, c);
    c.push(LocalSet(scratch));
    for slot in 0..6 {
        c.push(literal("\t", l));
        field(matrix, slot, scratch, c);
        c.push(Call(coordinate));
    }
    for slot in START..=RADIUS {
        c.push(literal("\t", l));
        field(class, slot, paint, c);
        c.push(Call(coordinate));
    }
    // One prefix, two enum values and eleven coordinates with separators.
    c.extend([
        Call(l.concatenate_strings(27)),
        Call(to_chars),
        RefCastNonNull(ARRAY_HEAP),
    ]);
    for slot in [FRACTIONS, ARGB] {
        field(class, slot, paint, c);
        c.push(RefCastNonNull(ARRAY_HEAP));
    }
    Ok(())
}

fn raster<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::{archive_runtime::Import, bytecode::arrays::ARRAY_HEAP};
    let paint = l.classes.load_builtin(BASE);
    let matrix = l.classes.load_builtin(TX);
    let model = Builtin::Desktop(ColorModel);
    let ints = l.classes.load("[I")?;
    c.extend([
        Call(static_call(
            class,
            model,
            "getRGBdefault",
            "()Ljava/awt/image/ColorModel;",
            l,
        )?),
        LocalGet(3),
        LocalGet(4),
        Call(virtual_call(
            model,
            "createCompatibleWritableRaster",
            "(II)Ljava/awt/image/WritableRaster;",
            l,
        )?),
        LocalSet(5),
        LocalGet(3),
        LocalGet(4),
        I32Mul,
        ArrayNewDefault(ints),
        LocalSet(6),
    ]);
    field(class, 0, 0, c);
    c.push(LocalSet(7));
    field(class, 1, 0, c);
    c.push(LocalSet(8));
    for slot in 0..6 {
        field(matrix, slot, 8, c);
    }
    for slot in START..=RADIUS {
        field(paint, slot, 7, c);
    }
    c.push(ArrayNewFixed {
        array_type_index: l.classes.load("[D")?,
        array_size: 11,
    });
    for slot in [FRACTIONS, ARGB] {
        field(paint, slot, 7, c);
        c.push(RefCastNonNull(ARRAY_HEAP));
    }
    for slot in [CYCLE, SPACE] {
        field(paint, slot, 7, c);
        c.push(Call(virtual_call(Builtin::Enum, "ordinal", "()I", l)?));
    }
    c.extend([
        LocalGet(1),
        LocalGet(2),
        LocalGet(3),
        LocalGet(6),
        cast(ints),
        Call(l.import(Import::GradientRaster)),
        LocalGet(5),
        I32Const(0),
        I32Const(0),
        LocalGet(3),
        LocalGet(4),
        LocalGet(6),
        Call(virtual_call(
            Builtin::Desktop(WritableRaster),
            "setDataElements",
            "(IIIILjava/lang/Object;)V",
            l,
        )?),
        LocalGet(5),
    ]);
    Ok(vec![PAYLOAD; 4])
}
