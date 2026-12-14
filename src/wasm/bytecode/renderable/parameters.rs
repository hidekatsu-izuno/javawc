use super::*;

fn setter<Rd: Read + Seek>(slot: u32, l: &mut Linker<Rd>) -> Result<W<'static>> {
    let method = if slot == 0 {
        "setSources"
    } else {
        "setParameters"
    };
    call(B(Parameters), method, "(Ljava/util/Vector;)V", l)
}

pub(super) fn emit<Rd: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<Rd>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let Method(_, name, desc) = m;
    let slot = u32::from(!name.contains("Source"));
    match name {
        "<init>" => {
            let args = desc.matches(';').count() as u32;
            // Both fields are initialized before a subclass setter can observe them.
            for i in 0..2 {
                vector(class, args + 1, l, c)?;
                assign(class, i, args + 1, c)
            }
            for i in 0..args {
                c.extend([W::LocalGet(0), W::LocalGet(i + 1), setter(i, l)?])
            }
            return Ok(vec![R]);
        }
        "clone" | "shallowClone" => {
            c.extend([W::LocalGet(0), W::Call(l.object_clone()), W::LocalSet(1)]);
            if name == "clone" {
                for i in 0..2 {
                    field(class, i, 0, c);
                    c.extend([W::RefIsNull, W::I32Eqz, W::If(EMPTY), W::LocalGet(1)]);
                    field(class, i, 0, c);
                    c.extend([call(V, "clone", OBJ, l)?, setter(i, l)?, W::End])
                }
            }
            c.push(W::LocalGet(1));
            return Ok(vec![R]);
        }
        "getParameters" | "getSources" => field(class, slot, 0, c),
        "setParameters" | "setSources" => assign(class, slot, 1, c),
        "removeParameters" | "removeSources" => {
            vector(class, 1, l, c)?;
            assign(class, slot, 1, c);
            return Ok(vec![R]);
        }
        "getNumParameters" | "getNumSources" => {
            field(class, slot, 0, c);
            c.push(call(V, "size", "()I", l)?)
        }
        "getParamClasses" => return classes(l, c),
        "addSource" | "setSource" | "add" | "set" => {
            let indexed = name.starts_with("set");
            if indexed {
                field(class, slot, 0, c);
                c.extend([
                    call(V, "size", "()I", l)?,
                    W::LocalGet(2),
                    W::I32Const(1),
                    W::I32Add,
                    W::I32LtS,
                    W::If(EMPTY),
                ]);
                field(class, slot, 0, c);
                c.extend([
                    W::LocalGet(2),
                    W::I32Const(1),
                    W::I32Add,
                    call(V, "setSize", "(I)V", l)?,
                    W::End,
                ])
            }
            field(class, slot, 0, c);
            c.push(W::LocalGet(1));
            if let Some(p) = Primitive::of(desc.as_bytes()[1]) {
                let descriptor = format!("({})L{};", p.descriptor(), p.wrapper());
                c.push(W::Call(static_call(
                    class,
                    Builtin::Wrapper(p),
                    "valueOf",
                    &descriptor,
                    l,
                )?))
            }
            if indexed {
                c.extend([
                    W::LocalGet(2),
                    call(V, "setElementAt", "(Ljava/lang/Object;I)V", l)?,
                ])
            } else {
                c.push(call(V, "addElement", ADD, l)?)
            }
            c.push(W::LocalGet(0));
        }
        _ => {
            field(class, slot, 0, c);
            c.extend([W::LocalGet(1), call(V, "elementAt", ELEMENT, l)?]);
            if let Some(p) = Primitive::of(desc.as_bytes()[3]) {
                let wrapper = Builtin::Wrapper(p);
                let target = l.classes.load_builtin(wrapper);
                l.checked_cast(target, 2, c);
                nonnull(2, l, c);
                c.push(call(
                    wrapper,
                    &format!("{}Value", p.name()),
                    &format!("(){}", p.descriptor()),
                    l,
                )?);
            } else if name == "getRenderedSource" || name == "getRenderableSource" {
                let target = l.classes.load_builtin(if name == "getRenderedSource" {
                    RENDERED
                } else {
                    B(Image)
                });
                l.checked_cast(target, 2, c)
            }
            return Ok(vec![R]);
        }
    }
    Ok(vec![])
}

fn classes<Rd: Read + Seek>(l: &mut Linker<Rd>, c: &mut Code) -> Result<Vec<ValType>> {
    let array = l.classes.load("[Ljava/lang/Class;")?;
    c.extend([
        W::LocalGet(0),
        call(B(Parameters), "getNumParameters", "()I", l)?,
        W::LocalTee(1),
        W::ArrayNewDefault(array),
        W::LocalSet(2),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(3),
        W::LocalGet(1),
        W::I32GeU,
        W::BrIf(1),
    ]);
    c.extend([
        W::LocalGet(0),
        W::LocalGet(3),
        call(B(Parameters), "getObjectParameter", ELEMENT, l)?,
        W::LocalSet(4),
    ]);
    nonnull(4, l, c);
    c.extend([
        W::LocalGet(2),
        cast(array),
        W::LocalGet(3),
        W::Block(BlockType::Result(R)),
    ]);
    // ParameterBlock has no boolean overload. A Boolean supplied as Object retains its class.
    for p in Primitive::VALUES
        .into_iter()
        .filter(|&p| p != Primitive::Boolean)
    {
        let ty = l.classes.load_builtin(Builtin::Wrapper(p));
        c.push(W::LocalGet(4));
        l.type_test(ty, c);
        c.extend([
            W::If(EMPTY),
            W::Call(l.primitive_mirror(p).1),
            W::Br(1),
            W::End,
        ])
    }
    c.extend([
        W::LocalGet(4),
        call(Builtin::Object, "getClass", "()Ljava/lang/Class;", l)?,
        W::End,
        W::ArraySet(array),
    ]);
    next(3, c);
    c.push(W::LocalGet(2));
    Ok(vec![I, R, I, R])
}
