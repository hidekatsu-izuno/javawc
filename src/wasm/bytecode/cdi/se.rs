//! CDI SE uses the service provider packaged with the application.
use super::super::{concat::word, exceptions, instant::static_call};
use super::*;

pub(super) fn signatures(class: Class) -> &'static [(&'static str, &'static str)] {
    match class {
        SeContainer => &[
            ("close", "()V"),
            ("isRunning", "()Z"),
            (
                "getBeanManager",
                "()Ljakarta/enterprise/inject/spi/BeanManager;",
            ),
            (
                "getBeanContainer",
                "()Ljakarta/enterprise/inject/spi/BeanContainer;",
            ),
        ],
        SeContainerInitializer => &[
            ("<init>", "()V"),
            (
                "newInstance",
                "()Ljakarta/enterprise/inject/se/SeContainerInitializer;",
            ),
            (
                "addBeanClasses",
                "([Ljava/lang/Class;)Ljakarta/enterprise/inject/se/SeContainerInitializer;",
            ),
            (
                "addPackages",
                "([Ljava/lang/Class;)Ljakarta/enterprise/inject/se/SeContainerInitializer;",
            ),
            (
                "addPackages",
                "(Z[Ljava/lang/Class;)Ljakarta/enterprise/inject/se/SeContainerInitializer;",
            ),
            (
                "addPackages",
                "([Ljava/lang/Package;)Ljakarta/enterprise/inject/se/SeContainerInitializer;",
            ),
            (
                "addPackages",
                "(Z[Ljava/lang/Package;)Ljakarta/enterprise/inject/se/SeContainerInitializer;",
            ),
            (
                "addExtensions",
                "([Ljakarta/enterprise/inject/spi/Extension;)Ljakarta/enterprise/inject/se/SeContainerInitializer;",
            ),
            (
                "addExtensions",
                "([Ljava/lang/Class;)Ljakarta/enterprise/inject/se/SeContainerInitializer;",
            ),
            (
                "enableInterceptors",
                "([Ljava/lang/Class;)Ljakarta/enterprise/inject/se/SeContainerInitializer;",
            ),
            (
                "enableDecorators",
                "([Ljava/lang/Class;)Ljakarta/enterprise/inject/se/SeContainerInitializer;",
            ),
            (
                "selectAlternatives",
                "([Ljava/lang/Class;)Ljakarta/enterprise/inject/se/SeContainerInitializer;",
            ),
            (
                "selectAlternativeStereotypes",
                "([Ljava/lang/Class;)Ljakarta/enterprise/inject/se/SeContainerInitializer;",
            ),
            (
                "addProperty",
                "(Ljava/lang/String;Ljava/lang/Object;)Ljakarta/enterprise/inject/se/SeContainerInitializer;",
            ),
            (
                "setProperties",
                "(Ljava/util/Map;)Ljakarta/enterprise/inject/se/SeContainerInitializer;",
            ),
            (
                "disableDiscovery",
                "()Ljakarta/enterprise/inject/se/SeContainerInitializer;",
            ),
            (
                "setClassLoader",
                "(Ljava/lang/ClassLoader;)Ljakarta/enterprise/inject/se/SeContainerInitializer;",
            ),
            ("initialize", "()Ljakarta/enterprise/inject/se/SeContainer;"),
        ],
        _ => unreachable!(),
    }
}
pub(super) fn access(name: &str) -> u16 {
    PUBLIC
        | match name {
            "<init>" | "getBeanContainer" => 0,
            "newInstance" => crate::java::classfile::STATIC,
            "addBeanClasses"
            | "addPackages"
            | "addExtensions"
            | "enableInterceptors"
            | "enableDecorators"
            | "selectAlternatives"
            | "selectAlternativeStereotypes" => ABSTRACT | crate::java::classfile::VARARGS,
            _ => ABSTRACT,
        }
}

pub(super) fn emit<T: Read + Seek>(
    name: &str,
    class: u32,
    l: &mut Linker<T>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let mut locals = vec![];
    match name {
        "<init>" => (),
        "getBeanContainer" => code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                B(SeContainer),
                "getBeanManager",
                "()Ljakarta/enterprise/inject/spi/BeanManager;",
                l,
            )?),
        ]),
        "newInstance" => {
            locals = vec![PAYLOAD; 2];
            let loader = Builtin::Services(super::super::services::Class::Loader);
            let iterator = Builtin::Collections(super::super::collections::Class::Iterator);
            let service = l.class_mirror(class).1;
            let more = virtual_call(iterator, "hasNext", "()Z", l)?;
            let failure = l.exception(Builtin::IllegalStateException);
            code.extend([
                W::Call(service),
                W::Call(service),
                W::Call(virtual_call(
                    Builtin::Class,
                    "getClassLoader",
                    "()Ljava/lang/ClassLoader;",
                    l,
                )?),
                W::Call(static_call(
                    class,
                    loader,
                    "load",
                    "(Ljava/lang/Class;Ljava/lang/ClassLoader;)Ljava/util/ServiceLoader;",
                    l,
                )?),
                W::Call(virtual_call(loader, "iterator", ITER, l)?),
                W::LocalTee(0),
                W::Call(more),
                W::I32Eqz,
                W::If(E),
            ]);
            exceptions::throw_new_with_message(
                failure,
                W::Call(word("No valid CDI implementation found", l)),
                &mut code,
            );
            code.extend([W::End, W::Block(E)]);
            // The API wraps only failures raised while instantiating the first provider.
            let config = l.exception(Builtin::ServiceConfigurationError);
            exceptions::open_catch(&mut code);
            code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(iterator, "next", GET, l)?),
                W::LocalSet(1),
                W::Br(2),
            ]);
            exceptions::close_catch(&mut code);
            code.extend([
                W::LocalTee(1),
                W::RefTestNonNull(wasm_encoder::HeapType::Concrete(config)),
                W::If(E),
            ]);
            code.extend(exceptions::new_throwable(
                failure,
                W::LocalGet(1),
                W::Call(word("Error while instantiating SeContainerInitializer", l)),
                true,
            ));
            code.extend([
                W::Throw(exceptions::TAG),
                W::End,
                W::LocalGet(1),
                W::Throw(exceptions::TAG),
                W::End,
                W::LocalGet(0),
                W::Call(more),
                W::If(E),
            ]);
            exceptions::throw_new_with_message(
                failure,
                W::Call(word(
                    "Two or more CDI implementations found, only one is supported",
                    l,
                )),
                &mut code,
            );
            code.extend([W::End, W::LocalGet(1)]);
        }
        _ => code.push(W::Unreachable),
    }
    code.push(W::End);
    Ok(Body::new(locals, code))
}
