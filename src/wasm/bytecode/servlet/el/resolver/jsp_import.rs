//! JSP imports resolve top-level names. Classes take precedence over
//! static members, and a null field value leaves the name unresolved.
use super::*;
use crate::wasm::bytecode::documents::virtual_call_from;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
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

    const HANDLER: Builtin = Builtin::Servlet(ElImportHandler);
    const RESOLVE: &str = "(Ljava/lang/String;)Ljava/lang/Class;";
    let (el_class, init) =
        collections::constructor(class, Builtin::Servlet(ElClass), "(Ljava/lang/Class;)V", l)?;
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(
            CONTEXT,
            "getImportHandler",
            "()Ljakarta/el/ImportHandler;",
            l,
        )?),
        W::LocalTee(4),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(3),
        W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(Builtin::String))),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(4),
        W::LocalGet(3),
        W::Call(virtual_call(HANDLER, "resolveClass", RESOLVE, l)?),
        W::LocalTee(5),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(3),
        W::Call(virtual_call(HANDLER, "resolveStatic", RESOLVE, l)?),
        W::LocalTee(5),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    // A static import may designate a method. Ignore only the lookup
    // failures specified by JSP; class initialization errors propagate.
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(5),
        W::LocalGet(3),
        W::Call(virtual_call(
            Builtin::Class,
            "getField",
            "(Ljava/lang/String;)Ljava/lang/reflect/Field;",
            l,
        )?),
        W::RefNull(NULL_REF),
        W::Call(virtual_call_from(
            class,
            Builtin::Field,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(4),
        W::Br(2), // completed the static-import arm
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalSet(5));
    for ty in [
        Builtin::IllegalArgumentException,
        Builtin::IllegalAccessException,
        Builtin::NoSuchFieldException,
        Builtin::SecurityException,
    ] {
        c.extend([
            W::LocalGet(5),
            W::RefTestNonNull(HeapType::Concrete(l.builtin_instance(ty))),
            W::BrIf(1),
        ]);
    }
    c.extend([
        W::LocalGet(5),
        W::Throw(exceptions::TAG),
        W::Else,
        W::StructNewDefault(el_class),
        W::LocalTee(4),
        W::LocalGet(5),
        W::Call(init),
        W::End,
        W::LocalGet(4),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(1),
        W::I32Const(1),
        W::Call(virtual_call(CONTEXT, "setPropertyResolved", "(Z)V", l)?),
        W::LocalGet(4),
        W::Return,
        W::End,
        W::RefNull(NULL_REF),
    ]);
    Ok(vec![PAYLOAD; 2])
}
