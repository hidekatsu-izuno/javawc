//! JNDI change and failure events with application-provided event contexts.
use super::{
    Body, beans,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    link::Linker,
};
use crate::java::classfile::{ABSTRACT, INTERFACE, MethodRef, PROTECTED, PUBLIC};
use Builtin::JndiEvent as B;
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const EVENT_OBJECT: Builtin = Builtin::Beans(beans::Class::EventObject);
const CHANGE: &str = "(Ljavax/naming/event/NamingEvent;)V";
const FAILURE: &str = "(Ljavax/naming/event/NamingExceptionEvent;)V";
const CONTEXT: &str = "()Ljavax/naming/event/EventContext;";
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    EventContext,
    EventDirContext,
    NamingEvent,
    NamingExceptionEvent,
    NamingListener,
    NamespaceChangeListener,
    ObjectChangeListener,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        EventContext,
        EventDirContext,
        NamingEvent,
        NamingExceptionEvent,
        NamingListener,
        NamespaceChangeListener,
        ObjectChangeListener,
    ];
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        match self {
            NamingEvent | NamingExceptionEvent => PUBLIC,
            _ => PUBLIC | INTERFACE | ABSTRACT,
        }
    }
    pub(super) fn name(self) -> &'static str {
        match self {
            EventContext => "javax/naming/event/EventContext",
            EventDirContext => "javax/naming/event/EventDirContext",
            NamingEvent => "javax/naming/event/NamingEvent",
            NamingExceptionEvent => "javax/naming/event/NamingExceptionEvent",
            NamingListener => "javax/naming/event/NamingListener",
            NamespaceChangeListener => "javax/naming/event/NamespaceChangeListener",
            ObjectChangeListener => "javax/naming/event/ObjectChangeListener",
        }
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            EventContext => vec![Builtin::Naming(super::naming::Class::Context)],
            EventDirContext => vec![
                B(EventContext),
                Builtin::JndiDir(super::jndidir::Class::DirContext),
            ],
            NamingListener => vec![Builtin::Beans(beans::Class::EventListener)],
            NamespaceChangeListener | ObjectChangeListener => vec![B(NamingListener)],
            _ => vec![],
        }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            NamingEvent | NamingExceptionEvent => EVENT_OBJECT,
            _ => Builtin::Object,
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            NamingEvent => &[PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD],
            NamingExceptionEvent => &[PAYLOAD],
            _ => &[],
        }
    }
    pub(super) fn instance_fields(self) -> &'static [(u16, &'static str, &'static str)] {
        match self {
            NamingEvent => &[
                (PROTECTED, "changeInfo", "Ljava/lang/Object;"),
                (PROTECTED, "type", "I"),
                (PROTECTED, "oldBinding", "Ljavax/naming/Binding;"),
                (PROTECTED, "newBinding", "Ljavax/naming/Binding;"),
            ],
            _ => &[],
        }
    }
}

pub(in crate::wasm::bytecode) fn method_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> &'static [&'static str] {
    if [EventContext, EventDirContext]
        .into_iter()
        .any(|ty| owner == ty.name() && Method::find(ty, name, descriptor).is_some())
    {
        &["javax/naming/NamingException"]
    } else {
        &[]
    }
}

#[derive(Clone, Copy)]
pub(super) struct Method(Class, &'static str);
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        let entries: &'static [(&str, &str)] = match owner {
            EventContext => &[
                (
                    "addNamingListener",
                    "(Ljavax/naming/Name;ILjavax/naming/event/NamingListener;)V",
                ),
                (
                    "addNamingListener",
                    "(Ljava/lang/String;ILjavax/naming/event/NamingListener;)V",
                ),
                (
                    "removeNamingListener",
                    "(Ljavax/naming/event/NamingListener;)V",
                ),
                ("targetMustExist", "()Z"),
            ],
            EventDirContext => &[
                (
                    "addNamingListener",
                    "(Ljavax/naming/Name;Ljava/lang/String;Ljavax/naming/directory/SearchControls;Ljavax/naming/event/NamingListener;)V",
                ),
                (
                    "addNamingListener",
                    "(Ljava/lang/String;Ljava/lang/String;Ljavax/naming/directory/SearchControls;Ljavax/naming/event/NamingListener;)V",
                ),
                (
                    "addNamingListener",
                    "(Ljavax/naming/Name;Ljava/lang/String;[Ljava/lang/Object;Ljavax/naming/directory/SearchControls;Ljavax/naming/event/NamingListener;)V",
                ),
                (
                    "addNamingListener",
                    "(Ljava/lang/String;Ljava/lang/String;[Ljava/lang/Object;Ljavax/naming/directory/SearchControls;Ljavax/naming/event/NamingListener;)V",
                ),
            ],
            NamingEvent => &[
                (
                    "<init>",
                    "(Ljavax/naming/event/EventContext;ILjavax/naming/Binding;Ljavax/naming/Binding;Ljava/lang/Object;)V",
                ),
                ("getType", "()I"),
                ("getEventContext", CONTEXT),
                ("getOldBinding", "()Ljavax/naming/Binding;"),
                ("getNewBinding", "()Ljavax/naming/Binding;"),
                ("getChangeInfo", "()Ljava/lang/Object;"),
                ("dispatch", "(Ljavax/naming/event/NamingListener;)V"),
            ],
            NamingExceptionEvent => &[
                (
                    "<init>",
                    "(Ljavax/naming/event/EventContext;Ljavax/naming/NamingException;)V",
                ),
                ("getException", "()Ljavax/naming/NamingException;"),
                ("getEventContext", CONTEXT),
                ("dispatch", "(Ljavax/naming/event/NamingListener;)V"),
            ],
            NamingListener => &[("namingExceptionThrown", FAILURE)],
            NamespaceChangeListener => &[
                ("objectAdded", CHANGE),
                ("objectRemoved", CHANGE),
                ("objectRenamed", CHANGE),
            ],
            ObjectChangeListener => &[("objectChanged", CHANGE)],
        };
        entries.iter().copied()
    }
    pub(super) fn find(owner: Class, n: &str, d: &str) -> Option<Self> {
        Self::signatures(owner)
            .find(|&(name, desc)| (name, desc) == (n, d))
            .map(|(name, _)| Self(owner, name))
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC | (self.0.access() & ABSTRACT)
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let Self(owner, name) = self;
        let mut locals = vec![];
        match name {
            "<init>" => {
                let parent = l.classes.load_builtin(EVENT_OBJECT);
                let init = l
                    .construct(
                        class,
                        &MethodRef {
                            class: EVENT_OBJECT.name().into(),
                            name: name.into(),
                            descriptor: "(Ljava/lang/Object;)V".into(),
                        },
                        parent,
                        class,
                    )?
                    .expect("EventObject constructor");
                c.extend([W::LocalGet(0), W::LocalGet(1), W::Call(init)]);
                let source: &[u32] = if owner == NamingEvent {
                    &[5, 2, 4, 3]
                } else {
                    &[2]
                };
                for (i, &arg) in source.iter().enumerate() {
                    c.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(arg),
                        W::StructSet {
                            struct_type_index: class,
                            field_index: 1 + i as u32,
                        },
                    ])
                }
            }
            "getType" => field(class, 2, 0, c),
            "getOldBinding" => field(class, 3, 0, c),
            "getNewBinding" => field(class, 4, 0, c),
            "getChangeInfo" | "getException" => field(class, 1, 0, c),
            "getEventContext" => {
                locals.push(PAYLOAD);
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        EVENT_OBJECT,
                        "getSource",
                        "()Ljava/lang/Object;",
                        l,
                    )?),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                require(1, EventContext, l, c);
                c.extend([W::End, W::LocalGet(1)])
            }
            "dispatch" if owner == NamingExceptionEvent => {
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        B(NamingListener),
                        "namingExceptionThrown",
                        FAILURE,
                        l,
                    )?),
                ])
            }
            "dispatch" => {
                // Unknown event types are valid, but invoke no callback.
                for (kind, method) in [
                    "objectAdded",
                    "objectRemoved",
                    "objectRenamed",
                    "objectChanged",
                ]
                .into_iter()
                .enumerate()
                {
                    let listener = if kind == 3 {
                        ObjectChangeListener
                    } else {
                        NamespaceChangeListener
                    };
                    field(class, 2, 0, c);
                    c.extend([W::I32Const(kind as i32), W::I32Eq, W::If(BlockType::Empty)]);
                    nonnull(1, l, c);
                    require(1, listener, l, c);
                    c.extend([
                        W::LocalGet(1),
                        W::LocalGet(0),
                        W::Call(virtual_call(B(listener), method, CHANGE, l)?),
                        W::Return,
                        W::End,
                    ]);
                }
            }
            _ => throw(Builtin::AbstractMethodError, l, c),
        }
        c.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn require<R: Read + Seek>(local: u32, ty: Class, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let expected = l.classes.load_builtin(B(ty));
    c.push(W::LocalGet(local));
    l.type_test(expected, c);
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    throw(Builtin::ClassCastException, l, c);
    c.push(W::End)
}
