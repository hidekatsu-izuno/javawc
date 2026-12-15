//! InjectionTarget overrides share the ordinary factory's scope storage.
//! Keep the bean itself in the provider queue for identity-based destroy.
use super::*;
use crate::wasm::bytecode::{
    cdi::{
        self,
        spi::{Class as S, call},
    },
    documents::virtual_call,
};

pub(super) fn slot<R: Read + Seek>(class: u32, l: &mut Linker<R>) -> u32 {
    if let Some(&slot) = l.bean_discovery.target_overrides.get(&class) {
        return slot;
    }
    let slot = l.global(Value::Ref(OBJECT));
    l.bean_discovery.target_overrides.insert(class, slot);
    slot
}

// Local 2 is the produced bean, local 3 holds the context until registration.
// Leave the else arm open for the direct constructor and injection sequence.
pub(super) fn dispatch<R: Read + Seek>(
    class: u32,
    slot: u32,
    original: Vec<u32>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<u32>> {
    let release = virtual_call(
        Builtin::Cdi(cdi::Class::CreationalContext),
        "release",
        "()V",
        l,
    )?;
    c.extend([
        W::GlobalGet(slot),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    c.extend(manager_reference(selection::archive(class, l), l));
    c.extend([
        W::RefNull(NULL_REF),
        call(S::BeanContainer, "createCreationalContext", l)?,
        W::LocalSet(3),
    ]);
    let create = [
        W::GlobalGet(slot),
        W::LocalGet(3),
        call(S::Producer, "produce", l)?,
        W::LocalSet(2),
        W::GlobalGet(slot),
        W::LocalGet(2),
        W::LocalGet(3),
        call(S::InjectionTarget, "inject", l)?,
        W::GlobalGet(slot),
        W::LocalGet(2),
        call(S::InjectionTarget, "postConstruct", l)?,
    ];
    let mut rollback = vec![W::LocalSet(2)];
    preserve_failure([W::LocalGet(3), W::Call(release)], &mut rollback);
    rollback.extend([W::LocalGet(2), W::Throw(TAG)]);
    run_and_catch(create, rollback, c);
    // Releasing the nested context after disposal also releases any dependent
    // parameters created by a wrapper delegating to the original target.
    let context = l.builtin_instance(Builtin::Cdi(cdi::Class::Creation));
    l.dependents()?.attach(context, vec![release], 2, 3, c);
    c.push(W::Else);

    let mut destroy = vec![W::GlobalGet(slot), W::RefIsNull, W::If(BlockType::Empty)];
    for method in original {
        remember_failure([W::LocalGet(0), W::Call(method)], &mut destroy);
    }
    throw_failure(&mut destroy);
    destroy.extend([
        W::Else,
        W::GlobalGet(slot),
        W::LocalGet(0),
        call(S::InjectionTarget, "preDestroy", l)?,
        W::GlobalGet(slot),
        W::LocalGet(0),
        call(S::Producer, "dispose", l)?,
        W::End,
        W::End,
    ]);
    Ok(vec![l.synthetic_disposer(Body::new([PAYLOAD; 2], destroy))])
}

// Local 0 owns the injected dependency, 1 is its manager and 2 is the
// extension-supplied point. A failed resolution must not leak dependents.
pub(in crate::wasm::bytecode) fn override_injection<R: Read + Seek>(
    l: &mut Linker<R>,
) -> Result<Body> {
    let release = virtual_call(
        Builtin::Cdi(cdi::Class::CreationalContext),
        "release",
        "()V",
        l,
    )?;
    let mut code = vec![
        W::LocalGet(1),
        W::RefNull(NULL_REF),
        call(S::BeanContainer, "createCreationalContext", l)?,
        W::LocalSet(3),
    ];
    let mut rollback = vec![W::LocalSet(4)];
    preserve_failure([W::LocalGet(3), W::Call(release)], &mut rollback);
    rollback.extend([W::LocalGet(4), W::Throw(TAG)]);
    run_and_catch(
        [
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(3),
            call(S::BeanManager, "getInjectableReference", l)?,
            W::LocalSet(4),
        ],
        rollback,
        &mut code,
    );
    let context = l.builtin_instance(Builtin::Cdi(cdi::Class::Creation));
    l.dependents()?
        .attach(context, vec![release], 0, 3, &mut code);
    code.extend([W::LocalGet(4), W::End]);
    Ok(Body::new([PAYLOAD; 2], code))
}
