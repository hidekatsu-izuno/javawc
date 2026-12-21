//! Each downstream consumer has its own clone of the filter. Publish the
//! mapping before starting the producer, which may call back synchronously.
use super::*;
use crate::wasm::bytecode::concat;
use W::*;
const TABLE: Builtin = Builtin::Collections(collections::Class::Hashtable);
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const INSTANCE: &str = "(Ljava/awt/image/ImageConsumer;)Ljava/awt/image/ImageFilter;";
const RESEND: &str = "(Ljava/awt/image/ImageProducer;)V";
const CLIENT: u32 = 0;

pub(super) fn emit<T: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let Method(owner, name, desc) = m;
    if owner == Filtered {
        return source(m, class, l, c);
    }
    match name {
        "<init>" => {
            if owner == Crop {
                for i in 1..=4 {
                    assign(class, i, i, c)
                }
            }
        }
        "clone" => c.extend([LocalGet(0), Call(l.object_clone())]),
        "getFilterInstance" => {
            c.extend([
                LocalGet(0),
                call(B(Filter), "clone", OBJ, l)?,
                LocalTee(2),
                cast(class),
                LocalGet(1),
                set(class, CLIENT),
                LocalGet(2),
            ]);
            return Ok(vec![R]);
        }
        "resendTopDownLeftRight" => c.extend([
            LocalGet(1),
            LocalGet(0),
            call(
                B(ImageProducer),
                "requestTopDownLeftRightResend",
                "(Ljava/awt/image/ImageConsumer;)V",
                l,
            )?,
        ]),
        "setProperties" => return properties(class, owner, l, c),
        "setPixels" if owner == Crop => return crop(class, desc, l, c),
        _ => {
            field(class, CLIENT, 0, c);
            if owner == Crop {
                field(class, 3, 0, c);
                field(class, 4, 0, c);
            } else {
                let count = match name {
                    "setPixels" => 8,
                    "setDimensions" => 2,
                    _ => 1,
                };
                c.extend((1..=count).map(LocalGet));
            }
            c.push(call(B(Consumer), name, desc, l)?);
        }
    }
    Ok(vec![])
}

fn source<T: Read + Seek>(
    Method(_, name, desc): Method,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    const SRC: u32 = 0;
    const TEMPLATE: u32 = 1;
    const PROXIES: u32 = 2;
    if name == "<init>" {
        assign(class, SRC, 1, c);
        assign(class, TEMPLATE, 2, c);
        return Ok(vec![]);
    }
    let add = matches!(name, "addConsumer" | "startProduction");
    field(class, PROXIES, 0, c);
    c.extend([LocalTee(2), RefIsNull, If(EMPTY)]);
    if add {
        let (table, init) = collections::constructor(class, TABLE, "()V", l)?;
        c.extend([StructNewDefault(table), LocalTee(2), Call(init)]);
        assign(class, PROXIES, 2, c);
    } else {
        if name == "isConsumer" {
            c.push(I32Const(0))
        }
        c.push(Return);
    }
    c.extend([
        End,
        LocalGet(2),
        LocalGet(1),
        call(TABLE, "get", GET, l)?,
        LocalTee(3),
        RefIsNull,
    ]);
    if name == "isConsumer" {
        c.push(I32Eqz);
        return Ok(vec![R, R]);
    }
    c.push(If(EMPTY));
    if add {
        field(class, TEMPLATE, 0, c);
        c.extend([
            LocalGet(1),
            call(B(Filter), "getFilterInstance", INSTANCE, l)?,
            LocalSet(3),
            LocalGet(2),
            LocalGet(1),
            LocalGet(3),
            call(TABLE, "put", PUT, l)?,
            Drop,
        ]);
        if name == "addConsumer" {
            c.extend([Else, Return])
        }
    } else {
        c.push(Return)
    }
    c.push(End);
    if name == "requestTopDownLeftRightResend" {
        c.push(LocalGet(3));
        field(class, SRC, 0, c);
        c.push(call(B(Filter), "resendTopDownLeftRight", RESEND, l)?);
    } else {
        field(class, SRC, 0, c);
        c.extend([LocalGet(3), call(B(ImageProducer), name, desc, l)?]);
        if name == "removeConsumer" {
            c.extend([
                LocalGet(2),
                LocalGet(1),
                call(TABLE, "remove", GET, l)?,
                Drop,
                LocalGet(2),
                call(TABLE, "isEmpty", "()Z", l)?,
                If(EMPTY),
                LocalGet(0),
                cast(class),
                NIL,
                set(class, PROXIES),
                End,
            ]);
        }
    }
    Ok(vec![R, R])
}

pub(super) fn properties<T: Read + Seek>(
    class: u32,
    owner: Class,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    c.extend([LocalGet(1), call(TABLE, "clone", OBJ, l)?, LocalSet(2)]);
    let put = call(TABLE, "put", PUT, l)?;
    if owner == Crop {
        let (rect, init) =
            collections::constructor(class, Builtin::Desktop(Desktop::Rectangle), "(IIII)V", l)?;
        c.extend([StructNewDefault(rect), LocalTee(3)]);
        for i in 1..=4 {
            field(class, i, 0, c)
        }
        c.extend([
            Call(init),
            LocalGet(2),
            Call(concat::word("croprect", l)),
            LocalGet(3),
            put.clone(),
            Drop,
        ]);
    }
    if owner == Replicate {
        let key = concat::word("rescale", l);
        let string = l.classes.load_builtin(Builtin::String);
        let decimal = static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "toString",
            "(I)Ljava/lang/String;",
            l,
        )?;
        c.extend([
            LocalGet(2),
            Call(key),
            LocalGet(2),
            Call(key),
            call(TABLE, "get", GET, l)?,
            LocalTee(3),
        ]);
        l.type_test(string, c);
        c.extend([
            If(BlockType::Result(R)),
            LocalGet(3),
            Call(concat::word(", ", l)),
            Call(l.concatenate_strings(2)),
            Else,
            Call(concat::word("", l)),
            End,
        ]);
        field(class, 3, 0, c);
        c.extend([Call(decimal), Call(concat::word("x", l))]);
        field(class, 4, 0, c);
        c.extend([
            Call(decimal),
            Call(l.concatenate_strings(4)),
            put.clone(),
            Drop,
        ]);
    }
    let key = concat::word("filters", l);
    let string = l.classes.load_builtin(Builtin::String);
    c.extend([
        LocalGet(2),
        Call(key),
        call(TABLE, "get", GET, l)?,
        LocalTee(3),
        RefIsNull,
        LocalGet(3),
    ]);
    l.type_test(string, c);
    c.extend([
        I32Or,
        If(EMPTY),
        LocalGet(2),
        Call(key),
        LocalGet(3),
        RefIsNull,
        If(BlockType::Result(R)),
        Call(concat::word("", l)),
        Else,
        LocalGet(3),
        End,
        LocalGet(0),
        call(Builtin::Object, "toString", "()Ljava/lang/String;", l)?,
        Call(l.concatenate_strings(2)),
        put,
        Drop,
        End,
    ]);
    field(class, CLIENT, 0, c);
    c.extend([
        LocalGet(2),
        call(B(Consumer), "setProperties", "(Ljava/util/Hashtable;)V", l)?,
    ]);
    Ok(vec![R, R])
}

fn crop<T: Read + Seek>(
    class: u32,
    desc: &str,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // Locals 9..12 contain the intersection in source coordinates. Widen
    // source endpoints before clamping to keep a large tile from wrapping.
    for pos in [1, 2] {
        let extent = pos + 2;
        let start = pos + 8;
        let end = extent + 8;
        c.push(LocalGet(pos));
        field(class, pos, 0, c);
        c.push(LocalGet(pos));
        field(class, pos, 0, c);
        c.extend([I32GtS, Select, LocalSet(start)]);
        field(class, pos, 0, c);
        field(class, extent, 0, c);
        c.extend([
            I32Add,
            LocalSet(end),
            LocalGet(pos),
            I64ExtendI32S,
            LocalGet(extent),
            I64ExtendI32S,
            I64Add,
            LocalTee(13),
            LocalGet(start),
            I64ExtendI32S,
            I64LeS,
            If(EMPTY),
            Return,
            End,
            LocalGet(13),
            LocalGet(end),
            I64ExtendI32S,
            I64LtS,
            If(EMPTY),
            LocalGet(13),
            I32WrapI64,
            LocalSet(end),
            End,
            LocalGet(end),
            LocalGet(start),
            I32LeS,
            If(EMPTY),
            Return,
            End,
        ]);
    }
    field(class, CLIENT, 0, c);
    for pos in [1, 2] {
        c.push(LocalGet(pos + 8));
        field(class, pos, 0, c);
        c.push(I32Sub);
    }
    c.extend([
        LocalGet(11),
        LocalGet(9),
        I32Sub,
        LocalGet(12),
        LocalGet(10),
        I32Sub,
        LocalGet(5),
        LocalGet(6),
        LocalGet(7),
        LocalGet(10),
        LocalGet(2),
        I32Sub,
        LocalGet(8),
        I32Mul,
        I32Add,
        LocalGet(9),
        LocalGet(1),
        I32Sub,
        I32Add,
        LocalGet(8),
        call(B(Consumer), "setPixels", desc, l)?,
    ]);
    Ok(vec![I, I, I, I, ValType::I64])
}
