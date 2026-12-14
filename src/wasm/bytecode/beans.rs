//! JavaBeans descriptors for reflection over guest classes.

mod change_support;
mod editor;
mod events;
mod feature;
mod info;
mod lookup;
mod property;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{HeapType, Instruction as W, ValType};

use crate::java::classfile::{
    ABSTRACT, INTERFACE, MethodRef, PRIVATE, PROTECTED, PUBLIC, STATIC, SYNCHRONIZED, TRANSIENT,
};

use super::{
    Body,
    classes::OBJECT,
    documents::virtual_call,
    exceptions::{Builtin, PAYLOAD},
    link::Linker,
};

const GET_CLASS: &str = "()Ljava/lang/Class;";
const GET_METHOD: &str = "()Ljava/lang/reflect/Method;";
const GET_STRING: &str = "()Ljava/lang/String;";
const SET_STRING: &str = "(Ljava/lang/String;)V";
const GET_OBJECT: &str = "()Ljava/lang/Object;";
const SET_OBJECT: &str = "(Ljava/lang/Object;)V";
const GET_ENUMERATION: &str = "()Ljava/util/Enumeration;";
const EQUALS: &str = "(Ljava/lang/Object;)Z";
const LOCALE: Builtin = Builtin::Collections(super::collections::Class::Locale);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    PropertyEditor,
    PropertyEditorSupport,
    BeanDescriptor,
    FeatureDescriptor,
    PropertyDescriptor,
    IntrospectionException,
    Introspector,
    BeanInfo,
    SimpleBeanInfo,
    MethodDescriptor,
    ParameterDescriptor,
    EventSetDescriptor,
    GenericBeanInfo,
    EventListener,
    EventListenerProxy,
    EventObject,
    PropertyChangeEvent,
    IndexedPropertyChangeEvent,
    PropertyChangeListener,
    PropertyChangeListenerProxy,
    PropertyChangeSupport,
    PropertyVetoException,
}

use Class::*;

impl Class {
    pub const ALL: &[Self] = &[
        PropertyEditor,
        PropertyEditorSupport,
        BeanDescriptor,
        FeatureDescriptor,
        PropertyDescriptor,
        IntrospectionException,
        Introspector,
        BeanInfo,
        SimpleBeanInfo,
        MethodDescriptor,
        ParameterDescriptor,
        EventSetDescriptor,
        GenericBeanInfo,
        EventListener,
        EventListenerProxy,
        EventObject,
        PropertyChangeEvent,
        IndexedPropertyChangeEvent,
        PropertyChangeListener,
        PropertyChangeListenerProxy,
        PropertyChangeSupport,
        PropertyVetoException,
    ];

    pub fn name(self) -> &'static str {
        match self {
            PropertyEditor => "java/beans/PropertyEditor",
            PropertyEditorSupport => "java/beans/PropertyEditorSupport",
            BeanDescriptor => "java/beans/BeanDescriptor",
            FeatureDescriptor => "java/beans/FeatureDescriptor",
            PropertyDescriptor => "java/beans/PropertyDescriptor",
            IntrospectionException => "java/beans/IntrospectionException",
            Introspector => "java/beans/Introspector",
            SimpleBeanInfo => "java/beans/SimpleBeanInfo",
            MethodDescriptor => "java/beans/MethodDescriptor",
            ParameterDescriptor => "java/beans/ParameterDescriptor",
            EventSetDescriptor => "java/beans/EventSetDescriptor",
            BeanInfo => "java/beans/BeanInfo",
            GenericBeanInfo => "java/beans/GenericBeanInfo",
            EventListener => "java/util/EventListener",
            EventListenerProxy => "java/util/EventListenerProxy",
            EventObject => "java/util/EventObject",
            PropertyChangeEvent => "java/beans/PropertyChangeEvent",
            IndexedPropertyChangeEvent => "java/beans/IndexedPropertyChangeEvent",
            PropertyChangeListener => "java/beans/PropertyChangeListener",
            PropertyChangeListenerProxy => "java/beans/PropertyChangeListenerProxy",
            PropertyChangeSupport => "java/beans/PropertyChangeSupport",
            PropertyVetoException => "java/beans/PropertyVetoException",
        }
    }

    pub fn access(self) -> u16 {
        match self {
            PropertyEditor | BeanInfo | EventListener | PropertyChangeListener => {
                PUBLIC | ABSTRACT | INTERFACE
            }
            EventListenerProxy => PUBLIC | ABSTRACT,
            GenericBeanInfo => 0,
            _ => PUBLIC,
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            BeanDescriptor | PropertyDescriptor | MethodDescriptor | ParameterDescriptor
            | EventSetDescriptor => Builtin::Beans(FeatureDescriptor),
            GenericBeanInfo => Builtin::Beans(SimpleBeanInfo),
            PropertyChangeEvent => Builtin::Beans(EventObject),
            IndexedPropertyChangeEvent => Builtin::Beans(PropertyChangeEvent),
            PropertyChangeListenerProxy => Builtin::Beans(EventListenerProxy),
            IntrospectionException | PropertyVetoException => Builtin::Exception,
            _ => Builtin::Object,
        }
    }

    pub fn interfaces(self) -> &'static [Builtin] {
        match self {
            PropertyEditorSupport => &[Builtin::Beans(PropertyEditor)],
            EventObject | PropertyChangeSupport => &[Builtin::Serializable],
            EventListenerProxy => &[Builtin::Beans(EventListener)],
            PropertyChangeListener => &[Builtin::Beans(EventListener)],
            PropertyChangeListenerProxy => &[Builtin::Beans(PropertyChangeListener)],
            SimpleBeanInfo => &[Builtin::Beans(BeanInfo)],
            _ => &[],
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            PropertyEditorSupport => &[PAYLOAD; 3],
            FeatureDescriptor => feature::FIELDS,
            PropertyDescriptor => property::FIELDS,
            EventObject => &[PAYLOAD],
            PropertyChangeEvent => &[PAYLOAD; 4],
            IndexedPropertyChangeEvent => &[ValType::I32],
            MethodDescriptor | BeanDescriptor => &[PAYLOAD; 2],
            GenericBeanInfo => &[PAYLOAD; 4],
            EventSetDescriptor => &[
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
            ],
            PropertyVetoException | EventListenerProxy | PropertyChangeListenerProxy => &[PAYLOAD],
            PropertyChangeSupport => &[PAYLOAD; 2],
            _ => &[],
        }
    }

    pub fn instance_fields(self) -> &'static [(u32, u16, &'static str, &'static str)] {
        match self {
            EventObject => &[(
                events::SOURCE,
                PROTECTED | TRANSIENT,
                "source",
                "Ljava/lang/Object;",
            )],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Editor(editor::Method),
    Feature(feature::Method),
    Property(property::Method),
    Event(events::Method),
    ChangeSupport(change_support::Method),
    Introspector(lookup::Method),
    Info(info::Method),
    IntrospectionException,
    Abstract,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (IntrospectionException, "<init>", SET_STRING) => Self::IntrospectionException,
        (PropertyChangeListener, "propertyChange", "(Ljava/beans/PropertyChangeEvent;)V") => Self::Abstract,
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| {
                editor::Method::operation(class, name, descriptor).map(|method| {
                    if class == PropertyEditor {
                        Self::Abstract
                    } else {
                        Self::Editor(method)
                    }
                })
            })
            .or_else(|| feature::Method::operation(class, name, descriptor).map(Self::Feature))
            .or_else(|| property::Method::operation(class, name, descriptor).map(Self::Property))
            .or_else(|| events::Method::operation(class, name, descriptor).map(Self::Event))
            .or_else(|| {
                change_support::Method::operation(class, name, descriptor).map(Self::ChangeSupport)
            })
            .or_else(|| lookup::Method::operation(class, name, descriptor).map(Self::Introspector))
            .or_else(|| info::Method::operation(class, name, descriptor).map(Self::Info))
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(editor::Method::operation_signatures(class))
            .chain(feature::Method::operation_signatures(class))
            .chain(property::Method::operation_signatures(class))
            .chain(events::Method::operation_signatures(class))
            .chain(change_support::Method::operation_signatures(class))
            .chain(lookup::Method::operation_signatures(class))
            .chain(info::Method::operation_signatures(class))
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Feature(feature::Method::Table) | Self::Property(property::Method::Type) => {
                PRIVATE
            }
            Self::Editor(editor::Method::Listener(_)) => PUBLIC | SYNCHRONIZED,
            Self::Property(method) if method.synchronized() => PUBLIC | SYNCHRONIZED,
            Self::Introspector(lookup::Method::Find) => STATIC,
            Self::Introspector(lookup::Method::Decapitalize) => PUBLIC | STATIC,
            Self::Info(info::Method::Discover { .. } | info::Method::Flush(_)) => PUBLIC | STATIC,
            Self::Abstract | Self::Info(info::Method::Abstract) => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Editor(method) => method.emit(class, linker, &mut code)?,
            Self::Feature(method) => method.emit(class, linker, &mut code)?,
            Self::Property(method) => method.emit(class, linker, &mut code)?,
            Self::Event(method) => method.emit(class, linker, &mut code)?,
            Self::ChangeSupport(method) => method.emit(class, linker, &mut code)?,
            Self::Introspector(method) => method.emit(linker, &mut code)?,
            Self::Info(method) => method.emit(class, linker, &mut code)?,
            Self::IntrospectionException => {
                let parent = linker.classes.load_builtin(Builtin::Exception);
                let ctor = linker
                    .construct(
                        class,
                        &reference(Builtin::Exception, "<init>", SET_STRING),
                        parent,
                        class,
                    )?
                    .expect("Exception message constructor");
                code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(ctor)]);
                Vec::new()
            }
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    ((owner == PropertyDescriptor.name()
        && matches!(name, "<init>" | "setReadMethod" | "setWriteMethod")
        && Method::find(PropertyDescriptor, name, descriptor).is_some())
        || (owner == Introspector.name()
            && name == "getBeanInfo"
            && Method::find(Introspector, name, descriptor).is_some()))
    .then_some(&["java/beans/IntrospectionException"])
}

pub(super) fn signature(owner: &str, name: &str, descriptor: &str) -> Option<&'static str> {
    match (owner, name, descriptor) {
        ("java/beans/BeanDescriptor", "<init>", info::BEAN_INIT) => Some("(Ljava/lang/Class<*>;)V"),
        ("java/beans/BeanDescriptor", "<init>", info::CUSTOM_INIT) => {
            Some("(Ljava/lang/Class<*>;Ljava/lang/Class<*>;)V")
        }
        ("java/beans/BeanDescriptor", "getBeanClass" | "getCustomizerClass", GET_CLASS) => {
            Some("()Ljava/lang/Class<*>;")
        }
        ("java/beans/FeatureDescriptor", "attributeNames", GET_ENUMERATION) => {
            Some("()Ljava/util/Enumeration<Ljava/lang/String;>;")
        }
        ("java/beans/Introspector", "getBeanInfo", info::DISCOVER) => {
            Some("(Ljava/lang/Class<*>;)Ljava/beans/BeanInfo;")
        }
        ("java/beans/Introspector", "getBeanInfo", info::DISCOVER_STOP) => {
            Some("(Ljava/lang/Class<*>;Ljava/lang/Class<*>;)Ljava/beans/BeanInfo;")
        }
        ("java/beans/Introspector", "getBeanInfo", info::DISCOVER_FLAGS) => {
            Some("(Ljava/lang/Class<*>;I)Ljava/beans/BeanInfo;")
        }
        ("java/beans/Introspector", "getBeanInfo", info::DISCOVER_STOP_FLAGS) => {
            Some("(Ljava/lang/Class<*>;Ljava/lang/Class<*>;I)Ljava/beans/BeanInfo;")
        }
        ("java/beans/Introspector", "flushFromCaches", "(Ljava/lang/Class;)V") => {
            Some("(Ljava/lang/Class<*>;)V")
        }
        (
            "java/beans/PropertyDescriptor",
            "getPropertyType" | "getPropertyEditorClass",
            GET_CLASS,
        ) => Some("()Ljava/lang/Class<*>;"),
        ("java/beans/PropertyDescriptor", "setPropertyEditorClass", "(Ljava/lang/Class;)V") => {
            Some("(Ljava/lang/Class<*>;)V")
        }
        ("java/beans/PropertyDescriptor", "<init>", property::DEFAULT_CTOR) => {
            Some("(Ljava/lang/String;Ljava/lang/Class<*>;)V")
        }
        ("java/beans/PropertyDescriptor", "<init>", property::NAMED_CTOR) => {
            Some("(Ljava/lang/String;Ljava/lang/Class<*>;Ljava/lang/String;Ljava/lang/String;)V")
        }
        _ => None,
    }
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn get(class: u32, field: u32, object: u32) -> [W<'static>; 3] {
    [
        W::LocalGet(object),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index: field,
        },
    ]
}

fn set(class: u32, field: u32, value: W<'static>) -> [W<'static>; 4] {
    [
        W::LocalGet(0),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: field,
        },
    ]
}

fn reference(owner: Builtin, name: &str, descriptor: &str) -> MethodRef {
    MethodRef {
        class: owner.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    }
}

fn call<R: Read + Seek>(
    caller: u32,
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        caller,
        &reference(owner, name, descriptor),
        owner.is_interface(),
    )
}

fn throw<R: Read + Seek>(message: W<'static>, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    super::exceptions::throw_new_with_message(
        linker.exception(Builtin::Beans(IntrospectionException)),
        message,
        code,
    );
}
