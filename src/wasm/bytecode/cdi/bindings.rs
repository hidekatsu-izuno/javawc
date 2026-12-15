//! Jakarta Interceptors default methods. The typed lookups also work for
//! application-defined contexts that override only the no-argument getter.
use super::*;
use crate::wasm::bytecode::{instant::static_call, link::NULL_REF};

pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    l: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let collections = Builtin::by_name("java/util/Collections").unwrap();
    if descriptor == "()Ljava/util/Set;" {
        code.extend([
            W::Call(static_call(class, collections, "emptySet", descriptor, l)?),
            W::End,
        ]);
        return Ok(Body::new([], code));
    }

    const CURSOR: u32 = 2;
    const ITEM: u32 = 3;
    const RESULT: u32 = 4;
    let multiple = name == "getInterceptorBindings";
    let iterator = Builtin::by_name("java/util/Iterator").unwrap();
    let set = Builtin::by_name("java/util/Set").unwrap();
    let annotation = Builtin::by_name("java/lang/annotation/Annotation").unwrap();
    if multiple {
        let layout = l.allocate(class, "java/util/HashSet")?;
        let ctor = crate::java::classfile::MethodRef {
            class: "java/util/HashSet".into(),
            name: "<init>".into(),
            descriptor: "()V".into(),
        };
        let init = l
            .construct(class, &ctor, layout, layout)?
            .ok_or_else(|| anyhow::anyhow!("missing HashSet constructor"))?;
        code.extend([
            W::Call(l.initialize(layout)),
            l.new_object(layout),
            W::LocalTee(RESULT),
            W::Call(init),
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            B(InvocationContext),
            "getInterceptorBindings",
            "()Ljava/util/Set;",
            l,
        )?),
        W::Call(virtual_call(set, "iterator", ITER, l)?),
        W::LocalSet(CURSOR),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(CURSOR),
        W::Call(virtual_call(iterator, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(CURSOR),
        W::Call(virtual_call(iterator, "next", GET, l)?),
    ]);
    let ty = l.classes.load_builtin(annotation);
    l.checked_cast(ty, ITEM, &mut code);
    code.extend([
        W::LocalTee(ITEM),
        W::Call(virtual_call(
            annotation,
            "annotationType",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::LocalGet(1),
        W::RefEq,
        W::If(E),
    ]);
    if multiple {
        code.extend([
            W::LocalGet(RESULT),
            W::LocalGet(ITEM),
            W::Call(virtual_call(set, "add", "(Ljava/lang/Object;)Z", l)?),
            W::Drop,
        ]);
    } else {
        code.extend([W::LocalGet(ITEM), W::Return]);
    }
    code.extend([W::End, W::Br(0), W::End, W::End]);
    if multiple {
        code.extend([
            W::LocalGet(RESULT),
            W::Call(static_call(
                class,
                collections,
                "unmodifiableSet",
                "(Ljava/util/Set;)Ljava/util/Set;",
                l,
            )?),
        ]);
    } else {
        code.push(W::RefNull(NULL_REF));
    }
    code.push(W::End);
    Ok(Body::new(vec![PAYLOAD; if multiple { 3 } else { 2 }], code))
}
