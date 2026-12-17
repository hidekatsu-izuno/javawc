//! Optional is a transparent read-only base. Delegate non-null properties
//! back to the active resolver chain, including application resolvers.
use super::*;

pub(super) fn emit<R: Read + Seek>(
    decl: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let name = decl.name.as_str();
    let common = name == "getCommonPropertyType";
    if !common {
        nonnull(1, l, c);
    }
    let ty = l
        .classes
        .load_builtin(Builtin::by_name("java/util/Optional").unwrap());
    c.extend([
        W::LocalGet(2),
        W::RefTestNonNull(HeapType::Concrete(ty)),
        W::If(BlockType::Empty),
    ]);
    let mut locals = vec![];
    match name {
        "getCommonPropertyType" => c.extend([mirror(Builtin::Object, l), W::Return]),
        "setValue" => exceptions::throw_new_with_message(
            l.exception(Builtin::Servlet(ElPropertyNotWritableException)),
            W::Call(word(
                "ELResolver not writable for type [java.util.Optional]",
                l,
            )),
            c,
        ),
        "convertToType" => {
            locals.push(PAYLOAD);
            c.extend(get(ty, 0, 2));
            c.extend([
                W::LocalTee(4),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(3),
                W::LocalGet(4),
                W::Call(virtual_call(
                    Builtin::Class,
                    "isInstance",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?),
                W::If(BlockType::Empty),
            ]);
            accept(l, c)?;
            c.extend([W::End, W::End]);
            exceptions::open_catch(c);
            c.extend([
                W::LocalGet(1),
                W::LocalGet(4),
                W::LocalGet(3),
                W::Call(virtual_call(
                    CONTEXT,
                    "convertToType",
                    "(Ljava/lang/Object;Ljava/lang/Class;)Ljava/lang/Object;",
                    l,
                )?),
                W::LocalSet(4),
            ]);
            accept(l, c)?;
            exceptions::close_catch(c);
            rethrow_unless(4, Builtin::Servlet(ElException), l, c);
        }
        _ => {
            if name == "invoke" {
                c.extend([W::LocalGet(3), W::RefIsNull, W::BrIf(0)]);
            }
            c.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(3),
                W::Call(virtual_call(
                    CONTEXT,
                    "setPropertyResolved",
                    "(Ljava/lang/Object;Ljava/lang/Object;)V",
                    l,
                )?),
            ]);
            match name {
                "isReadOnly" => c.extend([W::I32Const(1), W::Return]),
                "getType" => (),
                "invoke" | "getValue" => {
                    // Optional's single immutable payload is null for empty.
                    c.extend(get(ty, 0, 2));
                    c.extend([W::LocalTee(2), W::RefIsNull, W::BrIf(0)]);
                    if name == "getValue" {
                        c.extend([
                            W::LocalGet(3),
                            W::RefIsNull,
                            W::If(BlockType::Empty),
                            W::LocalGet(2),
                            W::Return,
                            W::End,
                        ]);
                    }
                    c.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            CONTEXT,
                            "getELResolver",
                            "()Ljakarta/el/ELResolver;",
                            l,
                        )?),
                        W::LocalGet(1),
                        W::LocalGet(2),
                        W::LocalGet(3),
                    ]);
                    if name == "invoke" {
                        c.extend([W::LocalGet(4), W::LocalGet(5)]);
                    }
                    c.extend([
                        W::Call(virtual_call(
                            Builtin::Servlet(ElResolver),
                            name,
                            &decl.descriptor,
                            l,
                        )?),
                        W::Return,
                    ]);
                }
                _ => unreachable!(),
            }
        }
    }
    c.push(W::End);
    fallback(name, c);
    Ok(locals)
}

fn accept<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(1),
        W::I32Const(1),
        W::Call(virtual_call(CONTEXT, "setPropertyResolved", "(Z)V", l)?),
        W::LocalGet(4),
        W::Return,
    ]);
    Ok(())
}
