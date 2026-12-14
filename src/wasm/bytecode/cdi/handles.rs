//! Lazy CDI Instance handles and destruction of individual provider results.
use super::super::{instant::static_call, link::NULL_REF};
use super::*;

const BEAN_DESTROY: &str =
    "(Ljava/lang/Object;Ljakarta/enterprise/context/spi/CreationalContext;)V";
pub(super) const BEAN_API: &[(&str, &str)] = &[
    ("get", GET),
    ("getBeanClass", "()Ljava/lang/Class;"),
    ("getScope", "()Ljava/lang/Class;"),
    ("getName", "()Ljava/lang/String;"),
    ("isAlternative", "()Z"),
    ("getInjectionPoints", "()Ljava/util/Set;"),
    ("getTypes", "()Ljava/util/Set;"),
    ("getQualifiers", "()Ljava/util/Set;"),
    ("getStereotypes", "()Ljava/util/Set;"),
    (
        "create",
        "(Ljakarta/enterprise/context/spi/CreationalContext;)Ljava/lang/Object;",
    ),
    ("destroy", BEAN_DESTROY),
];

pub(super) fn stream<R: Read + Seek>(
    name: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(W::LocalGet(0));
    if name == "handlesStream" {
        c.push(W::Call(virtual_call(
            B(Instance),
            "handles",
            "()Ljava/lang/Iterable;",
            l,
        )?));
    }
    c.extend([
        W::Call(virtual_call(
            Builtin::by_name("java/lang/Iterable").unwrap(),
            "spliterator",
            "()Ljava/util/Spliterator;",
            l,
        )?),
        W::I32Const(0),
        W::Call(static_call(
            class,
            Builtin::by_name("java/util/stream/StreamSupport").unwrap(),
            "stream",
            "(Ljava/util/Spliterator;Z)Ljava/util/stream/Stream;",
            l,
        )?),
    ]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    owner: Class,
    n: &str,
    id: u32,
    array: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let set = |field_index| W::StructSet {
        struct_type_index: id,
        field_index,
    };
    let contextual = B(Contextual);
    match (owner, n) {
        (View, "handles") => {
            field(id, 0, 0, c);
            field(id, 1, 0, c);
            c.push(W::StructNew(l.builtin_instance(B(HandleView))));
        }
        (View, "destroy") => {
            nonnull(1, l, c);
            c.extend([W::LocalGet(1), W::Call(l.destroy_client())]);
            c.extend([W::Block(E), W::Loop(E), W::LocalGet(2)]);
            field(id, 1, 0, c);
            c.extend([W::I32GeU, W::BrIf(1)]);
            field(id, 0, 0, c);
            c.extend([
                cast(array),
                W::LocalGet(2),
                W::ArrayGet(array),
                cast(array),
                W::I32Const(0),
                W::ArrayGet(array),
                W::LocalGet(1),
                W::RefNull(NULL_REF),
                W::Call(virtual_call(contextual, "destroy", BEAN_DESTROY, l)?),
                W::LocalGet(2),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(2),
                W::Br(0),
                W::End,
                W::End,
            ]);
            return Ok(vec![I]);
        }
        (BeanDescriptor, "getBeanClass") => field(id, 2, 0, c),
        (BeanDescriptor, "getScope") => field(id, 3, 0, c),
        (BeanDescriptor, "getName") => field(id, 4, 0, c),
        (BeanDescriptor, "isAlternative") => field(id, 5, 0, c),
        (BeanDescriptor, "getInjectionPoints") => {
            // Cache the immutable set on its owning descriptor. Each point refers
            // back to that descriptor, so the set cannot be shared across views.
            field(id, 10, 0, c);
            c.extend([
                W::RefIsNull,
                W::If(E),
                W::LocalGet(0),
                cast(id),
                W::LocalGet(0),
            ]);
            field(id, 9, 0, c);
            c.push(W::Call(l.injection_points()));
            super::points::set(id, l, c)?;
            c.extend([set(10), W::End]);
            field(id, 10, 0, c);
        }
        (BeanDescriptor, "getTypes" | "getQualifiers" | "getStereotypes") => {
            let index = match n {
                "getTypes" => 6,
                "getQualifiers" => 7,
                _ => 8,
            };
            field(id, index, 0, c);
            super::points::set(id, l, c)?;
        }
        (BeanDescriptor, "get" | "create") => {
            field(id, 0, 0, c);
            field(id, 1, 0, c);
            c.push(W::Call(virtual_call(
                Builtin::by_name("java/util/function/Function").unwrap(),
                "apply",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?));
        }
        (BeanDescriptor, "destroy") => {
            field(id, 1, 0, c);
            unlink(array, l.dependents()?.release, c);
            return Ok(vec![PAYLOAD; 4]);
        }
        (LazyHandle, "getBean") => field(id, 0, 0, c),
        (LazyHandle, "get") => {
            // 0 = unresolved, 1 = resolved (including null), 2 = destroyed.
            field(id, 2, 0, c);
            c.extend([W::I32Const(2), W::I32Eq, W::If(E)]);
            throw(Builtin::IllegalStateException, l, c);
            c.push(W::End);
            field(id, 2, 0, c);
            c.extend([W::I32Eqz, W::If(E), W::LocalGet(0), cast(id)]);
            field(id, 0, 0, c);
            c.extend([
                W::Call(virtual_call(
                    Builtin::by_name(PROVIDER).unwrap(),
                    "get",
                    GET,
                    l,
                )?),
                set(1),
                W::LocalGet(0),
                cast(id),
                W::I32Const(1),
                set(2),
                W::End,
            ]);
            field(id, 1, 0, c);
        }
        (LazyHandle, "close" | "destroy") => {
            field(id, 2, 0, c);
            c.extend([
                W::I32Const(1),
                W::I32Eq,
                W::If(E),
                W::LocalGet(0),
                cast(id),
                W::I32Const(2),
                set(2),
            ]);
            field(id, 1, 0, c);
            c.push(W::Call(l.destroy_client()));
            field(id, 0, 0, c);
            field(id, 1, 0, c);
            c.extend([
                W::LocalGet(0),
                cast(id),
                W::RefNull(NULL_REF),
                set(1),
                W::RefNull(NULL_REF),
                W::Call(virtual_call(contextual, "destroy", BEAN_DESTROY, l)?),
                W::End,
            ]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

// Remove the matching record before callbacks. Pass an isolated one-element
// queue through the same callback and nested-dependent release path as shutdown.
fn unlink(array: u32, release: u32, c: &mut Vec<W<'static>>) {
    const QUEUE: u32 = 3;
    const CURRENT: u32 = 4;
    const PREV: u32 = 5;
    const NEXT: u32 = 6;
    let at = |local, index| [W::LocalGet(local), cast(array), W::I32Const(index)];
    c.push(W::LocalSet(QUEUE));
    c.extend(at(QUEUE, 0));
    c.extend([
        W::ArrayGet(array),
        W::LocalSet(CURRENT),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(CURRENT),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    c.extend(at(CURRENT, 3));
    c.extend([W::ArrayGet(array), W::LocalSet(NEXT)]);
    c.extend(at(CURRENT, 1));
    c.extend([
        W::ArrayGet(array),
        W::LocalGet(1),
        W::RefEq,
        W::I32Eqz,
        W::If(E),
        W::LocalGet(CURRENT),
        W::LocalSet(PREV),
        W::LocalGet(NEXT),
        W::LocalSet(CURRENT),
        W::Br(1),
        W::End,
    ]);
    c.extend([W::LocalGet(PREV), W::RefIsNull, W::If(E)]);
    c.extend(at(QUEUE, 0));
    c.extend([W::LocalGet(NEXT), W::ArraySet(array), W::Else]);
    c.extend(at(PREV, 3));
    c.extend([
        W::LocalGet(NEXT),
        W::ArraySet(array),
        W::End,
        W::LocalGet(NEXT),
        W::RefIsNull,
        W::If(E),
    ]);
    c.extend(at(QUEUE, 1));
    // A non-null tail marker tells the provider it is already registered.
    c.extend([
        W::LocalGet(PREV),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::I32Const(0),
        W::RefI31,
        W::Else,
        W::LocalGet(PREV),
        W::End,
        W::ArraySet(array),
        W::End,
    ]);
    c.extend(at(CURRENT, 3));
    c.extend([
        W::RefNull(NULL_REF),
        W::ArraySet(array),
        W::LocalGet(CURRENT),
        W::LocalGet(CURRENT),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 2,
        },
        W::Call(release),
        W::End,
        W::End,
    ]);
}
