//! MBeanServer.deserialize opens an ObjectInputStream and leaves all object
//! and primitive reads to the caller. Only the resolver is loader-specific.
use super::*;
use crate::wasm::bytecode::{
    documents::{cast, nonnull},
    resource::{object_input, serialization},
};
use W::*;
use wasm_encoder::HeapType;

const EMPTY: BlockType = BlockType::Empty;
const LOADER: u32 = object_input::FIELDS.len() as u32;
const FOR_NAME: &str = "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;";
const GET_LOADER: &str = "()Ljava/lang/ClassLoader;";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode) enum Lookup {
    Bean,
    Repository,
    Named,
}

pub(super) fn open<R: Read + Seek>(
    class: u32,
    kind: Lookup,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Only javawc's concrete MBeanServer supplies the implementation.
    if l.classes.builtin(class) == Some(builtin(Server)) {
        exceptions::throw_new_with_message(
            l.exception(Builtin::UnsupportedOperationException),
            Call(word("Not supported.", l)),
            c,
        );
        return Ok(vec![]);
    }
    let bytes = if kind == Lookup::Named { 3 } else { 2 };
    let loader = bytes + 1;
    let temp = bytes + 2;
    let result = bytes + 3;
    // JmxMBeanServer resolves the two-argument overloads before the
    // MBeanInstantiator validates data. The named overload does the reverse.
    if kind == Lookup::Named {
        check_data(class, bytes, temp, l, c)?;
    }
    if kind == Lookup::Bean {
        c.extend([
            LocalGet(0),
            LocalGet(1),
            Call(virtual_call(
                builtin(Server),
                "getClassLoaderFor",
                "(Ljavax/management/ObjectName;)Ljava/lang/ClassLoader;",
                l,
            )?),
            LocalSet(loader),
        ]);
    } else {
        c.extend([LocalGet(1), RefIsNull]);
        invalid_if(class, temp, "Null className passed in parameter", l, c)?;
        c.push(Block(EMPTY));
        exceptions::open_catch(c);
        if kind == Lookup::Repository {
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
        } else {
            named_class(class, loader, temp, l, c)?;
        }
        c.extend([
            Call(virtual_call(
                Builtin::Class,
                "getClassLoader",
                GET_LOADER,
                l,
            )?),
            LocalSet(loader),
            Br(2),
        ]);
        catch_only(Builtin::ClassNotFoundException, temp, l, c);
        let (wrapper, init) = collections::constructor(
            class,
            builtin(ReflectionException),
            "(Ljava/lang/Exception;Ljava/lang/String;)V",
            l,
        )?;
        c.extend([StructNewDefault(wrapper), LocalTee(result), LocalGet(temp)]);
        if kind == Lookup::Repository {
            c.push(Call(word(
                "The given class could not be loaded by the default loader repository",
                l,
            )));
        } else {
            c.extend([
                LocalGet(2),
                RefIsNull,
                If(BlockType::Result(PAYLOAD)),
                Call(word("The MBean class could not be loaded", l)),
                Else,
                Call(word("The MBean class could not be loaded by the ", l)),
                LocalGet(2),
                Call(virtual_call(NAME, "toString", STR, l)?),
                Call(word(" class loader", l)),
                Call(l.concatenate_strings(3)),
                End,
            ]);
        }
        c.extend([Call(init), LocalGet(result), Throw(TAG), End]);
    }
    if kind != Lookup::Named {
        check_data(class, bytes, temp, l, c)?;
    }
    let (buf, new_buf) =
        collections::constructor(class, Builtin::ByteArrayInputStream, "([B)V", l)?;
    let (_, init) = collections::constructor(
        class,
        Builtin::ObjectInputStream,
        "(Ljava/io/InputStream;)V",
        l,
    )?;
    let stream = l.builtin_instance(builtin(ServerInput));
    c.extend([
        StructNewDefault(buf),
        LocalTee(temp),
        LocalGet(bytes),
        Call(new_buf),
    ]);
    exceptions::open_catch(c);
    c.extend([
        StructNewDefault(stream),
        LocalTee(result),
        LocalGet(temp),
        Call(init),
        LocalGet(result),
        cast(stream),
        LocalGet(loader),
        StructSet {
            struct_type_index: stream,
            field_index: LOADER,
        },
        LocalGet(result),
        Return,
    ]);
    catch_only(Builtin::IOException, temp, l, c);
    exceptions::throw_new_with_message(
        l.exception(builtin(OperationsException)),
        Call(word(
            "An IOException occurred trying to de-serialize the data",
            l,
        )),
        c,
    );
    Ok(vec![PAYLOAD; 3])
}

fn named_class<R: Read + Seek>(
    class: u32,
    loader: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([LocalGet(2), RefIsNull, If(EMPTY)]);
    field(class, OUTER, 0, c);
    c.extend([
        Call(l.object_class_function()),
        Call(virtual_call(
            Builtin::Class,
            "getClassLoader",
            GET_LOADER,
            l,
        )?),
        LocalSet(loader),
        Else,
    ]);
    // MBeanInstantiator asks the loader repository directly. A missing
    // entry becomes a ClassNotFoundException wrapped by ReflectionException.
    lookup(class, 2, l, c)?;
    c.extend([LocalTee(temp), RefIsNull, I32Eqz, If(EMPTY)]);
    field(l.classes.load_builtin(builtin(Record)), RECEIVER, temp, c);
    c.extend([
        LocalSet(loader),
        End,
        LocalGet(loader),
        RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::ClassLoader),
        )),
        I32Eqz,
        If(EMPTY),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::ClassNotFoundException),
        LocalGet(1),
        c,
    );
    c.extend([
        End,
        End,
        LocalGet(1),
        I32Const(0),
        LocalGet(loader),
        Call(static_method(
            class,
            Builtin::Class,
            "forName",
            FOR_NAME,
            l,
        )?),
    ]);
    Ok(())
}

fn check_data<R: Read + Seek>(
    class: u32,
    bytes: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([LocalGet(bytes), RefIsNull]);
    invalid_if(class, temp, "Null data passed in parameter", l, c)?;
    c.extend([
        LocalGet(bytes),
        cast(l.classes.load("[B")?),
        ArrayLen,
        I32Eqz,
    ]);
    invalid_if(class, temp, "Empty data passed in parameter", l, c)
}

fn invalid_if<R: Read + Seek>(
    class: u32,
    temp: u32,
    text: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (wrapper, init) = collections::constructor(
        class,
        builtin(RuntimeOperationsException),
        "(Ljava/lang/RuntimeException;Ljava/lang/String;)V",
        l,
    )?;
    c.extend([
        If(EMPTY),
        StructNewDefault(wrapper),
        LocalTee(temp),
        StructNewDefault(l.exception(Builtin::IllegalArgumentException)),
        Call(word(text, l)),
        Call(init),
        LocalGet(temp),
        Throw(TAG),
        End,
    ]);
    Ok(())
}

fn catch_only<R: Read + Seek>(
    kind: Builtin,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    exceptions::close_catch(c);
    c.extend([
        LocalTee(temp),
        RefTestNonNull(HeapType::Concrete(l.exception(kind))),
        I32Eqz,
        If(EMPTY),
        LocalGet(temp),
        Throw(TAG),
        End,
    ]);
}

pub(super) fn resolve<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, LOADER, 0, c);
    c.extend([LocalTee(2), RefIsNull, I32Eqz, If(EMPTY)]);
    nonnull(1, l, c);
    c.extend([
        LocalGet(1),
        Call(virtual_call(serialization::DESCRIPTOR, "getName", STR, l)?),
        I32Const(0),
        LocalGet(2),
        Call(static_method(
            class,
            Builtin::Class,
            "forName",
            FOR_NAME,
            l,
        )?),
        Return,
        End,
    ]);
    // The standard resolver uses the same scratch reference in slot 2.
    object_input::graph::resolve_class(l, c)
}
