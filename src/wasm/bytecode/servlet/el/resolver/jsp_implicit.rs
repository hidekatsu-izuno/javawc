//! Public JSP implicit objects reuse the generated page's live scope views.
use super::*;
use crate::wasm::bytecode::servlet::tag_context::page_el::{IMPLICIT, implicit_value};

pub(super) fn emit<R: Read + Seek>(
    _class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if name == "getCommonPropertyType" {
        c.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            mirror(Builtin::String, l),
            W::Else,
            W::RefNull(NULL_REF),
            W::End,
        ]);
        return Ok(vec![]);
    }

    nonnull(1, l, c);
    let read = name == "getValue";
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?;
    let resolved = virtual_call(CONTEXT, "setPropertyResolved", "(Z)V", l)?;
    let cache = l.classes.load_builtin(Builtin::Servlet(PageResolver));
    let views = read && l.classes.load("javawc/pages/RequestScope").is_ok();
    if read {
        let context = virtual_call(
            CONTEXT,
            "getContext",
            "(Ljava/lang/Class;)Ljava/lang/Object;",
            l,
        )?;
        c.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
            W::LocalGet(1),
            mirror(Builtin::Servlet(JspContext), l),
            W::Call(context),
        ]);
        let page = l.classes.load_builtin(Builtin::Servlet(PageContext));
        l.checked_cast(page, 4, c);
        c.push(W::LocalSet(4));
        if views {
            c.extend([
                W::LocalGet(1),
                W::Call(l.class_mirror(cache).1),
                W::Call(context),
                W::LocalSet(5),
            ]);
        }
    }
    for (field, (key, _)) in IMPLICIT.into_iter().enumerate() {
        if read && field == 1 {
            // Resolving pageContext itself may return null. The remaining
            // names require a page even to look up the implicit object cache.
            nonnull(4, l, c);
        }
        c.extend([W::Call(word(key, l)), W::LocalGet(3), W::Call(equals)]);
        // The JSP 4.0 API applies the null-base check to the first two
        // names in its metadata and write operations.
        if !read && field < 2 {
            c.extend([W::LocalGet(2), W::RefIsNull, W::I32And]);
        }
        c.push(W::If(BlockType::Empty));
        if name != "setValue" {
            c.extend([W::LocalGet(1), W::I32Const(1), W::Call(resolved)]);
        }
        match name {
            "setValue" => c.extend(exceptions::throw_new(
                l.exception(Builtin::Servlet(ElPropertyNotWritableException)),
            )),
            "isReadOnly" => c.push(W::I32Const(1)),
            "getType" => c.push(W::RefNull(NULL_REF)),
            _ if key == "pageContext" => c.push(W::LocalGet(4)),
            _ if views => {
                nonnull(5, l, c);
                implicit_value(cache, field, 5, 6, l, c)?;
            }
            _ => c.push(W::RefNull(NULL_REF)),
        }
        c.extend([W::Return, W::End]);
    }
    fallback(name, c);
    Ok(if read { vec![PAYLOAD; 4] } else { vec![] })
}
