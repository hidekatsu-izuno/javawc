//! Resolve top-level names through the application's BeanNameResolver.
use super::*;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if name == "getCommonPropertyType" {
        c.push(mirror(Builtin::String, l));
        return Ok(vec![]);
    }
    nonnull(1, l, c);
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(3),
        W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(Builtin::String))),
        W::I32Eqz,
        W::BrIf(0),
    ]);
    let bean = Builtin::Servlet(ElBeanNameResolver);
    let call = |method: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>| -> Result<()> {
        c.extend(get(class, 0, 0));
        c.push(W::LocalGet(3));
        let descriptor = match method {
            "getBean" => "(Ljava/lang/String;)Ljava/lang/Object;",
            "setBeanValue" => {
                c.push(W::LocalGet(4));
                "(Ljava/lang/String;Ljava/lang/Object;)V"
            }
            _ => "(Ljava/lang/String;)Z",
        };
        c.push(W::Call(virtual_call(bean, method, descriptor, l)?));
        Ok(())
    };
    call("isNameResolved", l, c)?;
    c.push(W::I32Eqz);
    if name == "setValue" {
        // Creation is consulted only for an unresolved name. A failed
        // setter must leave the context's resolved flag untouched.
        c.push(W::If(BlockType::Empty));
        call("canCreateBean", l, c)?;
        c.extend([W::I32Eqz, W::BrIf(1), W::End]);
        call("setBeanValue", l, c)?;
    } else {
        c.push(W::BrIf(0));
    }
    c.push(W::LocalGet(1));
    if matches!(name, "getValue" | "setValue") {
        c.extend([
            W::LocalGet(2),
            W::LocalGet(3),
            W::Call(virtual_call(
                CONTEXT,
                "setPropertyResolved",
                "(Ljava/lang/Object;Ljava/lang/Object;)V",
                l,
            )?),
        ]);
        if name == "getValue" {
            call("getBean", l, c)?;
        }
    } else {
        c.extend([
            W::I32Const(1),
            W::Call(virtual_call(CONTEXT, "setPropertyResolved", "(Z)V", l)?),
        ]);
        call("isReadOnly", l, c)?;
        if name == "getType" {
            c.push(W::BrIf(0));
            call("getBean", l, c)?;
            c.push(W::Call(virtual_call(
                Builtin::Object,
                "getClass",
                "()Ljava/lang/Class;",
                l,
            )?));
        }
    }
    c.extend([W::Return, W::End]);
    fallback(name, c);
    Ok(vec![])
}
