//! JMX contracts and the archive's in-process dynamic MBean server.

mod attribute_info;
mod errors;
mod operation_info;
mod registry;
mod values;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, FINAL, INTERFACE, PUBLIC, STATIC},
    wasm::bytecode::{
        collections,
        exceptions::{Builtin, PAYLOAD},
        link::Linker,
    },
};

use super::{Class as Management, LanguageClass};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Class {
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

const SERVER_PARENT: &[Builtin] = &[builtin(ServerConnection)];
const SERVER_API: &[Builtin] = &[builtin(Server)];

pub(super) const fn builtin(class: Class) -> Builtin {
    Builtin::Language(LanguageClass::Management(Management::Jmx(class)))
}

impl Class {
    pub(super) fn name(self) -> &'static str {
        match self {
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
            ServerConnection | Server | Query | Dynamic | Registration => {
                PUBLIC | ABSTRACT | INTERFACE
            }
            ServerImpl | Record => FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn parent(self) -> Builtin {
        match self {
            Exception | BadStringOperation | BadBinaryOperation | BadAttributeValue
            | InvalidApplication => Builtin::Exception,
            OperationsException | MBeanException | ReflectionException => builtin(Exception),
            MalformedName | InstanceNotFound | AlreadyExists | NotCompliant | AttributeNotFound
            | InvalidAttribute | Introspection | ServiceNotFound => builtin(OperationsException),
            RegistrationException => builtin(MBeanException),
            RuntimeBase => Builtin::RuntimeException,
            RuntimeOperationsException | RuntimeMBeanException | RuntimeErrorException => {
                builtin(RuntimeBase)
            }
            AttributeList => Builtin::Collections(collections::Class::ArrayList),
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
            Query => &[Builtin::Serializable],
            Attribute | Instance => &[Builtin::Serializable],
            Info | Feature => &[Builtin::Serializable, Builtin::Cloneable],
            _ => &[],
        }
    }

    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            ServerImpl | Attribute | Instance | Record | Feature => &[PAYLOAD; 2],
            Info => &[PAYLOAD; 6],
            AttributeInfo => attribute_info::FIELDS,
            OperationInfo => operation_info::FIELDS,
            ParameterInfo => operation_info::PARAMETER_FIELDS,
            MBeanException
            | ReflectionException
            | RuntimeOperationsException
            | RuntimeMBeanException
            | RuntimeErrorException => &[PAYLOAD],
            _ => &[],
        }
    }

    pub(in crate::wasm::bytecode) fn constructors(self) -> impl Iterator<Item = &'static str> {
        self.exception_constructors().chain(
            values::Method::operation_signatures(self)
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
    Error(errors::Method),
    Server(registry::Method),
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
        values::Method::operation(class, name, descriptor)
            .map(Self::Value)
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
            .chain(class.into_iter().flat_map(Interface::operation_signatures))
    }

    pub(super) fn flags(self) -> u16 {
        if let Self::Error(operation) = self {
            return operation.flags();
        }
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Platform => STATIC,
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
            Self::Server(operation) => operation.emit(class, linker, code),
            Self::Value(operation) => operation.emit(class, linker, code),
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
