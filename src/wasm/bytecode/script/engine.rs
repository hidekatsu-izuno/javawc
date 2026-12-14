use super::*;
const DERIVE: &str = "(Ljavax/script/Bindings;)Ljavax/script/ScriptContext;";

// Bindings supplied to eval replace only ENGINE_SCOPE for this invocation.
fn derive<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    nonnull(1, l, c);
    let ty = l.builtin_instance(Builtin::Script(SimpleScriptContext));
    c.extend([W::StructNewDefault(ty), W::LocalSet(3)]);
    for (slot, name, desc) in [
        (0, "getWriter", "()Ljava/io/Writer;"),
        (1, "getErrorWriter", "()Ljava/io/Writer;"),
        (2, "getReader", "()Ljava/io/Reader;"),
    ] {
        c.extend([
            W::LocalGet(3),
            cast(ty),
            W::LocalGet(2),
            call(CONTEXT, name, desc, l)?,
            store(ty, slot),
        ])
    }
    c.extend([
        W::LocalGet(3),
        W::LocalGet(1),
        W::I32Const(100),
        call(CONTEXT, "setBindings", SET, l)?,
        W::LocalGet(3),
        W::LocalGet(2),
        W::I32Const(200),
        call(CONTEXT, "getBindings", GET, l)?,
        W::I32Const(200),
        call(CONTEXT, "setBindings", SET, l)?,
        W::LocalGet(3),
    ]);
    Ok(())
}
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if m.owner == CompiledScript {
        if m.name == "<init>" {
            return Ok(vec![]);
        }
        let kind = Builtin::Script(CompiledScript);
        c.extend([
            W::LocalGet(0),
            W::LocalGet(0),
            call(kind, "getEngine", "()Ljavax/script/ScriptEngine;", l)?,
            call(ENGINE, "getContext", CTX, l)?,
        ]);
        if !m.desc.starts_with("()") {
            c.extend([
                W::LocalSet(2),
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(2),
                W::Else,
            ]);
            derive(l, c)?;
            c.push(W::End)
        }
        c.push(call(
            kind,
            "eval",
            "(Ljavax/script/ScriptContext;)Ljava/lang/Object;",
            l,
        )?);
        return Ok(vec![PAYLOAD; 2]);
    }
    match m.name {
        "<init>" => {
            let supplied = m.desc != "()V";
            if supplied {
                nonnull(1, l, c)
            }
            c.extend([W::LocalGet(0), cast(class)]);
            new(
                Builtin::Script(SimpleScriptContext),
                if supplied { 2 } else { 1 },
                l,
                c,
            )?;
            c.push(store(class, 0));
            if supplied {
                c.extend([
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::I32Const(100),
                    call(CONTEXT, "setBindings", SET, l)?,
                ])
            }
            return Ok(vec![PAYLOAD]);
        }
        "setContext" => {
            nonnull(1, l, c);
            set(class, 0, 1, c)
        }
        "getContext" => field(class, 0, 0, c),
        "getBindings" | "setBindings" => {
            let scope = if m.name == "getBindings" { 1 } else { 2 };
            c.extend([
                W::LocalGet(scope),
                W::I32Const(100),
                W::I32Ne,
                W::LocalGet(scope),
                W::I32Const(200),
                W::I32Ne,
                W::I32And,
            ]);
            fail(BAD, l, c);
            field(class, 0, 0, c);
            c.push(W::LocalGet(1));
            if m.name == "setBindings" {
                c.push(W::LocalGet(2))
            }
            c.push(call(CONTEXT, m.name, m.desc, l)?)
        }
        "put" | "get" => {
            let slot = if m.name == "get" { 2 } else { 3 };
            c.extend([
                W::LocalGet(0),
                W::I32Const(100),
                call(ENGINE, "getBindings", GET, l)?,
                W::LocalTee(slot),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            if m.name == "get" {
                c.push(NIL)
            }
            c.extend([W::Return, W::End, W::LocalGet(slot), W::LocalGet(1)]);
            if m.name == "put" {
                c.extend([W::LocalGet(2), call(map(), "put", PUT, l)?, W::Drop])
            } else {
                c.push(call(map(), "get", LOOKUP, l)?)
            }
            return Ok(vec![PAYLOAD]);
        }
        "getScriptContext" => {
            field(class, 0, 0, c);
            c.push(W::LocalSet(2));
            derive(l, c)?;
            return Ok(vec![PAYLOAD; 2]);
        }
        "eval" => {
            c.extend([W::LocalGet(0), W::LocalGet(1)]);
            if m.desc.contains("Bindings;") {
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(2),
                    W::Call(
                        l.virtual_call(
                            class,
                            &MethodRef {
                                class: AbstractScriptEngine.name().into(),
                                name: "getScriptContext".into(),
                                descriptor: DERIVE.into(),
                            },
                            false,
                        )?
                        .0,
                    ),
                ])
            } else {
                field(class, 0, 0, c)
            }
            c.push(call(
                ENGINE,
                "eval",
                if m.desc.starts_with("(Ljava/io/Reader;") {
                    "(Ljava/io/Reader;Ljavax/script/ScriptContext;)Ljava/lang/Object;"
                } else {
                    "(Ljava/lang/String;Ljavax/script/ScriptContext;)Ljava/lang/Object;"
                },
                l,
            )?)
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

pub(super) fn exception<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FILE: u32 = exceptions::THROWABLE_FIELDS.len() as u32;
    match m.name {
        "<init>" => {
            if m.desc == "(Ljava/lang/Exception;)V" {
                set(class, exceptions::CAUSE_FIELD, 1, c);
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    call(Builtin::Object, "toString", "()Ljava/lang/String;", l)?,
                    store(class, exceptions::DETAIL_FIELD),
                    W::End,
                ])
            } else {
                set(class, exceptions::DETAIL_FIELD, 1, c)
            }
            if m.desc.contains(";I") {
                set(class, FILE, 2, c)
            }
            for (slot, param, exists) in [
                (FILE + 1, 3, m.desc.contains(";I")),
                (FILE + 2, 4, m.desc.contains("II")),
            ] {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    if exists {
                        W::LocalGet(param)
                    } else {
                        W::I32Const(-1)
                    },
                    store(class, slot),
                ])
            }
        }
        "getFileName" => field(class, FILE, 0, c),
        "getLineNumber" => field(class, FILE + 1, 0, c),
        "getColumnNumber" => field(class, FILE + 2, 0, c),
        "getMessage" => {
            field(class, exceptions::DETAIL_FIELD, 0, c);
            c.push(W::LocalSet(1));
            field(class, FILE, 0, c);
            c.extend([
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Call(concat::word(" in ", l)),
            ]);
            field(class, FILE, 0, c);
            c.extend([W::Call(l.concatenate_strings(3)), W::LocalSet(1)]);
            for (slot, label) in [
                (FILE + 1, " at line number "),
                (FILE + 2, " at column number "),
            ] {
                field(class, slot, 0, c);
                c.extend([
                    W::I32Const(-1),
                    W::I32Ne,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(concat::word(label, l)),
                ]);
                field(class, slot, 0, c);
                c.extend([
                    W::Call(static_call(
                        class,
                        Builtin::String,
                        "valueOf",
                        "(I)Ljava/lang/String;",
                        l,
                    )?),
                    W::Call(l.concatenate_strings(3)),
                    W::LocalSet(1),
                    W::End,
                ]);
            }
            c.extend([W::End, W::LocalGet(1)]);
            return Ok(vec![PAYLOAD]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
