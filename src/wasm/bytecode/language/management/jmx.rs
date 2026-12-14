//! JMX contracts and the archive's in-process dynamic MBean server.

mod attribute_info;
mod errors;
pub(in crate::wasm::bytecode) mod notifications;
mod operation_info;
mod registry;
mod values;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, FINAL, INTERFACE, PROTECTED, PUBLIC, STATIC},
    wasm::bytecode::{
        collections,
        exceptions::{Builtin, PAYLOAD},
        link::Linker,
    },
};

use super::{Class as Management, LanguageClass};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Class {
    ServerFactory,
    PlatformAdapter,
    ServerConnection,
    Server,
    ServerImpl,
    Query,
    Dynamic,
    Registration,
    Instance,
    Record,
    Feature,
    Info,
    Attribute,
    AttributeList,
    AttributeInfo,
    ConstructorInfo,
    OperationInfo,
    ParameterInfo,
    NotificationInfo,
    Notification,
    NotificationListener,
    NotificationFilter,
    NotificationBroadcaster,
    NotificationEmitter,
    NotificationSupport,
    NotificationEntry,
    NotificationMatch,
    NotificationJob,
    ServerListener,
    ListenerNotFound,
    Exception,
    OperationsException,
    MalformedName,
    InstanceNotFound,
    AlreadyExists,
    NotCompliant,
    AttributeNotFound,
    InvalidAttribute,
    Introspection,
    ServiceNotFound,
    MBeanException,
    RegistrationException,
    ReflectionException,
    RuntimeBase,
    RuntimeOperationsException,
    RuntimeMBeanException,
    RuntimeErrorException,
    BadStringOperation,
    BadBinaryOperation,
    BadAttributeValue,
    InvalidApplication,
}

use Class::*;

const LISTENER_API: &[Builtin] = &[builtin(NotificationListener)];
const SERVER_PARENT: &[Builtin] = &[builtin(ServerConnection)];
const SERVER_API: &[Builtin] = &[builtin(Server)];
const EMITTER_PARENT: &[Builtin] = &[builtin(NotificationBroadcaster)];
const EMITTER_API: &[Builtin] = &[builtin(NotificationEmitter)];

pub(super) const fn builtin(class: Class) -> Builtin {
    Builtin::Language(LanguageClass::Management(Management::Jmx(class)))
}

impl Class {
    pub(super) fn name(self) -> &'static str {
        match self {
            ServerFactory => "javax/management/MBeanServerFactory",
            PlatformAdapter => "javawc/internal/PlatformMBean",
            ServerConnection => "javax/management/MBeanServerConnection",
            Server => "javax/management/MBeanServer",
            ServerImpl => "javawc/internal/MBeanServer",
            Query => "javax/management/QueryExp",
            Dynamic => "javax/management/DynamicMBean",
            Registration => "javax/management/MBeanRegistration",
            Instance => "javax/management/ObjectInstance",
            Record => "javawc/internal/MBeanRecord",
            Feature => "javax/management/MBeanFeatureInfo",
            Info => "javax/management/MBeanInfo",
            Attribute => "javax/management/Attribute",
            AttributeList => "javax/management/AttributeList",
            AttributeInfo => "javax/management/MBeanAttributeInfo",
            ConstructorInfo => "javax/management/MBeanConstructorInfo",
            OperationInfo => "javax/management/MBeanOperationInfo",
            ParameterInfo => "javax/management/MBeanParameterInfo",
            NotificationInfo => "javax/management/MBeanNotificationInfo",
            Notification => "javax/management/Notification",
            NotificationListener => "javax/management/NotificationListener",
            NotificationFilter => "javax/management/NotificationFilter",
            NotificationBroadcaster => "javax/management/NotificationBroadcaster",
            NotificationEmitter => "javax/management/NotificationEmitter",
            NotificationSupport => "javax/management/NotificationBroadcasterSupport",
            NotificationEntry => "javawc/internal/JmxNotificationEntry",
            NotificationMatch => "javawc/internal/JmxNotificationMatch",
            ServerListener => "javawc/internal/JmxServerListener",
            NotificationJob => "javawc/internal/JmxNotificationJob",
            ListenerNotFound => "javax/management/ListenerNotFoundException",
            Exception => "javax/management/JMException",
            OperationsException => "javax/management/OperationsException",
            MalformedName => "javax/management/MalformedObjectNameException",
            InstanceNotFound => "javax/management/InstanceNotFoundException",
            AlreadyExists => "javax/management/InstanceAlreadyExistsException",
            NotCompliant => "javax/management/NotCompliantMBeanException",
            AttributeNotFound => "javax/management/AttributeNotFoundException",
            InvalidAttribute => "javax/management/InvalidAttributeValueException",
            Introspection => "javax/management/IntrospectionException",
            ServiceNotFound => "javax/management/ServiceNotFoundException",
            MBeanException => "javax/management/MBeanException",
            RegistrationException => "javax/management/MBeanRegistrationException",
            ReflectionException => "javax/management/ReflectionException",
            RuntimeBase => "javax/management/JMRuntimeException",
            RuntimeOperationsException => "javax/management/RuntimeOperationsException",
            RuntimeMBeanException => "javax/management/RuntimeMBeanException",
            RuntimeErrorException => "javax/management/RuntimeErrorException",
            BadStringOperation => "javax/management/BadStringOperationException",
            BadBinaryOperation => "javax/management/BadBinaryOpValueExpException",
            BadAttributeValue => "javax/management/BadAttributeValueExpException",
            InvalidApplication => "javax/management/InvalidApplicationException",
        }
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            ServerConnection
            | Server
            | Query
            | Dynamic
            | Registration
            | NotificationListener
            | NotificationFilter
            | NotificationBroadcaster
            | NotificationEmitter => PUBLIC | ABSTRACT | INTERFACE,
            PlatformAdapter | ServerImpl | ServerListener | Record | NotificationEntry
            | NotificationMatch | NotificationJob => FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn parent(self) -> Builtin {
        match self {
            Exception | BadStringOperation | BadBinaryOperation | BadAttributeValue
            | InvalidApplication => Builtin::Exception,
            OperationsException | MBeanException | ReflectionException => builtin(Exception),
            MalformedName | InstanceNotFound | AlreadyExists | NotCompliant | AttributeNotFound
            | InvalidAttribute | Introspection | ServiceNotFound | ListenerNotFound => {
                builtin(OperationsException)
            }
            RegistrationException => builtin(MBeanException),
            RuntimeBase => Builtin::RuntimeException,
            RuntimeOperationsException | RuntimeMBeanException | RuntimeErrorException => {
                builtin(RuntimeBase)
            }
            AttributeList => Builtin::Collections(collections::Class::ArrayList),
            Notification => Builtin::Beans(crate::wasm::bytecode::beans::Class::EventObject),
            AttributeInfo | ConstructorInfo | OperationInfo | ParameterInfo | NotificationInfo => {
                builtin(Feature)
            }
            _ => Builtin::Object,
        }
    }

    pub(super) fn interfaces(self) -> &'static [Builtin] {
        match self {
            Server => SERVER_PARENT,
            ServerImpl => SERVER_API,
            PlatformAdapter => const { &[builtin(Dynamic)] },
            ServerListener => LISTENER_API,
            Query | NotificationFilter => &[Builtin::Serializable],
            NotificationListener => &[Builtin::Beans(
                crate::wasm::bytecode::beans::Class::EventListener,
            )],
            NotificationEmitter => EMITTER_PARENT,
            NotificationSupport => EMITTER_API,
            NotificationJob => &[Builtin::Sam(crate::wasm::bytecode::sam::RUNNABLE)],
            NotificationMatch => &[Builtin::Sam(crate::wasm::bytecode::sam::PREDICATE)],
            NotificationInfo => &[Builtin::Cloneable],
            Attribute | Instance => &[Builtin::Serializable],
            Info | Feature => &[Builtin::Serializable, Builtin::Cloneable],
            _ => &[],
        }
    }

    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            Record => &[PAYLOAD; 3],
            ServerListener => &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32],
            ServerImpl => &[PAYLOAD; 3],
            PlatformAdapter => &[PAYLOAD],
            Attribute | Instance | Feature => &[PAYLOAD; 2],
            Info => &[PAYLOAD; 6],
            AttributeInfo => attribute_info::FIELDS,
            OperationInfo => operation_info::FIELDS,
            ParameterInfo => operation_info::PARAMETER_FIELDS,
            NotificationInfo => &[PAYLOAD],
            Notification => notifications::VALUE_FIELDS,
            NotificationSupport => notifications::SUPPORT_FIELDS,
            NotificationEntry => notifications::ENTRY_FIELDS,
            NotificationMatch => notifications::MATCH_FIELDS,
            NotificationJob => notifications::JOB_FIELDS,
            MBeanException
            | ReflectionException
            | RuntimeOperationsException
            | RuntimeMBeanException
            | RuntimeErrorException => &[PAYLOAD],
            _ => &[],
        }
    }

    pub(in crate::wasm::bytecode) fn instance_fields(
        self,
    ) -> &'static [(u32, u16, &'static str, &'static str)] {
        match self {
            Notification => &[(
                notifications::SERIAL_SOURCE,
                PROTECTED,
                "source",
                "Ljava/lang/Object;",
            )],
            _ => &[],
        }
    }

    pub(in crate::wasm::bytecode) fn constructors(self) -> impl Iterator<Item = &'static str> {
        self.exception_constructors().chain(
            values::Method::operation_signatures(self)
                .chain(notifications::Method::operation_signatures(self))
                .filter_map(|(name, descriptor)| (name == "<init>").then_some(descriptor)),
        )
    }

    pub(in crate::wasm::bytecode) fn exception_constructors(
        self,
    ) -> impl Iterator<Item = &'static str> {
        errors::Method::operation_signatures(self)
            .filter_map(|(name, descriptor)| (name == "<init>").then_some(descriptor))
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Value(values::Method),
    Notification(notifications::Method),
    Error(errors::Method),
    Server(registry::Method),
    Factory(registry::factory::Method),
    Platform,
}

impl Method {
    pub(super) fn find(class: Management, name: &str, descriptor: &str) -> Option<Self> {
        if class == Management::Factory {
            return (name == "getPlatformMBeanServer"
                && descriptor == "()Ljavax/management/MBeanServer;")
                .then_some(Self::Platform);
        }
        let Management::Jmx(class) = class else {
            return None;
        };
        registry::factory::Method::operation(class, name, descriptor)
            .map(Self::Factory)
            .or_else(|| values::Method::operation(class, name, descriptor).map(Self::Value))
            .or_else(|| {
                notifications::Method::operation(class, name, descriptor).map(Self::Notification)
            })
            .or_else(|| errors::Method::operation(class, name, descriptor).map(Self::Error))
            .or_else(|| {
                registry::Method::operation(class, name, descriptor).map(|operation| {
                    if class.flags() & INTERFACE == 0 {
                        Self::Server(operation)
                    } else {
                        Self::Abstract
                    }
                })
            })
            .or_else(|| Interface::operation(class, name, descriptor).map(|_| Self::Abstract))
    }

    pub(super) fn signatures(
        class: Management,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        let platform = (class == Management::Factory)
            .then_some(("getPlatformMBeanServer", "()Ljavax/management/MBeanServer;"));
        let class = match class {
            Management::Jmx(class) => Some(class),
            _ => None,
        };
        platform
            .into_iter()
            .chain(class.into_iter().flat_map(registry::factory_signatures))
            .chain(
                class
                    .into_iter()
                    .flat_map(values::Method::operation_signatures),
            )
            .chain(
                class
                    .into_iter()
                    .flat_map(errors::Method::operation_signatures),
            )
            .chain(
                class
                    .into_iter()
                    .flat_map(registry::Method::operation_signatures),
            )
            .chain(
                class
                    .into_iter()
                    .flat_map(notifications::Method::operation_signatures),
            )
            .chain(class.into_iter().flat_map(Interface::operation_signatures))
    }

    pub(super) fn flags(self) -> u16 {
        if let Self::Error(operation) = self {
            return operation.flags();
        }
        if let Self::Notification(operation) = self {
            return operation.flags();
        }
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Platform => STATIC,
                Self::Factory(m) => m.access(),
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Platform => registry::platform(class, linker, code),
            Self::Factory(m) => m.emit(class, linker, code),
            Self::Server(operation) => operation.emit(class, linker, code),
            Self::Value(operation) => operation.emit(class, linker, code),
            Self::Notification(operation) => operation.emit(class, linker, code),
            Self::Error(operation) => {
                operation.emit(class, linker, code)?;
                Ok(Vec::new())
            }
            Self::Abstract => {
                code.push(W::Unreachable);
                Ok(Vec::new())
            }
        }
    }
}

enum Interface {
    Method,
}

impl Interface {
    runtime_methods! {
        class, name, descriptor => Self;
        (Dynamic, "getAttribute", "(Ljava/lang/String;)Ljava/lang/Object;") => Self::Method,
        (Dynamic, "setAttribute", "(Ljavax/management/Attribute;)V") => Self::Method,
        (Dynamic, "getAttributes", "([Ljava/lang/String;)Ljavax/management/AttributeList;") => Self::Method,
        (Dynamic, "setAttributes", "(Ljavax/management/AttributeList;)Ljavax/management/AttributeList;") => Self::Method,
        (Dynamic, "invoke", "(Ljava/lang/String;[Ljava/lang/Object;[Ljava/lang/String;)Ljava/lang/Object;") => Self::Method,
        (Dynamic, "getMBeanInfo", "()Ljavax/management/MBeanInfo;") => Self::Method,
        (Query, "apply", "(Ljavax/management/ObjectName;)Z") => Self::Method,
        (Query, "setMBeanServer", "(Ljavax/management/MBeanServer;)V") => Self::Method,
        (Registration, "preRegister", "(Ljavax/management/MBeanServer;Ljavax/management/ObjectName;)Ljavax/management/ObjectName;") => Self::Method,
        (Registration, "postRegister", "(Ljava/lang/Boolean;)V") => Self::Method,
        (Registration, "preDeregister" | "postDeregister", "()V") => Self::Method,
    }
}
