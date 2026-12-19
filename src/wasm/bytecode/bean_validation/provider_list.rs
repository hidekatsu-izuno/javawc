//! Cache each resolver's provider instances in discovery order. Only publish
//! the list after iteration succeeds so a failed load cannot leave a partial list.
use super::*;
use crate::wasm::bytecode::services;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    const ITER: u32 = 1;
    const LIST: u32 = 2;

    field(class, 0, 0, c);
    c.extend([W::RefIsNull, W::If(EMPTY)]);
    let declared = l.classes.declares_service(B(Provider));
    if declared {
        let service = l.classes.load_builtin(B(Provider));
        services::module_loader(service, ITER, l, c);
        c.extend([
            W::Call(virtual_call(
                Builtin::Services(services::Class::Loader),
                "iterator",
                "()Ljava/util/Iterator;",
                l,
            )?),
            W::LocalSet(ITER),
        ]);
        custom::metadata::collection(J(C::ArrayList), LIST, l, c)?;
        c.extend([
            W::Block(EMPTY),
            W::Loop(EMPTY),
            W::LocalGet(ITER),
            W::Call(virtual_call(J(C::Iterator), "hasNext", "()Z", l)?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(LIST),
            W::LocalGet(ITER),
            W::Call(virtual_call(J(C::Iterator), "next", OBJECT, l)?),
            W::Call(virtual_call(J(C::List), "add", "(Ljava/lang/Object;)Z", l)?),
            W::Drop,
            W::Br(0),
            W::End,
            W::End,
            // A service descriptor may be empty or contain only comments.
            W::LocalGet(LIST),
            W::Call(virtual_call(J(C::List), "isEmpty", "()Z", l)?),
            W::I32Eqz,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(LIST),
            W::Call(static_call(
                class,
                J(C::Collections),
                "unmodifiableList",
                "(Ljava/util/List;)Ljava/util/List;",
                l,
            )?),
            W::Else,
        ]);
    }
    c.extend([
        W::StructNewDefault(l.builtin_instance(B(BuiltinProvider))),
        W::Call(static_call(
            class,
            J(C::Collections),
            "singletonList",
            "(Ljava/lang/Object;)Ljava/util/List;",
            l,
        )?),
    ]);
    if declared {
        c.push(W::End);
    }
    c.extend([
        W::LocalSet(1),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::StructSet {
            struct_type_index: class,
            field_index: 0,
        },
        W::End,
    ]);
    field(class, 0, 0, c);
    Ok(vec![PAYLOAD; if declared { 2 } else { 1 }])
}
