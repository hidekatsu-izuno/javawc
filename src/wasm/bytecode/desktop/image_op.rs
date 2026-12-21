//! Java2D image and raster operations. BandCombineOp uses the virtual
//! pixel accessors so translated rasters and application rasters work alike.
mod convert;
mod transform;
mod convolve;
mod lookup;
mod rescale;
use super::*;
use crate::wasm::bytecode::documents::{cast, nonnull, throw};
use crate::wasm::bytecode::link::NULL_REF;
const RASTER: Builtin = Builtin::Desktop(Raster);
const WRITABLE: Builtin = Builtin::Desktop(WritableRaster);
const CREATE: &str = "(Ljava/awt/image/Raster;)Ljava/awt/image/WritableRaster;";
const FILTER: &str =
    "(Ljava/awt/image/Raster;Ljava/awt/image/WritableRaster;)Ljava/awt/image/WritableRaster;";
const POINT: &str = "(Ljava/awt/geom/Point2D;Ljava/awt/geom/Point2D;)Ljava/awt/geom/Point2D;";
const BOUNDS: &str = "(Ljava/awt/image/Raster;)Ljava/awt/geom/Rectangle2D;";
const HINTS: &str = "()Ljava/awt/RenderingHints;";
const MATRIX: u32 = 0;
const RENDERING: u32 = 1;
const ROWS: u32 = 2;
const COLS: u32 = 3;
const INT: ValType = ValType::I32;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Convert(convert::Op),
    Transform(transform::Op),
    ConvolveInit(bool),
    Edge,
    KernelCopy,
    ConvolveFilter(bool),
    RescaleInit(bool),
    Factors(u32),
    Count,
    RescaleFilter(bool),
    RescaleCreate,
    LookupInit,
    Table,
    ImageBounds,
    LookupFilter(bool),
    LookupCreate(bool),
    Abstract,
    Matrix(bool),
    Filter,
    Create,
    Bounds,
    Point,
    Hints,
}

impl Method {
    runtime_methods! {
       [pub(super) fn] class,name,descriptor=>Self;
       (RasterOp|BufferedImageOp,"getPoint2D",POINT)=>Self::Abstract,
       (RasterOp|BufferedImageOp,"getRenderingHints",HINTS)=>Self::Abstract,
       (RasterOp,"filter",FILTER)=>Self::Abstract,
       (RasterOp,"createCompatibleDestRaster",CREATE)=>Self::Abstract,
       (RasterOp,"getBounds2D",BOUNDS)=>Self::Abstract,
       (BufferedImageOp,"filter","(Ljava/awt/image/BufferedImage;Ljava/awt/image/BufferedImage;)Ljava/awt/image/BufferedImage;")=>Self::Abstract,
       (BufferedImageOp,"getBounds2D","(Ljava/awt/image/BufferedImage;)Ljava/awt/geom/Rectangle2D;")=>Self::Abstract,
       (BufferedImageOp,"createCompatibleDestImage","(Ljava/awt/image/BufferedImage;Ljava/awt/image/ColorModel;)Ljava/awt/image/BufferedImage;")=>Self::Abstract,
       (ConvolveOp,"<init>","(Ljava/awt/image/Kernel;)V")=>Self::ConvolveInit(false),
       (ConvolveOp,"<init>","(Ljava/awt/image/Kernel;ILjava/awt/RenderingHints;)V")=>Self::ConvolveInit(true),
       (ConvolveOp,"getEdgeCondition","()I")=>Self::Edge,
       (ConvolveOp,"getKernel","()Ljava/awt/image/Kernel;")=>Self::KernelCopy,
       (ConvolveOp,"filter",FILTER)=>Self::ConvolveFilter(false),
       (ConvolveOp,"filter","(Ljava/awt/image/BufferedImage;Ljava/awt/image/BufferedImage;)Ljava/awt/image/BufferedImage;")=>Self::ConvolveFilter(true),
       (AffineTransformOp,"<init>","(Ljava/awt/geom/AffineTransform;I)V")=>Self::Transform(transform::Op::Init(false)),
       (AffineTransformOp,"<init>","(Ljava/awt/geom/AffineTransform;Ljava/awt/RenderingHints;)V")=>Self::Transform(transform::Op::Init(true)),
       (AffineTransformOp,"getInterpolationType","()I")=>Self::Transform(transform::Op::Mode),
       (AffineTransformOp,"getTransform","()Ljava/awt/geom/AffineTransform;")=>Self::Transform(transform::Op::Copy),
       (AffineTransformOp,"getRenderingHints",HINTS)=>Self::Transform(transform::Op::Hints),
       (AffineTransformOp,"getPoint2D",POINT)=>Self::Transform(transform::Op::Point),
       (AffineTransformOp,"getBounds2D",BOUNDS)=>Self::Transform(transform::Op::Bounds(false)),
       (AffineTransformOp,"getBounds2D","(Ljava/awt/image/BufferedImage;)Ljava/awt/geom/Rectangle2D;")=>Self::Transform(transform::Op::Bounds(true)),
       (AffineTransformOp,"createCompatibleDestRaster",CREATE)=>Self::Transform(transform::Op::Create(false)),
       (AffineTransformOp,"createCompatibleDestImage",CREATE_IMAGE)=>Self::Transform(transform::Op::Create(true)),
       (AffineTransformOp,"filter",FILTER)=>Self::Transform(transform::Op::Filter(false)),
       (AffineTransformOp,"filter","(Ljava/awt/image/BufferedImage;Ljava/awt/image/BufferedImage;)Ljava/awt/image/BufferedImage;")=>Self::Transform(transform::Op::Filter(true)),
       (ColorConvertOp,"<init>","(Ljava/awt/RenderingHints;)V")=>Self::Convert(convert::Op::Spaces(0)),
       (ColorConvertOp,"<init>","(Ljava/awt/color/ColorSpace;Ljava/awt/RenderingHints;)V")=>Self::Convert(convert::Op::Spaces(1)),
       (ColorConvertOp,"<init>","(Ljava/awt/color/ColorSpace;Ljava/awt/color/ColorSpace;Ljava/awt/RenderingHints;)V")=>Self::Convert(convert::Op::Spaces(2)),
       (ColorConvertOp,"<init>","([Ljava/awt/color/ICC_Profile;Ljava/awt/RenderingHints;)V")=>Self::Convert(convert::Op::Profiles),
       (ColorConvertOp,"getICC_Profiles","()[Ljava/awt/color/ICC_Profile;")=>Self::Convert(convert::Op::Get),
       (ColorConvertOp,"createCompatibleDestRaster",CREATE)=>Self::Convert(convert::Op::Create(false)),
       (ColorConvertOp,"createCompatibleDestImage",CREATE_IMAGE)=>Self::Convert(convert::Op::Create(true)),
       (ColorConvertOp,"filter",FILTER)=>Self::Convert(convert::Op::Filter(false)),
       (ColorConvertOp,"filter","(Ljava/awt/image/BufferedImage;Ljava/awt/image/BufferedImage;)Ljava/awt/image/BufferedImage;")=>Self::Convert(convert::Op::Filter(true)),
       (RescaleOp,"<init>","(FFLjava/awt/RenderingHints;)V")=>Self::RescaleInit(false),
       (RescaleOp,"<init>","([F[FLjava/awt/RenderingHints;)V")=>Self::RescaleInit(true),
       (RescaleOp,"getNumFactors","()I")=>Self::Count,
       (RescaleOp,"getScaleFactors","([F)[F")=>Self::Factors(0),
       (RescaleOp,"getOffsets","([F)[F")=>Self::Factors(2),
       (RescaleOp,"filter",FILTER)=>Self::RescaleFilter(false),
       (RescaleOp,"filter","(Ljava/awt/image/BufferedImage;Ljava/awt/image/BufferedImage;)Ljava/awt/image/BufferedImage;")=>Self::RescaleFilter(true),
       (RescaleOp,"createCompatibleDestRaster",CREATE)=>Self::RescaleCreate,
       (LookupOp,"<init>","(Ljava/awt/image/LookupTable;Ljava/awt/RenderingHints;)V")=>Self::LookupInit,
       (LookupOp,"getTable","()Ljava/awt/image/LookupTable;")=>Self::Table,
       (LookupOp,"filter",FILTER)=>Self::LookupFilter(false),
       (LookupOp,"filter","(Ljava/awt/image/BufferedImage;Ljava/awt/image/BufferedImage;)Ljava/awt/image/BufferedImage;")=>Self::LookupFilter(true),
       (ColorConvertOp|ConvolveOp|RescaleOp|LookupOp,"getBounds2D","(Ljava/awt/image/BufferedImage;)Ljava/awt/geom/Rectangle2D;")=>Self::ImageBounds,
       (ConvolveOp|RescaleOp|LookupOp,"createCompatibleDestImage",CREATE_IMAGE)=>Self::LookupCreate(true),
       (ConvolveOp|LookupOp,"createCompatibleDestRaster",CREATE)=>Self::LookupCreate(false),
       (BandCombineOp,"<init>","([[FLjava/awt/RenderingHints;)V")=>Self::Matrix(true),
       (BandCombineOp,"getMatrix","()[[F")=>Self::Matrix(false),
       (BandCombineOp,"filter",FILTER)=>Self::Filter,
       (BandCombineOp,"createCompatibleDestRaster",CREATE)=>Self::Create,
       (ColorConvertOp|ConvolveOp|RescaleOp|LookupOp|BandCombineOp,"getBounds2D",BOUNDS)=>Self::Bounds,
       (ColorConvertOp|ConvolveOp|RescaleOp|LookupOp|BandCombineOp,"getPoint2D",POINT)=>Self::Point,
       (ColorConvertOp|ConvolveOp|RescaleOp|LookupOp|BandCombineOp,"getRenderingHints",HINTS)=>Self::Hints,
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Convert(convert::Op::Spaces(_) | convert::Op::Profiles | convert::Op::Create(_))
                | Self::Transform(transform::Op::Init(_) | transform::Op::Create(_))
                | Self::Edge
                | Self::ConvolveInit(_)
                | Self::RescaleInit(_)
                | Self::RescaleCreate
                | Self::LookupInit
                | Self::LookupCreate(_)
                | Self::Matrix(true)
                | Self::Filter
                | Self::Create => 0,
                _ => FINAL,
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Convert(op) => return convert::emit(op, class, l, c),
            Self::Transform(op) => return transform::emit(op, class, l, c),
            Self::ConvolveInit(full) => convolve::init(class, full, c),
            Self::Edge => rectangle::get(class, 0, 2, c),
            Self::KernelCopy => {
                rectangle::get(class, 0, 0, c);
                c.push(W::Call(virtual_call(
                    Builtin::Desktop(Kernel),
                    "clone",
                    "()Ljava/lang/Object;",
                    l,
                )?));
            }
            Self::ConvolveFilter(image) => return convolve::filter(class, image, l, c),
            Self::RescaleInit(arrays) => return rescale::init(class, arrays, l, c),
            Self::Factors(field) => return rescale::factors(class, field, l, c),
            Self::Count => {
                rectangle::get(class, 0, 0, c);
                c.extend([cast(l.classes.load("[F")?), W::ArrayLen]);
            }
            Self::RescaleFilter(image) => return rescale::filter(class, image, l, c),
            Self::RescaleCreate => {
                nonnull(1, l, c);
                c.push(W::LocalGet(1));
                for name in ["getWidth", "getHeight"] {
                    c.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(RASTER, name, "()I", l)?),
                    ]);
                }
                c.push(W::Call(virtual_call(
                    RASTER,
                    "createCompatibleWritableRaster",
                    "(II)Ljava/awt/image/WritableRaster;",
                    l,
                )?));
            }
            Self::LookupInit => {
                nonnull(1, l, c);
                for field_index in 0..2 {
                    c.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(field_index + 1),
                        W::StructSet {
                            struct_type_index: class,
                            field_index,
                        },
                    ]);
                }
            }
            Self::Table => rectangle::get(class, 0, 0, c),
            Self::LookupFilter(image) => return lookup::filter(class, image, l, c),
            Self::LookupCreate(true) => return lookup::create_image(class, l, c),
            Self::LookupCreate(false) => {
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        RASTER,
                        "createCompatibleWritableRaster",
                        "()Ljava/awt/image/WritableRaster;",
                        l,
                    )?),
                ]);
            }
            Self::Abstract => c.push(W::Unreachable),
            Self::Matrix(init) => return matrix(init, class, l, c),
            Self::Hints => rectangle::get(class, 0, RENDERING, c),
            Self::Bounds | Self::ImageBounds => {
                nonnull(1, l, c);
                if matches!(self, Self::ImageBounds) {
                    c.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            Builtin::Desktop(BufferedImage),
                            "getRaster",
                            "()Ljava/awt/image/WritableRaster;",
                            l,
                        )?),
                        W::LocalSet(1),
                    ]);
                }
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        RASTER,
                        "getBounds",
                        "()Ljava/awt/Rectangle;",
                        l,
                    )?),
                ]);
            }
            Self::Point => {
                let point = Builtin::Desktop(Point2D);
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::StructNewDefault(l.builtin_instance(point::FLOAT)),
                    W::LocalSet(2),
                    W::End,
                    W::LocalGet(2),
                ]);
                for name in ["getX", "getY"] {
                    c.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(point, name, "()D", l)?),
                    ]);
                }
                c.extend([
                    W::Call(virtual_call(point, "setLocation", "(DD)V", l)?),
                    W::LocalGet(2),
                ]);
            }
            Self::Create | Self::Filter => {
                return filter(matches!(self, Self::Create), class, l, c);
            }
        }
        Ok(vec![])
    }
}

pub(super) fn begin(index: u32, limit: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(limit),
        W::I32GeS,
        W::BrIf(1),
    ]);
}
pub(super) fn end(index: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
}
fn reject<R: Read + Seek>(error: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    throw(error, l, c);
    c.push(W::End);
}

// Clone each row independently, trimming longer rows to the width of row zero.
fn matrix<R: Read + Seek>(
    init: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let outer = l.classes.load("[[F")?;
    let inner = l.classes.load("[F")?;
    let dest = if init { 3 } else { 2 };
    let rows = dest + 1;
    let cols = rows + 1;
    let i = cols + 1;
    let row = i + 1;
    let mut locals = vec![];
    if !init {
        rectangle::get(class, 0, MATRIX, c);
        c.push(W::LocalSet(1));
        locals.push(PAYLOAD);
    }
    nonnull(1, l, c);
    c.extend([
        W::LocalGet(1),
        cast(outer),
        W::ArrayLen,
        W::LocalTee(rows),
        W::I32Eqz,
    ]);
    reject(Builtin::ArrayIndexOutOfBoundsException, l, c);
    c.extend([
        W::LocalGet(1),
        cast(outer),
        W::I32Const(0),
        W::ArrayGet(outer),
        W::LocalSet(row),
    ]);
    nonnull(row, l, c);
    c.extend([
        W::LocalGet(row),
        cast(inner),
        W::ArrayLen,
        W::LocalSet(cols),
        W::LocalGet(rows),
        W::ArrayNewDefault(outer),
        W::LocalSet(dest),
    ]);
    begin(i, rows, c);
    c.extend([
        W::LocalGet(1),
        cast(outer),
        W::LocalGet(i),
        W::ArrayGet(outer),
        W::LocalSet(row),
    ]);
    nonnull(row, l, c);
    c.extend([
        W::LocalGet(row),
        cast(inner),
        W::ArrayLen,
        W::LocalGet(cols),
        W::I32LtU,
    ]);
    c.extend([
        W::If(BlockType::Empty),
        literal("row ", l),
        W::LocalGet(i),
        W::Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(I)Ljava/lang/String;",
            l,
        )?),
        literal(" too short", l),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(row),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IndexOutOfBoundsException),
        W::LocalGet(row),
        c,
    );
    c.push(W::End);
    c.extend([
        W::LocalGet(dest),
        cast(outer),
        W::LocalGet(i),
        W::LocalGet(cols),
        W::ArrayNewDefault(inner),
        W::ArraySet(outer),
        W::LocalGet(dest),
        cast(outer),
        W::LocalGet(i),
        W::ArrayGet(outer),
        cast(inner),
        W::I32Const(0),
        W::LocalGet(row),
        cast(inner),
        W::I32Const(0),
        W::LocalGet(cols),
        W::ArrayCopy {
            array_type_index_dst: inner,
            array_type_index_src: inner,
        },
    ]);
    end(i, c);
    if init {
        for (field_index, slot) in [(MATRIX, dest), (RENDERING, 2), (ROWS, rows), (COLS, cols)] {
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(slot),
                W::StructSet {
                    struct_type_index: class,
                    field_index,
                },
            ]);
        }
    } else {
        c.push(W::LocalGet(dest));
    }
    locals.extend([PAYLOAD, INT, INT, INT, PAYLOAD]);
    Ok(locals)
}

fn filter<R: Read + Seek>(
    create: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BANDS: u32 = 3;
    const HEIGHT: u32 = 4;
    const WIDTH: u32 = 5;
    const SX: u32 = 6;
    const SY: u32 = 7;
    const DX: u32 = 8;
    const DY: u32 = 9;
    const X: u32 = 10;
    const Y: u32 = 11;
    const R: u32 = 12;
    const K: u32 = 13;
    const N: u32 = 14;
    const INPUT: u32 = 15;
    const OUTPUT: u32 = 16;
    const ROW: u32 = 17;
    const SUM: u32 = 18;
    let bands = virtual_call(RASTER, "getNumBands", "()I", l)?;
    nonnull(1, l, c);
    let count = if create { 2 } else { BANDS };
    c.extend([W::LocalGet(1), W::Call(bands), W::LocalSet(count)]);
    // A final extra column supplies a per-output-band bias.
    rectangle::get(class, 0, COLS, c);
    c.extend([W::LocalGet(count), W::I32Sub, W::I32Const(1), W::I32GtU]);
    dimension_error(class, COLS, count, l, c)?;
    rectangle::get(class, 0, ROWS, c);
    if create {
        c.extend([W::LocalGet(count), W::I32Ne]);
        dimension_error(class, 0, count, l, c)?;
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(
                RASTER,
                "createCompatibleWritableRaster",
                "()Ljava/awt/image/WritableRaster;",
                l,
            )?),
        ]);
        return Ok(vec![INT]);
    }
    c.extend([
        W::LocalSet(N),
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Desktop(BandCombineOp),
            "createCompatibleDestRaster",
            CREATE,
            l,
        )?),
        W::LocalSet(2),
        W::Else,
        W::LocalGet(2),
        W::Call(bands),
        W::LocalGet(N),
        W::I32Ne,
    ]);
    dimension_error(class, ROWS, count, l, c)?;
    c.push(W::End);
    let ints = l.classes.load("[I")?;
    let inner = l.classes.load("[F")?;
    let outer = l.classes.load("[[F")?;
    for (slot, obj, name) in [
        (HEIGHT, 1, "getHeight"),
        (WIDTH, 1, "getWidth"),
        (SX, 1, "getMinX"),
        (SY, 1, "getMinY"),
        (DX, 2, "getMinX"),
        (DY, 2, "getMinY"),
    ] {
        c.extend([
            W::LocalGet(obj),
            W::Call(virtual_call(RASTER, name, "()I", l)?),
            W::LocalSet(slot),
        ]);
    }
    c.extend([
        W::LocalGet(N),
        W::ArrayNewDefault(ints),
        W::LocalSet(OUTPUT),
    ]);
    begin(Y, HEIGHT, c);
    begin(X, WIDTH, c);
    pixel_coords(1, SX, SY, X, Y, c);
    c.extend([
        W::LocalGet(INPUT),
        W::Call(virtual_call(RASTER, "getPixel", "(II[I)[I", l)?),
        W::LocalSet(INPUT),
    ]);
    begin(R, N, c);
    rectangle::get(class, 0, MATRIX, c);
    c.extend([
        cast(outer),
        W::LocalGet(R),
        W::ArrayGet(outer),
        W::LocalSet(ROW),
        W::F32Const(0.0.into()),
        W::LocalSet(SUM),
    ]);
    begin(K, BANDS, c);
    c.extend([
        W::LocalGet(SUM),
        W::LocalGet(ROW),
        cast(inner),
        W::LocalGet(K),
        W::ArrayGet(inner),
        W::LocalGet(INPUT),
        cast(ints),
        W::LocalGet(K),
        W::ArrayGet(ints),
        W::F32ConvertI32S,
        W::F32Mul,
        W::F32Add,
        W::LocalSet(SUM),
    ]);
    end(K, c);
    c.extend([
        W::LocalGet(OUTPUT),
        cast(ints),
        W::LocalGet(R),
        W::LocalGet(SUM),
    ]);
    rectangle::get(class, 0, COLS, c);
    c.extend([
        W::LocalGet(BANDS),
        W::I32Ne,
        W::If(BlockType::Result(ValType::F32)),
        W::LocalGet(ROW),
        cast(inner),
        W::LocalGet(BANDS),
        W::ArrayGet(inner),
        W::Else,
        W::F32Const(0.0.into()),
        W::End,
        W::F32Add,
        W::I32TruncSatF32S,
        W::ArraySet(ints),
    ]);
    end(R, c);
    pixel_coords(2, DX, DY, X, Y, c);
    c.extend([
        W::LocalGet(OUTPUT),
        W::Call(virtual_call(WRITABLE, "setPixel", "(II[I)V", l)?),
    ]);
    end(X, c);
    end(Y, c);
    c.push(W::LocalGet(2));
    let mut locals = vec![INT; 12];
    locals.extend([PAYLOAD, PAYLOAD, PAYLOAD, ValType::F32]);
    Ok(locals)
}
fn pixel_coords(obj: u32, min_x: u32, min_y: u32, x: u32, y: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(obj),
        W::LocalGet(min_x),
        W::LocalGet(x),
        W::I32Add,
        W::LocalGet(min_y),
        W::LocalGet(y),
        W::I32Add,
    ]);
}

// OpenJDK reports the source band count in both dimension diagnostics.
fn dimension_error<R: Read + Seek>(
    class: u32,
    field: u32,
    count: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let number = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        l,
    )?;
    c.push(W::If(BlockType::Empty));
    if field == 0 {
        c.push(literal(
            "Don't know how to create a  compatible Raster with ",
            l,
        ));
        rectangle::get(class, 0, ROWS, c);
        c.extend([
            W::Call(number),
            literal(" bands.", l),
            W::Call(l.concatenate_strings(3)),
        ]);
    } else {
        let (prefix, middle) = if field == COLS {
            (
                "Number of columns in the matrix (",
                ") must be equal to the number of bands ([+1]) in src (",
            )
        } else {
            (
                "Number of rows in the matrix (",
                ") must be equal to the number of bands ([+1]) in dst (",
            )
        };
        c.push(literal(prefix, l));
        rectangle::get(class, 0, field, c);
        c.extend([
            W::Call(number),
            literal(middle, l),
            W::LocalGet(count),
            W::Call(number),
            literal(").", l),
            W::Call(l.concatenate_strings(5)),
        ]);
    }
    c.push(W::LocalSet(1));
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::LocalGet(1),
        c,
    );
    c.push(W::End);
    Ok(())
}

pub(super) const CREATE_IMAGE: &str =
    "(Ljava/awt/image/BufferedImage;Ljava/awt/image/ColorModel;)Ljava/awt/image/BufferedImage;";
const IMAGE: Builtin = Builtin::Desktop(BufferedImage);
const MODEL: Builtin = Builtin::Desktop(ColorModel);
const GET_MODEL: &str = "()Ljava/awt/image/ColorModel;";
const GET_RASTER: &str = "()Ljava/awt/image/WritableRaster;";

const SRC: u32 = 3;
const DST: u32 = 4;
const LUT: u32 = 5;
const INPUT: u32 = 6;
const OUTPUT: u32 = 7;
const ROW: u32 = 8;
const WIDTH: u32 = 9;
const HEIGHT: u32 = 10;
const BANDS: u32 = 11;
const COUNT: u32 = 12;
const SX: u32 = 13;
const SY: u32 = 14;
const DX: u32 = 15;
const DY: u32 = 16;
const X: u32 = 17;
const Y: u32 = 18;
const BAND: u32 = 19;
fn prepare<R: Read + Seek>(
    op: Builtin,
    image: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if image && op != Builtin::Desktop(ConvolveOp) {
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(IMAGE, "getColorModel", GET_MODEL, l)?),
            W::RefTestNonNull(HeapType::Concrete(
                l.classes.load_builtin(Builtin::Desktop(IndexColorModel)),
            )),
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            l.exception(Builtin::IllegalArgumentException),
            literal(
                if op == Builtin::Desktop(LookupOp) {
                    "LookupOp cannot be performed on an indexed image"
                } else {
                    "Rescaling cannot be performed on an indexed image"
                },
                l,
            ),
            c,
        );
        c.push(W::End);
    }
    c.extend([
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
    ]);
    if image {
        c.extend([
            W::RefNull(NULL_REF),
            W::Call(virtual_call(
                op,
                "createCompatibleDestImage",
                CREATE_IMAGE,
                l,
            )?),
        ]);
    } else {
        c.push(W::Call(virtual_call(
            op,
            "createCompatibleDestRaster",
            CREATE,
            l,
        )?));
    }
    c.extend([W::LocalSet(2), W::End]);
    for (src, dest) in [(1, SRC), (2, DST)] {
        c.push(W::LocalGet(src));
        if image {
            c.push(W::Call(virtual_call(IMAGE, "getRaster", GET_RASTER, l)?));
        }
        c.push(W::LocalSet(dest));
    }
    for (slot, name) in [
        (WIDTH, "getWidth"),
        (HEIGHT, "getHeight"),
        (BANDS, "getNumBands"),
    ] {
        let get = virtual_call(RASTER, name, "()I", l)?;
        c.extend([
            W::LocalGet(SRC),
            W::Call(get),
            W::LocalTee(slot),
            W::LocalGet(DST),
            W::Call(get),
            W::I32Ne,
        ]);
        if op == Builtin::Desktop(ConvolveOp) {
            c.push(W::If(BlockType::Empty));
            if slot == BANDS {
                convolve::failure(
                    if image {
                        "Unable to convolve src image"
                    } else {
                        "Different number of bands in src  and dst Rasters"
                    },
                    l,
                    c,
                );
            } else {
                // Restrict processing to the overlap of the two rasters.
                c.extend([
                    W::LocalGet(DST),
                    W::Call(get),
                    W::LocalGet(slot),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                    W::LocalGet(DST),
                    W::Call(get),
                    W::LocalSet(slot),
                    W::End,
                ]);
            }
            c.push(W::End);
        } else {
            reject(Builtin::IllegalArgumentException, l, c);
        }
    }
    for (obj, slot, name) in [
        (SRC, SX, "getMinX"),
        (SRC, SY, "getMinY"),
        (DST, DX, "getMinX"),
        (DST, DY, "getMinY"),
    ] {
        c.extend([
            W::LocalGet(obj),
            W::Call(virtual_call(RASTER, name, "()I", l)?),
            W::LocalSet(slot),
        ]);
    }
    Ok(())
}
