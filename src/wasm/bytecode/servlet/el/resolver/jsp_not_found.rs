//! Last resolver in the JSP chain. Strict mode is keyed by the actual
//! resolver class, so a subclass can have a separate setting.
use super::*;

pub(super) fn emit<R: Read + Seek>(
    _class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if name != "getCommonPropertyType" {
        nonnull(1, l, c);
    }
    if name != "getValue" {
        fallback(name, c);
        return Ok(vec![]);
    }
    let boolean = Builtin::Wrapper(Primitive::Boolean);
    c.extend([
        W::LocalGet(1),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(virtual_call(
            CONTEXT,
            "getContext",
            "(Ljava/lang/Class;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalTee(4),
        W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(boolean))),
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::Call(virtual_call(boolean, "booleanValue", "()Z", l)?),
        W::If(BlockType::Empty),
    ]);
    nonnull(3, l, c);
    exceptions::throw_new_with_detail(
        l.exception(Builtin::Servlet(ElPropertyNotFoundException)),
        [
            W::Call(word("Unknown identifier [", l)),
            W::LocalGet(3),
            W::Call(virtual_call(
                Builtin::Object,
                "toString",
                "()Ljava/lang/String;",
                l,
            )?),
            W::Call(word("]", l)),
            W::Call(l.concatenate_strings(3)),
        ],
        c,
    );
    c.extend([
        W::End,
        W::End,
        W::LocalGet(1),
        W::I32Const(1),
        W::Call(virtual_call(CONTEXT, "setPropertyResolved", "(Z)V", l)?),
        W::RefNull(NULL_REF),
    ]);
    Ok(vec![PAYLOAD])
}
