use super::super::exceptions;
use super::*;
const CRIF: Builtin = B(ContextFactory);
const PB: Builtin = B(Parameters);
const OP: Builtin = B(Operation);
const MAP: &str = "(ILjava/awt/image/renderable/RenderContext;Ljava/awt/image/renderable/ParameterBlock;Ljava/awt/image/renderable/RenderableImage;)Ljava/awt/image/renderable/RenderContext;";
const CREATE: &str = "(Ljava/awt/image/renderable/RenderContext;Ljava/awt/image/renderable/ParameterBlock;)Ljava/awt/image/RenderedImage;";

pub(super) fn emit<Rd: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<Rd>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let Method(_, name, desc) = m;
    match name {
        "<init>" | "setParameterBlock" => {
            let source = if name == "<init>" {
                assign(class, 0, 1, c);
                2
            } else {
                field(class, 1, 0, c);
                1
            };
            nonnull(source, l, c);
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(source),
                call(PB, "clone", OBJ, l)?,
                set(class, 1),
            ])
        }
        "getParameterBlock" => field(class, 1, 0, c),
        "getSources" => {
            sources(class, 1, l, c)?;
            c.push(W::LocalGet(1));
            return Ok(vec![R, I, R]);
        }
        "getPropertyNames" | "isDynamic" => {
            field(class, 0, 0, c);
            c.push(call(CRIF, name, desc, l)?)
        }
        "getProperty" => {
            field(class, 0, 0, c);
            field(class, 1, 0, c);
            c.extend([W::LocalGet(1),call(CRIF,name,"(Ljava/awt/image/renderable/ParameterBlock;Ljava/lang/String;)Ljava/lang/Object;",l)?])
        }
        "getWidth" | "getHeight" | "getMinX" | "getMinY" => {
            field(class, 2, 0, c);
            c.extend([W::RefIsNull, W::If(EMPTY), W::LocalGet(0), cast(class)]);
            field(class, 0, 0, c);
            field(class, 1, 0, c);
            c.extend([
                call(
                    CRIF,
                    "getBounds2D",
                    "(Ljava/awt/image/renderable/ParameterBlock;)Ljava/awt/geom/Rectangle2D;",
                    l,
                )?,
                set(class, 2),
                W::End,
            ]);
            field(class, 2, 0, c);
            let getter = match name {
                "getMinX" => "getX",
                "getMinY" => "getY",
                _ => name,
            };
            c.extend([
                call(
                    Builtin::Desktop(Desktop::RectangularShape),
                    getter,
                    "()D",
                    l,
                )?,
                W::F32DemoteF64,
            ])
        }
        "createDefaultRendering" | "createScaledRendering" => {
            let scaled = name == "createScaledRendering";
            let temp = if scaled { 6 } else { 1 };
            let (ctx, init) = collections::constructor(
                class,
                B(Context),
                "(Ljava/awt/geom/AffineTransform;Ljava/awt/RenderingHints;)V",
                l,
            )?;
            c.extend([W::StructNewDefault(ctx), W::LocalTee(temp)]);
            if scaled {
                for (i, dim) in [(1, "getWidth"), (2, "getHeight")] {
                    c.extend([
                        W::LocalGet(i),
                        W::F64ConvertI32S,
                        W::LocalGet(0),
                        call(OP, dim, "()F", l)?,
                        W::F64PromoteF32,
                        W::F64Div,
                        W::LocalSet(i + 3),
                    ])
                }
                // JDK snaps near-uniform scales to the vertical scale.
                c.extend([
                    W::LocalGet(5),
                    W::LocalGet(4),
                    W::LocalGet(4),
                    W::LocalGet(5),
                    W::F64Div,
                    W::F64Const(1.0.into()),
                    W::F64Sub,
                    W::F64Abs,
                    W::F64Const(0.01.into()),
                    W::F64Lt,
                    W::Select,
                    W::LocalGet(5),
                ]);
            } else {
                c.extend([W::F64Const(1.0.into()), W::F64Const(1.0.into())])
            }
            c.extend([
                W::Call(static_call(
                    class,
                    AFFINE,
                    "getScaleInstance",
                    "(DD)Ljava/awt/geom/AffineTransform;",
                    l,
                )?),
                if scaled { W::LocalGet(3) } else { NIL },
                W::Call(init),
                W::LocalGet(0),
                W::LocalGet(temp),
                call(OP, "createRendering", DRAW, l)?,
            ]);
            return Ok(if scaled {
                vec![ValType::F64, ValType::F64, R]
            } else {
                vec![R]
            });
        }
        "createRendering" => return draw(class, l, c),
        _ => unreachable!(),
    }
    Ok(vec![])
}

// Only the leading contiguous run of RenderableImage sources is mapped.
fn sources<Rd: Read + Seek>(class: u32, dest: u32, l: &mut Linker<Rd>, c: &mut Code) -> Result<()> {
    let (i, value) = (dest + 1, dest + 2);
    let count = call(PB, "getNumSources", "()I", l)?;
    field(class, 1, 0, c);
    c.extend([count.clone(), W::If(EMPTY)]);
    vector(class, dest, l, c)?;
    c.extend([W::Block(EMPTY), W::Loop(EMPTY), W::LocalGet(i)]);
    field(class, 1, 0, c);
    c.extend([count, W::I32GeU, W::BrIf(1)]);
    field(class, 1, 0, c);
    c.extend([
        W::LocalGet(i),
        call(PB, "getSource", ELEMENT, l)?,
        W::LocalTee(value),
    ]);
    let image = l.classes.load_builtin(B(Image));
    l.type_test(image, c);
    c.extend([
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(dest),
        W::LocalGet(value),
        call(V, "addElement", ADD, l)?,
    ]);
    next(i, c);
    c.push(W::End);
    Ok(())
}
fn draw<Rd: Read + Seek>(class: u32, l: &mut Linker<Rd>, c: &mut Code) -> Result<Vec<ValType>> {
    field(class, 1, 0, c);
    c.extend([call(PB, "clone", OBJ, l)?, W::LocalSet(2)]);
    sources(class, 3, l, c)?;
    exceptions::open_catch(c);
    c.extend([W::LocalGet(3), W::RefIsNull, W::I32Eqz, W::If(EMPTY)]);
    vector(class, 6, l, c)?;
    c.extend([
        W::I32Const(0),
        W::LocalSet(4),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(4),
        W::LocalGet(3),
        call(V, "size", "()I", l)?,
        W::I32GeU,
        W::BrIf(1),
    ]);
    field(class, 0, 0, c);
    c.extend([W::LocalGet(4), W::LocalGet(1)]);
    field(class, 1, 0, c);
    c.extend([
        W::LocalGet(0),
        call(CRIF, "mapRenderContext", MAP, l)?,
        W::LocalSet(5),
        W::LocalGet(3),
        W::LocalGet(4),
        call(V, "elementAt", ELEMENT, l)?,
        W::LocalGet(5),
        call(B(Image), "createRendering", DRAW, l)?,
        W::LocalTee(5),
        W::RefIsNull,
        W::If(EMPTY),
        NIL,
        W::Return,
        W::End,
        W::LocalGet(6),
        W::LocalGet(5),
        call(V, "addElement", ADD, l)?,
    ]);
    next(4, c);
    c.extend([
        W::LocalGet(4),
        W::If(EMPTY),
        W::LocalGet(2),
        W::LocalGet(6),
        call(PB, "setSources", "(Ljava/util/Vector;)V", l)?,
        W::End,
        W::End,
    ]);
    field(class, 0, 0, c);
    c.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        call(CRIF, "create", CREATE, l)?,
        W::Return,
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalTee(5));
    let bounds = l.exception(Builtin::ArrayIndexOutOfBoundsException);
    l.type_test(bounds, c);
    c.extend([
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(5),
        W::Throw(exceptions::TAG),
        W::End,
        NIL,
    ]);
    Ok(vec![R, R, I, R, R])
}
