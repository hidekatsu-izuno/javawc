//! PixelGrabber is a one-frame ImageConsumer. Keep the producer's sample
//! representation until the caller requests RGB or the source model changes.
use super::*;
use crate::wasm::bytecode::documents::throw;
use W::*;
use wasm_encoder::HeapType;
const SOURCE: u32 = 0;
const X: u32 = 1;
const Y: u32 = 2;
pub(super) const WIDTH: u32 = 3;
pub(super) const HEIGHT: u32 = 4;
pub(super) const PIXELS: u32 = 5;
pub(super) const MODEL: u32 = 6;
const OFFSET: u32 = 7;
const STRIDE: u32 = 8;
const ACTIVE: u32 = 9;
const FLAGS: u32 = 10;
// Only ToolkitImage's private consumer stays registered after SINGLEFRAMEDONE.
pub(super) const STREAM: u32 = 11;
pub(super) const DIRTY: u32 = 12;
pub(super) const OWNER: u32 = 13;
pub(super) const FIELDS: &[ValType] = &[R, I, I, I, I, R, R, I, I, I, I, I, I, R];
const CM: Builtin = Builtin::Desktop(Desktop::ColorModel);
const CLIENT: &str = "(Ljava/awt/image/ImageConsumer;)V";
const FRAME: i32 = 16;
const ALL: i32 = 32;
const ERROR: i32 = 64;
const ABORT: i32 = 128;
const GRABBED: i32 = FRAME | ALL;

fn store(class: u32, slot: u32, c: &mut Code, body: impl FnOnce(&mut Code)) {
    c.extend([LocalGet(0), cast(class)]);
    body(c);
    c.push(set(class, slot));
}
fn rgb<T: Read + Seek>(class: u32, l: &mut Linker<T>) -> Result<W<'static>> {
    Ok(Call(static_call(
        class,
        CM,
        "getRGBdefault",
        "()Ljava/awt/image/ColorModel;",
        l,
    )?))
}
fn mark(class: u32, bits: i32, c: &mut Code) {
    store(class, FLAGS, c, |c| {
        field(class, FLAGS, 0, c);
        c.extend([I32Const(bits), I32Or])
    });
}
fn size(class: u32, c: &mut Code) {
    field(class, WIDTH, 0, c);
    field(class, HEIGHT, 0, c);
    c.push(I32Mul);
}
fn allocate(class: u32, array: u32, c: &mut Code) {
    store(class, PIXELS, c, |c| {
        size(class, c);
        c.push(ArrayNewDefault(array))
    });
    store(class, OFFSET, c, |c| c.push(I32Const(0)));
    store(class, STRIDE, c, |c| field(class, WIDTH, 0, c));
}

// A public PixelGrabber has no owner. Only the toolkit's private reader
// forwards producer events to the ImageObserver list.
fn notify<T: Read + Seek>(
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
    event: impl FnOnce(&mut Code),
) -> Result<()> {
    field(class, OWNER, 0, c);
    c.extend([RefIsNull, I32Eqz, If(EMPTY)]);
    field(class, OWNER, 0, c);
    event(c);
    c.extend([
        call(B(ToolkitImage), observer::UPDATE, observer::UPDATE_DESC, l)?,
        End,
    ]);
    Ok(())
}

pub(super) fn emit<T: Read + Seek>(
    Method(_, name, desc): Method,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match name {
        "<init>" => {
            if desc.starts_with("(Ljava/awt/Image;") {
                nonnull(1, l, c);
                c.extend([
                    LocalGet(1),
                    call(
                        Builtin::Desktop(Desktop::Image),
                        "getSource",
                        "()Ljava/awt/image/ImageProducer;",
                        l,
                    )?,
                    LocalSet(1),
                ]);
            }
            for slot in SOURCE..=HEIGHT {
                assign(class, slot, slot + 1, c)
            }
            let force = desc.ends_with("Z)V");
            if force {
                c.extend([LocalGet(6), If(EMPTY)])
            } else {
                assign(class, PIXELS, 6, c);
                assign(class, OFFSET, 7, c);
                assign(class, STRIDE, 8, c);
            }
            c.extend([LocalGet(0), cast(class), rgb(class, l)?, set(class, MODEL)]);
            if force {
                c.push(End)
            }
        }
        "getWidth" | "getHeight" => {
            let slot = if name == "getWidth" { WIDTH } else { HEIGHT };
            c.push(I32Const(-1));
            field(class, slot, 0, c);
            field(class, slot, 0, c);
            c.extend([I32Const(0), I32LtS, Select]);
        }
        "getPixels" => field(class, PIXELS, 0, c),
        "getColorModel" => field(class, MODEL, 0, c),
        "getStatus" | "status" => field(class, FLAGS, 0, c),
        "abortGrabbing" => c.extend([
            LocalGet(0),
            I32Const(4),
            call(B(Grabber), "imageComplete", "(I)V", l)?,
        ]),
        "imageComplete" => {
            store(class, ACTIVE, c, |c| c.push(I32Const(0)));
            store(class, FLAGS, c, |c| {
                field(class, FLAGS, 0, c);
                c.push(I32Const(ERROR | ABORT));
                for (status, mask) in [(2, FRAME), (3, ALL), (4, ABORT)] {
                    c.extend([I32Const(mask), LocalGet(1), I32Const(status), I32Ne, Select]);
                }
                c.push(I32Or);
            });
            field(class, STREAM, 0, c);
            c.extend([LocalGet(1), I32Const(2), I32Eq, I32And, I32Eqz, If(EMPTY)]);
            store(class, STREAM, c, |c| c.push(I32Const(0)));
            field(class, SOURCE, 0, c);
            c.extend([
                LocalGet(0),
                call(B(ImageProducer), "removeConsumer", CLIENT, l)?,
                End,
                LocalGet(0),
                call(Builtin::Object, "notifyAll", "()V", l)?,
            ]);
            notify(class, l, c, |c| {
                c.push(I32Const(ERROR));
                for (status, mask) in [(2, FRAME), (3, ALL), (4, ABORT)] {
                    c.extend([I32Const(mask), LocalGet(1), I32Const(status), I32Ne, Select]);
                }
                for slot in [X, Y, WIDTH, HEIGHT] {
                    field(class, slot, 0, c);
                    c.extend([
                        I32Const(-1),
                        LocalGet(1),
                        I32Const(2),
                        I32Sub,
                        I32Const(2),
                        I32LtU,
                        Select,
                    ]);
                }
            })?;
        }
        "startGrabbing" => start(class, l, c)?,
        "grabPixels" if desc == "()Z" => c.extend([
            LocalGet(0),
            I64Const(0),
            call(B(Grabber), "grabPixels", "(J)Z", l)?,
        ]),
        "grabPixels" => {
            let now = static_call(class, Builtin::System, "currentTimeMillis", "()J", l)?;
            c.extend([Call(now), LocalGet(1), I64Add, LocalSet(2)]);
            start(class, l, c)?;
            c.extend([Block(EMPTY), Loop(EMPTY)]);
            field(class, ACTIVE, 0, c);
            c.extend([
                I32Eqz,
                BrIf(1),
                LocalGet(1),
                I64Eqz,
                If(EMPTY),
                I64Const(0),
                LocalSet(3),
                Else,
                LocalGet(2),
                Call(now),
                I64Sub,
                LocalTee(3),
                I64Const(0),
                I64LeS,
                BrIf(2),
                End,
                LocalGet(0),
                LocalGet(3),
                call(Builtin::Object, "wait", "(J)V", l)?,
                Br(0),
                End,
                End,
            ]);
            field(class, FLAGS, 0, c);
            c.extend([I32Const(GRABBED), I32And, I32Eqz, I32Eqz]);
            return Ok(vec![ValType::I64; 2]);
        }
        "setProperties" => {
            // Publish the table before notifying observers. A callback may
            // immediately look up the property on this same image.
            let image = l.classes.load_builtin(B(ToolkitImage));
            notify(class, l, c, |c| {
                field(class, OWNER, 0, c);
                c.extend([cast(image), LocalGet(1), set(image, url_image::PROPERTIES)]);
                c.extend([
                    I32Const(4),
                    I32Const(0),
                    I32Const(0),
                    I32Const(0),
                    I32Const(0),
                ]);
            })?;
        }
        "setHints" | "setColorModel" => {}
        "setDimensions" => {
            for (slot, origin, arg) in [(WIDTH, X, 1), (HEIGHT, Y, 2)] {
                field(class, slot, 0, c);
                c.extend([I32Const(0), I32LtS, If(EMPTY)]);
                store(class, slot, c, |c| {
                    c.push(LocalGet(arg));
                    field(class, origin, 0, c);
                    c.push(I32Sub)
                });
                c.push(End);
            }
            field(class, WIDTH, 0, c);
            c.extend([I32Const(0), I32LeS]);
            field(class, HEIGHT, 0, c);
            c.extend([
                I32Const(0),
                I32LeS,
                I32Or,
                If(EMPTY),
                LocalGet(0),
                I32Const(3),
                call(B(Grabber), "imageComplete", "(I)V", l)?,
                Else,
            ]);
            field(class, PIXELS, 0, c);
            c.push(RefIsNull);
            field(class, MODEL, 0, c);
            c.extend([rgb(class, l)?, RefEq, I32And, If(EMPTY)]);
            allocate(class, l.classes.load("[I")?, c);
            c.extend([End, End]);
            mark(class, 3, c);
            notify(class, l, c, |c| {
                c.extend([
                    I32Const(3),
                    I32Const(0),
                    I32Const(0),
                    LocalGet(1),
                    LocalGet(2),
                ]);
            })?;
        }
        "setPixels" => return accept(class, desc.contains("[B"), l, c),
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn start<T: Read + Seek>(class: u32, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    field(class, FLAGS, 0, c);
    c.extend([I32Const(GRABBED | ERROR), I32And]);
    field(class, ACTIVE, 0, c);
    c.extend([I32Or, I32Eqz, If(EMPTY)]);
    store(class, ACTIVE, c, |c| c.push(I32Const(1)));
    store(class, FLAGS, c, |c| {
        field(class, FLAGS, 0, c);
        c.extend([I32Const(!ABORT), I32And])
    });
    field(class, SOURCE, 0, c);
    c.extend([
        LocalGet(0),
        call(B(ImageProducer), "startProduction", CLIENT, l)?,
        End,
    ]);
    Ok(())
}

// Incoming x, y, width, height, model, array, offset and stride are locals 1..8.
const DEST: u32 = 9;
const OLD: u32 = 10;
const TO: u32 = 11;
const INDEX: u32 = 12;
const DELTA: u32 = 13;
const RAW: u32 = 14;
const UPDATE_HEIGHT: u32 = 15;

fn clip(class: u32, c: &mut Code) {
    for (origin, extent) in [(Y, HEIGHT), (X, WIDTH)] {
        field(class, origin, 0, c);
        c.extend([
            LocalGet(origin),
            I32Sub,
            LocalTee(DELTA),
            I32Const(0),
            I32GtS,
            If(EMPTY),
            LocalGet(DELTA),
            LocalGet(extent),
            I32GeS,
            If(EMPTY),
            Return,
            End,
            LocalGet(7),
            LocalGet(DELTA),
        ]);
        if origin == Y {
            c.extend([LocalGet(8), I32Mul])
        }
        c.extend([
            I32Add,
            LocalSet(7),
            LocalGet(extent),
            LocalGet(DELTA),
            I32Sub,
            LocalSet(extent),
        ]);
        field(class, origin, 0, c);
        c.extend([LocalSet(origin), End]);
        field(class, origin, 0, c);
        field(class, extent, 0, c);
        c.extend([
            I32Add,
            LocalGet(origin),
            I32Sub,
            LocalTee(DELTA),
            LocalGet(extent),
            I32LtS,
            If(EMPTY),
            LocalGet(DELTA),
            LocalTee(extent),
            I32Const(0),
            I32LeS,
            If(EMPTY),
            Return,
            End,
            End,
        ]);
    }
}

// A change in palette or transfer type promotes all earlier samples to ARGB.
fn promote<T: Read + Seek>(
    class: u32,
    bytes: u32,
    ints: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    field(class, PIXELS, 0, c);
    c.push(LocalSet(OLD));
    allocate(class, ints, c);
    field(class, PIXELS, 0, c);
    c.extend([
        LocalSet(DEST),
        I32Const(0),
        LocalSet(INDEX),
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(INDEX),
    ]);
    size(class, c);
    c.extend([I32GeU, BrIf(1), LocalGet(DEST), cast(ints), LocalGet(INDEX)]);
    field(class, MODEL, 0, c);
    c.extend([
        LocalGet(OLD),
        RefTestNonNull(HeapType::Concrete(bytes)),
        If(BlockType::Result(I)),
        LocalGet(OLD),
        cast(bytes),
        LocalGet(INDEX),
        ArrayGetU(bytes),
        Else,
        LocalGet(OLD),
        cast(ints),
        LocalGet(INDEX),
        ArrayGet(ints),
        End,
        call(CM, "getRGB", "(I)I", l)?,
        ArraySet(ints),
    ]);
    next(INDEX, c);
    c.extend([LocalGet(0), cast(class), rgb(class, l)?, set(class, MODEL)]);
    Ok(())
}

fn accept<T: Read + Seek>(
    class: u32,
    byte: bool,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let bytes = l.classes.load("[B")?;
    let ints = l.classes.load("[I")?;
    let src = if byte { bytes } else { ints };
    clip(class, c);
    c.extend([LocalGet(HEIGHT), LocalSet(UPDATE_HEIGHT)]);
    field(class, PIXELS, 0, c);
    c.extend([RefIsNull, If(EMPTY)]);
    allocate(class, src, c);
    assign(class, MODEL, 5, c);
    c.push(End);
    field(class, PIXELS, 0, c);
    c.push(RefTestNonNull(HeapType::Concrete(src)));
    field(class, MODEL, 0, c);
    c.extend([LocalGet(5), RefEq, I32And, LocalTee(RAW), I32Eqz, If(EMPTY)]);
    field(class, MODEL, 0, c);
    c.extend([rgb(class, l)?, RefEq, I32Eqz]);
    field(class, PIXELS, 0, c);
    c.extend([RefTestNonNull(HeapType::Concrete(bytes)), I32Or, If(EMPTY)]);
    promote(class, bytes, ints, l, c)?;
    c.extend([End, End]);
    field(class, PIXELS, 0, c);
    c.push(LocalSet(DEST));
    field(class, OFFSET, 0, c);
    c.push(LocalGet(Y));
    field(class, Y, 0, c);
    c.push(I32Sub);
    field(class, STRIDE, 0, c);
    c.extend([I32Mul, I32Add, LocalGet(X)]);
    field(class, X, 0, c);
    c.extend([
        I32Sub,
        I32Add,
        LocalSet(TO),
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(HEIGHT),
        I32Const(0),
        I32LeS,
        BrIf(1),
    ]);
    nonnull(6, l, c);
    let copy = l.call(
        class,
        &crate::java::classfile::MethodRef {
            class: "java/lang/System".into(),
            name: "arraycopy".into(),
            descriptor: "(Ljava/lang/Object;ILjava/lang/Object;II)V".into(),
        },
        false,
    )?;
    c.extend([
        LocalGet(RAW),
        If(EMPTY),
        LocalGet(6),
        LocalGet(7),
        LocalGet(DEST),
        LocalGet(TO),
        LocalGet(WIDTH),
        Call(copy),
        Else,
        I32Const(0),
        LocalSet(INDEX),
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(INDEX),
        LocalGet(WIDTH),
        I32GeS,
        BrIf(1),
    ]);
    for (array, ty, base) in [(6, src, 7), (DEST, ints, TO)] {
        c.extend([
            LocalGet(base),
            LocalGet(INDEX),
            I32Add,
            LocalGet(array),
            cast(ty),
            ArrayLen,
            I32GeU,
            If(EMPTY),
        ]);
        throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
        c.push(End);
    }
    c.extend([
        LocalGet(DEST),
        cast(ints),
        LocalGet(TO),
        LocalGet(INDEX),
        I32Add,
        LocalGet(5),
        LocalGet(6),
        cast(src),
        LocalGet(7),
        LocalGet(INDEX),
        I32Add,
        if byte {
            ArrayGetU(bytes)
        } else {
            ArrayGet(ints)
        },
        call(CM, "getRGB", "(I)I", l)?,
        ArraySet(ints),
    ]);
    next(INDEX, c);
    c.extend([
        End,
        LocalGet(7),
        LocalGet(8),
        I32Add,
        LocalSet(7),
        LocalGet(TO),
    ]);
    field(class, STRIDE, 0, c);
    c.extend([
        I32Add,
        LocalSet(TO),
        LocalGet(HEIGHT),
        I32Const(1),
        I32Sub,
        LocalSet(HEIGHT),
        Br(0),
        End,
        End,
    ]);
    store(class, DIRTY, c, |c| c.push(I32Const(1)));
    mark(class, 8, c);
    // Once the first frame is complete only frame boundaries trigger
    // repaint. Initial SOMEBITS notifications use the clipped update rectangle.
    field(class, FLAGS, 0, c);
    c.extend([I32Const(FRAME), I32And, I32Eqz, If(EMPTY)]);
    notify(class, l, c, |c| {
        c.extend([
            I32Const(8),
            LocalGet(X),
            LocalGet(Y),
            LocalGet(WIDTH),
            LocalGet(UPDATE_HEIGHT),
        ]);
    })?;
    c.push(End);
    Ok(vec![R, R, I, I, I, I, I])
}
