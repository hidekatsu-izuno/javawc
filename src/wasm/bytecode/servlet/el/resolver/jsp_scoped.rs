//! ScopedAttributeELResolver looks up the page from each caller's ELContext.
use super::*;

const JSP: Builtin = Builtin::Servlet(JspContext);

pub(super) fn emit<R: Read + Seek>(
    _class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if name != "getCommonPropertyType" {
        nonnull(1, l, c);
    }
    c.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
    // Only successful reads resolve the property. A write always claims a
    // top-level property, even when its key isn't a String.
    if matches!(name, "setValue" | "getType" | "isReadOnly") {
        resolve(l, c)?;
    }
    match name {
        "getCommonPropertyType" => c.extend([mirror(Builtin::String, l), W::Return]),
        "getType" => c.extend([mirror(Builtin::Object, l), W::Return]),
        "isReadOnly" => (),
        "getValue" | "setValue" => {
            let page = l.classes.load_builtin(Builtin::Servlet(PageContext));
            c.extend([
                W::LocalGet(3),
                W::RefTestNonNull(HeapType::Concrete(l.runtime_string())),
                W::If(BlockType::Empty),
                W::LocalGet(1),
                mirror(JSP, l),
                W::Call(virtual_call(
                    CONTEXT,
                    "getContext",
                    "(Ljava/lang/Class;)Ljava/lang/Object;",
                    l,
                )?),
            ]);
            // The null base slot is free for the PageContext and then the result.
            l.checked_cast(page, 2, c);
            c.push(W::LocalSet(2));
            nonnull(2, l, c);
            if name == "getValue" {
                c.extend([
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(virtual_call(
                        JSP,
                        "findAttribute",
                        "(Ljava/lang/String;)Ljava/lang/Object;",
                        l,
                    )?),
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                resolve(l, c)?;
                c.extend([W::LocalGet(2), W::Return, W::End]);
            } else {
                write(l, c)?;
            }
            c.push(W::End);
        }
        _ => unreachable!(),
    }
    c.push(W::End);
    fallback(name, c);
    Ok(vec![])
}

fn resolve<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(1),
        W::I32Const(1),
        W::Call(virtual_call(CONTEXT, "setPropertyResolved", "(Z)V", l)?),
    ]);
    Ok(())
}

fn write<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let get = virtual_call(
        JSP,
        "getAttribute",
        "(Ljava/lang/String;I)Ljava/lang/Object;",
        l,
    )?;
    let set = virtual_call(
        JSP,
        "setAttribute",
        "(Ljava/lang/String;Ljava/lang/Object;I)V",
        l,
    )?;
    // The JSP 4 API probes request, session and application in order.
    // Page scope is the default, even when a page attribute shadows another.
    for scope in [2, 3, 4, 1] {
        if scope != 1 {
            c.extend([
                W::LocalGet(2),
                W::LocalGet(3),
                W::I32Const(scope),
                W::Call(get),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
        }
        c.extend([
            W::LocalGet(2),
            W::LocalGet(3),
            W::LocalGet(4),
            W::I32Const(scope),
            W::Call(set),
            W::Return,
        ]);
        if scope != 1 {
            c.push(W::End);
        }
    }
    Ok(())
}
