//! Resolve the operation descriptor before loading any classes. Cached
//! results are usable even when no managed resource has been installed.
use super::cache::{DESC, RESULT, TEMP};
use super::*;
use crate::wasm::bytecode::instant::static_call;
const NAME: u32 = 8;
const OWNER: u32 = 9;
const TARGET: u32 = 10;
const CLASS: u32 = 11;
const PARAMS: u32 = 12;
const METHOD: u32 = 13;
const CAUSE: u32 = 14;
const INDEX: u32 = 15;
const PERIOD: u32 = 16;
const TEXT: &str = "()Ljava/lang/String;";
const GET_CLASS: &str = "()Ljava/lang/Class;";

fn raise<R: Read + Seek>(
    kind: Jmx,
    message: W<'static>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        NULL,
        NULL,
        message,
        W::I32Const(0),
        NULL,
        W::LocalGet(CAUSE),
        W::StructNew(l.exception(jmx(kind))),
        W::Throw(exceptions::TAG),
    ]);
}
fn service<R: Read + Seek>(
    prefix: &str,
    suffix: &str,
    detail: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        W::Call(word(prefix, l)),
        W::LocalGet(1),
        W::Call(word(suffix, l)),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(TEMP),
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(jmx(Jmx::ServiceNotFound)),
        NULL,
        W::LocalGet(TEMP),
        false,
    ));
    c.push(W::LocalSet(CAUSE));
    raise(
        Jmx::MBeanException,
        if detail { W::LocalGet(TEMP) } else { NULL },
        l,
        c,
    );
}
pub(super) fn emit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    error(
        Jmx::RuntimeOperationsException,
        Builtin::IllegalArgumentException,
        "An exception occurred while trying to invoke a method on a RequiredModelMBean",
        "Method name must not be null",
        l,
        c,
    );
    c.push(W::End);
    let part = virtual_call(Builtin::String, "substring", "(II)Ljava/lang/String;", l)?;
    c.extend([
        W::LocalGet(1),
        W::LocalTee(NAME),
        W::I32Const(46),
        W::Call(virtual_call(Builtin::String, "lastIndexOf", "(I)I", l)?),
        W::LocalTee(INDEX),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::I32Const(0),
        W::LocalGet(INDEX),
        W::Call(part),
        W::LocalSet(OWNER),
        W::LocalGet(1),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(NAME),
        W::End,
        W::LocalGet(NAME),
        W::I32Const(40),
        W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
        W::LocalTee(INDEX),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(NAME),
        W::I32Const(0),
        W::LocalGet(INDEX),
        W::Call(part),
        W::LocalSet(NAME),
        W::End,
    ]);
    field(class, INFO, 0, c);
    c.extend([
        W::LocalGet(NAME),
        W::Call(virtual_call(
            API,
            "getOperation",
            "(Ljava/lang/String;)Ljavax/management/modelmbean/ModelMBeanOperationInfo;",
            l,
        )?),
        W::LocalTee(TEMP),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    service("Operation ", " not in ModelMBeanInfo", true, l, c);
    c.extend([
        W::End,
        W::LocalGet(TEMP),
        W::Call(virtual_call(
            builtin(ModelMBeanOperationInfo),
            "getDescriptor",
            cache::READ,
            l,
        )?),
        W::LocalSet(DESC),
    ]);
    cache::resolve(class, PERIOD, l, c)?;
    c.extend([
        W::LocalGet(RESULT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::Return,
        W::End,
        W::LocalGet(OWNER),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    cache::text("class", l, c)?;
    c.extend([W::LocalSet(OWNER), W::End]);
    cache::text("name", l, c)?;
    c.push(W::LocalSet(NAME));
    cache::text("targetType", l, c)?;
    c.extend([
        W::LocalTee(TEMP),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEMP),
        W::Call(word("objectReference", l)),
        W::Call(virtual_call(
            Builtin::String,
            "equalsIgnoreCase",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let (ty, init) = collections::constructor(
        class,
        builtin(InvalidTargetObjectTypeException),
        "(Ljava/lang/String;)V",
        l,
    )?;
    c.extend([
        W::Call(word("Target type must be objectReference: ", l)),
        W::LocalGet(TEMP),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(TEMP),
        W::StructNewDefault(ty),
        W::LocalTee(CAUSE),
        W::LocalGet(TEMP),
        W::Call(init),
    ]);
    raise(Jmx::MBeanException, W::LocalGet(TEMP), l, c);
    c.extend([W::End, W::End]);
    cache::get("targetObject", l, c)?;
    c.push(W::LocalSet(TARGET));
    resolve(class, l, c)?;
    invoke(class, l, c)?;
    c.extend([
        W::LocalGet(RESULT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    cache::limit(class, l, c)?;
    cache::store(class, "operation", false, l, c)?;
    c.extend([W::End, W::LocalGet(RESULT)]);
    let mut locals = vec![PAYLOAD; 11];
    locals.extend([ValType::I32, ValType::I64]);
    Ok(locals)
}

fn resolve<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let lookup = virtual_call(
        Builtin::Class,
        "getMethod",
        "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
        l,
    )?;
    let get = virtual_call(Builtin::Object, "getClass", GET_CLASS, l)?;
    let loader = virtual_call(
        Builtin::Class,
        "getClassLoader",
        "()Ljava/lang/ClassLoader;",
        l,
    )?;
    let load = static_call(
        class,
        Builtin::Class,
        "forName",
        "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
        l,
    )?;
    let this = l.classes.load_builtin(THIS);
    let mirror = l.class_mirror(this).1;
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(TARGET),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    field(class, RESOURCE, 0, c);
    c.push(W::LocalSet(TARGET));
    // A method of RequiredModelMBean takes precedence over the resource.
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::Call(mirror),
        W::LocalSet(CLASS),
        W::LocalGet(OWNER),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(OWNER),
        W::I32Const(0),
        W::Call(mirror),
        W::Call(loader),
        W::Call(load),
        W::LocalSet(CLASS),
        W::Call(mirror),
        W::LocalGet(CLASS),
        W::Call(virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            l,
        )?),
        W::I32Eqz,
        W::BrIf(3),
        W::End,
    ]);
    parameters(load, loader, l, c)?;
    c.extend([
        W::LocalGet(CLASS),
        W::LocalGet(NAME),
        W::LocalGet(PARAMS),
        W::Call(lookup),
        W::LocalSet(METHOD),
        W::LocalGet(0),
        W::LocalSet(TARGET),
        W::Br(4),
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalTee(CAUSE));
    let ex = l.classes.load_builtin(Builtin::Exception);
    l.type_test(ex, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CAUSE),
        W::Throw(exceptions::TAG),
        W::End,
        W::End,
        W::End,
        W::LocalGet(TARGET),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    service("managedResource for invoke ", " is null", false, l, c);
    c.extend([
        W::End,
        W::LocalGet(TARGET),
        W::Call(get),
        W::LocalSet(CLASS),
        W::I32Const(0),
        W::LocalSet(INDEX),
    ]);
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(OWNER),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(OWNER),
        W::I32Const(0),
        W::LocalGet(CLASS),
        W::Call(loader),
        W::Call(load),
        W::LocalSet(CLASS),
        W::End,
        W::I32Const(1),
        W::LocalSet(INDEX),
    ]);
    parameters(load, loader, l, c)?;
    c.extend([
        W::LocalGet(CLASS),
        W::LocalGet(NAME),
        W::LocalGet(PARAMS),
        W::Call(lookup),
        W::LocalSet(METHOD),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalTee(CAUSE));
    let ex = l.classes.load_builtin(Builtin::NoSuchMethodException);
    l.type_test(ex, c);
    c.extend([
        W::If(BlockType::Empty),
        W::Call(word("Target method not found: ", l)),
        W::LocalGet(CLASS),
        W::Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
        W::Call(word(".", l)),
        W::LocalGet(NAME),
        W::Call(l.concatenate_strings(4)),
        W::LocalSet(TEMP),
        W::Else,
        W::LocalGet(CAUSE),
    ]);
    let ex = l.classes.load_builtin(Builtin::ClassNotFoundException);
    l.type_test(ex, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CAUSE),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(INDEX),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word("class for invoke ", l)),
        W::LocalGet(1),
        W::Call(word(" not found", l)),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(TEMP),
        W::Else,
        W::Call(word("Parameter class not found", l)),
        W::LocalSet(TEMP),
        W::End,
        W::End,
    ]);
    raise(Jmx::ReflectionException, W::LocalGet(TEMP), l, c);
    c.push(W::End);
    Ok(())
}

fn parameters<R: Read + Seek>(
    load: u32,
    loader: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let strings = l.classes.load("[Ljava/lang/String;")?;
    let types = l.classes.load("[Ljava/lang/Class;")?;
    // A one-based cursor leaves zero for failures resolving the owner.
    c.extend([
        NULL,
        W::LocalSet(PARAMS),
        W::LocalGet(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        cast(strings),
        W::ArrayLen,
        W::ArrayNewDefault(types),
        W::LocalSet(PARAMS),
        W::I32Const(1),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(3),
        cast(strings),
        W::ArrayLen,
        W::I32GtU,
        W::BrIf(1),
        W::LocalGet(3),
        cast(strings),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Sub,
        W::ArrayGet(strings),
        W::LocalSet(TEMP),
        W::LocalGet(PARAMS),
        cast(types),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Sub,
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for p in Primitive::VALUES {
        c.extend([
            W::Call(word(p.name(), l)),
            W::LocalGet(TEMP),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
            W::Call(l.primitive_mirror(p).1),
            W::Br(1),
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(TEMP),
        W::I32Const(0),
        W::LocalGet(CLASS),
        W::Call(loader),
        W::Call(load),
        W::End,
        W::ArraySet(types),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

fn invoke<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(METHOD),
        W::LocalGet(TARGET),
        W::LocalGet(2),
        W::Call(l.invoke_model_operation(class)?),
        W::LocalSet(RESULT),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalTee(CAUSE));
    let ite = l.classes.load_builtin(Builtin::InvocationTargetException);
    l.type_test(ite, c);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(CAUSE),
        W::Call(virtual_call(
            Builtin::Throwable,
            "getCause",
            "()Ljava/lang/Throwable;",
            l,
        )?),
        W::LocalTee(CAUSE),
    ]);
    let re = l.classes.load_builtin(jmx(Jmx::ReflectionException));
    l.type_test(re, c);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(CAUSE),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    for target in [true, false] {
        for (cause, wrapper, what) in [
            (Builtin::Error, Jmx::RuntimeErrorException, "Error occurred"),
            (
                Builtin::RuntimeException,
                if target {
                    Jmx::MBeanException
                } else {
                    Jmx::RuntimeOperationsException
                },
                if target {
                    "RuntimeException thrown"
                } else {
                    "RuntimeException occurred"
                },
            ),
            (
                Builtin::IllegalAccessException,
                Jmx::ReflectionException,
                "IllegalAccessException occurred",
            ),
            (
                Builtin::Exception,
                if target {
                    Jmx::MBeanException
                } else {
                    Jmx::ReflectionException
                },
                if target {
                    "Exception thrown"
                } else {
                    "Exception occurred"
                },
            ),
        ] {
            if target && cause == Builtin::IllegalAccessException {
                continue;
            }
            c.push(W::LocalGet(CAUSE));
            let ty = l.classes.load_builtin(cause);
            l.type_test(ty, c);
            c.extend([
                W::If(BlockType::Empty),
                W::Call(word(
                    &format!("{what} in RequiredModelMBean while trying to invoke operation "),
                    l,
                )),
                W::LocalGet(1),
                W::Call(l.concatenate_strings(2)),
                W::LocalSet(TEMP),
            ]);
            raise(wrapper, W::LocalGet(TEMP), l, c);
            c.push(W::End);
        }
        if target {
            c.push(W::Else);
        }
    }
    c.extend([
        W::End,
        W::LocalGet(CAUSE),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(())
}
