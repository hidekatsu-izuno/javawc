//! JMX remote identity and notification values, independent of the transport.
mod factory;
pub(super) use factory::check_keys;
mod server;
use super::{Class, Class::*, builtin, notifications};
use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::Import,
        bytecode::{
            boxing::Primitive,
            concat::word,
            documents::{cast, field, virtual_call},
            exceptions::{self, Builtin},
            instant::static_call,
            link::Linker,
        },
    },
};
use anyhow::{Context, Result};
use factory::{CREATE, CREATE_SERVER};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

const STR: &str = "()Ljava/lang/String;";
const ARRAY: &str = "[Ljavax/management/remote/TargetedNotification;";
const GET_ARRAY: &str = "()[Ljavax/management/remote/TargetedNotification;";
const CONNECTION: u32 = notifications::SERIAL_SOURCE + 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Contract,
    Server(server::Operation),
    Factory(bool, bool),
    Delegate,
    Principal,
    Equals,
    Hash,
    PrincipalText,
    Connection,
    Target,
    ResultNew,
    Get(u32),
    Targets,
    ResultText,
    TargetText,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (ConnectorServerFactory,"newJMXConnectorServer",CREATE_SERVER)=>Self::Factory(false,true),
        (ConnectorServerProvider,"newJMXConnectorServer",CREATE_SERVER)=>Self::Contract,
        (ConnectorServer,"<init>","()V"|"(Ljavax/management/MBeanServer;)V")=>Self::Server(server::Operation::New(descriptor!="()V")),
        (ConnectorServer,"getMBeanServer","()Ljavax/management/MBeanServer;")=>Self::Server(server::Operation::Get),
        (ConnectorServer,"setMBeanServerForwarder","(Ljavax/management/remote/MBeanServerForwarder;)V")=>Self::Server(server::Operation::Forward),
        (ConnectorServer,"getConnectionIds","()[Ljava/lang/String;")=>Self::Server(server::Operation::Ids),
        (ConnectorServer,"toJMXConnector","(Ljava/util/Map;)Ljavax/management/remote/JMXConnector;")=>Self::Server(server::Operation::Client),
        (ConnectorServer,"getNotificationInfo","()[Ljavax/management/MBeanNotificationInfo;")=>Self::Server(server::Operation::Info),
        (ConnectorServer,"connectionOpened"|"connectionClosed"|"connectionFailed","(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Object;)V")=>Self::Server(server::Operation::Event(match name{"connectionOpened"=>0,"connectionClosed"=>1,_=>2})),
        (ConnectorServer,"preRegister","(Ljavax/management/MBeanServer;Ljavax/management/ObjectName;)Ljavax/management/ObjectName;")=>Self::Server(server::Operation::Register),
        (ConnectorServer,"postRegister","(Ljava/lang/Boolean;)V")=>Self::Server(server::Operation::PostRegister),
        (ConnectorServer,"preDeregister","()V")=>Self::Server(server::Operation::BeforeRemoval),
        (ConnectorServer,"postDeregister","()V")=>Self::Server(server::Operation::AfterRemoval),
        (SubjectPermission,"<init>","(Ljava/lang/String;)V"|"(Ljava/lang/String;Ljava/lang/String;)V")=>Self::Server(server::Operation::Permission(descriptor=="(Ljava/lang/String;Ljava/lang/String;)V")),
        (ConnectorFactory,"connect","(Ljavax/management/remote/JMXServiceURL;)Ljavax/management/remote/JMXConnector;")=>Self::Factory(true,false),
        (ConnectorFactory,"connect"|"newJMXConnector",CREATE)=>Self::Factory(name=="connect",true),
        (Connector,"connect","()V"|"(Ljava/util/Map;)V")=>Self::Contract,
        (Connector,"getMBeanServerConnection","()Ljavax/management/MBeanServerConnection;")=>Self::Contract,
        (Connector,"getMBeanServerConnection","(Ljavax/security/auth/Subject;)Ljavax/management/MBeanServerConnection;")=>Self::Delegate,
        (Connector,"close","()V")=>Self::Contract,
        (Connector,"addConnectionNotificationListener"|"removeConnectionNotificationListener","(Ljavax/management/NotificationListener;Ljavax/management/NotificationFilter;Ljava/lang/Object;)V")=>Self::Contract,
        (Connector,"removeConnectionNotificationListener","(Ljavax/management/NotificationListener;)V")=>Self::Contract,
        (Connector,"getConnectionId",STR)=>Self::Contract,
        (ConnectorProvider,"newJMXConnector","(Ljavax/management/remote/JMXServiceURL;Ljava/util/Map;)Ljavax/management/remote/JMXConnector;")=>Self::Contract,
        (ServerForwarder,"getMBeanServer","()Ljavax/management/MBeanServer;")=>Self::Contract,
        (ServerForwarder,"setMBeanServer","(Ljavax/management/MBeanServer;)V")=>Self::Contract,
        (ConnectorServerMBean,"start"|"stop","()V")=>Self::Contract,
        (ConnectorServerMBean,"isActive","()Z")=>Self::Contract,
        (ConnectorServerMBean,"getConnectionIds","()[Ljava/lang/String;")=>Self::Contract,
        (ConnectorServerMBean,"getAttributes","()Ljava/util/Map;")=>Self::Contract,
        (ConnectorServerMBean,"setMBeanServerForwarder","(Ljavax/management/remote/MBeanServerForwarder;)V")=>Self::Contract,
        (ConnectorServerMBean,"toJMXConnector","(Ljava/util/Map;)Ljavax/management/remote/JMXConnector;")=>Self::Contract,
        (Addressable | ConnectorServerMBean,"getAddress","()Ljavax/management/remote/JMXServiceURL;")=>Self::Contract,
        (Authenticator,"authenticate","(Ljava/lang/Object;)Ljavax/security/auth/Subject;")=>Self::Contract,
        (JmxPrincipal,"<init>","(Ljava/lang/String;)V")=>Self::Principal,
        (JmxPrincipal,"getName",STR)=>Self::Get(0),
        (JmxPrincipal,"equals","(Ljava/lang/Object;)Z")=>Self::Equals,
        (JmxPrincipal,"hashCode","()I")=>Self::Hash,
        (JmxPrincipal,"toString",STR)=>Self::PrincipalText,
        (ConnectionNotification,"<init>","(Ljava/lang/String;Ljava/lang/Object;Ljava/lang/String;JLjava/lang/String;Ljava/lang/Object;)V")=>Self::Connection,
        (ConnectionNotification,"getConnectionId",STR)=>Self::Get(CONNECTION),
        (TargetedNotification,"<init>","(Ljavax/management/Notification;Ljava/lang/Integer;)V")=>Self::Target,
        (TargetedNotification,"getNotification","()Ljavax/management/Notification;")=>Self::Get(0),
        (TargetedNotification,"getListenerID","()Ljava/lang/Integer;")=>Self::Get(1),
        (TargetedNotification,"toString",STR)=>Self::TargetText,
        (NotificationResult,"<init>","(JJ[Ljavax/management/remote/TargetedNotification;)V")=>Self::ResultNew,
        (NotificationResult,"getEarliestSequenceNumber","()J")=>Self::Get(0),
        (NotificationResult,"getNextSequenceNumber","()J")=>Self::Get(1),
        (NotificationResult,"getTargetedNotifications",GET_ARRAY)=>Self::Targets,
        (NotificationResult,"toString",STR)=>Self::ResultText,
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let npe = Builtin::NullPointerException;
        let invalid = Builtin::IllegalArgumentException;
        match self {
            Self::Server(m) => return m.emit(class, l, c),
            Self::Factory(connect, env) => return factory::emit(class, connect, env, l, c),
            Self::Contract => unreachable!(),
            Self::Delegate => {
                c.extend([W::LocalGet(1), W::RefIsNull, W::I32Eqz]);
                reject(
                    Builtin::UnsupportedOperationException,
                    "Subject Delegation has been removed.",
                    l,
                    c,
                );
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        builtin(Connector),
                        "getMBeanServerConnection",
                        "()Ljavax/management/MBeanServerConnection;",
                        l,
                    )?),
                ]);
            }
            Self::Get(slot) => field(class, slot, 0, c),
            Self::Principal => {
                c.extend([W::LocalGet(1), W::RefIsNull]);
                reject(npe, "illegal null input", l, c);
                store(class, 0, 1, c);
            }
            Self::Equals => {
                let name = virtual_call(builtin(JmxPrincipal), "getName", STR, l)?;
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(0),
                    W::Call(name),
                    W::LocalGet(1),
                    W::Call(name),
                    W::Call(l.string_equals()),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
            Self::Hash => {
                field(class, 0, 0, c);
                c.push(W::Call(virtual_call(
                    Builtin::String,
                    "hashCode",
                    "()I",
                    l,
                )?));
            }
            Self::PrincipalText => {
                c.push(W::Call(word("JMXPrincipal:  ", l)));
                field(class, 0, 0, c);
                c.push(W::Call(l.concatenate_strings(2)));
            }
            Self::Connection => {
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::I32Or,
                    W::LocalGet(3),
                    W::RefIsNull,
                    W::I32Or,
                ]);
                reject(npe, "Illegal null argument", l, c);
                c.extend([W::LocalGet(4), W::I64Const(0), W::I64LtS]);
                reject(invalid, "Negative sequence number", l, c);
                let parent = builtin(Notification);
                let base = l.classes.load_builtin(parent);
                let init=l.construct(class,&MethodRef{class:parent.name().into(),name:"<init>".into(),descriptor:"(Ljava/lang/String;Ljava/lang/Object;JJLjava/lang/String;)V".into()},base,class)?.context("JMX connection notification parent constructor")?;
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(4),
                    W::I32Const(0),
                    W::Call(l.import(Import::SystemTime)),
                    W::LocalGet(5),
                    W::Call(init),
                ]);
                store(class, CONNECTION, 3, c);
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(6),
                    W::Call(virtual_call(
                        parent,
                        "setUserData",
                        "(Ljava/lang/Object;)V",
                        l,
                    )?),
                ]);
            }
            Self::Target => {
                for (local, message) in [
                    (1, "Invalid notification: null"),
                    (2, "Invalid listener ID: null"),
                ] {
                    c.extend([W::LocalGet(local), W::RefIsNull]);
                    reject(invalid, message, l, c);
                    store(class, local - 1, local, c);
                }
            }
            Self::TargetText => {
                for (slot, prefix) in [(0, "{"), (1, ", ")] {
                    c.push(W::Call(word(prefix, l)));
                    field(class, slot, 0, c);
                    c.push(W::Call(l.object_to_string()?));
                }
                c.extend([W::Call(word("}", l)), W::Call(l.concatenate_strings(5))]);
            }
            Self::ResultNew => {
                c.extend([W::LocalGet(3), W::RefIsNull]);
                reject(invalid, "Notifications null", l, c);
                c.extend([
                    W::LocalGet(1),
                    W::I64Const(0),
                    W::I64LtS,
                    W::LocalGet(2),
                    W::I64Const(0),
                    W::I64LtS,
                    W::I32Or,
                ]);
                reject(invalid, "Bad sequence numbers", l, c);
                store(class, 0, 1, c);
                store(class, 1, 2, c);
                c.extend([
                    W::LocalGet(3),
                    cast(l.classes.load(ARRAY)?),
                    W::ArrayLen,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::Call(l.object_clone()),
                    W::LocalSet(3),
                    W::End,
                ]);
                store(class, 2, 3, c);
            }
            Self::Targets => return notifications::copied_array(class, 2, ARRAY, l, c),
            Self::ResultText => {
                let owner = builtin(NotificationResult);
                let decimal = static_call(
                    class,
                    Builtin::Wrapper(Primitive::Long),
                    "toString",
                    "(J)Ljava/lang/String;",
                    l,
                )?;
                for (prefix, name) in [
                    ("NotificationResult: earliest=", "getEarliestSequenceNumber"),
                    ("; next=", "getNextSequenceNumber"),
                ] {
                    c.extend([
                        W::Call(word(prefix, l)),
                        W::LocalGet(0),
                        W::Call(virtual_call(owner, name, "()J", l)?),
                        W::Call(decimal),
                    ]);
                }
                c.extend([
                    W::Call(word("; nnotifs=", l)),
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        owner,
                        "getTargetedNotifications",
                        GET_ARRAY,
                        l,
                    )?),
                    cast(l.classes.load(ARRAY)?),
                    W::ArrayLen,
                    W::Call(static_call(
                        class,
                        Builtin::Wrapper(Primitive::Int),
                        "toString",
                        "(I)Ljava/lang/String;",
                        l,
                    )?),
                    W::Call(l.concatenate_strings(6)),
                ]);
            }
        }
        Ok(vec![])
    }
}

fn store(class: u32, field_index: u32, local: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(local),
        W::StructSet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

fn reject<R: Read + Seek>(
    kind: Builtin,
    message: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(l.exception(kind), W::Call(word(message, l)), c);
    c.push(W::End);
}
