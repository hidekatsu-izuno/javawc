//! Carry the selected view with an individual lazy factory invocation. Parent
//! and child selections share their destruction queue, never their metadata.
use super::*;
use crate::wasm::bytecode::{
    cdi::Class as C,
    documents::{field, virtual_call},
};

pub(in crate::wasm::bytecode) fn invocation<R: Read + Seek>(l: &mut Linker<R>) -> u32 {
    *l.bean_discovery.lookup_invocation.get_or_insert_with(|| {
        l.classes
            .define_hidden(OBJECT, "CdiLookup", vec![], &[Value::Ref(OBJECT); 2])
    })
}

pub(super) fn restore_queue<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let wrapper = invocation(l);
    c.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(wrapper)),
        W::If(BlockType::Empty),
    ]);
    field(wrapper, 0, 1, c);
    c.extend([W::LocalSet(1), W::End]);
}

pub(in crate::wasm::bytecode) fn body<R: Read + Seek>(
    point: bool,
    l: &mut Linker<R>,
) -> Result<Body> {
    let wrapper = invocation(l);
    let mut c = vec![];
    if !point {
        // The first two descriptor fields are the factory and its queue.
        // Allocate an invocation only for factories that read InjectionPoint.
        let bean = l.builtin_instance(Builtin::Cdi(C::BeanDescriptor));
        crate::wasm::bytecode::cdi::manager::contexts::custom_reference(0, l, &mut c)?;
        field(bean, 0, 0, &mut c);
        field(bean, 16, 0, &mut c);
        c.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
        field(bean, 1, 0, &mut c);
        c.push(W::Else);
        field(bean, 1, 0, &mut c);
        c.extend([
            W::LocalGet(1),
            W::StructNew(wrapper),
            W::End,
            W::Call(virtual_call(
                Builtin::by_name("java/util/function/Function").unwrap(),
                "apply",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            W::End,
        ]);
        return Ok(Body::new([], c));
    }
    // A direct manager invocation carries a copied point. A lazy invocation
    // carries a view with its source point and the current selection.
    let site = l.builtin_instance(Builtin::Cdi(C::Point));
    let view = l.builtin_instance(Builtin::Cdi(C::View));
    c.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(wrapper)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    field(wrapper, 1, 1, &mut c);
    c.extend([
        W::LocalTee(1),
        W::RefTestNonNull(HeapType::Concrete(site)),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    field(view, 5, 1, &mut c);
    c.extend([
        W::LocalTee(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        // BeanManager.createInstance has no annotated declaration. It
        // still exposes the selected type and the explicit qualifiers.
        W::RefNull(NULL_REF),
    ]);
    field(view, 4, 1, &mut c);
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(l.class_mirror(OBJECT).1),
        W::Else,
    ]);
    field(view, 4, 1, &mut c);
    c.extend([W::End, W::RefNull(NULL_REF), W::RefNull(NULL_REF)]);
    field(view, 3, 1, &mut c);
    c.extend([
        W::I32Const(0),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(site),
        W::Return,
        W::End,
        W::End,
    ]);
    // A view may outlive any individual get(). Copy its metadata instead
    // of modifying the source shared by parent and sibling selections.
    field(site, 0, 0, &mut c);
    field(view, 4, 1, &mut c);
    c.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
    field(site, 1, 0, &mut c);
    c.push(W::Else);
    field(view, 4, 1, &mut c);
    c.push(W::End);
    field(site, 2, 0, &mut c);
    field(site, 3, 0, &mut c);
    field(view, 3, 1, &mut c);
    for index in 5..=7 {
        field(site, index, 0, &mut c);
    }
    c.extend([W::StructNew(site), W::End]);
    Ok(Body::new([], c))
}
