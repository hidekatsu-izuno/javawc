//! Descriptor-backed attributes and accessor operations. A write captures
//! the previous value before calling the setter and notifying listeners.
use super::cache::{DESC, RESULT, TEMP};
use super::*;
use crate::wasm::bytecode::instant::static_call;
const NAME: u32 = 2;
const META: u32 = 3;
const TYPE: u32 = 8;
const GETTER: u32 = 9;
const SETTER: u32 = 10;
const OLD: u32 = 11;
const PERIOD: u32 = 12;
const ATTR: Builtin = jmx(Jmx::Attribute);
const META_TYPE: Builtin = builtin(ModelMBeanAttributeInfo);
const TEXT: &str = "()Ljava/lang/String;";
const GET: &str = "(Ljava/lang/String;)Ljava/lang/Object;";
const INVOKE: &str = "(Ljava/lang/String;[Ljava/lang/Object;[Ljava/lang/String;)Ljava/lang/Object;";

pub(super) fn emit<R: Read + Seek>(
    n: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let set = n.starts_with("set");
    let (action, param) = match n {
        "getAttribute" => ("get attribute", "attributeName"),
        "setAttribute" => ("set an attribute", "attribute"),
        "getAttributes" => ("get attributes", "attributeNames"),
        _ => ("set attributes", "attributes"),
    };
    c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    error(
        Jmx::RuntimeOperationsException,
        Builtin::IllegalArgumentException,
        &format!("Exception occurred trying to {action} of a RequiredModelMBean"),
        &format!("{param} must not be null"),
        l,
        c,
    );
    c.push(W::End);
    if n.ends_with('s') {
        return super::super::super::registry::factory::attributes(class, set, l, c);
    }
    if set {
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(ATTR, "getName", TEXT, l)?),
            W::LocalSet(NAME),
            W::LocalGet(1),
            W::Call(virtual_call(ATTR, "getValue", "()Ljava/lang/Object;", l)?),
            W::LocalSet(RESULT),
        ]);
    } else {
        c.extend([
            W::LocalGet(1),
            W::LocalSet(NAME),
            W::Block(BlockType::Empty),
        ]);
        exceptions::open_catch(c);
    }
    field(class, INFO, 0, c);
    c.extend([
        W::LocalGet(NAME),
        W::Call(virtual_call(
            API,
            "getAttribute",
            "(Ljava/lang/String;)Ljavax/management/modelmbean/ModelMBeanAttributeInfo;",
            l,
        )?),
        W::LocalTee(META),
        W::RefIsNull,
    ]);
    if set {
        missing("setAttribute failed: ", " is not found ", l, c);
    } else {
        missing(
            "getAttribute failed: ModelMBeanAttributeInfo not found for ",
            "",
            l,
            c,
        );
    }
    c.extend([
        W::LocalGet(META),
        W::Call(virtual_call(META_TYPE, "getDescriptor", cache::READ, l)?),
        W::LocalSet(DESC),
        W::LocalGet(META),
        W::Call(virtual_call(
            META_TYPE,
            if set { "isWritable" } else { "isReadable" },
            "()Z",
            l,
        )?),
        W::I32Eqz,
    ]);
    if set {
        missing("setAttribute failed: ", " is not writable ", l, c);
    } else {
        missing("getAttribute failed: ", " is not readable ", l, c);
    }
    c.extend([
        W::LocalGet(META),
        W::Call(virtual_call(META_TYPE, "getType", TEXT, l)?),
        W::LocalSet(TYPE),
    ]);
    if set {
        write(class, l, c)?;
    } else {
        read(class, l, c)?;
    }
    let mut locals = vec![PAYLOAD; 10];
    locals.push(ValType::I64);
    Ok(locals)
}

fn missing<R: Read + Seek>(before: &str, after: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::If(BlockType::Empty),
        W::Call(word(before, l)),
        W::LocalGet(NAME),
        W::Call(word(after, l)),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(TEMP),
    ]);
    exceptions::throw_new_with_message(
        l.exception(jmx(Jmx::AttributeNotFound)),
        W::LocalGet(TEMP),
        c,
    );
    c.push(W::End);
}

fn read<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    cache::resolve(class, PERIOD, l, c)?;
    c.extend([W::LocalGet(RESULT), W::RefIsNull, W::If(BlockType::Empty)]);
    cache::text("getMethod", l, c)?;
    c.extend([W::LocalTee(GETTER), W::RefIsNull, W::If(BlockType::Empty)]);
    cache::get("value", l, c)?;
    c.extend([W::LocalTee(RESULT), W::RefIsNull, W::If(BlockType::Empty)]);
    cache::get("default", l, c)?;
    c.extend([
        W::LocalSet(RESULT),
        W::End,
        W::Else,
        W::LocalGet(0),
        W::LocalGet(GETTER),
    ]);
    for ty in ["[Ljava/lang/Object;", "[Ljava/lang/String;"] {
        c.push(W::ArrayNewFixed {
            array_type_index: l.classes.load(ty)?,
            array_size: 0,
        });
    }
    c.extend([
        W::Call(virtual_call(THIS, "invoke", INVOKE, l)?),
        W::LocalTee(RESULT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    cache::store(class, "attribute", false, l, c)?;
    c.extend([W::End, W::End, W::End]);
    validate(false, class, l, c)?;
    c.push(W::Br(2));
    exceptions::close_catch(c);
    c.push(W::LocalSet(TEMP));
    for ty in [
        jmx(Jmx::MBeanException),
        jmx(Jmx::AttributeNotFound),
        Builtin::Exception,
    ] {
        c.push(W::LocalGet(TEMP));
        let tyid = l.classes.load_builtin(ty);
        l.type_test(tyid, c);
        if ty == Builtin::Exception {
            c.push(W::I32Eqz);
        }
        c.extend([
            W::If(BlockType::Empty),
            W::LocalGet(TEMP),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
    }
    c.extend([
        NULL,
        NULL,
        W::Call(word(
            "An exception occurred while trying to get an attribute value: ",
            l,
        )),
        W::LocalGet(TEMP),
        W::Call(virtual_call(Builtin::Throwable, "getMessage", TEXT, l)?),
        W::Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?),
        W::Call(l.concatenate_strings(2)),
        W::I32Const(0),
        NULL,
        W::LocalGet(TEMP),
        W::StructNew(l.exception(jmx(Jmx::MBeanException))),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(RESULT),
    ]);
    Ok(())
}

fn write<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    cache::text("setMethod", l, c)?;
    c.push(W::LocalSet(SETTER));
    cache::text("getMethod", l, c)?;
    c.extend([W::LocalSet(GETTER), W::Block(BlockType::Empty)]);
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(0),
        W::LocalGet(NAME),
        W::Call(virtual_call(THIS, "getAttribute", GET, l)?),
        W::LocalSet(OLD),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::Drop,
        W::Call(word("Unknown", l)),
        W::LocalSet(OLD),
        W::End,
        W::LocalGet(SETTER),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    validate(true, class, l, c)?;
    c.extend([
        W::Else,
        W::LocalGet(0),
        W::LocalGet(SETTER),
        W::LocalGet(RESULT),
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/Object;")?,
            array_size: 1,
        },
        W::LocalGet(TYPE),
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/String;")?,
            array_size: 1,
        },
        W::Call(virtual_call(THIS, "invoke", INVOKE, l)?),
        W::Drop,
        W::End,
    ]);
    cache::limit(class, l, c)?;
    c.extend([
        W::LocalGet(SETTER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(GETTER),
        W::RefIsNull,
        W::I32Eqz,
    ]);
    cache::enabled(l, c);
    c.extend([
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::Call(word(
            "No setMethod field is defined in the descriptor for ",
            l,
        )),
        W::LocalGet(NAME),
        W::Call(word(" attribute and caching is not enabled for it", l)),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(TEMP),
        NULL,
        NULL,
        NULL,
        W::I32Const(0),
        NULL,
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(jmx(Jmx::ServiceNotFound)),
        NULL,
        W::LocalGet(TEMP),
        false,
    ));
    c.extend([
        W::StructNew(l.exception(jmx(Jmx::MBeanException))),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    cache::store(class, "attribute", true, l, c)?;
    c.push(W::Else);
    cache::store(class, "attribute", false, l, c)?;
    c.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(NAME),
        W::LocalGet(OLD),
        W::StructNew(l.builtin_instance(ATTR)),
        W::LocalGet(1),
        W::Call(virtual_call(
            THIS,
            "sendAttributeChangeNotification",
            "(Ljavax/management/Attribute;Ljavax/management/Attribute;)V",
            l,
        )?),
    ]);
    Ok(())
}

fn validate<R: Read + Seek>(
    set: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let get = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", l)?;
    let name = virtual_call(Builtin::Class, "getName", TEXT, l)?;
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(RESULT),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(RESULT),
        W::Call(get),
        W::Call(name),
        W::LocalSet(TEMP),
        W::LocalGet(TYPE),
        W::LocalGet(TEMP),
        W::Call(l.string_equals()),
        W::BrIf(0),
        W::Block(BlockType::Empty),
    ]);
    // Only the read path maps primitive names to wrappers. Direct writes
    // ask the server repository when Class.forName cannot resolve the type.
    if !set {
        for p in Primitive::VALUES {
            c.extend([
                W::Call(word(p.name(), l)),
                W::LocalGet(TYPE),
                W::Call(l.string_equals()),
                W::If(BlockType::Empty),
                W::LocalGet(RESULT),
            ]);
            let ty = l.classes.load_builtin(Builtin::Wrapper(p));
            l.type_test(ty, c);
            c.extend([W::BrIf(2), W::Br(1), W::End]);
        }
    }
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(TYPE),
        W::I32Const(1),
        W::LocalGet(if set { 0 } else { RESULT }),
        W::Call(get),
        W::Call(virtual_call(
            Builtin::Class,
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
        W::Call(static_call(
            class,
            Builtin::Class,
            "forName",
            "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
            l,
        )?),
        W::LocalGet(RESULT),
        W::Call(virtual_call(
            Builtin::Class,
            "isInstance",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::BrIf(3),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalTee(3));
    let ty = l.classes.load_builtin(if set {
        Builtin::ClassNotFoundException
    } else {
        Builtin::Exception
    });
    l.type_test(ty, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    if set {
        c.extend([
            W::LocalGet(0),
            W::Call(
                l.virtual_call(
                    class,
                    &crate::java::classfile::MethodRef {
                        class: THIS.name().into(),
                        name: "getClassLoaderRepository".into(),
                        descriptor: REPO.into(),
                    },
                    false,
                )?
                .0,
            ),
            W::LocalTee(META),
            W::RefIsNull,
            W::BrIf(1),
        ]);
        exceptions::open_catch(c);
        c.extend([
            W::LocalGet(META),
            W::LocalGet(TYPE),
            W::Call(virtual_call(
                jmx(Jmx::LoaderRepo),
                "loadClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                l,
            )?),
            W::LocalGet(RESULT),
            W::Call(virtual_call(
                Builtin::Class,
                "isInstance",
                "(Ljava/lang/Object;)Z",
                l,
            )?),
            W::BrIf(3),
            W::Br(2),
        ]);
        exceptions::close_catch(c);
        c.push(W::LocalTee(META));
        l.type_test(ty, c);
        c.extend([W::BrIf(1), W::LocalGet(META), W::Throw(exceptions::TAG)]);
    }
    c.push(W::End);
    if set {
        c.extend([
            W::LocalGet(TYPE),
            W::Call(word(" expected, ", l)),
            W::LocalGet(TEMP),
            W::Call(word(" received.", l)),
            W::Call(l.concatenate_strings(4)),
            W::LocalSet(TEMP),
        ]);
        exceptions::throw_new_with_message(
            l.exception(jmx(Jmx::InvalidAttribute)),
            W::LocalGet(TEMP),
            c,
        );
    } else {
        error(
            Jmx::MBeanException,
            jmx(Jmx::InvalidAttribute),
            "An exception occurred while trying to get an attribute value through a RequiredModelMBean",
            "Wrong value type received for get attribute",
            l,
            c,
        );
    }
    c.push(W::End);
    Ok(())
}
