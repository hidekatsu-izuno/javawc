use super::*;
const INDEX: u32 = 4;
const ITEM: u32 = 5;
const KEY: u32 = 6;
const TEXT_OUT: u32 = 7;
const HASH: u32 = 8;
fn list<R: Read + Seek>(n: &str, d: &str, l: &mut Linker<R>) -> Result<W<'static>> {
    call(VECTOR, n, d, l)
}
fn values(class: u32, c: &mut Vec<W<'static>>) {
    field(class, 1, 0, c)
}
fn cursor<R: Read + Seek>(
    name: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if name == "close" {
        put(class, 0, W::RefNull(NULL_REF), c);
        return Ok(vec![]);
    }
    field(class, 0, 0, c);
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Result(INT)),
        W::I32Const(0),
        W::Else,
    ]);
    field(class, 1, 0, c);
    field(class, 0, 0, c);
    c.extend([list("size", "()I", l)?, W::I32LtU, W::End]);
    if name.starts_with("next") {
        c.push(W::I32Eqz);
        check(Builtin::NoSuchElementException, l, c);
        field(class, 0, 0, c);
        field(class, 1, 0, c);
        c.extend([
            list("get", GET, l)?,
            W::LocalSet(1),
            W::LocalGet(0),
            cast(class),
        ]);
        field(class, 1, 0, c);
        c.extend([W::I32Const(1), W::I32Add, store(class, 1)]);
        if !l.bean_discovery.environment.entries.is_empty() {
            // A WAR listing stores the context at index zero and relative
            // NameClassPairs after it. Resolve values only as next() consumes them.
            field(class, 2, 0, c);
            c.extend([
                W::I32Const(BINDINGS),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                call(contract("javax/naming/NameClassPair"), "getName", TEXT, l)?,
                W::LocalTee(1),
                W::RefNull(NULL_REF),
                W::RefNull(NULL_REF),
                W::I32Const(1),
            ]);
            field(class, 0, 0, c);
            c.extend([
                W::I32Const(0),
                list("get", GET, l)?,
                W::LocalGet(1),
                call(
                    contract("javax/naming/Context"),
                    "lookup",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    l,
                )?,
                W::StructNew(l.builtin_instance(contract("javax/naming/Binding"))),
                W::Return,
                W::End,
            ]);
        }
        field(class, 2, 0, c);
        c.extend([
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(1),
            call(ATTR, "getID", TEXT, l)?,
            W::Else,
            W::LocalGet(1),
            W::End,
        ]);
        return Ok(vec![PAYLOAD]);
    }
    Ok(vec![])
}
fn deep<R: Read + Seek>(class: u32, l: &mut Linker<R>) -> Result<W<'static>> {
    Ok(W::Call(static_call(
        class,
        Builtin::Objects,
        "deepEquals",
        "(Ljava/lang/Object;Ljava/lang/Object;)Z",
        l,
    )?))
}
// BasicAttribute.find requires identical array classes and compares only
// the immediate elements. Nested arrays are ordinary reference values here.
fn find_value<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let get_class = call(Builtin::Object, "getClass", "()Ljava/lang/Class;", l)?;
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let equal = W::Call(static_call(
        class,
        contract("java/util/Arrays"),
        "equals",
        "([Ljava/lang/Object;[Ljava/lang/Object;)Z",
        l,
    )?);
    c.extend([
        W::LocalGet(KEY),
        W::RefIsNull,
        W::LocalGet(ITEM),
        W::RefIsNull,
        W::I32Or,
        W::If(BlockType::Result(INT)),
        W::LocalGet(KEY),
        W::LocalGet(ITEM),
        W::RefEq,
        W::Else,
        W::LocalGet(KEY),
    ]);
    l.type_test(array, c);
    c.extend([
        W::If(BlockType::Result(INT)),
        W::LocalGet(KEY),
        get_class.clone(),
        W::LocalGet(ITEM),
        get_class,
        W::RefEq,
        W::If(BlockType::Result(INT)),
        W::LocalGet(KEY),
        W::LocalGet(ITEM),
        equal,
        W::Else,
        W::I32Const(0),
        W::End,
        W::Else,
        W::LocalGet(KEY),
        W::LocalGet(ITEM),
        deep(class, l)?,
        W::End,
        W::End,
    ]);
    Ok(())
}
fn make<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::StructNewDefault(l.builtin_instance(BASIC)),
        W::LocalTee(ITEM),
        W::LocalGet(1),
        W::LocalGet(2),
        init(class, BASIC, "(Ljava/lang/String;Ljava/lang/Object;)V", l)?,
    ]);
    Ok(())
}
fn begin<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
    ]);
    values(class, c);
    c.extend([list("size", "()I", l)?, W::I32GeU, W::BrIf(1)]);
    values(class, c);
    c.extend([W::LocalGet(INDEX), list("get", GET, l)?, W::LocalSet(ITEM)]);
    Ok(())
}
fn end(c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ])
}
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if m.owner == Cursor {
        return cursor(m.name, class, l, c);
    }
    let many = m.owner == BasicAttributes;
    let args = m.desc.split(')').next().unwrap();
    // Pad the locals up to INDEX so all overloads share the same loop body.
    let count = l.signature(m.desc)?.params.len();
    let mut locals = vec![PAYLOAD; 3 - count];
    locals.extend([INT, PAYLOAD, PAYLOAD, PAYLOAD, INT, INT]);
    let size = list("size", "()I", l)?;
    let add = list("add", ADD, l)?;
    match m.name {
        "<init>" => {
            if !many {
                put(class, 0, W::LocalGet(1), c)
            }
            if args.ends_with('Z') {
                put(class, 2, W::LocalGet(count as u32), c)
            }
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::StructNewDefault(l.builtin_instance(VECTOR)),
                W::LocalTee(ITEM),
                init(class, VECTOR, "()V", l)?,
                W::LocalGet(ITEM),
                store(class, 1),
            ]);
            if count >= 2 && args.contains("Ljava/lang/Object;") {
                if many {
                    nonnull(1, l, c);
                    make(class, l, c)?
                }
                values(class, c);
                c.extend([W::LocalGet(if many { ITEM } else { 2 }), add, W::Drop]);
            }
        }
        "getID" => field(class, 0, 0, c),
        "isCaseIgnored" | "isOrdered" => field(class, 2, 0, c),
        "size" => {
            values(class, c);
            c.push(size)
        }
        "clear" => {
            values(class, c);
            c.push(list("clear", "()V", l)?)
        }
        "getAttributeDefinition" | "getAttributeSyntaxDefinition" => throw(
            contract("javax/naming/OperationNotSupportedException"),
            l,
            c,
        ),
        "getAll" | "getIDs" => {
            values(class, c);
            c.extend([
                W::I32Const(0),
                W::I32Const((m.name == "getIDs") as i32),
                W::StructNew(l.builtin_instance(Builtin::JndiDir(Cursor))),
            ])
        }
        "clone" => {
            field(class, 0, 0, c);
            values(class, c);
            c.push(list("clone", OBJ, l)?);
            field(class, 2, 0, c);
            c.push(W::StructNew(l.builtin_instance(Builtin::JndiDir(m.owner))))
        }
        "get" if !many => {
            if count == 0 {
                values(class, c);
                c.extend([size, W::I32Eqz]);
                check(Builtin::NoSuchElementException, l, c)
            }
            values(class, c);
            c.extend([
                if count == 0 {
                    W::I32Const(0)
                } else {
                    W::LocalGet(1)
                },
                list("get", GET, l)?,
            ]);
        }
        "remove" if args == "(I" => {
            values(class, c);
            c.extend([W::LocalGet(1), list("remove", GET, l)?])
        }
        "hashCode" | "toString" | "equals" => describe(m, class, l, c)?,
        _ => {
            if many {
                if m.name == "put" {
                    if count == 2 {
                        make(class, l, c)?;
                        c.push(W::LocalGet(ITEM))
                    } else {
                        nonnull(1, l, c);
                        c.push(W::LocalGet(1))
                    }
                    c.extend([
                        W::LocalTee(TEXT_OUT),
                        call(ATTR, "getID", TEXT, l)?,
                        W::LocalSet(KEY),
                    ])
                } else {
                    c.extend([W::LocalGet(1), W::LocalSet(KEY)])
                }
                nonnull(KEY, l, c)
            } else {
                c.extend([W::LocalGet(count as u32), W::LocalSet(KEY)]);
                if matches!(m.name, "add" | "set") {
                    field(class, 2, 0, c);
                    c.extend([W::I32Eqz, W::If(BlockType::Empty)])
                }
            }
            begin(class, l, c)?;
            if many {
                field(class, 2, 0, c);
                c.push(W::If(BlockType::Result(INT)));
                for (i, n) in ["equalsIgnoreCase", "equals"].into_iter().enumerate() {
                    if i != 0 {
                        c.push(W::Else)
                    }
                    c.extend([
                        W::LocalGet(ITEM),
                        call(ATTR, "getID", TEXT, l)?,
                        W::LocalGet(KEY),
                        call(
                            Builtin::String,
                            n,
                            if i == 0 { "(Ljava/lang/String;)Z" } else { ADD },
                            l,
                        )?,
                    ])
                }
                c.push(W::End)
            } else {
                find_value(class, l, c)?
            }
            c.push(W::If(BlockType::Empty));
            match m.name {
                "put" => {
                    values(class, c);
                    c.extend([
                        W::LocalGet(INDEX),
                        W::LocalGet(TEXT_OUT),
                        list("set", "(ILjava/lang/Object;)Ljava/lang/Object;", l)?,
                        W::Return,
                    ])
                }
                "get" => c.extend([W::LocalGet(ITEM), W::Return]),
                "remove" => {
                    values(class, c);
                    c.extend([W::LocalGet(INDEX), list("remove", GET, l)?]);
                    if !many {
                        c.extend([W::Drop, W::I32Const(1)])
                    }
                    c.push(W::Return)
                }
                "contains" => c.extend([W::I32Const(1), W::Return]),
                "add" if count == 1 => c.extend([W::I32Const(0), W::Return]),
                _ => throw(Builtin::IllegalStateException, l, c),
            }
            c.push(W::End);
            end(c);
            if !many && matches!(m.name, "add" | "set") {
                c.push(W::End)
            }
            match m.name {
                "put" => {
                    values(class, c);
                    c.extend([W::LocalGet(TEXT_OUT), add, W::Drop, W::RefNull(NULL_REF)])
                }
                "add" | "set" => {
                    values(class, c);
                    c.push(W::LocalGet(1));
                    if count == 2 {
                        c.push(W::LocalGet(2))
                    }
                    c.push(list(m.name, m.desc, l)?)
                }
                _ => c.push(if many {
                    W::RefNull(NULL_REF)
                } else {
                    W::I32Const(0)
                }),
            }
        }
    }
    Ok(locals)
}
fn require(c: &mut Vec<W<'static>>) {
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ])
}
fn describe<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let many = m.owner == BasicAttributes;
    let api = if many {
        Builtin::JndiDir(Attributes)
    } else {
        ATTR
    };
    let id = call(ATTR, "getID", TEXT, l)?;
    let size = list("size", "()I", l)?;
    match m.name {
        "equals" => {
            c.push(W::LocalGet(1));
            let ty = l.classes.load_builtin(api);
            l.type_test(ty, c);
            require(c);
            field(class, 2, 0, c);
            c.extend([
                W::LocalGet(1),
                call(
                    api,
                    if many { "isCaseIgnored" } else { "isOrdered" },
                    "()Z",
                    l,
                )?,
                W::I32Eq,
            ]);
            require(c);
            values(class, c);
            c.extend([size, W::LocalGet(1), call(api, "size", "()I", l)?, W::I32Eq]);
            require(c);
            if !many {
                field(class, 0, 0, c);
                c.extend([
                    W::LocalGet(1),
                    id.clone(),
                    call(Builtin::String, "equals", ADD, l)?,
                ]);
                require(c)
            }
            begin(class, l, c)?;
            if many {
                c.extend([
                    W::LocalGet(ITEM),
                    W::LocalGet(1),
                    W::LocalGet(ITEM),
                    id,
                    call(
                        api,
                        "get",
                        "(Ljava/lang/String;)Ljavax/naming/directory/Attribute;",
                        l,
                    )?,
                    call(Builtin::Object, "equals", ADD, l)?,
                ])
            } else {
                field(class, 2, 0, c);
                c.extend([
                    W::If(BlockType::Result(INT)),
                    W::LocalGet(ITEM),
                    W::LocalGet(1),
                    W::LocalGet(INDEX),
                    call(ATTR, "get", GET, l)?,
                    deep(class, l)?,
                    W::Else,
                    W::LocalGet(1),
                    W::LocalGet(ITEM),
                    call(ATTR, "contains", ADD, l)?,
                    W::End,
                ])
            }
            require(c);
            end(c);
            c.push(W::I32Const(1))
        }
        "hashCode" => {
            let hash = call(Builtin::Object, "hashCode", "()I", l)?;
            if many {
                field(class, 2, 0, c)
            } else {
                field(class, 0, 0, c);
                c.push(hash.clone())
            }
            c.push(W::LocalSet(HASH));
            begin(class, l, c)?;
            c.extend([
                W::LocalGet(ITEM),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            if !many {
                let length = static_call(
                    class,
                    Builtin::ReflectArray,
                    "getLength",
                    "(Ljava/lang/Object;)I",
                    l,
                )?;
                let get = static_call(
                    class,
                    Builtin::ReflectArray,
                    "get",
                    "(Ljava/lang/Object;I)Ljava/lang/Object;",
                    l,
                )?;
                c.extend([
                    W::LocalGet(ITEM),
                    call(Builtin::Object, "getClass", "()Ljava/lang/Class;", l)?,
                    call(Builtin::Class, "isArray", "()Z", l)?,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::LocalSet(9),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(9),
                    W::LocalGet(ITEM),
                    W::Call(length),
                    W::I32GeU,
                    W::BrIf(1),
                    W::LocalGet(ITEM),
                    W::LocalGet(9),
                    W::Call(get),
                    W::LocalTee(KEY),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(HASH),
                    W::LocalGet(KEY),
                    hash.clone(),
                    W::I32Add,
                    W::LocalSet(HASH),
                    W::End,
                    W::LocalGet(9),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(9),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::Else,
                ])
            }
            c.extend([
                W::LocalGet(HASH),
                W::LocalGet(ITEM),
                hash,
                W::I32Add,
                W::LocalSet(HASH),
            ]);
            if !many {
                c.push(W::End)
            }
            c.push(W::End);
            end(c);
            c.push(W::LocalGet(HASH))
        }
        _ => {
            if many {
                values(class, c);
                c.extend([
                    size,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    word("No attributes", l),
                    W::Return,
                    W::End,
                    word("{", l),
                ])
            } else {
                field(class, 0, 0, c);
                values(class, c);
                c.extend([
                    size,
                    W::If(BlockType::Result(PAYLOAD)),
                    word(": ", l),
                    W::Else,
                    word(": No values", l),
                    W::End,
                    W::Call(l.concatenate_strings(2)),
                ])
            }
            c.push(W::LocalSet(TEXT_OUT));
            begin(class, l, c)?;
            c.extend([
                W::LocalGet(TEXT_OUT),
                W::LocalGet(INDEX),
                W::If(BlockType::Result(PAYLOAD)),
                word(", ", l),
                W::Else,
                word("", l),
                W::End,
            ]);
            if many {
                c.extend([W::LocalGet(ITEM), id, W::LocalSet(KEY)]);
                field(class, 2, 0, c);
                c.extend([
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(KEY),
                    call(Builtin::String, "toLowerCase", TEXT, l)?,
                    W::Else,
                    W::LocalGet(KEY),
                    W::End,
                    word("=", l),
                ])
            }
            concat::object_string(ITEM, l, c)?;
            c.extend([
                W::Call(l.concatenate_strings(if many { 5 } else { 3 })),
                W::LocalSet(TEXT_OUT),
            ]);
            end(c);
            c.push(W::LocalGet(TEXT_OUT));
            if many {
                c.extend([word("}", l), W::Call(l.concatenate_strings(2))])
            }
        }
    }
    Ok(())
}
