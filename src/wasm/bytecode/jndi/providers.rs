//! NamingManager and DirectoryManager state is scoped to the linked application.
use super::super::{Value, instant::static_call, naming::Class as Naming};
use super::*;
const OBJECT_FACTORY: Builtin = Builtin::Naming(Naming::ObjectFactory);
pub(super) const OBJECT_METHOD: &str = "(Ljava/lang/Object;Ljavax/naming/Name;Ljavax/naming/Context;Ljava/util/Hashtable;)Ljava/lang/Object;";

fn global<R: Read + Seek>(initial: bool, l: &mut Linker<R>) -> u32 {
    let i = usize::from(initial);
    if let Some(slot) = l.jndi_builders[i] {
        return slot;
    }
    let owner = if initial {
        FactoryBuilder
    } else {
        ObjectBuilder
    };
    let slot = l.builtin_global(owner.name(), Value::Ref(0));
    l.jndi_builders[i] = Some(slot);
    slot
}

pub(super) fn builder<R: Read + Seek>(
    _class: u32,
    initial: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let slot = global(initial, l);
    c.extend([
        W::GlobalGet(slot),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        W::GlobalGet(slot),
        W::LocalGet(0),
    ]);
    if initial {
        c.extend([
            W::Call(call(
                B(FactoryBuilder),
                "createInitialContextFactory",
                "(Ljava/util/Hashtable;)Ljavax/naming/spi/InitialContextFactory;",
                l,
            )?),
            W::LocalGet(0),
            W::Call(call(B(Factory), "getInitialContext", FACTORY, l)?),
        ]);
    } else {
        c.extend([
            W::LocalGet(3),
            W::Call(call(
                B(ObjectBuilder),
                "createObjectFactory",
                "(Ljava/lang/Object;Ljava/util/Hashtable;)Ljavax/naming/spi/ObjectFactory;",
                l,
            )?),
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(3),
            W::Call(call(OBJECT_FACTORY, "getObjectInstance", OBJECT_METHOD, l)?),
        ]);
    }
    c.extend([W::Return, W::End]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    owner: Class,
    name: &str,
    d: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match name {
        "<init>" => {}
        "hasInitialContextFactoryBuilder" => {
            c.extend([W::GlobalGet(global(true, l)), W::RefIsNull, W::I32Eqz])
        }
        "setObjectFactoryBuilder" | "setInitialContextFactoryBuilder" => {
            let slot = global(name.starts_with("setInitial"), l);
            c.extend([W::GlobalGet(slot), W::RefIsNull, W::I32Eqz, W::If(E)]);
            throw(Builtin::IllegalStateException, l, c);
            c.extend([W::End, W::LocalGet(0), W::GlobalSet(slot)]);
        }
        "getContinuationContext" | "getContinuationDirContext" => {
            super::super::documents::nonnull(0, l, c);
            let cpe = Builtin::Naming(Naming::CannotProceedException);
            c.extend([
                W::LocalGet(0),
                W::Call(call(
                    Builtin::Naming(Naming::NamingException),
                    "getResolvedObj",
                    "()Ljava/lang/Object;",
                    l,
                )?),
                W::LocalGet(0),
                W::Call(call(cpe, "getAltName", "()Ljavax/naming/Name;", l)?),
                W::LocalGet(0),
                W::Call(call(cpe, "getAltNameCtx", "()Ljavax/naming/Context;", l)?),
                W::LocalGet(0),
                W::Call(call(cpe, "getEnvironment", "()Ljava/util/Hashtable;", l)?),
                W::Call(static_call(
                    class,
                    B(Manager),
                    "getObjectInstance",
                    OBJECT_METHOD,
                    l,
                )?),
                W::LocalTee(1),
            ]);
            let expected = l.classes.load_builtin(if owner == Manager {
                CTX
            } else {
                Builtin::JndiDir(super::super::jndidir::Class::DirContext)
            });
            l.type_test(expected, c);
            c.extend([
                W::If(E),
                W::LocalGet(1),
                W::Return,
                W::End,
                W::LocalGet(0),
                W::Throw(super::super::exceptions::TAG),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        "getURLContext" => {
            // Match the standard prefix.scheme.schemeURLContextFactory naming convention.
            let table = Builtin::by_name("java/util/Hashtable").unwrap();
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(E),
                NIL,
                W::Return,
                W::End,
                W::LocalGet(1),
                W::Call(word("java.naming.factory.url.pkgs", l)),
                W::Call(call(table, "get", GET, l)?),
                W::LocalTee(2),
                W::RefIsNull,
                W::If(E),
                NIL,
                W::Return,
                W::End,
            ]);
            let concat = call(
                Builtin::String,
                "concat",
                "(Ljava/lang/String;)Ljava/lang/String;",
                l,
            )?;
            c.extend([
                W::LocalGet(2),
                W::Call(word(".", l)),
                W::Call(concat),
                W::LocalGet(0),
                W::Call(concat),
                W::Call(word(".", l)),
                W::Call(concat),
                W::LocalGet(0),
                W::Call(concat),
                W::Call(word("URLContextFactory", l)),
                W::Call(concat),
                W::LocalSet(2),
            ]);
            dispatch(
                class,
                OBJECT_FACTORY,
                "getObjectInstance",
                OBJECT_METHOD,
                2,
                3,
                &[4, 4, 4, 1],
                l,
                c,
            )?;
            c.push(NIL);
            return Ok(vec![PAYLOAD; 3]);
        }
        "getControlInstance" | "getObjectInstance" | "getStateToBind" => {
            let control = owner == ControlFactory;
            let object = name == "getObjectInstance";
            let (key, service, desc, args, env, base): (_, _, _, &[u32], _, _) = if control {
                (
                    "java.naming.factory.control",
                    B(ControlFactory),
                    "(Ljavax/naming/ldap/Control;)Ljavax/naming/ldap/Control;",
                    &[0],
                    2,
                    3,
                )
            } else {
                (
                    if object {
                        "java.naming.factory.object"
                    } else {
                        "java.naming.factory.state"
                    },
                    B(if object { DirFactory } else { DirState }),
                    d,
                    &[0, 1, 2, 3, 4],
                    3,
                    5,
                )
            };
            let (array, index, provider, instance) = (base, base + 1, base + 2, base + 3);
            if object {
                let slot = global(false, l);
                c.extend([
                    W::GlobalGet(slot),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(E),
                    W::GlobalGet(slot),
                    W::LocalGet(0),
                    W::LocalGet(3),
                    W::Call(call(
                        B(ObjectBuilder),
                        "createObjectFactory",
                        "(Ljava/lang/Object;Ljava/util/Hashtable;)Ljavax/naming/spi/ObjectFactory;",
                        l,
                    )?),
                    W::LocalTee(instance),
                ]);
                let dir = l.classes.load_builtin(service);
                l.type_test(dir, c);
                c.push(W::If(E));
                for (target, signature, count) in
                    [(service, d, 5), (OBJECT_FACTORY, OBJECT_METHOD, 4)]
                {
                    c.push(W::LocalGet(instance));
                    c.extend((0..count).map(W::LocalGet));
                    c.extend([W::Call(call(target, name, signature, l)?), W::Return]);
                    if count == 5 {
                        c.push(W::End);
                    }
                }
                c.push(W::End);

                let reference = Builtin::Naming(Naming::Reference);
                let referenceable = Builtin::Naming(Naming::Referenceable);
                let ty = l.classes.load_builtin(reference);
                let indirect = l.classes.load_builtin(referenceable);
                c.push(W::LocalGet(0));
                l.type_test(ty, c);
                c.extend([
                    W::If(E),
                    W::LocalGet(0),
                    W::LocalSet(array),
                    W::Else,
                    W::LocalGet(0),
                ]);
                l.type_test(indirect, c);
                c.extend([
                    W::If(E),
                    W::LocalGet(0),
                    W::Call(call(
                        referenceable,
                        "getReference",
                        "()Ljavax/naming/Reference;",
                        l,
                    )?),
                    W::LocalSet(array),
                    W::End,
                    W::End,
                    W::LocalGet(array),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(E),
                    W::LocalGet(array),
                    W::Call(call(
                        reference,
                        "getFactoryClassName",
                        "()Ljava/lang/String;",
                        l,
                    )?),
                    W::LocalTee(provider),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(E),
                ]);
                dispatch(
                    class,
                    service,
                    name,
                    desc,
                    provider,
                    instance,
                    &[array, 1, 2, 3, 4],
                    l,
                    c,
                )?;
                c.extend([W::LocalGet(0), W::Return, W::End, W::End]);
            }
            let ty = l.classes.load("[Ljava/lang/String;")?;
            c.extend([
                W::LocalGet(env),
                W::RefIsNull,
                W::I32Eqz,
                W::If(E),
                W::LocalGet(env),
                W::Call(word(key, l)),
                W::Call(call(
                    Builtin::by_name("java/util/Hashtable").unwrap(),
                    "get",
                    GET,
                    l,
                )?),
                W::LocalTee(array),
                W::RefIsNull,
                W::I32Eqz,
                W::If(E),
                W::LocalGet(array),
                W::Call(word(":", l)),
                W::Call(call(
                    Builtin::String,
                    "split",
                    "(Ljava/lang/String;)[Ljava/lang/String;",
                    l,
                )?),
                W::LocalSet(array),
                W::Block(E),
                W::Loop(E),
                W::LocalGet(index),
                W::LocalGet(array),
                cast(ty),
                W::ArrayLen,
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(array),
                cast(ty),
                W::LocalGet(index),
                W::ArrayGet(ty),
                W::LocalSet(provider),
            ]);
            dispatch(class, service, name, desc, provider, instance, args, l, c)?;
            c.extend([
                W::LocalGet(index),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(index),
                W::Br(0),
                W::End,
                W::End,
                W::End,
                W::End,
                W::LocalGet(0),
            ]);
            if !control && !object {
                c.extend([
                    W::LocalGet(4),
                    W::StructNew(l.builtin_instance(B(DirResult))),
                ]);
            }
            return Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
