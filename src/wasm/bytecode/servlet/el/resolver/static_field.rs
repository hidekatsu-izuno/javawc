//! Static properties are exposed only through ELClass. In particular,
// checking the type must not trigger the declaring class's initializer.
use super::*;
use crate::wasm::bytecode::documents::virtual_call_from;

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
    c.push(W::Block(BlockType::Empty));
    for (slot, ty) in [(2, Builtin::Servlet(ElClass)), (3, Builtin::String)] {
        c.extend([
            W::LocalGet(slot),
            W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(ty))),
            W::I32Eqz,
            W::BrIf(0),
        ]);
    }
    let mut locals = Vec::new();
    if name == "invoke" {
        locals = invoke::emit(true, class, l, c)?;
    } else if name == "setValue" {
        exceptions::throw_new_with_message(
            l.exception(Builtin::Servlet(ElPropertyNotWritableException)),
            W::LocalGet(3),
            c,
        );
    } else {
        locals.push(PAYLOAD);
        c.extend([
            W::LocalGet(2),
            W::Call(virtual_call(
                Builtin::Servlet(ElClass),
                "getKlass",
                "()Ljava/lang/Class;",
                l,
            )?),
            W::LocalSet(4),
            W::LocalGet(1),
        ]);
        if name == "getValue" {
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
        } else {
            c.extend([
                W::I32Const(1),
                W::Call(virtual_call(CONTEXT, "setPropertyResolved", "(Z)V", l)?),
            ]);
        }
        if name == "isReadOnly" {
            c.extend([W::I32Const(1), W::Return]);
        } else {
            exceptions::open_catch(c);
            c.extend([
                W::LocalGet(4),
                W::LocalGet(3),
                W::Call(virtual_call(
                    Builtin::Class,
                    "getField",
                    "(Ljava/lang/String;)Ljava/lang/reflect/Field;",
                    l,
                )?),
                W::LocalTee(4),
                W::Call(virtual_call(Builtin::Field, "getModifiers", "()I", l)?),
                W::I32Const(crate::java::classfile::STATIC as i32),
                W::I32And,
                W::If(BlockType::Empty),
            ]);
            if name == "getValue" {
                c.extend([
                    W::LocalGet(4),
                    W::RefNull(NULL_REF),
                    W::Call(virtual_call_from(
                        class,
                        Builtin::Field,
                        "get",
                        "(Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?),
                ]);
            } else {
                c.push(W::RefNull(NULL_REF));
            }
            c.extend([W::Return, W::End]);
            not_found(l, c);
            exceptions::close_catch(c);
            rethrow_unless(4, Builtin::ReflectiveOperationException, l, c);
            not_found(l, c);
        }
    }
    c.push(W::End);
    fallback(name, c);
    Ok(locals)
}

fn not_found<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    exceptions::throw_new_with_message(
        l.exception(Builtin::Servlet(ElPropertyNotFoundException)),
        W::LocalGet(3),
        c,
    );
}
