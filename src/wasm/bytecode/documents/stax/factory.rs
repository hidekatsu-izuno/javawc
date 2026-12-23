//! Two-argument StAX factory lookups never fall back to the default provider.
use super::*;
use crate::wasm::bytecode::{collections, instant::static_call, services};
use W::{Call, LocalGet as Get, LocalSet as Set, LocalTee as Tee};

pub(super) fn named<R: Read + Seek>(
    class: u32,
    api: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let kind = Builtin::Document(api);
    let error = l.exception(Builtin::Document(XmlFactoryError));
    c.extend([
        Get(0),
        Call(static_call(
            class,
            Builtin::System,
            "getProperty",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?),
        Tee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    if l.classes.declares_service(kind) {
        let ty = l.classes.load_builtin(kind);
        let loader = Builtin::Services(services::Class::Loader);
        let iter = Builtin::Collections(collections::Class::Iterator);
        c.extend([
            Call(concat::word(&api.name().replace('/', "."), l)),
            Get(0),
            Call(l.string_equals()),
            W::If(BlockType::Empty),
        ]);
        exceptions::open_catch(c);
        c.extend([
            Get(1),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            Call(l.class_mirror(ty).1),
            Call(static_call(
                class,
                loader,
                "load",
                "(Ljava/lang/Class;)Ljava/util/ServiceLoader;",
                l,
            )?),
            W::Else,
            Call(l.class_mirror(ty).1),
            Get(1),
            Call(static_call(
                class,
                loader,
                "load",
                "(Ljava/lang/Class;Ljava/lang/ClassLoader;)Ljava/util/ServiceLoader;",
                l,
            )?),
            W::End,
            Call(virtual_call(
                loader,
                "iterator",
                "()Ljava/util/Iterator;",
                l,
            )?),
            Tee(2),
            Call(virtual_call(iter, "hasNext", "()Z", l)?),
            W::If(BlockType::Empty),
            Get(2),
            Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
            W::Return,
            W::End,
            W::Br(2),
        ]);
        exceptions::close_catch(c);
        c.extend([
            Tee(2),
            W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
                l.classes.load_builtin(Builtin::ServiceConfigurationError),
            )),
            W::I32Eqz,
            W::If(BlockType::Empty),
            Get(2),
            W::Throw(exceptions::TAG),
            W::End,
            Call(concat::word("Provider for class ", l)),
            Get(0),
            Call(concat::word(" cannot be created", l)),
            Call(l.concatenate_strings(3)),
            Set(0),
        ]);
        c.extend(exceptions::new_throwable(
            l.exception(Builtin::RuntimeException),
            Get(2),
            Get(0),
            true,
        ));
        c.push(Set(2));
        c.extend(exceptions::new_throwable(error, Get(2), Get(0), true));
        c.extend([W::Throw(exceptions::TAG), W::End]);
    }
    c.extend([
        Call(concat::word("Provider for ", l)),
        Get(0),
        Call(concat::word(" cannot be found", l)),
        Call(l.concatenate_strings(3)),
        Set(0),
    ]);
    exceptions::throw_new_with_message(error, Get(0), c);
    c.extend([W::End, Get(2), Set(0)]);
    let (provider, implementation) = match api {
        XmlInputFactory => (
            "com.sun.xml.internal.stream.XMLInputFactoryImpl",
            XmlInputFactoryImpl,
        ),
        XmlOutputFactory => (
            "com.sun.xml.internal.stream.XMLOutputFactoryImpl",
            XmlOutputFactoryImpl,
        ),
        XmlEventFactory => (
            "com.sun.xml.internal.stream.events.XMLEventFactoryImpl",
            XmlEventFactoryImpl,
        ),
        _ => unreachable!(),
    };
    for alias in [provider, &implementation.name().replace('/', ".")] {
        c.extend([
            Get(0),
            Call(concat::word(alias, l)),
            Call(l.string_equals()),
            W::If(BlockType::Empty),
            W::StructNewDefault(instance(implementation, l)),
            W::Return,
            W::End,
        ]);
    }
    exceptions::open_catch(c);
    sax::driver(class, api, l, c)?;
    exceptions::close_catch(c);
    c.extend([
        Tee(1),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
            l.classes.load_builtin(Builtin::Exception),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        Get(1),
        W::Throw(exceptions::TAG),
        W::End,
        Call(concat::word("Provider ", l)),
        Get(0),
        Get(1),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
            l.classes.load_builtin(Builtin::ClassNotFoundException),
        )),
        W::If(BlockType::Result(PAYLOAD)),
        Call(concat::word(" not found", l)),
        W::Else,
        Call(concat::word(" could not be instantiated: ", l)),
        Get(1),
        Call(virtual_call(Builtin::Throwable, "toString", STRING, l)?),
        Call(l.concatenate_strings(2)),
        W::End,
        Call(l.concatenate_strings(3)),
        Set(0),
    ]);
    c.extend(exceptions::new_throwable(error, Get(1), Get(0), true));
    c.push(W::Throw(exceptions::TAG));
    Ok(vec![PAYLOAD])
}
