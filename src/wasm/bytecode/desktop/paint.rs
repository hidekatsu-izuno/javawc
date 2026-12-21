//! Two-colour gradients and repeated image tiles in user coordinates.
use super::*;
use crate::wasm::bytecode::documents::{cast, field, nonnull};
use W::*;

const TX: Builtin = Builtin::Desktop(AffineTransform);
const IMAGE: Builtin = Builtin::Desktop(BufferedImage);
const POINT: &str = "()Ljava/awt/geom/Point2D;";
const COLOR: &str = "()Ljava/awt/Color;";
const FIRST: u32 = 4;
const SECOND: u32 = 5;
const CYCLIC: u32 = 6;
const EMPTY: BlockType = BlockType::Empty;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Gradient(bool, bool),
    Texture,
    Point(u32),
    Get(u32),
    Bounds,
    Transparency(bool),
    Context(bool),
    Raster(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (GradientPaint,"<init>","(FFLjava/awt/Color;FFLjava/awt/Color;)V")=>Self::Gradient(false,false),
        (GradientPaint,"<init>","(FFLjava/awt/Color;FFLjava/awt/Color;Z)V")=>Self::Gradient(false,true),
        (GradientPaint,"<init>","(Ljava/awt/geom/Point2D;Ljava/awt/Color;Ljava/awt/geom/Point2D;Ljava/awt/Color;)V")=>Self::Gradient(true,false),
        (GradientPaint,"<init>","(Ljava/awt/geom/Point2D;Ljava/awt/Color;Ljava/awt/geom/Point2D;Ljava/awt/Color;Z)V")=>Self::Gradient(true,true),
        (GradientPaint,"getPoint1",POINT)=>Self::Point(0),
        (GradientPaint,"getPoint2",POINT)=>Self::Point(2),
        (GradientPaint,"getColor1",COLOR)=>Self::Get(FIRST),
        (GradientPaint,"getColor2",COLOR)=>Self::Get(SECOND),
        (GradientPaint,"isCyclic","()Z")=>Self::Get(CYCLIC),
        (GradientPaint,"getTransparency","()I")=>Self::Transparency(false),
        (GradientPaint,"createContext",PAINT_CONTEXT)=>Self::Context(false),
        (TexturePaint,"<init>","(Ljava/awt/image/BufferedImage;Ljava/awt/geom/Rectangle2D;)V")=>Self::Texture,
        (TexturePaint,"getImage","()Ljava/awt/image/BufferedImage;")=>Self::Get(FIRST),
        (TexturePaint,"getAnchorRect","()Ljava/awt/geom/Rectangle2D;")=>Self::Bounds,
        (TexturePaint,"getTransparency","()I")=>Self::Transparency(true),
        (TexturePaint,"createContext",PAINT_CONTEXT)=>Self::Context(true),
        (GradientContext,"getRaster","(IIII)Ljava/awt/image/Raster;")=>Self::Raster(false),
        (TextureContext,"getRaster","(IIII)Ljava/awt/image/Raster;")=>Self::Raster(true),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let store = |field_index| StructSet {
            struct_type_index: class,
            field_index,
        };
        match self {
            Self::Gradient(points, cycle) => {
                let step = if points { 2 } else { 3 };
                for end in 0..2 {
                    let base = step * end + 1;
                    if points {
                        nonnull(base, l, c);
                    }
                    nonnull(base + step - 1, l, c);
                    for axis in 0..2 {
                        c.extend([LocalGet(0), cast(class)]);
                        if points {
                            c.extend([
                                LocalGet(base),
                                Call(virtual_call(
                                    Builtin::Desktop(Point2D),
                                    if axis == 0 { "getX" } else { "getY" },
                                    "()D",
                                    l,
                                )?),
                                F32DemoteF64,
                            ]);
                        } else {
                            c.push(LocalGet(base + axis));
                        }
                        c.extend([F64PromoteF32, store(end * 2 + axis)]);
                    }
                    c.extend([
                        LocalGet(0),
                        cast(class),
                        LocalGet(base + step - 1),
                        store(FIRST + end),
                    ]);
                }
                if cycle {
                    c.extend([
                        LocalGet(0),
                        cast(class),
                        LocalGet(2 * step + 1),
                        store(CYCLIC),
                    ]);
                }
            }
            Self::Texture => {
                nonnull(1, l, c);
                nonnull(2, l, c);
                for (i, name) in ["getX", "getY", "getWidth", "getHeight"]
                    .into_iter()
                    .enumerate()
                {
                    c.extend([
                        LocalGet(0),
                        cast(class),
                        LocalGet(2),
                        Call(virtual_call(
                            Builtin::Desktop(RectangularShape),
                            name,
                            "()D",
                            l,
                        )?),
                        store(i as u32),
                    ]);
                }
                c.extend([LocalGet(0), cast(class), LocalGet(1), store(FIRST)]);
            }
            Self::Point(start) => {
                for i in start..start + 2 {
                    field(class, i, 0, c);
                    c.push(F32DemoteF64);
                }
                c.push(StructNew(
                    l.builtin_instance(Builtin::Desktop(Point2DFloat)),
                ));
            }
            Self::Get(i) => field(class, i, 0, c),
            Self::Bounds => {
                for i in 0..4 {
                    field(class, i, 0, c);
                }
                c.push(StructNew(
                    l.builtin_instance(Builtin::Desktop(RectangleDouble)),
                ));
            }
            Self::Transparency(true) => {
                field(class, FIRST, 0, c);
                c.push(Call(virtual_call(IMAGE, "getTransparency", "()I", l)?));
            }
            Self::Transparency(false) => {
                c.extend([I32Const(1), I32Const(3)]);
                for i in [FIRST, SECOND] {
                    field(class, i, 0, c);
                    c.push(Call(virtual_call(color::CLASS, "getAlpha", "()I", l)?));
                }
                c.extend([I32And, I32Const(255), I32Eq, Select]);
            }
            Self::Context(texture) => {
                let kind = if texture {
                    TextureContext
                } else {
                    GradientContext
                };
                nonnull(4, l, c);
                // Store an independent device-to-user transform. Singular transforms
                // sample the origin instead of failing context creation.
                c.extend([
                    LocalGet(0),
                    LocalGet(4),
                    Call(virtual_call(TX, "getDeterminant", "()D", l)?),
                    F64Abs,
                    num(f64::MIN_POSITIVE),
                    F64Le,
                    If(BlockType::Result(PAYLOAD)),
                    StructNewDefault(l.builtin_instance(TX)),
                    Else,
                    LocalGet(4),
                    Call(virtual_call(
                        TX,
                        "createInverse",
                        "()Ljava/awt/geom/AffineTransform;",
                        l,
                    )?),
                    End,
                    StructNew(l.builtin_instance(Builtin::Desktop(kind))),
                ]);
            }
            Self::Raster(texture) => return raster(class, texture, l, c),
        }
        Ok(vec![])
    }
}

fn num(x: f64) -> W<'static> {
    F64Const(x.into())
}

fn raster<R: Read + Seek>(
    class: u32,
    texture: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let paint = l.classes.load_builtin(Builtin::Desktop(if texture {
        TexturePaint
    } else {
        GradientPaint
    }));
    let transform = l.classes.load_builtin(TX);
    let model = Builtin::Desktop(ColorModel);
    let ints = l.classes.load("[I")?;
    const OUT: u32 = 5;
    const PIXELS: u32 = 6;
    const SOURCE: u32 = 7;
    const MATRIX: u32 = 8;
    const INDEX: u32 = 9;
    const A: u32 = 10;
    const B: u32 = 11;
    const X: u32 = 12;
    const Y: u32 = 13;
    const DX: u32 = 14;
    const DY: u32 = 15;
    const LENGTH: u32 = 16;
    const T: u32 = 17;
    const WEIGHT: u32 = 18;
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
        LocalSet(OUT),
        LocalGet(3),
        LocalGet(4),
        I32Mul,
        ArrayNewDefault(ints),
        LocalSet(PIXELS),
    ]);
    field(class, 0, 0, c);
    c.push(LocalSet(SOURCE));
    field(class, 1, 0, c);
    c.push(LocalSet(MATRIX));
    for axis in 0..2 {
        field(paint, FIRST + if texture { 0 } else { axis }, SOURCE, c);
        let getter = if texture {
            virtual_call(
                IMAGE,
                if axis == 0 { "getWidth" } else { "getHeight" },
                "()I",
                l,
            )?
        } else {
            virtual_call(color::CLASS, "getRGB", "()I", l)?
        };
        c.extend([Call(getter), LocalSet(A + axis)]);
        field(paint, axis + 2, SOURCE, c);
        if !texture {
            field(paint, axis, SOURCE, c);
            c.push(F64Sub);
        }
        c.push(LocalSet(DX + axis));
    }
    if !texture {
        c.extend([
            LocalGet(DX),
            LocalGet(DX),
            F64Mul,
            LocalGet(DY),
            LocalGet(DY),
            F64Mul,
            F64Add,
            LocalSet(LENGTH),
        ]);
    }
    // Java2D advances texture samples with a 31-bit fractional accumulator.
    // Quantize the tile origin and each step separately before walking pixels.
    const STEPS: u32 = 19;
    if texture {
        for axis in 0..2 {
            let slot = STEPS + 3 * axis;
            field(transform, axis + 4, MATRIX, c);
            field(paint, axis, SOURCE, c);
            c.push(F64Sub);
            for coord in 0..2 {
                field(transform, axis + 2 * coord, MATRIX, c);
                c.extend([LocalGet(1 + coord), F64ConvertI32S, F64Mul, F64Add]);
            }
            for part in 0..3 {
                if part > 0 {
                    field(transform, axis + 2 * (part - 1), MATRIX, c);
                }
                // Reduce to one tile, including negative coordinates.
                c.extend([
                    LocalGet(DX + axis),
                    F64Div,
                    LocalTee(T),
                    LocalGet(T),
                    F64Floor,
                    F64Sub,
                    LocalGet(A + axis),
                    F64ConvertI32S,
                    F64Mul,
                    LocalTee(T),
                    F64Floor,
                    I64TruncSatF64U,
                    I64Const(31),
                    I64Shl,
                    LocalGet(T),
                    LocalGet(T),
                    F64Floor,
                    F64Sub,
                    num(i32::MAX as f64),
                    F64Mul,
                    I64TruncSatF64U,
                    I64Add,
                    LocalSet(slot + part),
                ]);
            }
        }
    }
    c.extend([Loop(EMPTY), LocalGet(PIXELS), cast(ints), LocalGet(INDEX)]);
    if texture {
        field(paint, FIRST, SOURCE, c);
        for axis in 0..2 {
            let slot = STEPS + 3 * axis;
            c.push(LocalGet(slot));
            for coord in 0..2 {
                c.extend([
                    LocalGet(slot + 1 + coord),
                    LocalGet(INDEX),
                    LocalGet(3),
                    if coord == 0 { I32RemU } else { I32DivU },
                    I64ExtendI32U,
                    I64Mul,
                    I64Add,
                ]);
            }
            c.extend([
                I64Const(31),
                I64ShrU,
                LocalGet(A + axis),
                I64ExtendI32U,
                I64RemU,
                I32WrapI64,
            ]);
        }
        c.push(Call(virtual_call(IMAGE, "getRGB", "(II)I", l)?));
    } else {
        for axis in 0..2 {
            field(transform, axis + 4, MATRIX, c);
            for coord in 0..2 {
                field(transform, axis + 2 * coord, MATRIX, c);
                c.extend([
                    LocalGet(1 + coord),
                    LocalGet(INDEX),
                    LocalGet(3),
                    if coord == 0 { I32RemU } else { I32DivU },
                    I32Add,
                    F64ConvertI32S,
                    F64Mul,
                    F64Add,
                ]);
            }
            field(paint, axis, SOURCE, c);
            c.extend([F64Sub, LocalSet(X + axis)]);
        }
        c.extend([
            LocalGet(X),
            LocalGet(DX),
            F64Mul,
            LocalGet(Y),
            LocalGet(DY),
            F64Mul,
            F64Add,
            LocalGet(LENGTH),
            F64Div,
            LocalSet(T),
        ]);
        field(paint, CYCLIC, SOURCE, c);
        c.extend([
            If(BlockType::Result(ValType::F64)),
            num(1.),
            LocalGet(T),
            LocalGet(T),
            num(2.),
            F64Div,
            F64Floor,
            num(2.),
            F64Mul,
            F64Sub,
            num(1.),
            F64Sub,
            F64Abs,
            F64Sub,
            Else,
            LocalGet(T),
            num(0.),
            F64Max,
            num(1.),
            F64Min,
            End,
        ]);
        // Java2D uses a 257-entry ramp. Work in integer channel weights.
        c.extend([
            num(256.),
            F64Mul,
            I32TruncSatF64S,
            LocalSet(WEIGHT),
            I32Const(0),
        ]);
        for shift in [24, 16, 8, 0] {
            for rgb in [A, B] {
                c.extend([
                    LocalGet(rgb),
                    I32Const(shift),
                    I32ShrU,
                    I32Const(255),
                    I32And,
                ]);
                if rgb == A {
                    c.extend([I32Const(256), LocalGet(WEIGHT), I32Sub]);
                } else {
                    c.extend([LocalGet(WEIGHT)]);
                }
                c.push(I32Mul);
            }
            c.extend([I32Add, I32Const(8), I32ShrU, I32Const(shift), I32Shl, I32Or]);
        }
    }
    c.extend([
        ArraySet(ints),
        LocalGet(INDEX),
        I32Const(1),
        I32Add,
        LocalTee(INDEX),
        LocalGet(3),
        LocalGet(4),
        I32Mul,
        I32LtU,
        BrIf(0),
        End,
        LocalGet(OUT),
        I32Const(0),
        I32Const(0),
        LocalGet(3),
        LocalGet(4),
        LocalGet(PIXELS),
        Call(virtual_call(
            Builtin::Desktop(WritableRaster),
            "setDataElements",
            "(IIIILjava/lang/Object;)V",
            l,
        )?),
        LocalGet(OUT),
    ]);
    let mut locals = vec![PAYLOAD; 4];
    locals.extend([ValType::I32; 3]);
    locals.extend([ValType::F64; 6]);
    locals.push(ValType::I32);
    if texture {
        locals.extend([ValType::I64; 6]);
    }
    Ok(locals)
}
