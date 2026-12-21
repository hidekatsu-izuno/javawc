//! MemoryImageSource retains the caller's arrays. Updates pass the original
//! storage and adjusted scanline offset directly to Java consumers.
use super::*;
use crate::wasm::bytecode::exceptions;
use W::*;
use wasm_encoder::HeapType;
const SOURCE: Builtin = B(MemorySource);
const CLIENT: Builtin = B(Consumer);
const WIDTH: u32 = 0;
const HEIGHT: u32 = 1;
const MODEL: u32 = 2;
const PIXELS: u32 = 3;
const OFFSET: u32 = 4;
const STRIDE: u32 = 5;
const PROPS: u32 = 6;
const CLIENTS: u32 = 7;
const ANIMATED: u32 = 8;
const FULL: u32 = 9;
pub(super) const FIELDS: &[ValType] = &[I, I, R, R, I, I, R, R, I, I];
const CLIENT_ARG: &str = "(Ljava/awt/image/ImageConsumer;)V";
const UPDATE: &str = "(IIIIZ)V";

pub(super) fn emit<T: Read + Seek>(
    Method(_, name, desc): Method,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match name {
        "<init>" => {
            assign(class, WIDTH, 1, c);
            assign(class, HEIGHT, 2, c);
            let pixels = if desc.contains("ColorModel") {
                assign(class, MODEL, 3, c);
                4
            } else {
                c.extend([
                    LocalGet(0),
                    cast(class),
                    Call(static_call(
                        class,
                        Builtin::Desktop(Desktop::ColorModel),
                        "getRGBdefault",
                        "()Ljava/awt/image/ColorModel;",
                        l,
                    )?),
                    set(class, MODEL),
                ]);
                3
            };
            assign(class, PIXELS, pixels, c);
            assign(class, OFFSET, pixels + 1, c);
            assign(class, STRIDE, pixels + 2, c);
            let props = pixels + 3;
            let supplied = desc.contains("Hashtable");
            let (table, init) = collections::constructor(
                class,
                Builtin::Collections(collections::Class::Hashtable),
                "()V",
                l,
            )?;
            c.extend([
                LocalGet(props),
                RefIsNull,
                If(EMPTY),
                StructNewDefault(table),
                LocalTee(props),
                Call(init),
                End,
            ]);
            assign(class, PROPS, props, c);
            vector(class, props, l, c)?;
            assign(class, CLIENTS, props, c);
            if !supplied {
                return Ok(vec![R]);
            }
        }
        "isConsumer" | "removeConsumer" => {
            field(class, CLIENTS, 0, c);
            c.extend([
                LocalGet(1),
                call(
                    V,
                    if name == "isConsumer" {
                        "contains"
                    } else {
                        "removeElement"
                    },
                    "(Ljava/lang/Object;)Z",
                    l,
                )?,
            ]);
            if name == "removeConsumer" {
                c.push(Drop)
            }
        }
        "requestTopDownLeftRightResend" => {}
        "startProduction" => c.extend([
            LocalGet(0),
            LocalGet(1),
            call(SOURCE, "addConsumer", CLIENT_ARG, l)?,
        ]),
        "addConsumer" => return add(class, l, c),
        "setAnimated" | "setFullBufferUpdates" => {
            let hints = name == "setFullBufferUpdates";
            if hints {
                field(class, FULL, 0, c);
                c.extend([LocalGet(1), I32Eq, If(EMPTY), Return, End]);
                assign(class, FULL, 1, c);
                field(class, ANIMATED, 0, c);
                c.extend([I32Eqz, If(EMPTY), Return, End]);
            } else {
                assign(class, ANIMATED, 1, c);
                c.extend([LocalGet(1), If(EMPTY), Return, End]);
            }
            each(class, 2, 3, l, c)?;
            if hints {
                c.extend([
                    LocalGet(3),
                    I32Const(6),
                    I32Const(1),
                    LocalGet(1),
                    Select,
                    call(CLIENT, "setHints", "(I)V", l)?,
                ]);
            } else {
                complete(3, 3, l, c)?;
                registered(3, l, c)?;
                c.push(If(EMPTY));
                complete(3, 1, l, c)?;
                c.push(End);
            }
            next(2, c);
            if !hints {
                field(class, CLIENTS, 0, c);
                c.push(call(V, "removeAllElements", "()V", l)?);
            }
            return Ok(vec![I, R]);
        }
        "newPixels" => match desc {
            "()V" | "(IIII)V" => {
                c.push(LocalGet(0));
                rectangle(class, desc == "()V", c);
                c.extend([I32Const(1), call(SOURCE, name, UPDATE, l)?]);
            }
            UPDATE => return update(class, l, c),
            _ => {
                for (slot, local) in [(PIXELS, 1), (MODEL, 2), (OFFSET, 3), (STRIDE, 4)] {
                    assign(class, slot, local, c)
                }
                c.extend([LocalGet(0), call(SOURCE, name, "()V", l)?]);
            }
        },
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn registered<T: Read + Seek>(client: u32, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    c.extend([
        LocalGet(0),
        LocalGet(client),
        call(SOURCE, "isConsumer", "(Ljava/awt/image/ImageConsumer;)Z", l)?,
    ]);
    Ok(())
}

fn complete<T: Read + Seek>(
    client: u32,
    status: i32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        LocalGet(client),
        I32Const(status),
        call(CLIENT, "imageComplete", "(I)V", l)?,
    ]);
    Ok(())
}

fn each<T: Read + Seek>(
    class: u32,
    index: u32,
    client: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    // Vector.elements observes changes to the list during callbacks.
    c.extend([
        I32Const(0),
        LocalSet(index),
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(index),
    ]);
    field(class, CLIENTS, 0, c);
    c.extend([call(V, "size", "()I", l)?, I32GeU, BrIf(1)]);
    field(class, CLIENTS, 0, c);
    c.extend([
        LocalGet(index),
        call(V, "elementAt", ELEMENT, l)?,
        LocalSet(client),
    ]);
    Ok(())
}

fn rectangle(class: u32, whole: bool, c: &mut Code) {
    if whole {
        c.extend([I32Const(0), I32Const(0)]);
        field(class, WIDTH, 0, c);
        field(class, HEIGHT, 0, c);
    } else {
        c.extend((1..=4).map(LocalGet));
    }
}

fn pixels<T: Read + Seek>(
    class: u32,
    client: u32,
    whole: bool,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    let bytes = l.classes.load("[B")?;
    field(class, PIXELS, 0, c);
    c.extend([RefTestNonNull(HeapType::Concrete(bytes)), If(EMPTY)]);
    for byte in [true, false] {
        if !byte {
            c.push(Else)
        }
        c.push(LocalGet(client));
        rectangle(class, whole, c);
        for slot in [MODEL, PIXELS, OFFSET] {
            field(class, slot, 0, c)
        }
        if !whole {
            field(class, STRIDE, 0, c);
            c.extend([LocalGet(2), I32Mul, I32Add, LocalGet(1), I32Add]);
        }
        field(class, STRIDE, 0, c);
        let sig = if byte {
            "(IIIILjava/awt/image/ColorModel;[BII)V"
        } else {
            "(IIIILjava/awt/image/ColorModel;[III)V"
        };
        c.push(call(CLIENT, "setPixels", sig, l)?);
    }
    c.push(End);
    Ok(())
}

fn add<T: Read + Seek>(class: u32, l: &mut Linker<T>, c: &mut Code) -> Result<Vec<ValType>> {
    field(class, CLIENTS, 0, c);
    c.extend([
        LocalGet(1),
        call(V, "contains", "(Ljava/lang/Object;)Z", l)?,
        If(EMPTY),
        Return,
        End,
    ]);
    field(class, CLIENTS, 0, c);
    c.extend([LocalGet(1), call(V, "addElement", ADD, l)?]);
    exceptions::open_catch(c);
    for (name, desc, slots) in [
        ("setDimensions", "(II)V", &[WIDTH, HEIGHT][..]),
        ("setProperties", "(Ljava/util/Hashtable;)V", &[PROPS][..]),
        (
            "setColorModel",
            "(Ljava/awt/image/ColorModel;)V",
            &[MODEL][..],
        ),
        ("setHints", "(I)V", &[][..]),
    ] {
        registered(1, l, c)?;
        c.extend([I32Eqz, If(EMPTY), Return, End, LocalGet(1)]);
        for &slot in slots {
            field(class, slot, 0, c)
        }
        if name == "setHints" {
            c.extend([I32Const(6), I32Const(1)]);
            field(class, FULL, 0, c);
            c.extend([Select, I32Const(30)]);
            field(class, ANIMATED, 0, c);
            c.push(Select);
        }
        c.push(call(CLIENT, name, desc, l)?);
    }
    registered(1, l, c)?;
    c.extend([I32Eqz, If(EMPTY), Return, End]);
    pixels(class, 1, true, l, c)?;
    registered(1, l, c)?;
    c.extend([If(EMPTY), LocalGet(1), I32Const(2), I32Const(3)]);
    field(class, ANIMATED, 0, c);
    c.extend([Select, call(CLIENT, "imageComplete", "(I)V", l)?]);
    field(class, ANIMATED, 0, c);
    c.extend([I32Eqz, If(EMPTY)]);
    registered(1, l, c)?;
    c.push(If(EMPTY));
    complete(1, 1, l, c)?;
    c.extend([
        LocalGet(0),
        LocalGet(1),
        call(SOURCE, "removeConsumer", CLIENT_ARG, l)?,
        End,
        End,
        End,
        Return,
    ]);
    exceptions::close_catch(c);
    c.extend([
        LocalTee(2),
        RefTestNonNull(HeapType::Concrete(l.exception(Builtin::Exception))),
        I32Eqz,
        If(EMPTY),
        LocalGet(2),
        Throw(exceptions::TAG),
        End,
    ]);
    registered(1, l, c)?;
    c.push(If(EMPTY));
    complete(1, 1, l, c)?;
    c.push(End);
    Ok(vec![R])
}

fn update<T: Read + Seek>(class: u32, l: &mut Linker<T>, c: &mut Code) -> Result<Vec<ValType>> {
    field(class, ANIMATED, 0, c);
    c.extend([I32Eqz, If(EMPTY), Return, End]);
    field(class, FULL, 0, c);
    c.extend([
        If(EMPTY),
        I32Const(0),
        LocalSet(1),
        I32Const(0),
        LocalSet(2),
    ]);
    for (slot, dst) in [(WIDTH, 3), (HEIGHT, 4)] {
        field(class, slot, 0, c);
        c.push(LocalSet(dst))
    }
    c.push(Else);
    for (pos, len, bound) in [(1, 3, WIDTH), (2, 4, HEIGHT)] {
        c.extend([
            LocalGet(pos),
            I32Const(0),
            I32LtS,
            If(EMPTY),
            LocalGet(len),
            LocalGet(pos),
            I32Add,
            LocalSet(len),
            I32Const(0),
            LocalSet(pos),
            End,
            LocalGet(pos),
            LocalGet(len),
            I32Add,
        ]);
        field(class, bound, 0, c);
        c.extend([I32GtS, If(EMPTY)]);
        field(class, bound, 0, c);
        c.extend([LocalGet(pos), I32Sub, LocalSet(len), End]);
    }
    c.extend([
        End,
        LocalGet(3),
        I32Const(0),
        I32GtS,
        LocalGet(4),
        I32Const(0),
        I32GtS,
        I32And,
        LocalTee(8),
        LocalGet(5),
        I32Or,
        I32Eqz,
        If(EMPTY),
        Return,
        End,
    ]);
    each(class, 6, 7, l, c)?;
    c.extend([LocalGet(8), If(EMPTY)]);
    registered(7, l, c)?;
    c.push(If(EMPTY));
    pixels(class, 7, false, l, c)?;
    c.extend([End, End, LocalGet(5), If(EMPTY)]);
    registered(7, l, c)?;
    c.push(If(EMPTY));
    complete(7, 2, l, c)?;
    c.extend([End, End]);
    next(6, c);
    Ok(vec![I, R, I])
}
