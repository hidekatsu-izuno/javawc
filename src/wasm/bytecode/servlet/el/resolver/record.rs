//! Record properties use public zero-argument accessors. Reading a field
//! directly would skip custom accessors, including exceptions they throw.
use super::*;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let common = name == "getCommonPropertyType";
    if !common {
        nonnull(1, l, c);
    }
    c.extend([
        W::LocalGet(2),
        W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(Builtin::Record))),
        W::If(BlockType::Empty),
    ]);
    if common {
        c.extend([
            mirror(Builtin::Object, l),
            W::Return,
            W::End,
            W::RefNull(NULL_REF),
        ]);
        return Ok(vec![]);
    }
    let slot = if name == "setValue" { 5 } else { 4 };
    c.extend([
        W::LocalGet(3),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(
            CONTEXT,
            "setPropertyResolved",
            "(Ljava/lang/Object;Ljava/lang/Object;)V",
            l,
        )?),
        W::LocalGet(3),
        W::Call(virtual_call(
            Builtin::Object,
            "toString",
            "()Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(3),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::LocalGet(3),
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/Class;")?,
            array_size: 0,
        },
        W::Call(l.record_method_lookup()?),
        W::LocalSet(slot),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    rethrow_unless(slot, Builtin::NoSuchMethodException, l, c);
    exceptions::throw_new_with_message(
        l.exception(Builtin::Servlet(ElPropertyNotFoundException)),
        W::LocalGet(3),
        c,
    );
    c.push(W::End);
    match name {
        "getType" => (),
        "isReadOnly" => c.extend([W::I32Const(1), W::Return]),
        "setValue" => exceptions::throw_new_with_message(
            l.exception(Builtin::Servlet(ElPropertyNotWritableException)),
            W::LocalGet(3),
            c,
        ),
        "getValue" => {
            exceptions::open_catch(c);
            c.extend([
                W::LocalGet(slot),
                W::LocalGet(2),
                W::ArrayNewFixed {
                    array_type_index: l.classes.load("[Ljava/lang/Object;")?,
                    array_size: 0,
                },
                W::Call(l.invoke_record_method(class)?),
                W::Return,
            ]);
            exceptions::close_catch(c);
            invocation_failure(slot, l, c)?;
        }
        _ => unreachable!(),
    }
    c.push(W::End);
    fallback(name, c);
    Ok(vec![PAYLOAD])
}
