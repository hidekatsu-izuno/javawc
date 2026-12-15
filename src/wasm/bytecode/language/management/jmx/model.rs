mod info;
mod required;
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
    ModelMBeanAttributeInfo,
    ModelMBeanConstructorInfo,
    ModelMBeanOperationInfo,
    ModelMBeanNotificationInfo,
    DescriptorAccess,
    DescriptorSupport,
    ModelMBean,
    RequiredModelMBean,
    ModelMBeanInfo,
    ModelMBeanInfoSupport,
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
        ModelMBeanAttributeInfo,
        ModelMBeanConstructorInfo,
        ModelMBeanOperationInfo,
        ModelMBeanNotificationInfo,
        DescriptorAccess,
        DescriptorSupport,
        ModelMBean,
        RequiredModelMBean,
        ModelMBeanInfo,
        ModelMBeanInfoSupport,
        ModelMBeanNotificationBroadcaster,
        PersistentMBean,
        XMLParseException,
        InvalidTargetObjectTypeException,
    ];
    pub(in crate::wasm::bytecode) fn name(self) -> &'static str {
        match self {
            ModelMBeanAttributeInfo => "javax/management/modelmbean/ModelMBeanAttributeInfo",
            ModelMBeanConstructorInfo => "javax/management/modelmbean/ModelMBeanConstructorInfo",
            ModelMBeanOperationInfo => "javax/management/modelmbean/ModelMBeanOperationInfo",
            ModelMBeanNotificationInfo => "javax/management/modelmbean/ModelMBeanNotificationInfo",
            DescriptorAccess => "javax/management/DescriptorAccess",
            DescriptorSupport => "javax/management/modelmbean/DescriptorSupport",
            RequiredModelMBean => "javax/management/modelmbean/RequiredModelMBean",
            ModelMBean => "javax/management/modelmbean/ModelMBean",
            ModelMBeanInfoSupport => "javax/management/modelmbean/ModelMBeanInfoSupport",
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
            DescriptorAccess
            | ModelMBean
            | ModelMBeanInfo
            | ModelMBeanNotificationBroadcaster
            | PersistentMBean => PUBLIC | INTERFACE | ABSTRACT,
            _ => PUBLIC,
        }
    }
    pub(in crate::wasm::bytecode) fn parent(self) -> Builtin {
        match self {
            XMLParseException | InvalidTargetObjectTypeException => Builtin::Exception,
            ModelMBeanInfoSupport => jmx(Jmx::Info),
            ModelMBeanAttributeInfo => jmx(Jmx::AttributeInfo),
            ModelMBeanConstructorInfo => jmx(Jmx::ConstructorInfo),
            ModelMBeanOperationInfo => jmx(Jmx::OperationInfo),
            ModelMBeanNotificationInfo => jmx(Jmx::NotificationInfo),
            _ => Builtin::Object,
        }
    }
    pub(in crate::wasm::bytecode) fn interfaces(self) -> &'static [Builtin] {
        match self {
            RequiredModelMBean => {
                const {
                    &[
                        builtin(ModelMBean),
                        jmx(Jmx::Registration),
                        jmx(Jmx::NotificationEmitter),
                    ]
                }
            }
            ModelMBeanInfoSupport => const { &[builtin(ModelMBeanInfo)] },
            DescriptorAccess => const { &[jmx(Jmx::DescriptorRead)] },
            ModelMBeanAttributeInfo
            | ModelMBeanConstructorInfo
            | ModelMBeanOperationInfo
            | ModelMBeanNotificationInfo => const { &[builtin(DescriptorAccess)] },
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
        if self == RequiredModelMBean {
            required::FIELDS
        } else if matches!(self, DescriptorSupport | InvalidTargetObjectTypeException) {
            &[super::PAYLOAD]
        } else {
            &[]
        }
    }
}
// Keep checked exception declarations alongside the remote or management signature.
type Signature = (Class, &'static str, &'static str, &'static [&'static str]);
const MODEL_ERRORS: &[&str] = &[
    "javax/management/MBeanException",
    "javax/management/RuntimeOperationsException",
];
const METHODS: &[Signature] = &[
    (
        RequiredModelMBean,
        "getClassLoaderRepository",
        required::REPO,
        &[],
    ),
    (
        RequiredModelMBean,
        "getAttribute",
        "(Ljava/lang/String;)Ljava/lang/Object;",
        &[
            "javax/management/AttributeNotFoundException",
            "javax/management/MBeanException",
            "javax/management/ReflectionException",
        ],
    ),
    (
        RequiredModelMBean,
        "setAttribute",
        "(Ljavax/management/Attribute;)V",
        &[
            "javax/management/AttributeNotFoundException",
            "javax/management/InvalidAttributeValueException",
            "javax/management/MBeanException",
            "javax/management/ReflectionException",
        ],
    ),
    (
        RequiredModelMBean,
        "getAttributes",
        "([Ljava/lang/String;)Ljavax/management/AttributeList;",
        &[],
    ),
    (
        RequiredModelMBean,
        "setAttributes",
        "(Ljavax/management/AttributeList;)Ljavax/management/AttributeList;",
        &[],
    ),
    (
        RequiredModelMBean,
        "invoke",
        "(Ljava/lang/String;[Ljava/lang/Object;[Ljava/lang/String;)Ljava/lang/Object;",
        &[
            "javax/management/MBeanException",
            "javax/management/ReflectionException",
        ],
    ),
    (
        RequiredModelMBean,
        "addNotificationListener",
        super::notifications::ENTRY,
        &["java/lang/IllegalArgumentException"],
    ),
    (
        RequiredModelMBean,
        "removeNotificationListener",
        super::notifications::ENTRY,
        &["javax/management/ListenerNotFoundException"],
    ),
    (
        RequiredModelMBean,
        "removeNotificationListener",
        super::notifications::LISTENER,
        &["javax/management/ListenerNotFoundException"],
    ),
    (RequiredModelMBean, "<init>", "()V", MODEL_ERRORS),
    (RequiredModelMBean, "<init>", required::SET, MODEL_ERRORS),
    (
        RequiredModelMBean,
        "getMBeanInfo",
        "()Ljavax/management/MBeanInfo;",
        &[],
    ),
    (
        RequiredModelMBean,
        "getNotificationInfo",
        "()[Ljavax/management/MBeanNotificationInfo;",
        &[],
    ),
    (
        RequiredModelMBean,
        "preRegister",
        "(Ljavax/management/MBeanServer;Ljavax/management/ObjectName;)Ljavax/management/ObjectName;",
        &["java/lang/Exception"],
    ),
    (
        RequiredModelMBean,
        "postRegister",
        "(Ljava/lang/Boolean;)V",
        &[],
    ),
    (
        RequiredModelMBean,
        "preDeregister",
        "()V",
        &["java/lang/Exception"],
    ),
    (RequiredModelMBean, "postDeregister", "()V", &[]),
    (
        ModelMBeanInfoSupport,
        "<init>",
        "(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/modelmbean/ModelMBeanAttributeInfo;[Ljavax/management/modelmbean/ModelMBeanConstructorInfo;[Ljavax/management/modelmbean/ModelMBeanOperationInfo;[Ljavax/management/modelmbean/ModelMBeanNotificationInfo;)V",
        &[],
    ),
    (
        ModelMBeanInfoSupport,
        "<init>",
        "(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/modelmbean/ModelMBeanAttributeInfo;[Ljavax/management/modelmbean/ModelMBeanConstructorInfo;[Ljavax/management/modelmbean/ModelMBeanOperationInfo;[Ljavax/management/modelmbean/ModelMBeanNotificationInfo;Ljavax/management/Descriptor;)V",
        &[],
    ),
    (
        ModelMBeanInfoSupport,
        "<init>",
        "(Ljavax/management/modelmbean/ModelMBeanInfo;)V",
        &[],
    ),
    (ModelMBeanInfoSupport, "clone", "()Ljava/lang/Object;", &[]),
    (
        ModelMBeanInfoSupport,
        "getDescriptor",
        "()Ljavax/management/Descriptor;",
        &[],
    ),
    (
        ModelMBeanInfoSupport,
        "getMBeanDescriptor",
        "()Ljavax/management/Descriptor;",
        &["javax/management/MBeanException"],
    ),
    (
        ModelMBeanInfoSupport,
        "getDescriptor",
        "(Ljava/lang/String;)Ljavax/management/Descriptor;",
        MODEL_ERRORS,
    ),
    (
        ModelMBeanInfoSupport,
        "getDescriptor",
        "(Ljava/lang/String;Ljava/lang/String;)Ljavax/management/Descriptor;",
        MODEL_ERRORS,
    ),
    (
        ModelMBeanInfoSupport,
        "getDescriptors",
        "(Ljava/lang/String;)[Ljavax/management/Descriptor;",
        MODEL_ERRORS,
    ),
    (
        ModelMBeanInfoSupport,
        "setDescriptor",
        "(Ljavax/management/Descriptor;Ljava/lang/String;)V",
        MODEL_ERRORS,
    ),
    (
        ModelMBeanInfoSupport,
        "setDescriptors",
        "([Ljavax/management/Descriptor;)V",
        MODEL_ERRORS,
    ),
    (
        ModelMBeanInfoSupport,
        "setMBeanDescriptor",
        "(Ljavax/management/Descriptor;)V",
        MODEL_ERRORS,
    ),
    (
        ModelMBeanInfoSupport,
        "getAttribute",
        "(Ljava/lang/String;)Ljavax/management/modelmbean/ModelMBeanAttributeInfo;",
        MODEL_ERRORS,
    ),
    (
        ModelMBeanInfoSupport,
        "getOperation",
        "(Ljava/lang/String;)Ljavax/management/modelmbean/ModelMBeanOperationInfo;",
        MODEL_ERRORS,
    ),
    (
        ModelMBeanInfoSupport,
        "getConstructor",
        "(Ljava/lang/String;)Ljavax/management/modelmbean/ModelMBeanConstructorInfo;",
        MODEL_ERRORS,
    ),
    (
        ModelMBeanInfoSupport,
        "getNotification",
        "(Ljava/lang/String;)Ljavax/management/modelmbean/ModelMBeanNotificationInfo;",
        MODEL_ERRORS,
    ),
    (
        DescriptorAccess,
        "setDescriptor",
        "(Ljavax/management/Descriptor;)V",
        &[],
    ),
    (
        ModelMBeanAttributeInfo,
        "<init>",
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ZZZ)V",
        &[],
    ),
    (
        ModelMBeanAttributeInfo,
        "<init>",
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ZZZLjavax/management/Descriptor;)V",
        &[],
    ),
    (
        ModelMBeanAttributeInfo,
        "<init>",
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/reflect/Method;Ljava/lang/reflect/Method;)V",
        &["javax/management/IntrospectionException"],
    ),
    (
        ModelMBeanAttributeInfo,
        "<init>",
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/reflect/Method;Ljava/lang/reflect/Method;Ljavax/management/Descriptor;)V",
        &["javax/management/IntrospectionException"],
    ),
    (
        ModelMBeanAttributeInfo,
        "<init>",
        "(Ljavax/management/modelmbean/ModelMBeanAttributeInfo;)V",
        &[],
    ),
    (
        ModelMBeanAttributeInfo,
        "getDescriptor",
        "()Ljavax/management/Descriptor;",
        &[],
    ),
    (
        ModelMBeanAttributeInfo,
        "setDescriptor",
        "(Ljavax/management/Descriptor;)V",
        &[],
    ),
    (
        ModelMBeanAttributeInfo,
        "clone",
        "()Ljava/lang/Object;",
        &[],
    ),
    (
        ModelMBeanAttributeInfo,
        "toString",
        "()Ljava/lang/String;",
        &[],
    ),
    (
        ModelMBeanConstructorInfo,
        "<init>",
        "(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/MBeanParameterInfo;)V",
        &[],
    ),
    (
        ModelMBeanConstructorInfo,
        "<init>",
        "(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/MBeanParameterInfo;Ljavax/management/Descriptor;)V",
        &[],
    ),
    (
        ModelMBeanConstructorInfo,
        "<init>",
        "(Ljava/lang/String;Ljava/lang/reflect/Constructor;)V",
        &[],
    ),
    (
        ModelMBeanConstructorInfo,
        "<init>",
        "(Ljava/lang/String;Ljava/lang/reflect/Constructor;Ljavax/management/Descriptor;)V",
        &[],
    ),
    (
        ModelMBeanConstructorInfo,
        "getDescriptor",
        "()Ljavax/management/Descriptor;",
        &[],
    ),
    (
        ModelMBeanConstructorInfo,
        "setDescriptor",
        "(Ljavax/management/Descriptor;)V",
        &[],
    ),
    (
        ModelMBeanConstructorInfo,
        "clone",
        "()Ljava/lang/Object;",
        &[],
    ),
    (
        ModelMBeanConstructorInfo,
        "toString",
        "()Ljava/lang/String;",
        &[],
    ),
    (
        ModelMBeanOperationInfo,
        "<init>",
        "(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/MBeanParameterInfo;Ljava/lang/String;I)V",
        &[],
    ),
    (
        ModelMBeanOperationInfo,
        "<init>",
        "(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/MBeanParameterInfo;Ljava/lang/String;ILjavax/management/Descriptor;)V",
        &[],
    ),
    (
        ModelMBeanOperationInfo,
        "<init>",
        "(Ljava/lang/String;Ljava/lang/reflect/Method;)V",
        &[],
    ),
    (
        ModelMBeanOperationInfo,
        "<init>",
        "(Ljava/lang/String;Ljava/lang/reflect/Method;Ljavax/management/Descriptor;)V",
        &[],
    ),
    (
        ModelMBeanOperationInfo,
        "<init>",
        "(Ljavax/management/modelmbean/ModelMBeanOperationInfo;)V",
        &[],
    ),
    (
        ModelMBeanOperationInfo,
        "getDescriptor",
        "()Ljavax/management/Descriptor;",
        &[],
    ),
    (
        ModelMBeanOperationInfo,
        "setDescriptor",
        "(Ljavax/management/Descriptor;)V",
        &[],
    ),
    (
        ModelMBeanOperationInfo,
        "clone",
        "()Ljava/lang/Object;",
        &[],
    ),
    (
        ModelMBeanOperationInfo,
        "toString",
        "()Ljava/lang/String;",
        &[],
    ),
    (
        ModelMBeanNotificationInfo,
        "<init>",
        "([Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
        &[],
    ),
    (
        ModelMBeanNotificationInfo,
        "<init>",
        "([Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljavax/management/Descriptor;)V",
        &[],
    ),
    (
        ModelMBeanNotificationInfo,
        "<init>",
        "(Ljavax/management/modelmbean/ModelMBeanNotificationInfo;)V",
        &[],
    ),
    (
        ModelMBeanNotificationInfo,
        "getDescriptor",
        "()Ljavax/management/Descriptor;",
        &[],
    ),
    (
        ModelMBeanNotificationInfo,
        "setDescriptor",
        "(Ljavax/management/Descriptor;)V",
        &[],
    ),
    (
        ModelMBeanNotificationInfo,
        "clone",
        "()Ljava/lang/Object;",
        &[],
    ),
    (
        ModelMBeanNotificationInfo,
        "toString",
        "()Ljava/lang/String;",
        &[],
    ),
    (DescriptorSupport, "<init>", "()V", &[]),
    (
        DescriptorSupport,
        "<init>",
        "(Ljava/lang/String;)V",
        &[
            "javax/management/MBeanException",
            "javax/management/RuntimeOperationsException",
            "javax/management/modelmbean/XMLParseException",
        ],
    ),
    (
        DescriptorSupport,
        "toXMLString",
        "()Ljava/lang/String;",
        &[],
    ),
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
fn signatures_for(k: Class) -> impl Iterator<Item = &'static Signature> {
    METHODS.iter().filter(move |s| {
        s.0 == k
            || (k == RequiredModelMBean
                && matches!(
                    s.0,
                    ModelMBean | PersistentMBean | ModelMBeanNotificationBroadcaster
                ))
    })
}
pub(super) fn checked(owner: &str, name: &str, desc: &str) -> Option<&'static [&'static str]> {
    signatures_for(*Class::ALL.iter().find(|k| k.name() == owner)?)
        .find(|(_, n, d, _)| *n == name && *d == desc)
        .map(|s| s.3)
}
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Required(&'static str, &'static str),
    Info(Class, &'static str, &'static str),
    Init(Class, &'static str),
    Support(&'static str, &'static str),
}
impl Method {
    pub(in crate::wasm::bytecode) fn find(k: Class, n: &str, d: &str) -> Option<Self> {
        let row = signatures_for(k).find(|s| s.1 == n && s.2 == d)?;
        Some(if k == RequiredModelMBean {
            Self::Required(row.1, row.2)
        } else if k == DescriptorSupport {
            Self::Support(row.1, row.2)
        } else if k.flags() & INTERFACE != 0 {
            Self::Abstract
        } else {
            if matches!(k, XMLParseException | InvalidTargetObjectTypeException) {
                Self::Init(k, row.2)
            } else {
                Self::Info(k, row.1, row.2)
            }
        })
    }
    pub(in crate::wasm::bytecode) fn signatures(
        k: Class,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        signatures_for(k).map(|s| (s.1, s.2))
    }
    pub(in crate::wasm::bytecode) fn flags(self) -> u16 {
        if matches!(self, Self::Required("getClassLoaderRepository", _)) {
            return crate::java::classfile::PROTECTED;
        }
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
        if let Self::Required(n, d) = self {
            return required::emit(n, d, class, l, c);
        }
        if let Self::Info(k, n, d) = self {
            return info::emit(k, n, d, class, l, c);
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

// Both base and ModelMBean feature arrays can be returned by the copy source.
fn reference_array<R: Read + Seek>(l: &mut Linker<R>) -> Result<u32> {
    l.classes.load("[Ljava/lang/Object;")?;
    Ok(l.classes.reference_array().expect("JMX reference array"))
}
