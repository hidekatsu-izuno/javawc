//! Static provider methods are allowed only in explicit named modules.
use super::*;

const EMPTY: BlockType = BlockType::Empty;

// Resolve returns a Method for factories and a Class for constructors. Looking
// up the declaration must not initialize the class or invoke the factory.
pub(super) fn resolve<R: Read + Seek>(
    loader: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    const CLASS: u32 = 2;
    const NAME: u32 = 3;
    const METHODS: u32 = 4;
    const INDEX: u32 = 5;
    const METHOD: u32 = 6;
    const FOUND: u32 = 7;
    let array = l.classes.load("[Ljava/lang/reflect/Method;")?;
    let mirror = l.classes.load_builtin(Builtin::Class);
    let flags = i32::from(PUBLIC | STATIC);
    c.extend(get(loader, EXPLICIT_PROVIDERS, 0));
    c.extend([
        W::LocalTee(METHODS),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(METHODS),
        W::LocalGet(NAME),
        W::Call(invoke_virtual(
            Builtin::Collections(collections::Class::List),
            "contains",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::If(EMPTY),
        W::LocalGet(CLASS),
        cast(mirror),
        W::Call(l.scoped_declared_methods(false)),
        W::LocalSet(METHODS),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(INDEX),
        W::LocalGet(METHODS),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(METHODS),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(METHOD),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::LocalGet(METHOD),
        W::Call(invoke_virtual(
            Builtin::Method,
            "getName",
            "()Ljava/lang/String;",
            l,
        )?),
        W::Call(concat::word("provider", l)),
        W::Call(l.string_equals()),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(METHOD),
        W::Call(invoke_virtual(
            Builtin::Method,
            "getParameterCount",
            "()I",
            l,
        )?),
        W::BrIf(0),
        W::LocalGet(METHOD),
        W::Call(invoke_virtual(Builtin::Method, "getModifiers", "()I", l)?),
        W::I32Const(flags),
        W::I32And,
        W::I32Const(flags),
        W::I32Ne,
        W::BrIf(0),
        W::LocalGet(FOUND),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
    ]);
    reject(
        loader,
        ": class ",
        " declares more than one public static provider() method",
        l,
        c,
    );
    c.extend([
        W::End,
        W::LocalGet(METHOD),
        W::LocalSet(FOUND),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(FOUND),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
    ]);
    c.extend(get(loader, SERVICE, 0));
    c.extend([
        W::LocalGet(FOUND),
        W::Call(invoke_virtual(
            Builtin::Method,
            "getReturnType",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(invoke_virtual(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            l,
        )?),
        W::I32Eqz,
        W::If(EMPTY),
    ]);
    reject(loader, ": ", ".provider() return type not a subtype", l, c);
    c.extend([
        W::End,
        W::LocalGet(FOUND),
        W::Return,
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

fn reject<R: Read + Seek>(
    loader: u32,
    prefix: &str,
    suffix: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend(get(loader, SERVICE_NAME, 0));
    c.extend([
        W::Call(concat::word(prefix, l)),
        W::LocalGet(3),
        W::Call(concat::word(suffix, l)),
        W::Call(l.concatenate_strings(4)),
        W::LocalSet(3),
    ]);
    configuration_error(3, l, c);
    c.push(W::Return);
}

pub(super) fn invoke<R: Read + Seek>(
    loader: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let method = l.classes.load_builtin(Builtin::Method);
    c.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(method)),
        W::If(EMPTY),
        W::LocalGet(0),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::Call(l.invoke_public_static_method(loader)?),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(EMPTY),
    ]);
    message(" returned null", l, c)?;
    configuration_error(3, l, c);
    c.extend([
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(2),
        W::Return,
        W::End,
    ]);
    Ok(())
}

fn message<R: Read + Seek>(suffix: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let mirror = l.classes.load_builtin(Builtin::Class);
    c.extend(get(mirror, CLASS_NAME, 1));
    c.extend([
        W::Call(concat::word(": ", l)),
        W::LocalGet(0),
        W::Call(invoke_virtual(
            Builtin::Method,
            "toString",
            "()Ljava/lang/String;",
            l,
        )?),
        W::Call(concat::word(suffix, l)),
        W::Call(l.concatenate_strings(4)),
        W::LocalSet(3),
    ]);
    Ok(())
}

pub(super) fn failure<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let method = l.classes.load_builtin(Builtin::Method);
    c.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(method)),
        W::If(EMPTY),
        W::LocalGet(2),
        W::RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::ServiceConfigurationError),
        )),
        W::If(EMPTY),
        W::LocalGet(2),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(2),
        W::RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::InvocationTargetException),
        )),
        W::If(EMPTY),
        W::LocalGet(2),
        W::Call(invoke_virtual(
            Builtin::InvocationTargetException,
            "getCause",
            "()Ljava/lang/Throwable;",
            l,
        )?),
        W::LocalSet(2),
        W::End,
    ]);
    message(" failed", l, c)?;
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::ServiceConfigurationError),
        W::LocalGet(2),
        W::LocalGet(3),
        true,
    ));
    c.extend([W::Throw(exceptions::TAG), W::End]);
    Ok(())
}
