use super::*;
const LIST: &str = "()Ljava/util/List;";
const ITER: &str = "()Ljava/util/Iterator;";
const TEXT: &str = "()Ljava/lang/String;";

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match m.name {
        "<init>" => return discover(m.desc != "()V", class, l, c),
        "getBindings" => field(class, 0, 0, c),
        "setBindings" => {
            c.extend([W::LocalGet(1), W::RefIsNull]);
            fail(BAD, l, c);
            set(class, 0, 1, c)
        }
        "get" | "put" => {
            field(class, 0, 0, c);
            c.push(W::LocalGet(1));
            if m.name == "put" {
                c.extend([W::LocalGet(2), call(map(), "put", PUT, l)?, W::Drop])
            } else {
                c.push(call(map(), "get", LOOKUP, l)?)
            }
        }
        "getEngineFactories" => {
            field(class, 1, 0, c);
            c.push(immutable(class, l)?)
        }
        n => {
            let (slot, selector) = if n.ends_with("Name") {
                (2, "getNames")
            } else if n.ends_with("Extension") {
                (3, "getExtensions")
            } else {
                (4, "getMimeTypes")
            };
            nonnull(1, l, c);
            field(class, slot, 0, c);
            c.push(W::LocalGet(1));
            if n.starts_with("register") {
                nonnull(2, l, c);
                c.extend([W::LocalGet(2), call(map(), "put", PUT, l)?, W::Drop])
            } else {
                c.extend([call(map(), "get", LOOKUP, l)?, W::LocalSet(2)]);
                field(class, 1, 0, c);
                let list = java("java/util/List");
                let iter = java("java/util/Iterator");
                c.extend([
                    call(list, "iterator", ITER, l)?,
                    W::LocalSet(3),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                ]);
                // Try the explicitly associated factory first. A failed provider must
                // not prevent the next matching provider from serving the request.
                c.push(W::Block(BlockType::Empty));
                exceptions::open_catch(c);
                c.extend([
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    call(iter, "hasNext", "()Z", l)?,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    NIL,
                    W::Return,
                    W::End,
                    W::LocalGet(3),
                    call(iter, "next", "()Ljava/lang/Object;", l)?,
                    W::LocalTee(2),
                    call(FACTORY, selector, LIST, l)?,
                    W::LocalTee(4),
                    W::RefIsNull,
                    W::BrIf(3),
                    W::LocalGet(4),
                    W::LocalGet(1),
                    call(list, "contains", "(Ljava/lang/Object;)Z", l)?,
                    W::I32Eqz,
                    W::BrIf(3),
                    W::End,
                    W::LocalGet(2),
                    call(
                        FACTORY,
                        "getScriptEngine",
                        "()Ljavax/script/ScriptEngine;",
                        l,
                    )?,
                    W::LocalTee(4),
                    W::RefIsNull,
                    W::BrIf(2),
                    W::LocalGet(4),
                ]);
                field(class, 0, 0, c);
                c.extend([
                    W::I32Const(200),
                    call(ENGINE, "setBindings", SET, l)?,
                    W::LocalGet(4),
                    W::Return,
                ]);
                exceptions::close_catch(c);
                c.push(W::LocalTee(4));
                let ex = l.classes.load_builtin(Builtin::Exception);
                l.type_test(ex, c);
                c.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(4),
                    W::Throw(exceptions::TAG),
                    W::End,
                    W::End,
                    NIL,
                    W::LocalSet(2),
                    W::Br(0),
                    W::End,
                    W::End,
                    NIL,
                ]);
                return Ok(vec![PAYLOAD; 3]);
            }
        }
    }
    Ok(vec![])
}

fn discover<R: Read + Seek>(
    explicit: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let list = java("java/util/List");
    let loader = java("java/util/ServiceLoader");
    let iter = java("java/util/Iterator");
    for slot in 0..5 {
        c.extend([W::LocalGet(0), cast(class)]);
        new(
            match slot {
                0 => Builtin::Script(SimpleBindings),
                1 => java("java/util/ArrayList"),
                _ => java("java/util/HashMap"),
            },
            2,
            l,
            c,
        )?;
        c.push(store(class, slot))
    }
    field(class, 1, 0, c);
    let factory = l.classes.load_builtin(FACTORY);
    c.push(W::LocalSet(2));
    let mirror = l.class_mirror(factory).1;
    const LOAD: &str = "(Ljava/lang/Class;)Ljava/util/ServiceLoader;";
    if explicit {
        c.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(mirror),
            W::Call(static_call(class, loader, "loadInstalled", LOAD, l)?),
            W::Else,
            W::Call(mirror),
            W::LocalGet(1),
            W::Call(static_call(
                class,
                loader,
                "load",
                "(Ljava/lang/Class;Ljava/lang/ClassLoader;)Ljava/util/ServiceLoader;",
                l,
            )?),
            W::End,
        ]);
    } else {
        c.extend([
            W::Call(mirror),
            W::Call(static_call(class, loader, "load", LOAD, l)?),
        ]);
    }
    c.extend([
        call(loader, "iterator", ITER, l)?,
        W::LocalSet(3),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        call(iter, "hasNext", "()Z", l)?,
        W::I32Eqz,
        W::BrIf(1),
    ]);
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(3),
        call(iter, "next", "()Ljava/lang/Object;", l)?,
        W::LocalSet(4),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    let config = l
        .classes
        .load_builtin(java("java/util/ServiceConfigurationError"));
    c.push(W::LocalTee(4));
    l.type_test(config, c);
    c.extend([
        W::BrIf(1),
        W::LocalGet(4),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    // Insert by engine name, retaining only the first factory with that name.
    c.extend([
        W::I32Const(0),
        W::LocalSet(5),
        W::LocalGet(4),
        call(FACTORY, "getEngineName", TEXT, l)?,
        W::LocalSet(6),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(5),
        W::LocalGet(2),
        call(list, "size", "()I", l)?,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(2),
        W::LocalGet(5),
        call(list, "get", "(I)Ljava/lang/Object;", l)?,
        call(FACTORY, "getEngineName", TEXT, l)?,
        W::LocalTee(7),
        W::LocalGet(6),
        W::RefEq,
        W::BrIf(2),
        W::LocalGet(7),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(6),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(6),
        W::LocalGet(7),
        call(Builtin::String, "compareTo", "(Ljava/lang/String;)I", l)?,
        W::LocalTee(8),
        W::I32Eqz,
        W::BrIf(3),
        W::LocalGet(8),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(2),
        W::End,
        W::LocalGet(5),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(5),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(2),
        W::LocalGet(5),
        W::LocalGet(4),
        call(list, "add", "(ILjava/lang/Object;)V", l)?,
        W::Br(0),
        W::End,
        W::End,
    ]);
    // Registered and archive providers have priority over the built-in engine.
    c.extend([
        W::LocalGet(2),
        W::StructNewDefault(l.builtin_instance(Builtin::Script(WasmFactory))),
        call(list, "add", "(Ljava/lang/Object;)Z", l)?,
        W::Drop,
    ]);
    let mut locals = vec![PAYLOAD, PAYLOAD, PAYLOAD, INT, PAYLOAD, PAYLOAD, INT];
    if !explicit {
        locals.insert(0, PAYLOAD)
    }
    Ok(locals)
}
