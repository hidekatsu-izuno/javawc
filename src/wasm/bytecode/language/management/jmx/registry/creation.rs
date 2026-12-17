//! Resolve public constructors through each server's repository or a named loader.
use super::*;
use crate::wasm::bytecode::documents::cast;
use W::*;
const E: BlockType = BlockType::Empty;
const LOADER: &str = "Ljavax/management/ObjectName;";
const ARGS: &str = "[Ljava/lang/Object;[Ljava/lang/String;";

pub(super) fn domains<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let strings = l.classes.load("[Ljava/lang/String;")?;
    allocate(class, SET, "()V", &[], 1, l, c)?;
    c.push(LocalSet(1));
    field(class, TABLE, 0, c);
    c.extend([
        Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", l)?),
        Call(virtual_call(
            SET_API,
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        LocalSet(2),
        Block(E),
        Loop(E),
        LocalGet(2),
        Call(virtual_call(ITERATOR, "hasNext", "()Z", l)?),
        I32Eqz,
        BrIf(1),
        LocalGet(1),
        LocalGet(2),
        Call(virtual_call(ITERATOR, "next", "()Ljava/lang/Object;", l)?),
        Call(virtual_call(NAME, "getDomain", STR, l)?),
        Call(virtual_call(SET, "add", "(Ljava/lang/Object;)Z", l)?),
        Drop,
        Br(0),
        End,
        End,
        LocalGet(1),
        I32Const(0),
        ArrayNewDefault(strings),
        Call(virtual_call(
            SET,
            "toArray",
            "([Ljava/lang/Object;)[Ljava/lang/Object;",
            l,
        )?),
    ]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn construct<R: Read + Seek>(
    class: u32,
    create: bool,
    named: bool,
    params: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    values::checked_null(1, l, c);
    if create {
        c.extend([LocalGet(0), LocalGet(0), LocalGet(1)]);
        let mut desc = String::from("(Ljava/lang/String;");
        if named {
            desc.push_str(LOADER);
            c.push(LocalGet(3));
        }
        if params {
            desc.push_str(ARGS);
            let arg = 3 + named as u32;
            c.extend([LocalGet(arg), LocalGet(arg + 1)]);
        }
        desc.push_str(")Ljava/lang/Object;");
        c.extend([Call(virtual_call(builtin(Server),"instantiate",&desc,l)?),LocalGet(2),
            Call(virtual_call(builtin(Server),"registerMBean","(Ljava/lang/Object;Ljavax/management/ObjectName;)Ljavax/management/ObjectInstance;",l)?)]);
        return Ok(vec![]);
    }
    let arg = 2 + named as u32;
    let loader = arg + 2 * params as u32;
    let (ty, types, item, cause, scratch, index) = (
        loader + 1,
        loader + 2,
        loader + 3,
        loader + 4,
        loader + 5,
        loader + 6,
    );
    let classes = l.classes.load("[Ljava/lang/Class;")?;
    let resolve = static_method(
        class,
        Builtin::Class,
        "forName",
        "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
        l,
    )?;
    // A missing named loader is an InstanceNotFoundException, not a constructor failure.
    if named {
        c.extend([
            LocalGet(0),
            LocalGet(2),
            Call(virtual_call(
                builtin(Server),
                "getClassLoader",
                "(Ljavax/management/ObjectName;)Ljava/lang/ClassLoader;",
                l,
            )?),
            LocalSet(loader),
        ]);
    }
    exceptions::open_catch(c);
    if named {
        c.extend([LocalGet(1), I32Const(0), LocalGet(loader), Call(resolve)]);
    } else {
        c.extend([
            LocalGet(0),
            Call(virtual_call(
                builtin(Server),
                "getClassLoaderRepository",
                "()Ljavax/management/loading/ClassLoaderRepository;",
                l,
            )?),
            LocalGet(1),
            Call(virtual_call(
                builtin(LoaderRepo),
                "loadClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                l,
            )?),
        ]);
    }
    c.push(LocalSet(ty));
    if params {
        let sig = arg + 1;
        let strings = l.classes.load("[Ljava/lang/String;")?;
        c.extend([
            LocalGet(ty),
            Call(virtual_call(
                Builtin::Class,
                "getClassLoader",
                "()Ljava/lang/ClassLoader;",
                l,
            )?),
            LocalSet(loader),
            LocalGet(sig),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(sig),
            cast(strings),
            ArrayLen,
            ArrayNewDefault(classes),
            LocalSet(types),
            Block(E),
            Loop(E),
            LocalGet(index),
            LocalGet(sig),
            cast(strings),
            ArrayLen,
            I32GeU,
            BrIf(1),
            LocalGet(sig),
            cast(strings),
            LocalGet(index),
            ArrayGet(strings),
            LocalSet(item),
            LocalGet(types),
            cast(classes),
            LocalGet(index),
            Block(BlockType::Result(PAYLOAD)),
        ]);
        for primitive in Primitive::VALUES {
            c.extend([
                Call(word(primitive.name(), l)),
                LocalGet(item),
                Call(l.string_equals()),
                If(E),
                Call(l.primitive_mirror(primitive).1),
                Br(1),
                End,
            ]);
        }
        c.extend([
            LocalGet(item),
            I32Const(0),
            LocalGet(loader),
            Call(resolve),
            End,
            ArraySet(classes),
            LocalGet(index),
            I32Const(1),
            I32Add,
            LocalSet(index),
            Br(0),
            End,
            End,
            End,
        ]);
    }
    c.extend([
        LocalGet(ty),
        LocalGet(types),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
        I32Const(0),
        ArrayNewDefault(classes),
        Else,
        LocalGet(types),
        End,
        Call(virtual_call(
            Builtin::Class,
            "getConstructor",
            "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;",
            l,
        )?),
        if params {
            LocalGet(arg)
        } else {
            RefNull(NULL_REF)
        },
        Call(virtual_call(
            Builtin::ReflectConstructor,
            "newInstance",
            "([Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        Return,
    ]);
    exceptions::close_catch(c);
    c.push(LocalSet(cause));
    c.push(LocalGet(cause));
    let invocation = l.classes.load_builtin(Builtin::InvocationTargetException);
    l.type_test(invocation, c);
    c.extend([
        If(E),
        LocalGet(cause),
        Call(virtual_call(
            Builtin::Throwable,
            "getCause",
            "()Ljava/lang/Throwable;",
            l,
        )?),
        LocalSet(cause),
    ]);
    for (base, wrapper, desc) in [
        (
            Builtin::RuntimeException,
            RuntimeMBeanException,
            "(Ljava/lang/RuntimeException;)V",
        ),
        (
            Builtin::Error,
            RuntimeErrorException,
            "(Ljava/lang/Error;)V",
        ),
        (
            Builtin::Exception,
            MBeanException,
            "(Ljava/lang/Exception;)V",
        ),
    ] {
        let id = l.classes.load_builtin(base);
        c.push(LocalGet(cause));
        l.type_test(id, c);
        c.push(If(E));
        allocate(class, builtin(wrapper), desc, &[cause], scratch, l, c)?;
        c.extend([Throw(TAG), End]);
    }
    c.extend([LocalGet(cause), Throw(TAG), End, LocalGet(cause)]);
    let id = l.classes.load_builtin(Builtin::Exception);
    l.type_test(id, c);
    c.push(If(E));
    allocate(
        class,
        builtin(ReflectionException),
        "(Ljava/lang/Exception;)V",
        &[cause],
        scratch,
        l,
        c,
    )?;
    c.extend([Throw(TAG), End, LocalGet(cause), Throw(TAG)]);
    let mut locals = vec![PAYLOAD; 6];
    locals.push(ValType::I32);
    Ok(locals)
}
