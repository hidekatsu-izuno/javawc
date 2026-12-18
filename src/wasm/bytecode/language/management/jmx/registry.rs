//! Archive-local registrations with virtual dispatch to Java DynamicMBean objects.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        boxing::Primitive,
        collections,
        concat::word,
        documents::{field, virtual_call},
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::{Linker, NULL_REF},
    },
};

use super::super::{FACTORY, NAME};
use super::{Class, Class::*, builtin, notifications, values};
mod creation;
mod deserialize;
pub(super) mod factory;
mod listeners;
pub(super) mod loading;
pub(super) mod standard;
use listeners::{ADD, ADD_NAMED, REMOVE, REMOVE_NAMED};

const MAP: Builtin = Builtin::Collections(collections::Class::LinkedHashMap);
const SET: Builtin = Builtin::Collections(collections::Class::LinkedHashSet);
const ARRAY_LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);
const SET_API: Builtin = Builtin::Collections(collections::Class::Set);
const ITERATOR: Builtin = Builtin::Collections(collections::Class::Iterator);

const DELEGATE_SUPPORT: u32 = 4;
const DELEGATE_SEQUENCE: u32 = 5;
const OUTER: u32 = 6;
const TABLE: u32 = 0;
const DOMAIN: u32 = 1;
const RECEIVER: u32 = 0;
const INSTANCE: u32 = 1;
// Callbacks, notifications and loader lookup use the original receiver.
const DISPATCH: u32 = 3;

const ITEM: &str = "()Ljava/lang/Object;";
const STR: &str = "()Ljava/lang/String;";
const LOOKUP: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const GET_INFO: &str = "()Ljavax/management/MBeanInfo;";
const MATCH_NAME: &str = "(Ljavax/management/ObjectName;)Z";
const BIND_QUERY: &str = "(Ljavax/management/MBeanServer;)V";
const PRE_REGISTER: &str =
    "(Ljavax/management/MBeanServer;Ljavax/management/ObjectName;)Ljavax/management/ObjectName;";
const POST_REGISTER: &str = "(Ljava/lang/Boolean;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Register,
    Deserialize(deserialize::Lookup),
    ResolveInputClass,
    Listener { add: bool, named: bool, exact: bool },
    Notify,
    Remove,
    Instance,
    Registered,
    InstanceOf,
    Count,
    Domain,
    Domains,
    Construct(bool, bool, bool),
    Query(bool),
    Delegate(&'static str, &'static str, u32),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Server | ServerConnection | ServerImpl, "addNotificationListener", ADD | ADD_NAMED) =>
            Self::Listener { add:true, named:descriptor==ADD_NAMED, exact:false },
        (Server | ServerConnection | ServerImpl, "removeNotificationListener", REMOVE | REMOVE_NAMED | ADD | ADD_NAMED) =>
            Self::Listener { add:false, named:matches!(descriptor,REMOVE_NAMED|ADD_NAMED), exact:matches!(descriptor,ADD|ADD_NAMED) },
        (ServerListener, "handleNotification", "(Ljavax/management/Notification;Ljava/lang/Object;)V") => Self::Notify,
        (Server | ServerConnection | ServerImpl, "getDomains", "()[Ljava/lang/String;") => Self::Domains,
        (Server | ServerImpl, "instantiate", "(Ljava/lang/String;)Ljava/lang/Object;") => Self::Construct(false, false, false),
        (Server | ServerImpl, "instantiate", "(Ljava/lang/String;[Ljava/lang/Object;[Ljava/lang/String;)Ljava/lang/Object;") => Self::Construct(false, false, true),
        (Server | ServerImpl, "instantiate", "(Ljava/lang/String;Ljavax/management/ObjectName;)Ljava/lang/Object;") => Self::Construct(false, true, false),
        (Server | ServerImpl, "instantiate", "(Ljava/lang/String;Ljavax/management/ObjectName;[Ljava/lang/Object;[Ljava/lang/String;)Ljava/lang/Object;") => Self::Construct(false, true, true),
        (Server | ServerConnection | ServerImpl, "createMBean", "(Ljava/lang/String;Ljavax/management/ObjectName;)Ljavax/management/ObjectInstance;") => Self::Construct(true, false, false),
        (Server | ServerConnection | ServerImpl, "createMBean", "(Ljava/lang/String;Ljavax/management/ObjectName;[Ljava/lang/Object;[Ljava/lang/String;)Ljavax/management/ObjectInstance;") => Self::Construct(true, false, true),
        (Server | ServerConnection | ServerImpl, "createMBean", "(Ljava/lang/String;Ljavax/management/ObjectName;Ljavax/management/ObjectName;)Ljavax/management/ObjectInstance;") => Self::Construct(true, true, false),
        (Server | ServerConnection | ServerImpl, "createMBean", "(Ljava/lang/String;Ljavax/management/ObjectName;Ljavax/management/ObjectName;[Ljava/lang/Object;[Ljava/lang/String;)Ljavax/management/ObjectInstance;") => Self::Construct(true, true, true),
        (Server | ServerImpl, "deserialize", "(Ljavax/management/ObjectName;[B)Ljava/io/ObjectInputStream;") => Self::Deserialize(deserialize::Lookup::Bean),
        (Server | ServerImpl, "deserialize", "(Ljava/lang/String;[B)Ljava/io/ObjectInputStream;") => Self::Deserialize(deserialize::Lookup::Repository),
        (Server | ServerImpl, "deserialize", "(Ljava/lang/String;Ljavax/management/ObjectName;[B)Ljava/io/ObjectInputStream;") => Self::Deserialize(deserialize::Lookup::Named),
        (ServerInput, "resolveClass", "(Ljava/io/ObjectStreamClass;)Ljava/lang/Class;") => Self::ResolveInputClass,
        (Server | ServerImpl, "registerMBean", "(Ljava/lang/Object;Ljavax/management/ObjectName;)Ljavax/management/ObjectInstance;") => Self::Register,
        (Server | ServerConnection | ServerImpl, "unregisterMBean", "(Ljavax/management/ObjectName;)V") => Self::Remove,
        (Server | ServerConnection | ServerImpl, "getObjectInstance", "(Ljavax/management/ObjectName;)Ljavax/management/ObjectInstance;") => Self::Instance,
        (Server | ServerConnection | ServerImpl, "isInstanceOf", "(Ljavax/management/ObjectName;Ljava/lang/String;)Z") => Self::InstanceOf,
        (Server | ServerConnection | ServerImpl, "isRegistered", MATCH_NAME) => Self::Registered,
        (Server | ServerConnection | ServerImpl, "getMBeanCount", "()Ljava/lang/Integer;") => Self::Count,
        (Server | ServerConnection | ServerImpl, "getDefaultDomain", STR) => Self::Domain,
        (Server | ServerConnection | ServerImpl, "queryNames", "(Ljavax/management/ObjectName;Ljavax/management/QueryExp;)Ljava/util/Set;") => Self::Query(false),
        (Server | ServerConnection | ServerImpl, "queryMBeans", "(Ljavax/management/ObjectName;Ljavax/management/QueryExp;)Ljava/util/Set;") => Self::Query(true),
        (Server | ServerConnection | ServerImpl, "invoke", "(Ljavax/management/ObjectName;Ljava/lang/String;[Ljava/lang/Object;[Ljava/lang/String;)Ljava/lang/Object;") =>
            Self::Delegate("invoke", "(Ljava/lang/String;[Ljava/lang/Object;[Ljava/lang/String;)Ljava/lang/Object;", 4),
        (Server | ServerConnection | ServerImpl, "getMBeanInfo", "(Ljavax/management/ObjectName;)Ljavax/management/MBeanInfo;") =>
            Self::Delegate("getMBeanInfo", GET_INFO, 1),
        (Server | ServerConnection | ServerImpl, "getAttribute", "(Ljavax/management/ObjectName;Ljava/lang/String;)Ljava/lang/Object;") =>
            Self::Delegate("getAttribute", "(Ljava/lang/String;)Ljava/lang/Object;", 2),
        (Server | ServerConnection | ServerImpl, "setAttribute", "(Ljavax/management/ObjectName;Ljavax/management/Attribute;)V") =>
            Self::Delegate("setAttribute", "(Ljavax/management/Attribute;)V", 2),
        (Server | ServerConnection | ServerImpl, "getAttributes", "(Ljavax/management/ObjectName;[Ljava/lang/String;)Ljavax/management/AttributeList;") =>
            Self::Delegate("getAttributes", "([Ljava/lang/String;)Ljavax/management/AttributeList;", 2),
        (Server | ServerConnection | ServerImpl, "setAttributes", "(Ljavax/management/ObjectName;Ljavax/management/AttributeList;)Ljavax/management/AttributeList;") =>
            Self::Delegate("setAttributes", "(Ljavax/management/AttributeList;)Ljavax/management/AttributeList;", 2),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Listener { add, named, exact } => {
                return listeners::change(class, add, named, exact, linker, code);
            }
            Self::Notify => listeners::notify(class, linker, code)?,
            Self::Deserialize(lookup) => return deserialize::open(class, lookup, linker, code),
            Self::ResolveInputClass => return deserialize::resolve(class, linker, code),
            Self::Register => return register(class, linker, code),
            Self::Remove => return remove(class, linker, code),
            Self::Query(instances) => return query(class, instances, linker, code),
            Self::Count => {
                field(class, TABLE, 0, code);
                code.push(W::Call(virtual_call(MAP, "size", "()I", linker)?));
                let wrapper = Builtin::Wrapper(Primitive::Int);
                code.push(W::Call(static_method(
                    class,
                    wrapper,
                    "valueOf",
                    "(I)Ljava/lang/Integer;",
                    linker,
                )?));
            }
            Self::Domains => return creation::domains(class, linker, code),
            Self::Construct(create, loader, params) => {
                return creation::construct(class, create, loader, params, linker, code);
            }
            Self::Domain => field(class, DOMAIN, 0, code),
            Self::InstanceOf => return instance_of(class, linker, code),
            Self::Registered => {
                values::checked_null(1, linker, code);
                normalize(class, 1, linker, code)?;
                lookup(class, 1, linker, code)?;
                code.extend([W::RefIsNull, W::I32Eqz]);
            }
            Self::Instance => {
                let entry = 2;
                require_record(class, entry, linker, code)?;
                field(
                    linker.classes.load_builtin(builtin(Record)),
                    INSTANCE,
                    entry,
                    code,
                );
                return Ok(vec![PAYLOAD]);
            }
            Self::Delegate(method, descriptor, arguments) => {
                let entry = arguments + 1;
                require_record(class, entry, linker, code)?;
                if arguments > 1 && method != "invoke" {
                    values::checked_null(2, linker, code);
                }
                field(
                    linker.classes.load_builtin(builtin(Record)),
                    DISPATCH,
                    entry,
                    code,
                );
                code.extend((2..=arguments).map(W::LocalGet));
                code.push(W::Call(virtual_call(
                    builtin(Dynamic),
                    method,
                    descriptor,
                    linker,
                )?));
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(Vec::new())
    }
}

pub(super) fn platform<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let cache = linker.object_constant(FACTORY, "platformMBeanServer").index;
    code.extend([W::GlobalGet(cache), W::RefIsNull, W::If(BlockType::Empty)]);
    factory::create(class, None, true, true, None, linker, code)?;
    code.extend([W::GlobalSet(cache), W::End, W::GlobalGet(cache)]);
    Ok(vec![PAYLOAD; 6])
}

fn normalize<R: Read + Seek>(
    class: u32,
    name: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let domain = virtual_call(NAME, "getDomain", STR, linker)?;
    let empty = virtual_call(Builtin::String, "isEmpty", "()Z", linker)?;
    code.extend([
        W::LocalGet(name),
        W::Call(domain),
        W::Call(empty),
        W::If(BlockType::Empty),
    ]);
    field(class, DOMAIN, 0, code);
    code.extend([
        W::LocalGet(name),
        W::Call(virtual_call(NAME, "toString", STR, linker)?),
        W::Call(linker.concatenate_strings(2)),
        W::Call(static_method(
            class,
            NAME,
            "getInstance",
            "(Ljava/lang/String;)Ljavax/management/ObjectName;",
            linker,
        )?),
        W::LocalSet(name),
        W::End,
    ]);
    Ok(())
}

fn lookup<R: Read + Seek>(
    class: u32,
    name: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, TABLE, 0, code);
    code.extend([
        W::LocalGet(name),
        W::Call(virtual_call(MAP, "get", LOOKUP, linker)?),
    ]);
    Ok(())
}

fn require_record<R: Read + Seek>(
    class: u32,
    entry: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    values::checked_null(1, linker, code);
    normalize(class, 1, linker, code)?;
    lookup(class, 1, linker, code)?;
    code.extend([W::LocalTee(entry), W::RefIsNull, W::If(BlockType::Empty)]);
    throw_named(InstanceNotFound, 1, linker, code)?;
    code.push(W::End);
    Ok(())
}

fn register<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INFO: u32 = 3;
    const CAUSE: u32 = 4;
    const RESULT: u32 = 5;
    let dynamic = linker.classes.load_builtin(builtin(Dynamic));
    let lifecycle = linker.classes.load_builtin(builtin(Registration));
    let register = virtual_call(builtin(Registration), "preRegister", PRE_REGISTER, linker)?;
    values::checked_null(1, linker, code);
    code.push(W::LocalGet(1));
    linker.type_test(dynamic, code);
    code.extend([W::If(BlockType::Result(PAYLOAD)), W::LocalGet(1), W::Else]);
    if standard::possible(linker) {
        code.extend([
            W::LocalGet(1),
            W::StructNew(linker.builtin_instance(builtin(StandardAdapter))),
        ]);
    } else {
        code.extend(exceptions::throw_new(
            linker.exception(builtin(NotCompliant)),
        ));
    }
    code.extend([
        W::End,
        W::LocalTee(6),
        W::Call(virtual_call(
            builtin(Dynamic),
            "getMBeanInfo",
            GET_INFO,
            linker,
        )?),
        W::LocalTee(INFO),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(builtin(NotCompliant)),
    ));
    code.push(W::End);

    code.extend([
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    normalize(class, 2, linker, code)?;
    code.push(W::End);
    code.push(W::LocalGet(1));
    linker.type_test(lifecycle, code);
    code.push(W::If(BlockType::Empty));
    checked_callback(
        class,
        "preRegister",
        [
            W::LocalGet(1),
            W::LocalGet(0),
            crate::wasm::bytecode::documents::cast(class),
            W::StructGet {
                struct_type_index: class,
                field_index: OUTER,
            },
            W::LocalGet(2),
            W::Call(register),
            W::LocalSet(2),
        ],
        CAUSE,
        linker,
        code,
    )?;
    code.push(W::End);
    code.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
    post_register(1, false, lifecycle, linker, code)?;
    values::checked_null(2, linker, code);
    code.push(W::End);
    normalize(class, 2, linker, code)?;
    code.extend([
        W::LocalGet(2),
        W::Call(virtual_call(NAME, "isPattern", "()Z", linker)?),
        W::If(BlockType::Empty),
    ]);
    post_register(1, false, lifecycle, linker, code)?;
    code.extend(exceptions::throw_new(
        linker.exception(builtin(NotCompliant)),
    ));
    code.push(W::End);
    lookup(class, 2, linker, code)?;
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    post_register(1, false, lifecycle, linker, code)?;
    throw_named(AlreadyExists, 2, linker, code)?;
    code.push(W::End);
    field(class, TABLE, 0, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(INFO),
        W::Call(values::info_class_name(linker)?),
        W::StructNew(linker.builtin_instance(builtin(Instance))),
        W::LocalTee(RESULT),
        W::RefNull(NULL_REF),
        W::LocalGet(6),
        W::StructNew(linker.builtin_instance(builtin(Record))),
        W::Call(virtual_call(MAP, "put", PUT, linker)?),
        W::Drop,
    ]);
    listeners::registration(class, true, 2, CAUSE, linker, code)?;
    post_register(1, true, lifecycle, linker, code)?;
    code.push(W::LocalGet(RESULT));
    Ok(vec![PAYLOAD; 4])
}

fn post_register<R: Read + Seek>(
    object: u32,
    succeeded: bool,
    lifecycle: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::LocalGet(object));
    linker.type_test(lifecycle, code);
    code.push(W::If(BlockType::Empty));
    let value = linker.object_constant(
        Builtin::Wrapper(Primitive::Boolean),
        if succeeded { "TRUE" } else { "FALSE" },
    );
    code.extend([
        W::LocalGet(object),
        W::Call(linker.initialize(value.owner)),
        W::GlobalGet(value.index),
        W::Call(virtual_call(
            builtin(Registration),
            "postRegister",
            POST_REGISTER,
            linker,
        )?),
        W::End,
    ]);
    Ok(())
}

fn remove<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ENTRY: u32 = 2;
    const OBJECT: u32 = 3;
    const CAUSE: u32 = 4;
    require_record(class, ENTRY, linker, code)?;
    let record = linker.classes.load_builtin(builtin(Record));
    let lifecycle = linker.classes.load_builtin(builtin(Registration));
    let pre = virtual_call(builtin(Registration), "preDeregister", "()V", linker)?;
    let post = virtual_call(builtin(Registration), "postDeregister", "()V", linker)?;
    field(record, RECEIVER, ENTRY, code);
    code.push(W::LocalTee(OBJECT));
    linker.type_test(lifecycle, code);
    code.push(W::If(BlockType::Empty));
    checked_callback(
        class,
        "preDeregister",
        [W::LocalGet(OBJECT), W::Call(pre)],
        CAUSE,
        linker,
        code,
    )?;
    code.push(W::End);
    field(class, TABLE, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(MAP, "remove", LOOKUP, linker)?),
        W::Drop,
    ]);
    listeners::registration(class, false, 1, CAUSE, linker, code)?;
    code.extend([W::LocalGet(OBJECT)]);
    linker.type_test(lifecycle, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(OBJECT),
        W::Call(post),
        W::End,
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn checked_callback<R: Read + Seek>(
    class: u32,
    callback: &str,
    instructions: impl IntoIterator<Item = W<'static>>,
    cause: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend(instructions);
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.push(W::LocalSet(cause));

    let registration = linker.classes.load_builtin(builtin(RegistrationException));
    code.push(W::LocalGet(cause));
    linker.type_test(registration, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(cause),
        W::Throw(TAG),
        W::End,
    ]);

    // Each allocation below is on the exceptional path and can reuse locals 1 and 2.
    const DETAIL: u32 = 1;
    const WRAPPER: u32 = 2;
    for (base, wrapper, descriptor, label) in [
        (
            Builtin::RuntimeException,
            RuntimeMBeanException,
            "(Ljava/lang/RuntimeException;Ljava/lang/String;)V",
            "RuntimeException",
        ),
        (
            Builtin::Error,
            RuntimeErrorException,
            "(Ljava/lang/Error;Ljava/lang/String;)V",
            "Error",
        ),
        (
            Builtin::Exception,
            RegistrationException,
            "(Ljava/lang/Exception;Ljava/lang/String;)V",
            "Exception",
        ),
    ] {
        let base = linker.classes.load_builtin(base);
        code.push(W::LocalGet(cause));
        linker.type_test(base, code);
        let message = format!("{label} thrown in {callback} method");
        code.extend([
            W::If(BlockType::Empty),
            W::Call(word(&message, linker)),
            W::LocalSet(DETAIL),
        ]);
        allocate(
            class,
            builtin(wrapper),
            descriptor,
            &[cause, DETAIL],
            WRAPPER,
            linker,
            code,
        )?;
        code.extend([W::Throw(TAG), W::End]);
    }
    allocate(
        class,
        Builtin::RuntimeException,
        "(Ljava/lang/Throwable;)V",
        &[cause],
        WRAPPER,
        linker,
        code,
    )?;
    code.extend([W::Throw(TAG), W::End]);
    Ok(())
}

fn query<R: Read + Seek>(
    class: u32,
    instances: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const RESULT: u32 = 3;
    const CURSOR: u32 = 4;
    const NAME_LOCAL: u32 = 5;
    const RECORD_LOCAL: u32 = 6;
    const KEYS: u32 = 7;
    const CONSTRUCTED: u32 = 8;
    allocate(class, SET, "()V", &[], CONSTRUCTED, linker, code)?;
    code.push(W::LocalSet(RESULT));
    field(class, TABLE, 0, code);
    code.extend([
        W::Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", linker)?),
        W::LocalSet(KEYS),
    ]);
    allocate(
        class,
        ARRAY_LIST,
        "(Ljava/util/Collection;)V",
        &[KEYS],
        CONSTRUCTED,
        linker,
        code,
    )?;
    code.extend([
        W::Call(virtual_call(
            ARRAY_LIST,
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?),
        W::LocalSet(CURSOR),
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    normalize(class, 1, linker, code)?;
    const PREVIOUS: u32 = 9;
    const FAILURE: u32 = 10;
    let current_server = super::query::current(class, linker)?;
    let set_server = virtual_call(builtin(Query), "setMBeanServer", BIND_QUERY, linker)?;
    let apply = virtual_call(builtin(Query), "apply", MATCH_NAME, linker)?;
    code.extend([
        W::End,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(current_server),
        W::LocalSet(PREVIOUS),
        W::LocalGet(2),
        W::LocalGet(0),
        W::Call(set_server),
        W::End,
        W::Block(BlockType::Empty),
    ]);
    // A custom predicate sees one server binding for the entire query.
    // Restore it even when an Error escapes from the predicate.
    exceptions::open_catch(code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::Call(virtual_call(ITERATOR, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(CURSOR),
        W::Call(virtual_call(ITERATOR, "next", ITEM, linker)?),
        W::LocalSet(NAME_LOCAL),
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(NAME_LOCAL),
        W::Call(virtual_call(NAME, "apply", MATCH_NAME, linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::End,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    predicate(apply, NAME_LOCAL, linker, code);
    code.extend([W::I32Eqz, W::BrIf(1), W::End]);
    lookup(class, NAME_LOCAL, linker, code)?;
    code.extend([
        W::LocalTee(RECORD_LOCAL),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(RESULT),
    ]);
    if instances {
        field(
            linker.classes.load_builtin(builtin(Record)),
            INSTANCE,
            RECORD_LOCAL,
            code,
        );
    } else {
        code.push(W::LocalGet(NAME_LOCAL));
    }
    code.extend([
        W::Call(virtual_call(
            SET_API,
            "add",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(FAILURE),
        W::End,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(PREVIOUS),
        W::Call(set_server),
        W::End,
        W::LocalGet(FAILURE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(TAG),
        W::End,
        W::LocalGet(RESULT),
    ]);
    Ok(vec![PAYLOAD; 9])
}

fn predicate<R: Read + Seek>(
    apply: u32,
    name: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::Block(BlockType::Result(ValType::I32)),
        W::Block(BlockType::Result(PAYLOAD)),
        W::TryTable(
            BlockType::Empty,
            std::borrow::Cow::Borrowed(&[wasm_encoder::Catch::One { tag: TAG, label: 0 }]),
        ),
        W::LocalGet(2),
        W::LocalGet(name),
        W::Call(apply),
        W::Br(2),
        W::End,
        W::Unreachable,
        W::End,
        W::LocalTee(name),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::Exception))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(name),
        W::Throw(TAG),
        W::End,
        W::I32Const(0),
        W::End,
    ]);
}

fn throw_named<R: Read + Seek>(
    error: Class,
    name: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(name),
        W::Call(virtual_call(NAME, "toString", STR, linker)?),
        W::LocalSet(name),
    ]);
    exceptions::throw_new_with_message(linker.exception(builtin(error)), W::LocalGet(name), code);
    Ok(())
}

fn allocate<R: Read + Seek>(
    caller: u32,
    builtin: Builtin,
    descriptor: &str,
    arguments: &[u32],
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(builtin);
    let method = MethodRef {
        class: builtin.name().into(),
        name: "<init>".into(),
        descriptor: descriptor.into(),
    };
    let init = linker
        .construct(caller, &method, class, class)?
        .context("JMX collection constructor")?;
    code.extend([W::StructNewDefault(class), W::LocalTee(local)]);
    code.extend(arguments.iter().copied().map(W::LocalGet));
    code.extend([W::Call(init), W::LocalGet(local)]);
    Ok(())
}

fn static_method<R: Read + Seek>(
    caller: u32,
    builtin: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        caller,
        &MethodRef {
            class: builtin.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}
pub(super) fn factory_signatures(
    class: Class,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    factory::Method::operation_signatures(class)
}

pub(super) fn loading_signatures(
    class: Class,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    loading::Method::operation_signatures(class)
}

// Resolve class names without initializing them. A missing registration must
// escape the catch that turns class resolution failures into a negative match.
fn instance_of<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ENTRY: u32 = 3;
    const RESOURCE: u32 = 4;
    const REPORTED: u32 = 5;
    const LOADER: u32 = 6;
    const TARGET: u32 = 7;
    require_record(class, ENTRY, l, c)?;
    let record = l.classes.load_builtin(builtin(Record));
    field(record, RECEIVER, ENTRY, c);
    c.push(W::LocalSet(RESOURCE));
    let get_class = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", l)?;
    let resolve = static_method(
        class,
        Builtin::Class,
        "forName",
        "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
        l,
    )?;
    exceptions::open_catch(c);
    c.push(W::LocalGet(RESOURCE));
    let dynamic = l.classes.load_builtin(builtin(Dynamic));
    l.type_test(dynamic, c);
    c.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(RESOURCE),
        W::Call(virtual_call(builtin(Dynamic), "getMBeanInfo", GET_INFO, l)?),
        W::LocalTee(REPORTED),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(REPORTED),
        W::Call(values::info_class_name(l)?),
        W::Else,
        W::LocalGet(RESOURCE),
        W::Call(get_class),
        W::Call(virtual_call(Builtin::Class, "getName", STR, l)?),
        W::End,
        W::LocalTee(REPORTED),
        W::RefIsNull,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Or,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(REPORTED),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(RESOURCE),
        W::Call(get_class),
        W::Call(virtual_call(
            Builtin::Class,
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
        W::LocalSet(LOADER),
        W::LocalGet(2),
        W::I32Const(0),
        W::LocalGet(LOADER),
        W::Call(resolve),
        W::LocalTee(TARGET),
        W::LocalGet(RESOURCE),
        W::Call(virtual_call(
            Builtin::Class,
            "isInstance",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(TARGET),
        W::LocalGet(REPORTED),
        W::I32Const(0),
        W::LocalGet(LOADER),
        W::Call(resolve),
        W::Call(virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            l,
        )?),
        W::Return,
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalTee(ENTRY));
    let exception = l.classes.load_builtin(Builtin::Exception);
    l.type_test(exception, c);
    c.extend([
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(ENTRY),
        W::Throw(TAG),
    ]);
    Ok(vec![PAYLOAD; 5])
}

// MBeanServer redeclares the connection methods without IOException. Keep
// the exception order for reflection and for generated proxy catch clauses.
pub(super) fn checked(
    remote: bool,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    const IO: &str = "java/io/IOException";
    const INSTANCE: &str = "javax/management/InstanceNotFoundException";
    const REFLECTION: &str = "javax/management/ReflectionException";
    const MBEAN: &str = "javax/management/MBeanException";
    const ATTR: &str = "javax/management/AttributeNotFoundException";
    const REGISTER: &str = "javax/management/MBeanRegistrationException";
    const EXISTS: &str = "javax/management/InstanceAlreadyExistsException";
    const COMPLIANT: &str = "javax/management/NotCompliantMBeanException";
    let errors: &'static [&'static str] = match name {
        "createMBean"
            if descriptor
                .contains("Ljavax/management/ObjectName;Ljavax/management/ObjectName;") =>
        {
            &[REFLECTION, EXISTS, REGISTER, MBEAN, COMPLIANT, INSTANCE, IO]
        }
        "createMBean" => &[REFLECTION, EXISTS, REGISTER, MBEAN, COMPLIANT, IO],
        "unregisterMBean" => &[INSTANCE, REGISTER, IO],
        "getObjectInstance" | "isInstanceOf" | "addNotificationListener" => &[INSTANCE, IO],
        "queryMBeans" | "queryNames" | "isRegistered" | "getMBeanCount" | "getDefaultDomain"
        | "getDomains" => &[IO],
        "getAttribute" => &[MBEAN, ATTR, INSTANCE, REFLECTION, IO],
        "getAttributes" | "setAttributes" => &[INSTANCE, REFLECTION, IO],
        "setAttribute" => &[
            INSTANCE,
            ATTR,
            "javax/management/InvalidAttributeValueException",
            MBEAN,
            REFLECTION,
            IO,
        ],
        "invoke" => &[INSTANCE, MBEAN, REFLECTION, IO],
        "removeNotificationListener" => {
            &[INSTANCE, "javax/management/ListenerNotFoundException", IO]
        }
        "getMBeanInfo" => &[
            INSTANCE,
            "javax/management/IntrospectionException",
            REFLECTION,
            IO,
        ],
        "registerMBean" if !remote => return Some(&[EXISTS, REGISTER, COMPLIANT]),
        "instantiate" if !remote => {
            return Some(if descriptor.contains("Ljavax/management/ObjectName;") {
                &[REFLECTION, MBEAN, INSTANCE]
            } else {
                &[REFLECTION, MBEAN]
            });
        }
        "getClassLoader" | "getClassLoaderFor" if !remote => return Some(&[INSTANCE]),
        _ => return None,
    };
    Some(if remote {
        errors
    } else {
        &errors[..errors.len() - 1]
    })
}
