//! Shared lifecycle and notification behavior for application-defined connector servers.
use super::*;
use crate::{
    java::classfile::{PROTECTED, PUBLIC, SYNCHRONIZED},
    wasm::bytecode::{
        collections::{self, Class as Coll},
        exceptions::PAYLOAD,
        link::NULL_REF,
        security_domain,
    },
};
const SERVER: u32 = notifications::SUPPORT_FIELDS.len() as u32;
const NAME: u32 = SERVER + 1;
const IDS: u32 = NAME + 1;
const API: Builtin = builtin(ConnectorServerMBean);
const LIST: Builtin = Builtin::Collections(Coll::ArrayList);
const TYPES: [&str; 3] = [
    "jmx.remote.connection.opened",
    "jmx.remote.connection.closed",
    "jmx.remote.connection.failed",
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    New(bool),
    Get,
    Forward,
    Ids,
    Client,
    Info,
    Event(usize),
    Register,
    PostRegister,
    BeforeRemoval,
    AfterRemoval,
    Permission(bool),
}
impl Operation {
    pub(in crate::wasm::bytecode::language::management::jmx) fn flags(self) -> u16 {
        match self {
            Self::Event(_) => PROTECTED,
            Self::Get | Self::Forward | Self::Register | Self::BeforeRemoval => {
                PUBLIC | SYNCHRONIZED
            }
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::New(bound) => {
                let parent = builtin(NotificationSupport);
                let base = l.classes.load_builtin(parent);
                let init = l
                    .construct(
                        class,
                        &MethodRef {
                            class: parent.name().into(),
                            name: "<init>".into(),
                            descriptor: "()V".into(),
                        },
                        base,
                        class,
                    )?
                    .context("JMX connector notification support")?;
                c.extend([W::LocalGet(0), W::Call(init)]);
                if bound {
                    store(class, SERVER, 1, c);
                }
                let tmp = if bound { 2 } else { 1 };
                let (ty, init) = collections::constructor(class, LIST, "()V", l)?;
                c.extend([W::StructNewDefault(ty), W::LocalTee(tmp), W::Call(init)]);
                store(class, IDS, tmp, c);
                return Ok(vec![PAYLOAD]);
            }
            Self::Get => field(class, SERVER, 0, c),
            Self::Forward => {
                c.extend([W::LocalGet(1), W::RefIsNull]);
                reject(
                    Builtin::IllegalArgumentException,
                    "Invalid null argument: mbsf",
                    l,
                    c,
                );
                field(class, SERVER, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                ]);
                field(class, SERVER, 0, c);
                c.extend([
                    W::Call(virtual_call(
                        builtin(ServerForwarder),
                        "setMBeanServer",
                        "(Ljavax/management/MBeanServer;)V",
                        l,
                    )?),
                    W::End,
                ]);
                store(class, SERVER, 1, c);
            }
            Self::Ids => {
                field(class, IDS, 0, c);
                c.extend([
                    W::I32Const(0),
                    W::ArrayNewDefault(l.classes.load("[Ljava/lang/String;")?),
                    W::Call(virtual_call(
                        LIST,
                        "toArray",
                        "([Ljava/lang/Object;)[Ljava/lang/Object;",
                        l,
                    )?),
                ]);
            }
            Self::Client => {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(API, "isActive", "()Z", l)?),
                    W::I32Eqz,
                ]);
                reject(
                    Builtin::IllegalStateException,
                    "Connector is not active",
                    l,
                    c,
                );
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        API,
                        "getAddress",
                        "()Ljavax/management/remote/JMXServiceURL;",
                        l,
                    )?),
                    W::LocalGet(1),
                    W::Call(static_call(
                        class,
                        builtin(ConnectorFactory),
                        "newJMXConnector",
                        CREATE,
                        l,
                    )?),
                ]);
            }
            Self::Info => {
                let (ty, init) = collections::constructor(
                    class,
                    builtin(NotificationInfo),
                    "([Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                    l,
                )?;
                c.extend([W::StructNewDefault(ty), W::LocalTee(1)]);
                for name in TYPES {
                    c.push(W::Call(word(name, l)));
                }
                c.extend([
                    W::ArrayNewFixed {
                        array_type_index: l.classes.load("[Ljava/lang/String;")?,
                        array_size: TYPES.len() as u32,
                    },
                    W::Call(word("javax.management.remote.JMXConnectionNotification", l)),
                    W::Call(word("A client connection has been opened or closed", l)),
                    W::Call(init),
                    W::LocalGet(1),
                    W::ArrayNewFixed {
                        array_type_index: l
                            .classes
                            .load("[Ljavax/management/MBeanNotificationInfo;")?,
                        array_size: 1,
                    },
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Event(kind) => {
                c.extend([W::LocalGet(1), W::RefIsNull]);
                reject(Builtin::NullPointerException, "Illegal null argument", l, c);
                // ArrayList retains duplicate IDs and removes only the first match.
                field(class, IDS, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        LIST,
                        if kind == 0 { "add" } else { "remove" },
                        "(Ljava/lang/Object;)Z",
                        l,
                    )?),
                    W::Drop,
                ]);
                let (ty, init) = collections::constructor(
                    class,
                    builtin(ConnectionNotification),
                    "(Ljava/lang/String;Ljava/lang/Object;Ljava/lang/String;JLjava/lang/String;Ljava/lang/Object;)V",
                    l,
                )?;
                let seq = l.jmx_connection_sequence();
                c.extend([
                    W::StructNewDefault(ty),
                    W::LocalTee(4),
                    W::Call(word(TYPES[kind], l)),
                ]);
                field(class, NAME, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(0),
                    W::Else,
                ]);
                field(class, NAME, 0, c);
                c.extend([
                    W::End,
                    W::LocalGet(1),
                    W::GlobalGet(seq),
                    W::GlobalGet(seq),
                    W::I64Const(1),
                    W::I64Add,
                    W::GlobalSet(seq),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(init),
                    W::LocalGet(0),
                    W::LocalGet(4),
                    W::Call(virtual_call(
                        builtin(NotificationSupport),
                        "sendNotification",
                        "(Ljavax/management/Notification;)V",
                        l,
                    )?),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Register => {
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::I32Or,
                ]);
                reject(
                    Builtin::NullPointerException,
                    "Null MBeanServer or ObjectName",
                    l,
                    c,
                );
                field(class, SERVER, 0, c);
                c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                store(class, SERVER, 1, c);
                store(class, NAME, 2, c);
                c.extend([W::End, W::LocalGet(2)]);
            }
            Self::PostRegister => (),
            Self::BeforeRemoval | Self::AfterRemoval => {
                if matches!(self, Self::BeforeRemoval) {
                    field(class, NAME, 0, c);
                    c.extend([
                        W::RefIsNull,
                        W::BrIf(0),
                        W::LocalGet(0),
                        W::Call(virtual_call(API, "isActive", "()Z", l)?),
                        W::I32Eqz,
                        W::BrIf(0),
                        W::LocalGet(0),
                        W::Call(virtual_call(API, "stop", "()V", l)?),
                    ]);
                }
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::RefNull(NULL_REF),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: NAME,
                    },
                ]);
            }
            Self::Permission(actions) => {
                let locals = security_domain::permission::initialize_basic(class, actions, l, c)?;
                if actions {
                    c.extend([W::LocalGet(2), W::RefIsNull, W::I32Eqz]);
                    reject(Builtin::IllegalArgumentException, "Non-null actions", l, c);
                }
                return Ok(locals);
            }
        }
        Ok(vec![])
    }
}
