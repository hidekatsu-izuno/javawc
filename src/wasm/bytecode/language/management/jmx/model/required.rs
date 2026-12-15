//! RequiredModelMBean lifecycle and metadata. The registered flag is set by
//! postRegister, independently of the server reference saved by preRegister.
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    collections,
    documents::{cast, field, nonnull, virtual_call},
    exceptions::{self, PAYLOAD},
    link::NULL_REF,
};
mod attribute;
mod cache;
mod delivery;
mod notifications;
mod operation;
pub(super) const REPO: &str = "()Ljavax/management/loading/ClassLoaderRepository;";
const INFO: u32 = 0;
const RESOURCE: u32 = 1;
const SERVER: u32 = 2;
const REGISTERED: u32 = 3;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD];
pub(super) const SET: &str = "(Ljavax/management/modelmbean/ModelMBeanInfo;)V";
const API: Builtin = builtin(ModelMBeanInfo);
const THIS: Builtin = builtin(RequiredModelMBean);
const NULL: W<'static> = W::RefNull(NULL_REF);

fn put(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}
fn error<R: Read + Seek>(
    wrapper: Jmx,
    cause: Builtin,
    msg: &str,
    detail: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([NULL, NULL, W::Call(word(msg, l)), W::I32Const(0), NULL]);
    c.extend(exceptions::new_throwable(
        l.exception(cause),
        NULL,
        W::Call(word(detail, l)),
        false,
    ));
    c.extend([
        W::StructNew(l.exception(jmx(wrapper))),
        W::Throw(exceptions::TAG),
    ]);
}
pub(super) fn emit<R: Read + Seek>(
    n: &str,
    d: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let receiver = [W::LocalGet(0), cast(class)];
    match n {
        "<init>" if d == "()V" => {
            let desc = METHODS
                .iter()
                .find(|s| {
                    s.0 == ModelMBeanInfoSupport
                        && s.1 == "<init>"
                        && s.2.ends_with("NotificationInfo;)V")
                })
                .unwrap()
                .2;
            let (ty, init) =
                collections::constructor(class, builtin(ModelMBeanInfoSupport), desc, l)?;
            c.extend([
                W::StructNewDefault(ty),
                W::LocalTee(1),
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Object,
                    "getClass",
                    "()Ljava/lang/Class;",
                    l,
                )?),
                W::Call(virtual_call(
                    Builtin::Class,
                    "getName",
                    "()Ljava/lang/String;",
                    l,
                )?),
                W::Call(word("Default ModelMBean", l)),
                NULL,
                NULL,
                NULL,
                NULL,
                W::Call(init),
            ]);
            c.extend(receiver);
            c.extend([W::LocalGet(1), put(class, INFO)]);
            return Ok(vec![PAYLOAD]);
        }
        "<init>" => c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(THIS, "setModelMBeanInfo", SET, l)?),
        ]),
        "setModelMBeanInfo" => {
            c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
            error(
                Jmx::RuntimeOperationsException,
                Builtin::IllegalArgumentException,
                "Exception occurred trying to initialize the ModelMBeanInfo of the RequiredModelMBean",
                "ModelMBeanInfo must not be null",
                l,
                c,
            );
            c.push(W::End);
            field(class, REGISTERED, 0, c);
            c.push(W::If(BlockType::Empty));
            error(
                Jmx::RuntimeOperationsException,
                Builtin::IllegalStateException,
                "Exception occurred trying to set the ModelMBeanInfo of the RequiredModelMBean",
                "cannot call setModelMBeanInfo while ModelMBean is registered",
                l,
                c,
            );
            c.push(W::End);
            c.extend(receiver);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(API, "clone", "()Ljava/lang/Object;", l)?),
                put(class, INFO),
            ]);
        }
        "getMBeanInfo" => {
            field(class, INFO, 0, c);
            c.push(W::Call(virtual_call(
                API,
                "clone",
                "()Ljava/lang/Object;",
                l,
            )?));
        }
        "getAttribute" | "setAttribute" | "getAttributes" | "setAttributes" => {
            return attribute::emit(n, class, l, c);
        }
        "invoke" => return operation::emit(class, l, c),
        "getNotificationInfo" => return notifications::emit(class, l, c),
        "setManagedResource" => {
            let (ty, init) = collections::constructor(
                class,
                builtin(InvalidTargetObjectTypeException),
                "(Ljava/lang/String;)V",
                l,
            )?;
            c.extend([
                W::Call(word("objectReference", l)),
                W::LocalGet(2),
                W::Call(virtual_call(
                    Builtin::String,
                    "equalsIgnoreCase",
                    "(Ljava/lang/String;)Z",
                    l,
                )?),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::StructNewDefault(ty),
                W::LocalTee(3),
                W::LocalGet(2),
                W::Call(init),
                W::LocalGet(3),
                W::Throw(exceptions::TAG),
                W::End,
            ]);
            c.extend(receiver);
            c.extend([W::LocalGet(1), put(class, RESOURCE)]);
            return Ok(vec![PAYLOAD]);
        }
        "load" | "store" => {
            let msg = "Persistence not supported for this MBean";
            error(
                Jmx::MBeanException,
                jmx(Jmx::ServiceNotFound),
                msg,
                msg,
                l,
                c,
            );
        }
        "getClassLoaderRepository" => {
            field(class, SERVER, 0, c);
            c.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
            let msg = if l.classes.target_release() >= 15 {
                W::Call(word(
                    r#"Cannot invoke "javax.management.MBeanServer.getClassLoaderRepository()" because "server" is null"#,
                    l,
                ))
            } else {
                NULL
            };
            exceptions::throw_new_with_message(l.exception(Builtin::NullPointerException), msg, c);
            c.extend([
                W::End,
                W::LocalGet(1),
                W::Call(virtual_call(
                    jmx(Jmx::Server),
                    "getClassLoaderRepository",
                    REPO,
                    l,
                )?),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        "preRegister" => {
            c.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
            exceptions::throw_new_with_message(
                l.exception(Builtin::NullPointerException),
                W::Call(word("name of RequiredModelMBean to registered is null", l)),
                c,
            );
            c.push(W::End);
            c.extend(receiver);
            c.extend([W::LocalGet(1), put(class, SERVER), W::LocalGet(2)]);
        }
        "postRegister" => {
            nonnull(1, l, c);
            c.extend(receiver);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::Wrapper(Primitive::Boolean),
                    "booleanValue",
                    "()Z",
                    l,
                )?),
                put(class, REGISTERED),
            ]);
        }
        "preDeregister" => {}
        "postDeregister" => {
            c.extend(receiver.clone());
            c.extend([W::I32Const(0), put(class, REGISTERED)]);
            c.extend(receiver);
            c.extend([NULL, put(class, SERVER)]);
        }
        _ => return delivery::emit(n, d, class, l, c),
    }
    Ok(vec![])
}
