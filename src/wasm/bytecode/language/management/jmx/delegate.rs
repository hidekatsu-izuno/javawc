//! MBeanServerBuilder and the registered MBeanServerDelegate share identity,
//! lifecycle notification sequencing and the application's overridden getters.
use super::{Class, Class::*, builtin, notifications, registry::factory};
use crate::{
    java::classfile::{ABSTRACT, SYNCHRONIZED},
    wasm::bytecode::{
        collections,
        concat::word,
        documents::{cast, field, nonnull, virtual_call},
        exceptions::{Builtin, PAYLOAD},
        link::Linker,
    },
};
use W::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

pub(in crate::wasm::bytecode) const DELEGATE: Builtin = builtin(ServerDelegate);
pub(in crate::wasm::bytecode) const OBJECT_NAME: Builtin = super::super::NAME;
const SUPPORT: Builtin = builtin(NotificationSupport);
const STR: &str = "()Ljava/lang/String;";
const ENTRY: &str = notifications::ENTRY;
const LISTENER: &str = notifications::LISTENER;
const SEND: &str = "(Ljavax/management/Notification;)V";
const INFO: &str = "()[Ljavax/management/MBeanNotificationInfo;";
const NEW_SERVER: &str = "(Ljava/lang/String;Ljavax/management/MBeanServer;Ljavax/management/MBeanServerDelegate;)Ljavax/management/MBeanServer;";

pub(in crate::wasm::bytecode) fn constant<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    factory::name_value(class, factory::DELEGATE, l, c)
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Builder,
    Delegate,
    Server,
    Init,
    Abstract,
    Id,
    Text(usize),
    Add,
    Remove(bool),
    Info,
    Send,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (ServerBuilder,"<init>","()V")=>Self::Builder,
        (ServerBuilder,"newMBeanServerDelegate","()Ljavax/management/MBeanServerDelegate;")=>Self::Delegate,
        (ServerBuilder,"newMBeanServer",NEW_SERVER)=>Self::Server,
        (ServerDelegate,"<init>","()V")=>Self::Init,
        (ServerDelegate | DelegateMBean,"getMBeanServerId"|"getSpecificationName"|"getSpecificationVendor"|"getSpecificationVersion"|"getImplementationName"|"getImplementationVendor"|"getImplementationVersion",STR)=>
            if class==DelegateMBean {Self::Abstract} else if name=="getMBeanServerId"{Self::Id}else{Self::Text(factory::DELEGATE_TEXT.iter().position(|(k,_)|*k==&name[3..]).unwrap())},
        (ServerDelegate,"getNotificationInfo",INFO)=>Self::Info,
        (ServerDelegate,"addNotificationListener",ENTRY)=>Self::Add,
        (ServerDelegate,"removeNotificationListener",ENTRY|LISTENER)=>Self::Remove(descriptor==ENTRY),
        (ServerDelegate,"sendNotification",SEND)=>Self::Send,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Id | Self::Add | Self::Remove(_) => SYNCHRONIZED,
            Self::Abstract => ABSTRACT,
            _ => 0,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => c.push(Unreachable),
            Self::Builder => {}
            Self::Delegate | Self::Server => {
                let (ty, init) = collections::constructor(class, DELEGATE, "()V", l)?;
                if matches!(self, Self::Delegate) {
                    c.extend([StructNewDefault(ty), LocalTee(1), Call(init), LocalGet(1)]);
                    return Ok(vec![PAYLOAD]);
                }
                // The common factory uses 0..4 for domain, map, ID, server and ObjectName.
                c.extend([
                    LocalGet(1),
                    LocalSet(0),
                    LocalGet(2),
                    LocalSet(6),
                    LocalGet(3),
                    LocalTee(5),
                    RefIsNull,
                    If(BlockType::Empty),
                    StructNewDefault(ty),
                    LocalTee(5),
                    Call(init),
                    End,
                ]);
                factory::create(class, Some(0), false, false, Some((5, 6)), l, c)?;
                return Ok(vec![PAYLOAD; 3]);
            }
            Self::Init => {
                c.extend([LocalGet(0), cast(class)]);
                factory::new_id(class, l, c)?;
                c.push(StructSet {
                    struct_type_index: class,
                    field_index: 0,
                });
                let (info, new_info) = collections::constructor(
                    class,
                    builtin(NotificationInfo),
                    notifications::INFO,
                    l,
                )?;
                let (support, new_support) = collections::constructor(
                    class,
                    SUPPORT,
                    "([Ljavax/management/MBeanNotificationInfo;)V",
                    l,
                )?;
                c.extend([
                    StructNewDefault(info),
                    LocalTee(1),
                    Call(word("JMX.mbean.unregistered", l)),
                    Call(word("JMX.mbean.registered", l)),
                    ArrayNewFixed {
                        array_type_index: l.classes.load("[Ljava/lang/String;")?,
                        array_size: 2,
                    },
                    Call(word("javax.management.MBeanServerNotification", l)),
                    Call(word(
                        "Notifications sent by the MBeanServerDelegate MBean",
                        l,
                    )),
                    Call(new_info),
                    StructNewDefault(support),
                    LocalTee(2),
                    LocalGet(1),
                    ArrayNewFixed {
                        array_type_index: l
                            .classes
                            .load("[Ljavax/management/MBeanNotificationInfo;")?,
                        array_size: 1,
                    },
                    Call(new_support),
                    LocalGet(0),
                    cast(class),
                    LocalGet(2),
                    StructSet {
                        struct_type_index: class,
                        field_index: 1,
                    },
                ]);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Id => field(class, 0, 0, c),
            Self::Text(index) => c.push(Call(word(factory::DELEGATE_TEXT[index].1, l))),
            Self::Info | Self::Add | Self::Remove(_) | Self::Send => {
                if matches!(self, Self::Send) {
                    nonnull(1, l, c);
                    let notification = builtin(Notification);
                    c.extend([
                        LocalGet(1),
                        Call(virtual_call(notification, "getSequenceNumber", "()J", l)?),
                        I64Const(1),
                        I64LtS,
                        If(BlockType::Empty),
                        LocalGet(0),
                        cast(class),
                    ]);
                    field(class, 2, 0, c);
                    c.extend([
                        I64Const(1),
                        I64Add,
                        StructSet {
                            struct_type_index: class,
                            field_index: 2,
                        },
                        LocalGet(1),
                    ]);
                    field(class, 2, 0, c);
                    c.extend([
                        Call(virtual_call(notification, "setSequenceNumber", "(J)V", l)?),
                        End,
                    ]);
                }
                let (method, desc, n) = match self {
                    Self::Info => ("getNotificationInfo", INFO, 0),
                    Self::Add => ("addNotificationListener", ENTRY, 3),
                    Self::Remove(true) => ("removeNotificationListener", ENTRY, 3),
                    Self::Remove(false) => ("removeNotificationListener", LISTENER, 1),
                    Self::Send => ("sendNotification", SEND, 1),
                    _ => unreachable!(),
                };
                field(class, 1, 0, c);
                c.extend((1..=n).map(LocalGet));
                c.push(Call(virtual_call(SUPPORT, method, desc, l)?));
            }
        }
        Ok(vec![])
    }
}
