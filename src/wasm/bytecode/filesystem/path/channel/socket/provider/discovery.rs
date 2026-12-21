//! Resolve each SPI once per guest, using the system loader, never the thread context loader.
use super::*;
use crate::wasm::bytecode::{
    collections, concat,
    documents::virtual_call,
    exceptions::{self, PAYLOAD},
    instant::static_call,
    resource, services,
};

pub(super) fn select<R: Read + Seek>(
    base: Builtin,
    class: u32,
    native: u32,
    slot: u32,
    asynchronous: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use W::*;
    const VALUE: u32 = 0;
    const ERROR: u32 = 1;
    let name = base.name().replace('/', ".");
    code.extend([
        Block(BlockType::Empty),
        Call(concat::word(&name, linker)),
        Call(static_call(
            class,
            Builtin::System,
            "getProperty",
            "(Ljava/lang/String;)Ljava/lang/String;",
            linker,
        )?),
        LocalTee(VALUE),
        RefIsNull,
        I32Eqz,
        If(BlockType::Empty),
        Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        LocalGet(VALUE),
        I32Const(1),
        Call(linker.loader(resource::SYSTEM)),
        Call(static_call(
            class,
            Builtin::Class,
            "forName",
            "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
            linker,
        )?),
    ]);
    let constructor_lookup = !asynchronous && linker.classes.target_release() >= 17;
    if constructor_lookup {
        let (lookup, construct) = linker.no_arg_constructor(class, true)?;
        let refs = linker.classes.load("[Ljava/lang/Class;")?;
        code.extend([
            ArrayNewFixed {
                array_type_index: refs,
                array_size: 0,
            },
            Call(lookup),
            RefNull(NULL_REF),
            Call(construct),
        ]);
    } else {
        code.push(Call(virtual_call(
            Builtin::Class,
            "newInstance",
            "()Ljava/lang/Object;",
            linker,
        )?));
    }
    code.extend([LocalSet(VALUE), Br(2)]);
    exceptions::close_catch(code);
    code.push(LocalSet(ERROR));
    let mut failures = vec![
        Builtin::ClassNotFoundException,
        Builtin::IllegalAccessException,
        Builtin::InstantiationException,
    ];
    if constructor_lookup {
        failures.extend([
            Builtin::InvocationTargetException,
            Builtin::NoSuchMethodException,
        ]);
    }
    code.push(I32Const(0));
    for failure in failures {
        code.extend([
            LocalGet(ERROR),
            RefTestNonNull(super::super::cast_heap(linker.exception(failure))),
            I32Or,
        ]);
    }
    code.push(If(BlockType::Empty));
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::ServiceConfigurationError),
        LocalGet(ERROR),
        RefNull(NULL_REF),
        true,
    ));
    code.extend([
        Throw(exceptions::TAG),
        End,
        LocalGet(ERROR),
        Throw(exceptions::TAG),
        End,
        LocalGet(VALUE),
    ]);
    linker.checked_cast(class, ERROR, code);
    linker.publish_shared_object(VALUE, code);
    code.extend([
        RefCastNonNull(super::super::cast_heap(class)),
        GlobalSet(slot),
        Br(1),
        End,
    ]);

    if linker.classes.declares_service(base) || crate::wasm::split::enabled() {
        let loader = Builtin::Services(services::Class::Loader);
        let iterator = Builtin::Collections(collections::Class::Iterator);
        code.extend([
            Call(linker.class_mirror(class).1),
            Call(linker.loader(resource::SYSTEM)),
            Call(static_call(
                class,
                loader,
                "load",
                "(Ljava/lang/Class;Ljava/lang/ClassLoader;)Ljava/util/ServiceLoader;",
                linker,
            )?),
            Call(virtual_call(
                loader,
                "iterator",
                "()Ljava/util/Iterator;",
                linker,
            )?),
            LocalTee(VALUE),
            Call(virtual_call(iterator, "hasNext", "()Z", linker)?),
            If(BlockType::Empty),
            LocalGet(VALUE),
            Call(virtual_call(
                iterator,
                "next",
                "()Ljava/lang/Object;",
                linker,
            )?),
            LocalTee(VALUE),
        ]);
        linker.publish_shared_object(VALUE, code);
        code.extend([
            RefCastNonNull(super::super::cast_heap(class)),
            GlobalSet(slot),
            Br(1),
            End,
        ]);
    }
    code.extend([StructNew(native), GlobalSet(slot), End]);
    Ok(vec![PAYLOAD; 2])
}
