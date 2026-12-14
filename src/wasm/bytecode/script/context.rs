use super::*;

fn validate<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    nonnull(1, l, c);
    c.push(W::LocalGet(1));
    let ty = l.runtime_string();
    l.checked_cast(ty, 1, c);
    c.push(call(Builtin::String, "isEmpty", "()Z", l)?);
    fail(BAD, l, c);
    Ok(())
}
pub(super) fn bindings<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match m.name {
        "<init>" if m.desc == "()V" => {
            c.extend([W::LocalGet(0), cast(class)]);
            new(java("java/util/HashMap"), 1, l, c)?;
            c.push(store(class, 0));
            return Ok(vec![PAYLOAD]);
        }
        "<init>" => {
            nonnull(1, l, c);
            set(class, 0, 1, c)
        }
        "putAll" => {
            nonnull(1, l, c);
            let iter = java("java/util/Iterator");
            let entry = java("java/util/Map$Entry");
            c.extend([
                W::LocalGet(1),
                call(map(), "entrySet", "()Ljava/util/Set;", l)?,
                call(
                    java("java/util/Set"),
                    "iterator",
                    "()Ljava/util/Iterator;",
                    l,
                )?,
                W::LocalSet(2),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(2),
                call(iter, "hasNext", "()Z", l)?,
                W::I32Eqz,
                W::BrIf(1),
                W::LocalGet(0),
                W::LocalGet(2),
                call(iter, "next", "()Ljava/lang/Object;", l)?,
                W::LocalTee(3),
                call(entry, "getKey", "()Ljava/lang/Object;", l)?,
                W::LocalGet(3),
                call(entry, "getValue", "()Ljava/lang/Object;", l)?,
                call(map(), "put", PUT, l)?,
                W::Drop,
                W::Br(0),
                W::End,
                W::End,
            ]);
            return Ok(vec![PAYLOAD; 2]);
        }
        "put" if m.desc == PUT => {
            let ty = l.runtime_string();
            c.extend([W::LocalGet(0), W::LocalGet(1)]);
            l.checked_cast(ty, 1, c);
            c.extend([
                W::LocalGet(2),
                call(
                    Builtin::Script(Bindings),
                    "put",
                    "(Ljava/lang/String;Ljava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?,
            ])
        }
        n => {
            if matches!(n, "containsKey" | "get" | "remove" | "put") {
                validate(l, c)?
            }
            field(class, 0, 0, c);
            if !m.desc.starts_with("()") {
                c.push(W::LocalGet(1))
            }
            if n == "put" {
                c.push(W::LocalGet(2))
            }
            c.push(call(map(), n, if n == "put" { PUT } else { m.desc }, l)?)
        }
    }
    Ok(vec![])
}
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match m.name {
        "<init>" => {
            let (writer, ctor) =
                init(java("java/io/PrintWriter"), "(Ljava/io/OutputStream;Z)V", l)?;
            for (i, (system, global)) in [l.standard_output(), l.standard_error()]
                .into_iter()
                .enumerate()
            {
                c.extend([
                    W::Call(system),
                    W::LocalGet(0),
                    cast(class),
                    W::StructNewDefault(writer),
                    W::LocalTee(1),
                    W::GlobalGet(global),
                    W::I32Const(1),
                    W::Call(ctor),
                    W::LocalGet(1),
                    store(class, i as u32),
                ])
            }
            let (reader, ctor) = init(
                java("java/io/InputStreamReader"),
                "(Ljava/io/InputStream;)V",
                l,
            )?;
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::StructNewDefault(reader),
                W::LocalTee(1),
                W::GlobalGet(l.standard_input()?.index),
                W::Call(ctor),
                W::LocalGet(1),
                store(class, 2),
                W::LocalGet(0),
                cast(class),
            ]);
            new(Builtin::Script(SimpleBindings), 1, l, c)?;
            c.push(store(class, 3));
            return Ok(vec![PAYLOAD]);
        }
        "setBindings" | "getBindings" => {
            let write = m.name == "setBindings";
            let arg = if write { 2 } else { 1 };
            for (scope, slot) in [(100, 3), (200, 4)] {
                c.extend([
                    W::LocalGet(arg),
                    W::I32Const(scope),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                if write {
                    if scope == 100 {
                        nonnull(1, l, c)
                    }
                    set(class, slot, 1, c)
                } else {
                    field(class, slot, 0, c)
                }
                c.extend([W::Return, W::End])
            }
            throw(BAD, l, c)
        }
        "getScopes" => {
            new(java("java/util/ArrayList"), 1, l, c)?;
            c.push(W::Drop);
            for scope in [100, 200] {
                c.extend([
                    W::LocalGet(1),
                    W::I32Const(scope),
                    W::Call(static_call(
                        class,
                        java("java/lang/Integer"),
                        "valueOf",
                        "(I)Ljava/lang/Integer;",
                        l,
                    )?),
                    call(java("java/util/List"), "add", "(Ljava/lang/Object;)Z", l)?,
                    W::Drop,
                ])
            }
            c.extend([W::LocalGet(1), immutable(class, l)?]);
            return Ok(vec![PAYLOAD]);
        }
        n if n.contains("Attribute") => {
            validate(l, c)?;
            if !m.desc.contains("I)") {
                for (scope, slot) in [(100, 3), (200, 4)] {
                    field(class, slot, 0, c);
                    c.extend([
                        W::LocalTee(2),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(2),
                        W::LocalGet(1),
                        call(map(), "containsKey", "(Ljava/lang/Object;)Z", l)?,
                        W::If(BlockType::Empty),
                    ]);
                    if n == "getAttributesScope" {
                        c.push(W::I32Const(scope))
                    } else {
                        c.extend([
                            W::LocalGet(0),
                            W::LocalGet(1),
                            W::I32Const(scope),
                            call(
                                CONTEXT,
                                "getAttribute",
                                "(Ljava/lang/String;I)Ljava/lang/Object;",
                                l,
                            )?,
                        ])
                    }
                    c.extend([W::Return, W::End, W::End])
                }
                c.push(if n == "getAttributesScope" {
                    W::I32Const(-1)
                } else {
                    NIL
                });
                return Ok(vec![PAYLOAD]);
            }
            let write = n == "setAttribute";
            let scope = if write { 3 } else { 2 };
            c.extend([
                W::LocalGet(0),
                W::LocalGet(scope),
                call(CONTEXT, "getBindings", GET, l)?,
                W::LocalTee(scope + 1),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            if !write {
                c.push(NIL)
            }
            c.extend([W::Return, W::End, W::LocalGet(scope + 1), W::LocalGet(1)]);
            if write {
                c.extend([W::LocalGet(2), call(map(), "put", PUT, l)?, W::Drop])
            } else {
                c.push(call(
                    map(),
                    if n == "removeAttribute" {
                        "remove"
                    } else {
                        "get"
                    },
                    LOOKUP,
                    l,
                )?)
            }
            return Ok(vec![PAYLOAD]);
        }
        n => {
            let slot = match &n[3..] {
                "Writer" => 0,
                "ErrorWriter" => 1,
                "Reader" => 2,
                _ => unreachable!(),
            };
            if n.starts_with("get") {
                field(class, slot, 0, c)
            } else {
                set(class, slot, 1, c)
            }
        }
    }
    Ok(vec![])
}
