use super::*;
pub(super) fn lookup<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    count(class, l, c)?;
    c.push(W::LocalSet(2));
    // JDBC labels take precedence even if an earlier column has that name.
    // Keep the name fallback for metadata with no labels.
    for method in ["getColumnLabel", "getColumnName"] {
        c.extend([
            W::I32Const(0),
            W::LocalSet(3),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(3),
            W::LocalGet(2),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(1),
        ]);
        field(class, META, 0, c);
        c.extend([
            W::LocalGet(3),
            W::I32Const(1),
            W::I32Add,
            W::LocalTee(3),
            W::Call(virtual_call(api(META_API), method, "(I)Ljava/lang/String;", l)?),
            W::Call(virtual_call(
                Builtin::String,
                "equalsIgnoreCase",
                "(Ljava/lang/String;)Z",
                l,
            )?),
            W::I32Eqz,
            W::BrIf(0),
            W::LocalGet(3),
            W::Return,
            W::End,
            W::End,
        ]);
    }
    c.push(W::I32Const(1));
    reject(l, c);
    c.push(W::Unreachable);
    Ok(vec![I, I])
}

pub(super) fn access<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Method(_, name, desc) = m;
    let (params, ret) = desc[1..].split_once(')').unwrap();
    let by_name = params.starts_with("Ljava/lang/String;");
    let args = if by_name {
        &params["Ljava/lang/String;".len()..]
    } else {
        &params[1..]
    };
    let write = name.starts_with("update");
    if args.starts_with("Ljava/io/")
        || (write
            && !matches!(
                name,
                "updateInt"
                    | "updateLong"
                    | "updateByte"
                    | "updateShort"
                    | "updateFloat"
                    | "updateDouble"
                    | "updateBoolean"
                    | "updateObject"
                    | "updateString"
                    | "updateNString"
                    | "updateBytes"
                    | "updateNull"
                    | "updateDate"
                    | "updateTime"
                    | "updateTimestamp"
                    | "updateBigDecimal"
                    | "updateBlob"
                    | "updateClob"
                    | "updateArray"
                    | "updateRef"
            ))
        || (!write && !args.is_empty() && args != "Ljava/lang/Class;")
    {
        throw(UNSUPPORTED, l, c);
        return Ok(vec![]);
    }
    let first = if args.is_empty() {
        2
    } else if args == "Ljava/lang/Object;I" {
        4
    } else if args.contains("SQLType;") {
        throw(UNSUPPORTED, l, c);
        return Ok(vec![]);
    } else {
        3
    };
    let (col, value, width) = (first, first + 1, first + 2);
    if by_name {
        c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(
                api(RESULT),
                "findColumn",
                "(Ljava/lang/String;)I",
                l,
            )?),
        ])
    } else {
        c.push(W::LocalGet(1))
    }
    c.extend([W::I32Const(1), W::I32Sub, W::LocalTee(col)]);
    count(class, l, c)?;
    c.extend([W::LocalTee(width), W::I32GeU]);
    reject(l, c);
    if name == "updateObject" && args == "Ljava/lang/Object;I" {
        // Scale before mutating the edit buffer. BigDecimal is immutable.
        let decimal = api("java/math/BigDecimal");
        let ty = l.classes.load_builtin(decimal);
        c.extend([
            W::LocalGet(2),
            W::RefTestNonNull(HeapType::Concrete(ty)),
            W::If(BlockType::Empty),
        ]);
        field(class, META, 0, c);
        c.extend([
            W::LocalGet(col),
            W::I32Const(1),
            W::I32Add,
            W::Call(virtual_call(api(META_API), "getColumnType", "(I)I", l)?),
            W::I32Const(2), // Types.NUMERIC and Types.DECIMAL
            W::I32Sub,
            W::I32Const(1),
            W::I32LeU,
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::LocalGet(3),
            W::Call(virtual_call(decimal, "setScale", "(I)Ljava/math/BigDecimal;", l)?),
            W::LocalSet(2),
            W::End,
            W::End,
        ]);
    }
    let array = l.classes.load(ROW)?;
    if name == "columnUpdated" {
        field(class, INSERT, 0, c);
        reject(l, c);
    }
    field(class, BUFFER, 0, c);
    c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    cursor::valid(class, l, c)?;
    if write {
        c.extend([W::LocalGet(0), cast(class)]);
        current(class, ROWS, l, c)?;
        c.extend([
            W::LocalSet(value),
            // Only edited rows carry a second half of per-column markers.
            // Copy markers on subsequent edits so cancel cannot mutate the saved row.
            W::LocalGet(width),
            W::I32Const(2),
            W::I32Mul,
            W::ArrayNewDefault(array),
            set(class, BUFFER),
        ]);
        field(class, BUFFER, 0, c);
        c.extend([
            cast(array),
            W::I32Const(0),
            W::LocalGet(value),
            cast(array),
            W::I32Const(0),
            W::LocalGet(value),
            cast(array),
            W::ArrayLen,
            W::ArrayCopy {
                array_type_index_src: array,
                array_type_index_dst: array,
            },
            W::End,
        ]);
        field(class, INSERT, 0, c);
        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        field(class, BUFFER, 0, c);
        c.extend([
            cast(array),
            W::LocalGet(width),
            W::LocalGet(col),
            W::I32Add,
            W::Call(concat::word("1", l)),
            W::ArraySet(array),
            W::End,
        ]);
        field(class, BUFFER, 0, c);
    } else {
        current(class, ROWS, l, c)?;
        c.extend([W::LocalSet(value), W::Else]);
        field(class, BUFFER, 0, c);
        c.extend([W::LocalSet(value), W::End, W::LocalGet(value)]);
        if name == "columnUpdated" {
            c.extend([
                cast(array),
                W::ArrayLen,
                W::LocalGet(width),
                W::I32GtU,
                W::If(BlockType::Result(I)),
                W::LocalGet(value),
                cast(array),
                W::LocalGet(width),
                W::LocalGet(col),
                W::I32Add,
                W::ArrayGet(array),
                W::RefIsNull,
                W::I32Eqz,
                W::Else,
                W::I32Const(0),
                W::End,
            ]);
            return Ok(vec![I, PAYLOAD, I]);
        }
    }
    c.extend([cast(array), W::LocalGet(col)]);
    if write {
        if args.is_empty() {
            c.push(NIL)
        } else {
            c.push(W::LocalGet(2));
            if args.len() == 1 {
                let p = Primitive::of(args.as_bytes()[0]).unwrap();
                c.push(W::Call(static_call(
                    class,
                    Builtin::Wrapper(p),
                    "valueOf",
                    &p.factory_descriptor(),
                    l,
                )?))
            }
        }
        c.push(W::ArraySet(array));
    } else {
        c.extend([
            W::ArrayGet(array),
            W::LocalSet(value),
            W::LocalGet(0),
            cast(class),
            W::LocalGet(value),
            W::RefIsNull,
            set(class, WAS_NULL),
        ]);
        if ret.len() == 1 {
            let p = Primitive::of(ret.as_bytes()[0]).unwrap();
            c.extend([
                W::LocalGet(value),
                W::RefIsNull,
                W::If(BlockType::Empty),
                match p {
                    Primitive::Long => W::I64Const(0),
                    Primitive::Float => W::F32Const(0f32.into()),
                    Primitive::Double => W::F64Const(0f64.into()),
                    _ => W::I32Const(0),
                },
                W::Return,
                W::End,
            ]);
            if p == Primitive::Boolean {
                c.extend([
                    W::LocalGet(value),
                    W::Call(virtual_call(
                        Builtin::Object,
                        "toString",
                        "()Ljava/lang/String;",
                        l,
                    )?),
                    W::LocalTee(value),
                    W::Call(concat::word("1", l)),
                    W::Call(l.string_equals()),
                    W::LocalGet(value),
                    W::Call(static_call(
                        class,
                        Builtin::Wrapper(p),
                        "parseBoolean",
                        "(Ljava/lang/String;)Z",
                        l,
                    )?),
                    W::I32Or,
                ]);
            } else {
                let number = l.classes.load_builtin(Builtin::Number);
                c.extend([
                    W::LocalGet(value),
                    W::RefTestNonNull(HeapType::Concrete(number)),
                    W::If(BlockType::Empty),
                    W::LocalGet(value),
                    W::Call(virtual_call(
                        Builtin::Number,
                        &format!("{}Value", p.name()),
                        &format!("(){ret}"),
                        l,
                    )?),
                    W::Return,
                    W::End,
                ]);
                let parser = match p {
                    Primitive::Int => "parseInt",
                    Primitive::Byte => "parseByte",
                    Primitive::Short => "parseShort",
                    Primitive::Long => "parseLong",
                    Primitive::Double => "parseDouble",
                    _ => "parseFloat",
                };
                c.extend([
                    W::LocalGet(value),
                    W::Call(virtual_call(
                        Builtin::Object,
                        "toString",
                        "()Ljava/lang/String;",
                        l,
                    )?),
                    W::Call(static_call(
                        class,
                        Builtin::Wrapper(p),
                        parser,
                        &format!("(Ljava/lang/String;){ret}"),
                        l,
                    )?),
                ]);
            }
        } else {
            if args == "Ljava/lang/Class;" {
                nonnull(2, l, c);
                c.extend([
                    W::LocalGet(2),
                    W::LocalGet(value),
                    W::Call(virtual_call(
                        Builtin::Class,
                        "cast",
                        "(Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?),
                ])
            } else if ret == "Ljava/lang/String;" {
                c.extend([
                    W::LocalGet(value),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    NIL,
                    W::Return,
                    W::End,
                    W::LocalGet(value),
                    W::Call(virtual_call(
                        Builtin::Object,
                        "toString",
                        "()Ljava/lang/String;",
                        l,
                    )?),
                ])
            } else {
                c.push(W::LocalGet(value))
            }
        }
    }
    Ok(vec![I, PAYLOAD, I])
}
