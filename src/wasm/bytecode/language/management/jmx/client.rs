//! Interface classification and in-process JMX proxies.
use super::{Class, Class::*, builtin};
use crate::{
    java::classfile::{PUBLIC, STATIC},
    wasm::bytecode::{
        annotation,
        boxing::Primitive,
        collections,
        concat::word,
        documents::{cast, field, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        instant::static_call,
        link::{Linker, NULL_REF},
    },
};
use W::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
use crate::wasm::bytecode::Code;
const E: BlockType = BlockType::Empty;
const S: Builtin = Builtin::String;
const SERVER: Builtin = builtin(ServerConnection);
const TEXT: &str = "()Ljava/lang/String;";
const EQ: &str = "(Ljava/lang/Object;)Z";
const INIT: &str = "(Ljavax/management/MBeanServerConnection;Ljavax/management/ObjectName;)V";
const INIT_MX: &str = "(Ljavax/management/MBeanServerConnection;Ljavax/management/ObjectName;Z)V";
const MAKE: &str = "(Ljavax/management/MBeanServerConnection;Ljavax/management/ObjectName;Ljava/lang/Class;)Ljava/lang/Object;";
const MAKE_NOTIFY: &str = "(Ljavax/management/MBeanServerConnection;Ljavax/management/ObjectName;Ljava/lang/Class;Z)Ljava/lang/Object;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    IsMx,
    Init(bool),
    Get(u32),
    Make(bool, bool),
    Invoke,
}
impl Method {
    runtime_methods! {
    [pub(super) fn] class, name, descriptor => Self;
    (JmxApi,"isMXBeanInterface","(Ljava/lang/Class;)Z")=>Self::IsMx,
    (JmxApi,"newMBeanProxy"|"newMXBeanProxy",MAKE|MAKE_NOTIFY)=>Self::Make(name=="newMXBeanProxy",descriptor==MAKE_NOTIFY),
    (ClientHandler,"newProxyInstance",MAKE_NOTIFY)=>Self::Make(false,true),
    (ClientHandler,"<init>",INIT|INIT_MX)=>Self::Init(descriptor==INIT_MX),
    (ClientHandler,"getMBeanServerConnection","()Ljavax/management/MBeanServerConnection;")=>Self::Get(0),
    (ClientHandler,"getObjectName","()Ljavax/management/ObjectName;")=>Self::Get(1),
    (ClientHandler,"isMXBean","()Z")=>Self::Get(2),
    (ClientHandler,"invoke","(Ljava/lang/Object;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;")=>Self::Invoke,
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::IsMx | Self::Make(..) => STATIC,
            _ => 0,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let class = Builtin::Class;
        match self {
            Self::IsMx => {
                nonnull(0, l, c);
                let mx = Builtin::Annotation(annotation::Class::MXBean);
                let ty = l.classes.load_builtin(mx);
                c.extend([
                    LocalGet(0),
                    Call(virtual_call(class, "isInterface", "()Z", l)?),
                    LocalGet(0),
                    Call(virtual_call(class, "getModifiers", "()I", l)?),
                    I32Const(PUBLIC as i32),
                    I32And,
                    I32And,
                    I32Eqz,
                    If(E),
                    I32Const(0),
                    Return,
                    End,
                    LocalGet(0),
                    Call(l.class_mirror(ty).1),
                    Call(virtual_call(
                        class,
                        "getAnnotation",
                        "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
                        l,
                    )?),
                    LocalTee(1),
                    RefIsNull,
                    If(BlockType::Result(ValType::I32)),
                    LocalGet(0),
                    Call(virtual_call(class, "getName", TEXT, l)?),
                    Call(word("MXBean", l)),
                    Call(virtual_call(S, "endsWith", "(Ljava/lang/String;)Z", l)?),
                    Else,
                    LocalGet(1),
                    Call(virtual_call(mx, "value", "()Z", l)?),
                    End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Init(mx) => {
                for (i, msg) in [(1, "Null connection"), (2, "Null object name")] {
                    c.extend([LocalGet(i), RefIsNull, If(E)]);
                    exceptions::throw_new_with_message(
                        l.exception(Builtin::IllegalArgumentException),
                        Call(word(msg, l)),
                        c,
                    );
                    c.push(End);
                }
                for i in 0..3 {
                    c.extend([
                        LocalGet(0),
                        cast(id),
                        if i == 2 && !mx {
                            I32Const(0)
                        } else {
                            LocalGet(i + 1)
                        },
                        StructSet {
                            struct_type_index: id,
                            field_index: i,
                        },
                    ]);
                }
            }
            Self::Get(i) => field(id, i, 0, c),
            Self::Make(mx, notify) => {
                nonnull(2, l, c);
                c.extend([
                    LocalGet(2),
                    Call(virtual_call(class, "isInterface", "()Z", l)?),
                    I32Eqz,
                    If(E),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::IllegalArgumentException),
                    Call(word("Not an interface", l)),
                    c,
                );
                c.push(End);
                let n = if notify { 4 } else { 3 };
                let (handler, init) =
                    collections::constructor(id, builtin(ClientHandler), INIT_MX, l)?;
                let array = l.classes.load("[Ljava/lang/Class;")?;
                let emitter = l.classes.load_builtin(builtin(NotificationEmitter));
                let factory = static_call(
                    id,
                    Builtin::Proxy,
                    "newProxyInstance",
                    "(Ljava/lang/ClassLoader;[Ljava/lang/Class;Ljava/lang/reflect/InvocationHandler;)Ljava/lang/Object;",
                    l,
                )?;
                c.extend([
                    l.new_object(handler),
                    LocalTee(n),
                    LocalGet(0),
                    LocalGet(1),
                    I32Const(mx as i32),
                    Call(init),
                    LocalGet(2),
                    Call(virtual_call(
                        class,
                        "getClassLoader",
                        "()Ljava/lang/ClassLoader;",
                        l,
                    )?),
                    if notify { LocalGet(3) } else { I32Const(0) },
                    If(BlockType::Result(PAYLOAD)),
                    LocalGet(2),
                    Call(l.class_mirror(emitter).1),
                    ArrayNewFixed {
                        array_type_index: array,
                        array_size: 2,
                    },
                    Else,
                    LocalGet(2),
                    ArrayNewFixed {
                        array_type_index: array,
                        array_size: 1,
                    },
                    End,
                    LocalGet(n),
                    Call(factory),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Invoke => return invoke(id, l, c),
        }
        Ok(vec![])
    }
}

fn receiver(id: u32, c: &mut Code) {
    field(id, 0, 0, c);
    field(id, 1, 0, c);
}
fn invoke<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    const NAME: u32 = 4;
    const TYPES: u32 = 5;
    const RET: u32 = 6;
    const TEMP: u32 = 7;
    const LEN: u32 = 8;
    const I: u32 = 9;
    let m = Builtin::Method;
    let classes = l.classes.load("[Ljava/lang/Class;")?;
    let strings = l.classes.load("[Ljava/lang/String;")?;
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    let eq = virtual_call(S, "equals", EQ, l)?;
    let class_name = virtual_call(Builtin::Class, "getName", TEXT, l)?;
    nonnull(2, l, c);
    c.extend([
        LocalGet(2),
        Call(virtual_call(m, "getName", TEXT, l)?),
        LocalSet(NAME),
        LocalGet(2),
        Call(virtual_call(
            m,
            "getParameterTypes",
            "()[Ljava/lang/Class;",
            l,
        )?),
        LocalTee(TYPES),
        cast(classes),
        ArrayLen,
        LocalSet(LEN),
        LocalGet(2),
        Call(virtual_call(m, "getReturnType", "()Ljava/lang/Class;", l)?),
        Call(class_name),
        LocalSet(RET),
    ]);
    let declaring = virtual_call(m, "getDeclaringClass", "()Ljava/lang/Class;", l)?;
    let obj = l.classes.load_builtin(Builtin::Object);
    c.extend([
        LocalGet(2),
        Call(declaring),
        Call(l.class_mirror(obj).1),
        RefEq,
        If(E),
    ]);
    c.extend([LocalGet(NAME), Call(word("hashCode", l)), Call(eq), If(E)]);
    for i in 0..2 {
        field(id, i, 0, c);
        c.push(Call(virtual_call(Builtin::Object, "hashCode", "()I", l)?));
    }
    c.extend([
        I32Add,
        Call(l.wrapper_factory(Primitive::Int)),
        Return,
        End,
        LocalGet(NAME),
        Call(word("equals", l)),
        Call(eq),
        If(E),
        Block(E),
        LocalGet(3),
        cast(objects),
        I32Const(0),
        ArrayGet(objects),
        LocalTee(TEMP),
        RefIsNull,
        BrIf(0),
        LocalGet(1),
        Call(l.object_class_function()),
        LocalGet(TEMP),
        Call(l.object_class_function()),
        RefEq,
        I32Eqz,
        BrIf(0),
        LocalGet(TEMP),
        Call(static_call(
            id,
            Builtin::Proxy,
            "getInvocationHandler",
            "(Ljava/lang/Object;)Ljava/lang/reflect/InvocationHandler;",
            l,
        )?),
        LocalTee(TEMP),
    ]);
    l.type_test(id, c);
    c.extend([I32Eqz, BrIf(0)]);
    for i in 0..2 {
        field(id, i, 0, c);
        field(id, i, TEMP, c);
        c.extend([
            Call(virtual_call(Builtin::Object, "equals", EQ, l)?),
            I32Eqz,
            BrIf(0),
        ]);
    }
    c.extend([
        I32Const(1),
        LocalSet(I),
        End,
        LocalGet(I),
        Call(l.wrapper_factory(Primitive::Boolean)),
        Return,
        End,
    ]);
    field(id, 2, 0, c);
    c.extend([
        If(BlockType::Result(PAYLOAD)),
        Call(word("MXBeanProxy(", l)),
        Else,
        Call(word("MBeanProxy(", l)),
        End,
    ]);
    field(id, 0, 0, c);
    c.extend([Call(l.object_to_string()?), Call(word("[", l))]);
    field(id, 1, 0, c);
    c.extend([
        Call(l.object_to_string()?),
        Call(word("])", l)),
        Call(l.concatenate_strings(5)),
        Return,
        End,
    ]);
    for api in [NotificationEmitter, NotificationBroadcaster] {
        let ty = l.classes.load_builtin(builtin(api));
        c.extend([
            LocalGet(2),
            Call(declaring),
            Call(l.class_mirror(ty).1),
            RefEq,
        ]);
    }
    c.extend([
        I32Or,
        If(E),
        LocalGet(NAME),
        Call(word("getNotificationInfo", l)),
        Call(eq),
        If(E),
    ]);
    receiver(id, c);
    c.extend([
        Call(virtual_call(
            SERVER,
            "getMBeanInfo",
            "(Ljavax/management/ObjectName;)Ljavax/management/MBeanInfo;",
            l,
        )?),
        Call(virtual_call(
            builtin(Info),
            "getNotifications",
            "()[Ljavax/management/MBeanNotificationInfo;",
            l,
        )?),
        Return,
        End,
    ]);
    for (op, n, desc) in [
        (
            "addNotificationListener",
            3,
            "(Ljavax/management/ObjectName;Ljavax/management/NotificationListener;Ljavax/management/NotificationFilter;Ljava/lang/Object;)V",
        ),
        (
            "removeNotificationListener",
            3,
            "(Ljavax/management/ObjectName;Ljavax/management/NotificationListener;Ljavax/management/NotificationFilter;Ljava/lang/Object;)V",
        ),
        (
            "removeNotificationListener",
            1,
            "(Ljavax/management/ObjectName;Ljavax/management/NotificationListener;)V",
        ),
    ] {
        c.extend([
            LocalGet(NAME),
            Call(word(op, l)),
            Call(eq),
            LocalGet(LEN),
            I32Const(n),
            I32Eq,
            I32And,
            If(E),
        ]);
        receiver(id, c);
        for i in 0..n {
            c.extend([LocalGet(3), cast(objects), I32Const(i), ArrayGet(objects)]);
        }
        c.extend([
            Call(virtual_call(SERVER, op, desc, l)?),
            RefNull(NULL_REF),
            Return,
            End,
        ]);
    }
    c.push(End);
    for prefix in ["get", "is", "set"] {
        let set = prefix == "set";
        let size = prefix.len() as i32;
        c.extend([
            LocalGet(LEN),
            I32Const(set as i32),
            I32Eq,
            LocalGet(NAME),
            Call(word(prefix, l)),
            Call(virtual_call(S, "startsWith", "(Ljava/lang/String;)Z", l)?),
            I32And,
            LocalGet(NAME),
            Call(virtual_call(S, "length", "()I", l)?),
            I32Const(size),
            I32GtS,
            I32And,
            LocalGet(RET),
            Call(word(if prefix == "is" { "boolean" } else { "void" }, l)),
            Call(eq),
        ]);
        if prefix == "get" {
            c.push(I32Eqz);
        }
        c.extend([I32And, If(E)]);
        let (attr, init) = collections::constructor(
            id,
            builtin(Attribute),
            "(Ljava/lang/String;Ljava/lang/Object;)V",
            l,
        )?;
        if set {
            c.extend([l.new_object(attr), LocalTee(TEMP)]);
        } else {
            receiver(id, c);
        }
        c.extend([
            LocalGet(NAME),
            I32Const(size),
            Call(virtual_call(S, "substring", "(I)Ljava/lang/String;", l)?),
        ]);
        if set {
            c.extend([
                LocalGet(3),
                cast(objects),
                I32Const(0),
                ArrayGet(objects),
                Call(init),
            ]);
            receiver(id, c);
            c.extend([
                LocalGet(TEMP),
                Call(virtual_call(
                    SERVER,
                    "setAttribute",
                    "(Ljavax/management/ObjectName;Ljavax/management/Attribute;)V",
                    l,
                )?),
                RefNull(NULL_REF),
            ]);
        } else {
            c.push(Call(virtual_call(
                SERVER,
                "getAttribute",
                "(Ljavax/management/ObjectName;Ljava/lang/String;)Ljava/lang/Object;",
                l,
            )?));
            mapped_result(id, TEMP, l, c)?;
        }
        c.extend([Return, End]);
    }
    c.extend([
        LocalGet(LEN),
        ArrayNewDefault(strings),
        LocalSet(TEMP),
        Block(E),
        Loop(E),
        LocalGet(I),
        LocalGet(LEN),
        I32GeU,
        BrIf(1),
        LocalGet(TEMP),
        cast(strings),
        LocalGet(I),
        LocalGet(TYPES),
        cast(classes),
        LocalGet(I),
        ArrayGet(classes),
        Call(class_name),
        ArraySet(strings),
        LocalGet(I),
        I32Const(1),
        I32Add,
        LocalSet(I),
        Br(0),
        End,
        End,
    ]);
    receiver(id, c);
    let invoke = virtual_call(
        SERVER,
        "invoke",
        "(Ljavax/management/ObjectName;Ljava/lang/String;[Ljava/lang/Object;[Ljava/lang/String;)Ljava/lang/Object;",
        l,
    )?;
    c.extend([LocalGet(NAME), LocalGet(3), LocalGet(TEMP), Call(invoke)]);
    mapped_result(id, TEMP, l, c)?;
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}

// The MXBean mapping depends on the declared generic type, including empty
// containers. Standard MBean proxies always return the original value.
fn mapped_result<R: Read + Seek>(
    id: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.push(LocalSet(temp));
    field(id, 2, 0, c);
    c.extend([
        If(BlockType::Result(PAYLOAD)),
        LocalGet(temp),
        LocalGet(2),
        Call(virtual_call(
            Builtin::Method,
            "getGenericReturnType",
            "()Ljava/lang/reflect/Type;",
            l,
        )?),
        Call(l.from_open_value_helper()),
        Else,
        LocalGet(temp),
        End,
    ]);
    Ok(())
}
