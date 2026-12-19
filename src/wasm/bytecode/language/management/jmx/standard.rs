//! StandardMBean wrappers use the selected interface for dispatch, even when
//! the implementation has a different name or implements several interfaces.
use super::{Class, Class::*, builtin, notifications, registry};
use crate::{
    java::classfile::{FINAL, PROTECTED, PUBLIC},
    wasm::bytecode::{
        concat::word,
        documents::{cast, field, virtual_call, virtual_call_from},
        exceptions::{self, Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
    },
};
use W::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const BASE: Builtin = builtin(StandardBean);
const E: BlockType = BlockType::Empty;
const NULL: W<'static> = RefNull(NULL_REF);
use crate::wasm::bytecode::Code;
const TEXT: &str = "()Ljava/lang/String;";
const CLASS: &str = "()Ljava/lang/Class;";
const INFO: &str = "()Ljavax/management/MBeanInfo;";
const CACHE: &str = "(Ljavax/management/MBeanInfo;)V";
const META: &str = "(Ljavax/management/MBeanInfo;)Ljava/lang/String;";
const FEATURE: &str = "(Ljavax/management/MBeanFeatureInfo;)Ljava/lang/String;";
const CTORS: &str = "([Ljavax/management/MBeanConstructorInfo;Ljava/lang/Object;)[Ljavax/management/MBeanConstructorInfo;";
const NOTIFICATIONS: &str = "[Ljavax/management/MBeanNotificationInfo;";
const NOTIFY_INFO: &str = "()[Ljavax/management/MBeanNotificationInfo;";
const REMOVE: &str = "(Ljavax/management/NotificationListener;)V";
const LISTEN: &str = "(Ljavax/management/NotificationListener;Ljavax/management/NotificationFilter;Ljava/lang/Object;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool, bool, bool),
    Set,
    Get(u32),
    ImplementationClass,
    ClassName,
    Description(Class),
    Parameter(bool),
    Impact,
    Constructors,
    Cache,
    PreRegister,
    Noop,
    Listen(bool, bool),
    Notifications,
    Send,
}
impl Method {
    runtime_methods! {
    [pub(super) fn] class, name, descriptor => Self;
    (StandardBean,"<init>","(Ljava/lang/Object;Ljava/lang/Class;)V"|"(Ljava/lang/Object;Ljava/lang/Class;Z)V"|"(Ljava/lang/Class;)V"|"(Ljava/lang/Class;Z)V")=>Self::Init(descriptor.starts_with("(Ljava/lang/Object;"),descriptor.contains(";Z"),false),
    (EmitterBean,"<init>","(Ljava/lang/Object;Ljava/lang/Class;Ljavax/management/NotificationEmitter;)V"|"(Ljava/lang/Object;Ljava/lang/Class;ZLjavax/management/NotificationEmitter;)V"|"(Ljava/lang/Class;Ljavax/management/NotificationEmitter;)V"|"(Ljava/lang/Class;ZLjavax/management/NotificationEmitter;)V")=>Self::Init(descriptor.starts_with("(Ljava/lang/Object;"),descriptor.contains(";Z"),true),
    (StandardBean,"setImplementation","(Ljava/lang/Object;)V")=>Self::Set,
    (StandardBean,"getImplementation","()Ljava/lang/Object;")=>Self::Get(0),
    (StandardBean,"getMBeanInterface",CLASS)=>Self::Get(1),
    (StandardBean,"getImplementationClass",CLASS)=>Self::ImplementationClass,
    (StandardBean,"getCachedMBeanInfo",INFO)=>Self::Get(2),
    (StandardBean,"cacheMBeanInfo",CACHE)=>Self::Cache,
    (StandardBean,"getClassName",META)=>Self::ClassName,
    (StandardBean,"getDescription",META)=>Self::Description(Info),
    (StandardBean,"getDescription",FEATURE)=>Self::Description(Feature),
    (StandardBean,"getDescription","(Ljavax/management/MBeanAttributeInfo;)Ljava/lang/String;")=>Self::Description(AttributeInfo),
    (StandardBean,"getDescription","(Ljavax/management/MBeanConstructorInfo;)Ljava/lang/String;")=>Self::Description(ConstructorInfo),
    (StandardBean,"getDescription","(Ljavax/management/MBeanOperationInfo;)Ljava/lang/String;")=>Self::Description(OperationInfo),
    (StandardBean,"getParameterName"|"getDescription","(Ljavax/management/MBeanConstructorInfo;Ljavax/management/MBeanParameterInfo;I)Ljava/lang/String;"|"(Ljavax/management/MBeanOperationInfo;Ljavax/management/MBeanParameterInfo;I)Ljava/lang/String;")=>Self::Parameter(name=="getParameterName"),
    (StandardBean,"getImpact","(Ljavax/management/MBeanOperationInfo;)I")=>Self::Impact,
    (StandardBean,"getConstructors",CTORS)=>Self::Constructors,
    (StandardBean,"preRegister","(Ljavax/management/MBeanServer;Ljavax/management/ObjectName;)Ljavax/management/ObjectName;")=>Self::PreRegister,
    (StandardBean,"postRegister","(Ljava/lang/Boolean;)V")=>Self::Noop,
    (StandardBean,"preDeregister"|"postDeregister","()V")=>Self::Noop,
    (EmitterBean,"getNotificationInfo",NOTIFY_INFO)=>Self::Notifications,
    (EmitterBean,"addNotificationListener",LISTEN)=>Self::Listen(true,true),
    (EmitterBean,"removeNotificationListener",REMOVE|LISTEN)=>Self::Listen(false,descriptor==LISTEN),
    (EmitterBean,"sendNotification","(Ljavax/management/Notification;)V")=>Self::Send,
    }
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Init(false, ..)
            | Self::Get(2)
            | Self::Cache
            | Self::ClassName
            | Self::Description(_)
            | Self::Parameter(_)
            | Self::Impact
            | Self::Constructors => PROTECTED,
            Self::Get(1) => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(wrapped, mx, emitter) => {
                let bean = wrapped as u32;
                let api = bean + 1;
                let source = api + 1 + mx as u32;
                let temp = source + emitter as u32;
                let parent = l.classes.load_builtin(BASE);
                required(bean, "implementation is null", l, c);
                let flag = if mx {
                    Some(api + 1)
                } else if emitter {
                    Some(temp)
                } else {
                    None
                };
                registry::standard::select(bean, api, flag, l, c)?;
                store(parent, 0, LocalGet(bean), c);
                store(parent, 1, LocalGet(api), c);
                if mx {
                    store(parent, 3, LocalGet(api + 1), c);
                }
                if emitter {
                    required(source, "Null emitter", l, c);
                    store(id, 4, LocalGet(source), c);
                    let arr = l.classes.load(NOTIFICATIONS)?;
                    c.extend([
                        LocalGet(0),
                        cast(id),
                        LocalGet(source),
                        Call(virtual_call(
                            builtin(NotificationBroadcaster),
                            "getNotificationInfo",
                            NOTIFY_INFO,
                            l,
                        )?),
                        LocalTee(source),
                        RefIsNull,
                        If(BlockType::Result(PAYLOAD)),
                        I32Const(0),
                        ArrayNewDefault(arr),
                        Else,
                        LocalGet(source),
                        Call(l.object_clone()),
                        End,
                        StructSet {
                            struct_type_index: id,
                            field_index: 5,
                        },
                    ]);
                    if !mx {
                        return Ok(vec![ValType::I32]);
                    }
                }
            }
            Self::Set => {
                required(1, "implementation is null", l, c);
                field(id, 1, 0, c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(
                        Builtin::Class,
                        "isInstance",
                        "(Ljava/lang/Object;)Z",
                        l,
                    )?),
                    I32Eqz,
                    If(E),
                ]);
                c.extend(exceptions::throw_new(l.exception(builtin(NotCompliant))));
                c.push(End);
                store(id, 0, LocalGet(1), c);
            }
            Self::Get(slot) => field(id, slot, 0, c),
            Self::ImplementationClass => {
                field(id, 0, 0, c);
                c.push(Call(l.object_class_function()));
            }
            Self::Cache => store(id, 2, LocalGet(1), c),
            Self::ClassName => c.extend([
                LocalGet(1),
                RefIsNull,
                If(BlockType::Result(PAYLOAD)),
                LocalGet(0),
                Call(virtual_call(BASE, "getImplementationClass", CLASS, l)?),
                Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
                Else,
                LocalGet(1),
                Call(virtual_call(builtin(Info), "getClassName", TEXT, l)?),
                End,
            ]),
            Self::Description(kind) if !matches!(kind, Info | Feature) => c.extend([
                LocalGet(0),
                LocalGet(1),
                Call(virtual_call_from(id, BASE, "getDescription", FEATURE, l)?),
            ]),
            Self::Description(_) | Self::Parameter(_) => {
                let local = if matches!(self, Self::Parameter(_)) {
                    2
                } else {
                    1
                };
                let kind = if matches!(self, Self::Description(Info)) {
                    Info
                } else {
                    Feature
                };
                let name = if matches!(self, Self::Parameter(true)) {
                    "getName"
                } else {
                    "getDescription"
                };
                c.extend([
                    LocalGet(local),
                    RefIsNull,
                    If(BlockType::Result(PAYLOAD)),
                    NULL,
                    Else,
                    LocalGet(local),
                    Call(virtual_call(builtin(kind), name, TEXT, l)?),
                    End,
                ]);
            }
            Self::Impact => c.extend([
                LocalGet(1),
                RefIsNull,
                If(BlockType::Result(ValType::I32)),
                I32Const(3), // MBeanOperationInfo.UNKNOWN
                Else,
                LocalGet(1),
                Call(virtual_call(builtin(OperationInfo), "getImpact", "()I", l)?),
                End,
            ]),
            Self::Constructors => c.extend([
                LocalGet(2),
                RefIsNull,
                LocalGet(0),
                LocalGet(2),
                RefEq,
                I32Or,
                If(BlockType::Result(PAYLOAD)),
                LocalGet(1),
                Else,
                NULL,
                End,
            ]),
            Self::PreRegister => c.push(LocalGet(2)),
            Self::Noop => {}
            Self::Notifications => {
                field(id, 5, 0, c);
                c.extend([
                    RefIsNull,
                    If(E),
                    I32Const(0),
                    ArrayNewDefault(l.classes.load(NOTIFICATIONS)?),
                    Return,
                    End,
                ]);
                return notifications::copied_array(id, 5, NOTIFICATIONS, l, c);
            }
            Self::Listen(add, full) => {
                field(id, 4, 0, c);
                c.push(LocalGet(1));
                if full {
                    c.extend([LocalGet(2), LocalGet(3)]);
                }
                let target = if !add && full {
                    NotificationEmitter
                } else {
                    NotificationBroadcaster
                };
                c.push(Call(virtual_call(
                    builtin(target),
                    if add {
                        "addNotificationListener"
                    } else {
                        "removeNotificationListener"
                    },
                    if full { LISTEN } else { REMOVE },
                    l,
                )?));
            }
            Self::Send => {
                let support = l.classes.load_builtin(builtin(NotificationSupport));
                field(id, 4, 0, c);
                l.type_test(support, c);
                c.extend([I32Eqz, If(E)]);
                c.push(Call(word(
                    "Cannot sendNotification when emitter is not an instance of NotificationBroadcasterSupport: ",
                    l,
                )));
                field(id, 4, 0, c);
                c.extend([
                    Call(l.object_class_function()),
                    Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
                    Call(l.concatenate_strings(2)),
                    LocalSet(1),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::ClassCastException),
                    LocalGet(1),
                    c,
                );
                c.push(End);
                field(id, 4, 0, c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(
                        builtin(NotificationSupport),
                        "sendNotification",
                        "(Ljavax/management/Notification;)V",
                        l,
                    )?),
                ]);
            }
        }
        Ok(vec![])
    }
}
fn required<R: Read + Seek>(arg: u32, msg: &str, l: &mut Linker<R>, c: &mut Code) {
    c.extend([LocalGet(arg), RefIsNull, If(E)]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        Call(word(msg, l)),
        c,
    );
    c.push(End);
}
fn store(id: u32, slot: u32, value: W<'static>, c: &mut Code) {
    c.extend([
        LocalGet(0),
        cast(id),
        value,
        StructSet {
            struct_type_index: id,
            field_index: slot,
        },
    ]);
}
pub(super) fn cached<R: Read + Seek>(
    id: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        LocalGet(0),
        Call(virtual_call_from(id, BASE, "getCachedMBeanInfo", INFO, l)?),
        LocalTee(temp),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(temp),
        Return,
        End,
    ]);
    Ok(())
}
pub(super) fn customize<R: Read + Seek>(
    id: u32,
    temp: u32,
    item: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let info = l.classes.load_builtin(builtin(Info));
    c.push(LocalSet(temp));
    for (slot, name) in [(0, "getClassName"), (1, "getDescription")] {
        c.extend([
            LocalGet(temp),
            cast(info),
            LocalGet(0),
            LocalGet(temp),
            Call(virtual_call_from(id, BASE, name, META, l)?),
            StructSet {
                struct_type_index: info,
                field_index: slot,
            },
        ]);
    }
    c.extend([LocalGet(temp), cast(info), LocalGet(0)]);
    field(info, 3, temp, c);
    field(id, 0, 0, c);
    c.extend([
        Call(virtual_call_from(id, BASE, "getConstructors", CTORS, l)?),
        StructSet {
            struct_type_index: info,
            field_index: 3,
        },
    ]);
    // The arrays above were built for this call. Apply subclass hooks before
    // the resulting metadata becomes visible to any caller.
    for (slot, kind) in [(2, AttributeInfo), (3, ConstructorInfo), (4, OperationInfo)] {
        let component = l.classes.load_builtin(builtin(kind));
        let array = l.classes.load(&format!("[L{};", kind.name()))?;
        let desc = format!("(L{};)Ljava/lang/String;", kind.name());
        field(info, slot, temp, c);
        begin_items(array, item, c);
        c.extend([
            LocalGet(item),
            cast(component),
            LocalGet(0),
            LocalGet(item),
            Call(virtual_call_from(id, BASE, "getDescription", &desc, l)?),
            StructSet {
                struct_type_index: component,
                field_index: 1,
            },
        ]);
        if kind == OperationInfo {
            c.extend([
                LocalGet(item),
                cast(component),
                LocalGet(0),
                LocalGet(item),
                Call(virtual_call_from(
                    id,
                    BASE,
                    "getImpact",
                    "(Ljavax/management/MBeanOperationInfo;)I",
                    l,
                )?),
                StructSet {
                    struct_type_index: component,
                    field_index: super::operation_info::IMPACT,
                },
            ]);
        }
        if kind != AttributeInfo {
            let params = l.classes.load("[Ljavax/management/MBeanParameterInfo;")?;
            let param = l.classes.load_builtin(builtin(ParameterInfo));
            let desc = format!(
                "(L{};Ljavax/management/MBeanParameterInfo;I)Ljava/lang/String;",
                kind.name()
            );
            field(component, 3, item, c);
            begin_items(params, item + 2, c);
            for (slot, op) in [(0, "getParameterName"), (1, "getDescription")] {
                c.extend([
                    LocalGet(item + 2),
                    cast(param),
                    LocalGet(0),
                    LocalGet(item),
                    LocalGet(item + 2),
                    LocalGet(item + 3),
                    Call(virtual_call_from(id, BASE, op, &desc, l)?),
                    StructSet {
                        struct_type_index: param,
                        field_index: slot,
                    },
                ]);
            }
            end_items(item + 2, c);
        }
        end_items(item, c);
    }
    c.extend([
        LocalGet(0),
        LocalGet(temp),
        Call(virtual_call_from(id, BASE, "cacheMBeanInfo", CACHE, l)?),
        LocalGet(temp),
    ]);
    Ok(())
}
// Array, index and current element use separate locals for nested parameter loops.
fn begin_items(array: u32, item: u32, c: &mut Code) {
    c.extend([
        LocalSet(item + 4),
        I32Const(0),
        LocalSet(item + 1),
        Block(E),
        LocalGet(item + 4),
        RefIsNull,
        BrIf(0),
        Loop(E),
        LocalGet(item + 1),
        LocalGet(item + 4),
        cast(array),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(item + 4),
        cast(array),
        LocalGet(item + 1),
        ArrayGet(array),
        LocalSet(item),
    ]);
}
fn end_items(item: u32, c: &mut Code) {
    c.extend([
        LocalGet(item + 1),
        I32Const(1),
        I32Add,
        LocalSet(item + 1),
        Br(0),
        End,
        End,
    ]);
}
pub(super) fn checked(name: &str, desc: &str) -> Option<&'static [&'static str]> {
    match name {
        "<init>" if desc.ends_with("Class;)V") => {
            Some(&["javax/management/NotCompliantMBeanException"])
        }
        "setImplementation" => Some(&["javax/management/NotCompliantMBeanException"]),
        "getAttribute" => Some(&[
            "javax/management/AttributeNotFoundException",
            "javax/management/MBeanException",
            "javax/management/ReflectionException",
        ]),
        "setAttribute" => Some(&[
            "javax/management/AttributeNotFoundException",
            "javax/management/InvalidAttributeValueException",
            "javax/management/MBeanException",
            "javax/management/ReflectionException",
        ]),
        "invoke" => Some(&[
            "javax/management/MBeanException",
            "javax/management/ReflectionException",
        ]),
        "removeNotificationListener" => Some(&["javax/management/ListenerNotFoundException"]),
        "preRegister" | "preDeregister" => Some(&["java/lang/Exception"]),
        _ => None,
    }
}
