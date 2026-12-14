//! Default methods and service resolution shared by build-compatible extensions.
use super::*;

pub(super) fn emit<T: Read + Seek>(
    k: Class,
    n: &str,
    d: &str,
    id: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match (k, n) {
        (BceBuildServicesResolver, "<init>") => {}
        (BceBuildServicesResolver, "setBuildServices") => {
            c.extend([W::LocalGet(0), W::RefIsNull, W::If(E)]);
            error(
                Builtin::IllegalArgumentException,
                "BuildServices instance must not be null",
                l,
                c,
            );
            c.push(W::End);
            l.publish_shared_object(0, c);
            c.extend([W::LocalGet(0), W::GlobalSet(slot(l))]);
        }
        (BceAnnotationBuilder, "of") => {
            let locals = resolve(id, l, c)?;
            c.extend([
                call(BceBuildServices, "annotationBuilderFactory", l)?,
                W::LocalGet(0),
                W::Call(virtual_call(
                    B(BceAnnotationBuilderFactory),
                    "create",
                    d,
                    l,
                )?),
            ]);
            return Ok(locals);
        }
        (BceAnnotationBuilder, "value") => {
            // All overloads insert the conventional member name before the arguments.
            let member = format!("(Ljava/lang/String;{}", &d[1..]);
            c.extend([W::LocalGet(0), W::Call(word("value", l)), W::LocalGet(1)]);
            if d.starts_with("(Ljava/lang/Class;L")
                || d.starts_with("(Ljava/lang/Class;[")
                || d.starts_with("(Ljakarta/enterprise/lang/model/declarations/ClassInfo;L")
                || d.starts_with("(Ljakarta/enterprise/lang/model/declarations/ClassInfo;[")
            {
                c.push(W::LocalGet(2));
            }
            c.push(W::Call(virtual_call(B(k), "member", &member, l)?));
        }
        (BceInterceptorInfo | BceBeanInfo, "isInterceptor") => {
            c.push(W::I32Const(i32::from(k == BceInterceptorInfo)))
        }
        (BceInterceptorInfo, "asInterceptor") => c.push(W::LocalGet(0)),
        (BceBeanInfo, "asInterceptor") => {
            error(Builtin::IllegalStateException, "Not an interceptor", l, c)
        }
        (BceScopeInfo, "name") => c.extend([
            W::LocalGet(0),
            call(k, "annotation", l)?,
            call(ModelClassInfo, "name", l)?,
        ]),
        (BceClassConfig | BceFieldConfig | BceMethodConfig | BceParameterConfig, _) => {
            // Covariant bridges forward to the declaration with the same argument list.
            let params = d.split_inclusive(')').next().unwrap();
            let target = k
                .api()
                .iter()
                .find(|(name, desc, flags)| {
                    *name == n && desc.starts_with(params) && flags & ABSTRACT != 0
                })
                .expect("configuration bridge");
            c.push(W::LocalGet(0));
            if params != "()" {
                c.push(W::LocalGet(1));
            }
            c.push(W::Call(virtual_call(B(k), n, target.1, l)?));
        }
        _ => unreachable!("unexpected build SPI method {}.{n}", k.name()),
    }
    Ok(vec![])
}

fn slot<T: Read + Seek>(l: &mut Linker<T>) -> u32 {
    if let Some(slot) = l.cdi_build_services {
        return slot;
    }
    let api = l.classes.load_builtin(B(BceBuildServices));
    let slot=l.builtin_global("jakarta/enterprise/inject/build/compatible/spi/BuildServicesResolver/configuredBuildServices",Value::Ref(api));
    l.cdi_build_services = Some(slot);
    slot
}

// AnnotationBuilder.of has one argument. Locals 1..5 store the service iterator,
// candidate, priority, best provider and best priority respectively.
fn resolve<T: Read + Seek>(id: u32, l: &mut Linker<T>, c: &mut Code) -> Result<Vec<ValType>> {
    let global = slot(l);
    let loader = java("java/util/ServiceLoader");
    let iterator = java("java/util/Iterator");
    let api = l.classes.load_builtin(B(BceBuildServices));
    let resolver = l.classes.load_builtin(B(BceBuildServicesResolver));
    let failure = l.exception(Builtin::IllegalStateException);
    let config = l.exception(Builtin::ServiceConfigurationError);
    c.extend([W::GlobalGet(global), W::RefIsNull, W::If(E), W::Block(E)]);
    exceptions::open_catch(c);
    c.extend([
        W::Call(l.class_mirror(api).1),
        W::Call(l.class_mirror(resolver).1),
        W::Call(virtual_call(
            Builtin::Class,
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
        W::Call(static_call(
            id,
            loader,
            "load",
            "(Ljava/lang/Class;Ljava/lang/ClassLoader;)Ljava/util/ServiceLoader;",
            l,
        )?),
        W::Call(virtual_call(
            loader,
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(1),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(1),
        W::Call(virtual_call(iterator, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        W::Call(virtual_call(iterator, "next", "()Ljava/lang/Object;", l)?),
        W::LocalTee(2),
        call(Prioritized, "getPriority", l)?,
        W::LocalSet(3),
        W::LocalGet(4),
        W::RefIsNull,
        W::LocalGet(3),
        W::LocalGet(5),
        W::I32GtS,
        W::I32Or,
        W::If(E),
        W::LocalGet(2),
        W::LocalSet(4),
        W::LocalGet(3),
        W::LocalSet(5),
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(2),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(config)),
        W::If(E),
    ]);
    c.extend(exceptions::new_throwable(
        failure,
        W::LocalGet(2),
        NIL,
        true,
    ));
    c.extend([
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(2),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(4),
        W::RefIsNull,
        W::If(E),
    ]);
    error(
        Builtin::IllegalStateException,
        "Unable to locate BuildServices implementation",
        l,
        c,
    );
    c.push(W::End);
    l.publish_shared_object(4, c);
    c.extend([
        W::LocalGet(4),
        W::GlobalSet(global),
        W::End,
        W::GlobalGet(global),
    ]);
    Ok(vec![R, R, I, R, I])
}
