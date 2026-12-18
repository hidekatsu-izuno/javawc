//! One filter factory per guest. A public getter does not lock the choice.
use super::*;

fn getter<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    crate::wasm::bytecode::instant::static_call(
        class,
        Builtin::Serialization(Class::FilterConfig),
        "getSerialFilterFactory",
        "()Ljava/util/function/BinaryOperator;",
        linker,
    )
}

pub(super) fn get<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (factory, _, error) = linker.serial_factory();
    code.extend([
        W::GlobalGet(factory),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::GlobalGet(error),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word(
            "Serial filter factory initialization incomplete",
            linker,
        )),
        W::Else,
        W::GlobalGet(error),
        W::End,
        W::LocalSet(0),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalStateException),
        W::LocalGet(0),
        code,
    );
    code.extend([W::End, W::GlobalGet(factory)]);
    Ok(vec![PAYLOAD])
}

pub(super) fn set<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (factory, locked, _) = linker.serial_factory();
    code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(concat::word("filterFactory", linker)),
        code,
    );
    code.extend([W::End, W::GlobalGet(locked), W::If(BlockType::Empty)]);
    let detail = [
        W::Call(concat::word("Cannot replace filter factory: ", linker)),
        W::Call(getter(class, linker)?),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(virtual_call(
            Builtin::Class,
            "getName",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::Call(linker.concatenate_strings(2)),
    ];
    exceptions::throw_new_with_detail(
        linker.exception(Builtin::IllegalStateException),
        detail,
        code,
    );
    code.push(W::End);
    linker.publish_shared_object(0, code);
    code.extend([
        W::LocalGet(0),
        W::GlobalSet(factory),
        W::I32Const(1),
        W::GlobalSet(locked),
    ]);
    Ok(vec![])
}

// Constructors pass (null, global filter). The setter passes (current, requested).
pub(in super::super) fn apply<R: Read + Seek>(
    class: u32,
    initial: Option<u32>,
    temp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (_, locked, _) = linker.serial_factory();
    code.extend([
        W::I32Const(1),
        W::GlobalSet(locked),
        W::Call(getter(class, linker)?),
    ]);
    if let Some(get) = initial {
        code.extend([W::RefNull(NULL_REF), W::Call(get)]);
    } else {
        field(class, super::super::object_input::FILTER, 0, code);
        code.push(W::LocalGet(1));
    }
    code.push(W::Call(virtual_call(
        Builtin::Sam(sam::BINARY_OPERATOR),
        "apply",
        sam::BINARY_OPERATOR.descriptor,
        linker,
    )?));
    let filter = linker
        .classes
        .load_builtin(Builtin::Serialization(Class::Filter));
    linker.checked_cast(filter, temp, code);
    Ok(())
}

// Called once during Config initialization, after parsing the static filter.
// From Java 21 a failed factory still permits access to the static filter.
pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    initialized: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::instant::static_call;
    const KEY: &str = "jdk.serialFilterFactory";
    const NAME: u32 = 0;
    const VALUE: u32 = 2;
    const CAUSE: u32 = 3;
    let (factory, locked, error) = linker.serial_factory();
    let builtin = linker.builtin_instance(Builtin::Serialization(Class::FilterFactory));
    filter::startup_setting(class, KEY, NAME, linker, code)?;
    code.extend([
        W::LocalGet(NAME),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNew(builtin),
        W::LocalSet(VALUE),
        W::Else,
        W::I32Const(1),
        W::GlobalSet(locked),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    let loader = static_call(
        class,
        Builtin::ClassLoader,
        "getSystemClassLoader",
        "()Ljava/lang/ClassLoader;",
        linker,
    )?;
    let load = static_call(
        class,
        Builtin::Class,
        "forName",
        "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
        linker,
    )?;
    let (lookup, create) = linker.no_arg_constructor(class, true)?;
    let parameters = linker.classes.load("[Ljava/lang/Class;")?;
    code.extend([
        W::LocalGet(NAME),
        W::I32Const(1),
        W::Call(loader),
        W::Call(load),
        W::ArrayNewFixed {
            array_type_index: parameters,
            array_size: 0,
        },
        W::Call(lookup),
        W::RefNull(NULL_REF),
        W::Call(create),
    ]);
    let contract = linker
        .classes
        .load_builtin(Builtin::Sam(sam::BINARY_OPERATOR));
    linker.bytecode_cast(contract, VALUE, code);
    code.extend([W::LocalSet(VALUE), W::Br(2)]);
    exceptions::close_catch(code);
    let legacy = linker.classes.target_release() == 17;
    if legacy {
        code.extend([W::I32Const(-1), W::GlobalSet(initialized)]);
    }
    code.extend([
        W::LocalTee(CAUSE),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::Exception))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CAUSE),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(CAUSE),
        W::RefTestNonNull(HeapType::Concrete(
            linker.exception(Builtin::InvocationTargetException),
        )),
        W::If(BlockType::Empty),
        W::LocalGet(CAUSE),
        W::Call(virtual_call(
            Builtin::Throwable,
            "getCause",
            "()Ljava/lang/Throwable;",
            linker,
        )?),
        W::LocalSet(CAUSE),
        W::End,
    ]);
    if legacy {
        code.extend(exceptions::new_throwable(
            linker.exception(Builtin::ExceptionInInitializerError),
            W::LocalGet(CAUSE),
            W::RefNull(NULL_REF),
            true,
        ));
        code.push(W::Throw(exceptions::TAG));
    } else {
        code.extend([
            W::Call(concat::word("invalid jdk.serialFilterFactory: ", linker)),
            W::LocalGet(NAME),
            W::Call(concat::word(": ", linker)),
            W::LocalGet(CAUSE),
            W::Call(linker.object_class_function()),
            W::Call(virtual_call(
                Builtin::Class,
                "getName",
                "()Ljava/lang/String;",
                linker,
            )?),
            W::Call(concat::word(": ", linker)),
            W::LocalGet(CAUSE),
            W::Call(virtual_call(
                Builtin::Throwable,
                "getMessage",
                "()Ljava/lang/String;",
                linker,
            )?),
            W::LocalSet(VALUE),
        ]);
        concat::object_string(VALUE, linker, code)?;
        code.extend([
            W::Call(linker.concatenate_strings(6)),
            W::GlobalSet(error),
            W::Return,
        ]);
    }
    code.extend([W::End, W::End]);
    linker.publish_shared_object(VALUE, code);
    code.extend([W::LocalGet(VALUE), W::GlobalSet(factory)]);
    Ok(())
}
