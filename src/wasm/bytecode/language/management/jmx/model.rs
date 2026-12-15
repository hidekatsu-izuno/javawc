mod support;
use super::{Class as Jmx, builtin as jmx};
use crate::{
    java::classfile::{ABSTRACT, INTERFACE, PUBLIC},
    wasm::bytecode::{concat::word, exceptions::Builtin, link::Linker},
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Class {
    DescriptorSupport,
    ModelMBean,
    ModelMBeanInfo,
    ModelMBeanNotificationBroadcaster,
    PersistentMBean,
    XMLParseException,
    InvalidTargetObjectTypeException,
}
use Class::*;
const fn builtin(k: Class) -> Builtin {
    jmx(Jmx::Model(k))
}
impl Class {
    pub(in crate::wasm::bytecode) const ALL: &'static [Self] = &[
        DescriptorSupport,
        ModelMBean,
        ModelMBeanInfo,
        ModelMBeanNotificationBroadcaster,
        PersistentMBean,
        XMLParseException,
        InvalidTargetObjectTypeException,
    ];
    pub(in crate::wasm::bytecode) fn name(self) -> &'static str {
        match self {
            DescriptorSupport => "javax/management/modelmbean/DescriptorSupport",
            ModelMBean => "javax/management/modelmbean/ModelMBean",
            ModelMBeanInfo => "javax/management/modelmbean/ModelMBeanInfo",
            ModelMBeanNotificationBroadcaster => {
                "javax/management/modelmbean/ModelMBeanNotificationBroadcaster"
            }
            PersistentMBean => "javax/management/PersistentMBean",
            XMLParseException => "javax/management/modelmbean/XMLParseException",
            InvalidTargetObjectTypeException => {
                "javax/management/modelmbean/InvalidTargetObjectTypeException"
            }
        }
    }
    pub(in crate::wasm::bytecode) fn flags(self) -> u16 {
        match self {
            ModelMBean | ModelMBeanInfo | ModelMBeanNotificationBroadcaster | PersistentMBean => {
                PUBLIC | INTERFACE | ABSTRACT
            }
            _ => PUBLIC,
        }
    }
    pub(in crate::wasm::bytecode) fn parent(self) -> Builtin {
        match self {
            XMLParseException | InvalidTargetObjectTypeException => Builtin::Exception,
            _ => Builtin::Object,
        }
    }
    pub(in crate::wasm::bytecode) fn interfaces(self) -> &'static [Builtin] {
        match self {
            DescriptorSupport => const { &[jmx(Jmx::Descriptor)] },
            ModelMBean => {
                const {
                    &[
                        jmx(Jmx::Dynamic),
                        builtin(PersistentMBean),
                        builtin(ModelMBeanNotificationBroadcaster),
                    ]
                }
            }
            ModelMBeanNotificationBroadcaster => const { &[jmx(Jmx::NotificationBroadcaster)] },
            _ => &[],
        }
    }
    pub(in crate::wasm::bytecode) fn fields(self) -> &'static [ValType] {
        if matches!(self, DescriptorSupport | InvalidTargetObjectTypeException) {
            &[super::PAYLOAD]
        } else {
            &[]
        }
    }
}
// Keep checked exception declarations alongside the remote or management signature.
type Signature = (Class, &'static str, &'static str, &'static [&'static str]);
const METHODS: &[Signature] = &[
    (DescriptorSupport, "<init>", "()V", &[]),
    (
        DescriptorSupport,
        "<init>",
        "(I)V",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
        ],
    ),
    (
        DescriptorSupport,
        "<init>",
        "(Ljavax/management/modelmbean/DescriptorSupport;)V",
        &[],
    ),
    (
        DescriptorSupport,
        "<init>",
        "([Ljava/lang/String;[Ljava/lang/Object;)V",
        &["javax/management/RuntimeOperationsException"],
    ),
    (DescriptorSupport, "<init>", "([Ljava/lang/String;)V", &[]),
    (
        DescriptorSupport,
        "getFieldValue",
        "(Ljava/lang/String;)Ljava/lang/Object;",
        &["javax/management/RuntimeOperationsException"],
    ),
    (
        DescriptorSupport,
        "setField",
        "(Ljava/lang/String;Ljava/lang/Object;)V",
        &["javax/management/RuntimeOperationsException"],
    ),
    (DescriptorSupport, "getFields", "()[Ljava/lang/String;", &[]),
    (
        DescriptorSupport,
        "getFieldNames",
        "()[Ljava/lang/String;",
        &[],
    ),
    (
        DescriptorSupport,
        "getFieldValues",
        "([Ljava/lang/String;)[Ljava/lang/Object;",
        &[],
    ),
    (
        DescriptorSupport,
        "setFields",
        "([Ljava/lang/String;[Ljava/lang/Object;)V",
        &["javax/management/RuntimeOperationsException"],
    ),
    (
        DescriptorSupport,
        "clone",
        "()Ljava/lang/Object;",
        &["javax/management/RuntimeOperationsException"],
    ),
    (
        DescriptorSupport,
        "removeField",
        "(Ljava/lang/String;)V",
        &[],
    ),
    (DescriptorSupport, "equals", "(Ljava/lang/Object;)Z", &[]),
    (DescriptorSupport, "hashCode", "()I", &[]),
    (
        DescriptorSupport,
        "isValid",
        "()Z",
        &["javax/management/RuntimeOperationsException"],
    ),
    (DescriptorSupport, "toString", "()Ljava/lang/String;", &[]),
    (
        ModelMBean,
        "setModelMBeanInfo",
        "(Ljavax/management/modelmbean/ModelMBeanInfo;)V",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
        ],
    ),
    (
        ModelMBean,
        "setManagedResource",
        "(Ljava/lang/Object;Ljava/lang/String;)V",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
            "javax/management/InstanceNotFoundException",
            "javax/management/modelmbean/InvalidTargetObjectTypeException",
        ],
    ),
    (
        ModelMBeanInfo,
        "getDescriptors",
        "(Ljava/lang/String;)[Ljavax/management/Descriptor;",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
        ],
    ),
    (
        ModelMBeanInfo,
        "setDescriptors",
        "([Ljavax/management/Descriptor;)V",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
        ],
    ),
    (
        ModelMBeanInfo,
        "getDescriptor",
        "(Ljava/lang/String;Ljava/lang/String;)Ljavax/management/Descriptor;",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
        ],
    ),
    (
        ModelMBeanInfo,
        "setDescriptor",
        "(Ljavax/management/Descriptor;Ljava/lang/String;)V",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
        ],
    ),
    (
        ModelMBeanInfo,
        "getMBeanDescriptor",
        "()Ljavax/management/Descriptor;",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
        ],
    ),
    (
        ModelMBeanInfo,
        "setMBeanDescriptor",
        "(Ljavax/management/Descriptor;)V",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
        ],
    ),
    (
        ModelMBeanInfo,
        "getAttribute",
        "(Ljava/lang/String;)Ljavax/management/modelmbean/ModelMBeanAttributeInfo;",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
        ],
    ),
    (
        ModelMBeanInfo,
        "getOperation",
        "(Ljava/lang/String;)Ljavax/management/modelmbean/ModelMBeanOperationInfo;",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
        ],
    ),
    (
        ModelMBeanInfo,
        "getNotification",
        "(Ljava/lang/String;)Ljavax/management/modelmbean/ModelMBeanNotificationInfo;",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
        ],
    ),
    (ModelMBeanInfo, "clone", "()Ljava/lang/Object;", &[]),
    (
        ModelMBeanInfo,
        "getAttributes",
        "()[Ljavax/management/MBeanAttributeInfo;",
        &[],
    ),
    (ModelMBeanInfo, "getClassName", "()Ljava/lang/String;", &[]),
    (
        ModelMBeanInfo,
        "getConstructors",
        "()[Ljavax/management/MBeanConstructorInfo;",
        &[],
    ),
    (
        ModelMBeanInfo,
        "getDescription",
        "()Ljava/lang/String;",
        &[],
    ),
    (
        ModelMBeanInfo,
        "getNotifications",
        "()[Ljavax/management/MBeanNotificationInfo;",
        &[],
    ),
    (
        ModelMBeanInfo,
        "getOperations",
        "()[Ljavax/management/MBeanOperationInfo;",
        &[],
    ),
    (
        ModelMBeanNotificationBroadcaster,
        "sendNotification",
        "(Ljavax/management/Notification;)V",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
        ],
    ),
    (
        ModelMBeanNotificationBroadcaster,
        "sendNotification",
        "(Ljava/lang/String;)V",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
        ],
    ),
    (
        ModelMBeanNotificationBroadcaster,
        "sendAttributeChangeNotification",
        "(Ljavax/management/AttributeChangeNotification;)V",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
        ],
    ),
    (
        ModelMBeanNotificationBroadcaster,
        "sendAttributeChangeNotification",
        "(Ljavax/management/Attribute;Ljavax/management/Attribute;)V",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
        ],
    ),
    (
        ModelMBeanNotificationBroadcaster,
        "addAttributeChangeNotificationListener",
        "(Ljavax/management/NotificationListener;Ljava/lang/String;Ljava/lang/Object;)V",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
            "java/lang/IllegalArgumentException",
        ],
    ),
    (
        ModelMBeanNotificationBroadcaster,
        "removeAttributeChangeNotificationListener",
        "(Ljavax/management/NotificationListener;Ljava/lang/String;)V",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
            "javax/management/ListenerNotFoundException",
        ],
    ),
    (
        PersistentMBean,
        "load",
        "()V",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
            "javax/management/InstanceNotFoundException",
        ],
    ),
    (
        PersistentMBean,
        "store",
        "()V",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
            "javax/management/InstanceNotFoundException",
        ],
    ),
    (XMLParseException, "<init>", "()V", &[]),
    (XMLParseException, "<init>", "(Ljava/lang/String;)V", &[]),
    (
        XMLParseException,
        "<init>",
        "(Ljava/lang/Exception;Ljava/lang/String;)V",
        &[],
    ),
    (InvalidTargetObjectTypeException, "<init>", "()V", &[]),
    (
        InvalidTargetObjectTypeException,
        "<init>",
        "(Ljava/lang/String;)V",
        &[],
    ),
    (
        InvalidTargetObjectTypeException,
        "<init>",
        "(Ljava/lang/Exception;Ljava/lang/String;)V",
        &[],
    ),
];
pub(super) fn checked(owner: &str, name: &str, desc: &str) -> Option<&'static [&'static str]> {
    METHODS
        .iter()
        .find(|(k, n, d, _)| k.name() == owner && *n == name && *d == desc)
        .map(|s| s.3)
}
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Init(Class, &'static str),
    Support(&'static str, &'static str),
}
impl Method {
    pub(in crate::wasm::bytecode) fn find(k: Class, n: &str, d: &str) -> Option<Self> {
        let row = METHODS.iter().find(|s| s.0 == k && s.1 == n && s.2 == d)?;
        Some(if k == DescriptorSupport {
            Self::Support(row.1, row.2)
        } else if k.flags() & INTERFACE != 0 {
            Self::Abstract
        } else {
            Self::Init(k, row.2)
        })
    }
    pub(in crate::wasm::bytecode) fn signatures(
        k: Class,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        METHODS.iter().filter(move |s| s.0 == k).map(|s| (s.1, s.2))
    }
    pub(in crate::wasm::bytecode) fn flags(self) -> u16 {
        if let Self::Support(n, d) = self {
            return support::flags(n, d);
        }
        if matches!(self, Self::Abstract) {
            PUBLIC | ABSTRACT
        } else {
            PUBLIC
        }
    }
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        use crate::wasm::bytecode::{
            collections,
            documents::{cast, nonnull},
            exceptions::THROWABLE_FIELDS,
            instant::static_call,
        };
        if let Self::Support(n, d) = self {
            return support::emit(n, d, class, l, c);
        }
        let Self::Init(kind, desc) = self else {
            c.push(W::Unreachable);
            return Ok(vec![]);
        };
        let xml = kind == XMLParseException;
        let nested = desc.starts_with("(Ljava/lang/Exception;");
        let (_, init) =
            collections::constructor(class, Builtin::Exception, "(Ljava/lang/String;)V", l)?;
        c.push(W::LocalGet(0));
        if desc == "()V" {
            c.push(W::Call(word(
                if xml {
                    "XML Parse Exception."
                } else {
                    "InvalidTargetObjectTypeException: "
                },
                l,
            )));
        } else {
            let text = static_call(
                class,
                Builtin::String,
                "valueOf",
                "(Ljava/lang/Object;)Ljava/lang/String;",
                l,
            )?;
            c.extend([
                W::Call(word(
                    if xml {
                        "XML Parse Exception: "
                    } else {
                        "InvalidTargetObjectTypeException: "
                    },
                    l,
                )),
                W::LocalGet(if nested { 2 } else { 1 }),
                W::Call(text),
                W::Call(l.concatenate_strings(2)),
            ]);
            if nested {
                if xml {
                    nonnull(1, l, c);
                    c.extend([
                        W::Call(word(":", l)),
                        W::LocalGet(1),
                        W::Call(text),
                        W::Call(l.concatenate_strings(3)),
                    ]);
                } else {
                    c.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::If(BlockType::Result(super::PAYLOAD)),
                        W::Call(word("", l)),
                        W::Else,
                        W::Call(word("\n\t triggered by:", l)),
                        W::LocalGet(1),
                        W::Call(text),
                        W::Call(l.concatenate_strings(2)),
                        W::End,
                        W::Call(l.concatenate_strings(2)),
                    ]);
                }
            }
        }
        c.push(W::Call(init));
        if nested && !xml {
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                W::StructSet {
                    struct_type_index: class,
                    field_index: THROWABLE_FIELDS.len() as u32,
                },
            ]);
        }
        Ok(vec![])
    }
}
