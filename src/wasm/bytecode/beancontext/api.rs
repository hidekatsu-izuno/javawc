use super::*;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode) enum Class {
    Context,
    Child,
    ChildComponentProxy,
    ChildSupport,
    ContainerProxy,
    Event,
    MembershipEvent,
    MembershipListener,
    Proxy,
    ServiceAvailableEvent,
    ServiceProvider,
    ServiceProviderBeanInfo,
    ServiceRevokedEvent,
    ServiceRevokedListener,
    Services,
    ServicesListener,
    ServicesSupport,
    Support,
    DesignMode,
    Visibility,
    VetoableChangeListener,
    VetoableChangeSupport,
    BCSIterator,
    BCSChild,
    BCSSServiceProvider,
    TooManyListenersException,
    BCSSProxyServiceProvider,
    BCSSChild,
}
impl Class {
    pub(in crate::wasm::bytecode) const ALL: &[Self] = &[
        Context,
        Child,
        ChildComponentProxy,
        ChildSupport,
        ContainerProxy,
        Event,
        MembershipEvent,
        MembershipListener,
        Proxy,
        ServiceAvailableEvent,
        ServiceProvider,
        ServiceProviderBeanInfo,
        ServiceRevokedEvent,
        ServiceRevokedListener,
        Services,
        ServicesListener,
        ServicesSupport,
        Support,
        DesignMode,
        Visibility,
        VetoableChangeListener,
        VetoableChangeSupport,
        BCSIterator,
        BCSChild,
        BCSSServiceProvider,
        TooManyListenersException,
        BCSSProxyServiceProvider,
        BCSSChild,
    ];
    pub(in crate::wasm::bytecode) fn name(self) -> &'static str {
        match self {
            Context => "java/beans/beancontext/BeanContext",
            Child => "java/beans/beancontext/BeanContextChild",
            ChildComponentProxy => "java/beans/beancontext/BeanContextChildComponentProxy",
            ChildSupport => "java/beans/beancontext/BeanContextChildSupport",
            ContainerProxy => "java/beans/beancontext/BeanContextContainerProxy",
            Event => "java/beans/beancontext/BeanContextEvent",
            MembershipEvent => "java/beans/beancontext/BeanContextMembershipEvent",
            MembershipListener => "java/beans/beancontext/BeanContextMembershipListener",
            Proxy => "java/beans/beancontext/BeanContextProxy",
            ServiceAvailableEvent => "java/beans/beancontext/BeanContextServiceAvailableEvent",
            ServiceProvider => "java/beans/beancontext/BeanContextServiceProvider",
            ServiceProviderBeanInfo => "java/beans/beancontext/BeanContextServiceProviderBeanInfo",
            ServiceRevokedEvent => "java/beans/beancontext/BeanContextServiceRevokedEvent",
            ServiceRevokedListener => "java/beans/beancontext/BeanContextServiceRevokedListener",
            Services => "java/beans/beancontext/BeanContextServices",
            ServicesListener => "java/beans/beancontext/BeanContextServicesListener",
            ServicesSupport => "java/beans/beancontext/BeanContextServicesSupport",
            Support => "java/beans/beancontext/BeanContextSupport",
            DesignMode => "java/beans/DesignMode",
            Visibility => "java/beans/Visibility",
            VetoableChangeListener => "java/beans/VetoableChangeListener",
            VetoableChangeSupport => "java/beans/VetoableChangeSupport",
            BCSIterator => "java/beans/beancontext/BeanContextSupport$BCSIterator",
            BCSChild => "java/beans/beancontext/BeanContextSupport$BCSChild",
            BCSSServiceProvider => {
                "java/beans/beancontext/BeanContextServicesSupport$BCSSServiceProvider"
            }
            TooManyListenersException => "java/util/TooManyListenersException",
            BCSSProxyServiceProvider => {
                "java/beans/beancontext/BeanContextServicesSupport$BCSSProxyServiceProvider"
            }
            BCSSChild => "java/beans/beancontext/BeanContextServicesSupport$BCSSChild",
        }
    }
    pub(in crate::wasm::bytecode) fn access(self) -> u16 {
        match self {
            Context => PUBLIC | INTERFACE | ABSTRACT,
            Child => PUBLIC | INTERFACE | ABSTRACT,
            ChildComponentProxy => PUBLIC | INTERFACE | ABSTRACT,
            ChildSupport => PUBLIC,
            ContainerProxy => PUBLIC | INTERFACE | ABSTRACT,
            Event => PUBLIC | ABSTRACT,
            MembershipEvent => PUBLIC,
            MembershipListener => PUBLIC | INTERFACE | ABSTRACT,
            Proxy => PUBLIC | INTERFACE | ABSTRACT,
            ServiceAvailableEvent => PUBLIC,
            ServiceProvider => PUBLIC | INTERFACE | ABSTRACT,
            ServiceProviderBeanInfo => PUBLIC | INTERFACE | ABSTRACT,
            ServiceRevokedEvent => PUBLIC,
            ServiceRevokedListener => PUBLIC | INTERFACE | ABSTRACT,
            Services => PUBLIC | INTERFACE | ABSTRACT,
            ServicesListener => PUBLIC | INTERFACE | ABSTRACT,
            ServicesSupport => PUBLIC,
            Support => PUBLIC,
            DesignMode => PUBLIC | INTERFACE | ABSTRACT,
            Visibility => PUBLIC | INTERFACE | ABSTRACT,
            VetoableChangeListener => PUBLIC | INTERFACE | ABSTRACT,
            VetoableChangeSupport => PUBLIC,
            BCSIterator => PUBLIC | FINAL,
            BCSChild => PUBLIC,
            BCSSServiceProvider => PUBLIC,
            TooManyListenersException => PUBLIC,
            BCSSProxyServiceProvider => PUBLIC,
            BCSSChild => PUBLIC,
        }
    }
    pub(in crate::wasm::bytecode) fn interfaces(self) -> Vec<Builtin> {
        match self {
            Context => vec![
                contract("java/beans/beancontext/BeanContextChild"),
                contract("java/util/Collection"),
                contract("java/beans/DesignMode"),
                contract("java/beans/Visibility"),
            ],
            ChildSupport => vec![
                contract("java/beans/beancontext/BeanContextChild"),
                contract("java/beans/beancontext/BeanContextServicesListener"),
                contract("java/io/Serializable"),
            ],
            MembershipListener => vec![contract("java/util/EventListener")],
            ServiceProviderBeanInfo => vec![contract("java/beans/BeanInfo")],
            ServiceRevokedListener => vec![contract("java/util/EventListener")],
            Services => vec![
                contract("java/beans/beancontext/BeanContext"),
                contract("java/beans/beancontext/BeanContextServicesListener"),
            ],
            ServicesListener => vec![contract(
                "java/beans/beancontext/BeanContextServiceRevokedListener",
            )],
            ServicesSupport => vec![contract("java/beans/beancontext/BeanContextServices")],
            Support => vec![
                contract("java/beans/beancontext/BeanContext"),
                contract("java/io/Serializable"),
                contract("java/beans/PropertyChangeListener"),
                contract("java/beans/VetoableChangeListener"),
            ],
            VetoableChangeListener => vec![contract("java/util/EventListener")],
            VetoableChangeSupport => vec![contract("java/io/Serializable")],
            BCSIterator => vec![ITER],
            BCSChild => vec![contract("java/io/Serializable")],
            BCSSServiceProvider => vec![contract("java/io/Serializable")],
            BCSSProxyServiceProvider => vec![
                contract("java/beans/beancontext/BeanContextServiceProvider"),
                contract("java/beans/beancontext/BeanContextServiceRevokedListener"),
            ],
            _ => vec![],
        }
    }
}
pub(super) fn entries(k: Class) -> &'static [(&'static str, &'static str, u16)] {
    match k {
        Context => &[
            (
                "instantiateChild",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                PUBLIC | ABSTRACT,
            ),
            (
                "getResourceAsStream",
                "(Ljava/lang/String;Ljava/beans/beancontext/BeanContextChild;)Ljava/io/InputStream;",
                PUBLIC | ABSTRACT,
            ),
            (
                "getResource",
                "(Ljava/lang/String;Ljava/beans/beancontext/BeanContextChild;)Ljava/net/URL;",
                PUBLIC | ABSTRACT,
            ),
            (
                "addBeanContextMembershipListener",
                "(Ljava/beans/beancontext/BeanContextMembershipListener;)V",
                PUBLIC | ABSTRACT,
            ),
            (
                "removeBeanContextMembershipListener",
                "(Ljava/beans/beancontext/BeanContextMembershipListener;)V",
                PUBLIC | ABSTRACT,
            ),
        ],
        Child => &[
            (
                "setBeanContext",
                "(Ljava/beans/beancontext/BeanContext;)V",
                PUBLIC | ABSTRACT,
            ),
            (
                "getBeanContext",
                "()Ljava/beans/beancontext/BeanContext;",
                PUBLIC | ABSTRACT,
            ),
            (
                "addPropertyChangeListener",
                "(Ljava/lang/String;Ljava/beans/PropertyChangeListener;)V",
                PUBLIC | ABSTRACT,
            ),
            (
                "removePropertyChangeListener",
                "(Ljava/lang/String;Ljava/beans/PropertyChangeListener;)V",
                PUBLIC | ABSTRACT,
            ),
            (
                "addVetoableChangeListener",
                "(Ljava/lang/String;Ljava/beans/VetoableChangeListener;)V",
                PUBLIC | ABSTRACT,
            ),
            (
                "removeVetoableChangeListener",
                "(Ljava/lang/String;Ljava/beans/VetoableChangeListener;)V",
                PUBLIC | ABSTRACT,
            ),
        ],
        ChildComponentProxy => &[("getComponent", "()Ljava/awt/Component;", PUBLIC | ABSTRACT)],
        ChildSupport => &[
            ("<init>", "()V", PUBLIC),
            (
                "<init>",
                "(Ljava/beans/beancontext/BeanContextChild;)V",
                PUBLIC,
            ),
            (
                "setBeanContext",
                "(Ljava/beans/beancontext/BeanContext;)V",
                PUBLIC | SYNCHRONIZED,
            ),
            (
                "getBeanContext",
                "()Ljava/beans/beancontext/BeanContext;",
                PUBLIC | SYNCHRONIZED,
            ),
            (
                "addPropertyChangeListener",
                "(Ljava/lang/String;Ljava/beans/PropertyChangeListener;)V",
                PUBLIC,
            ),
            (
                "removePropertyChangeListener",
                "(Ljava/lang/String;Ljava/beans/PropertyChangeListener;)V",
                PUBLIC,
            ),
            (
                "addVetoableChangeListener",
                "(Ljava/lang/String;Ljava/beans/VetoableChangeListener;)V",
                PUBLIC,
            ),
            (
                "removeVetoableChangeListener",
                "(Ljava/lang/String;Ljava/beans/VetoableChangeListener;)V",
                PUBLIC,
            ),
            (
                "serviceRevoked",
                "(Ljava/beans/beancontext/BeanContextServiceRevokedEvent;)V",
                PUBLIC,
            ),
            (
                "serviceAvailable",
                "(Ljava/beans/beancontext/BeanContextServiceAvailableEvent;)V",
                PUBLIC,
            ),
            (
                "getBeanContextChildPeer",
                "()Ljava/beans/beancontext/BeanContextChild;",
                PUBLIC,
            ),
            ("isDelegated", "()Z", PUBLIC),
            (
                "firePropertyChange",
                "(Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V",
                PUBLIC,
            ),
            (
                "fireVetoableChange",
                "(Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V",
                PUBLIC,
            ),
            (
                "validatePendingSetBeanContext",
                "(Ljava/beans/beancontext/BeanContext;)Z",
                PUBLIC,
            ),
            ("releaseBeanContextResources", "()V", PROTECTED),
            ("initializeBeanContextResources", "()V", PROTECTED),
        ],
        ContainerProxy => &[("getContainer", "()Ljava/awt/Container;", PUBLIC | ABSTRACT)],
        Event => &[
            (
                "<init>",
                "(Ljava/beans/beancontext/BeanContext;)V",
                PROTECTED,
            ),
            (
                "getBeanContext",
                "()Ljava/beans/beancontext/BeanContext;",
                PUBLIC,
            ),
            (
                "setPropagatedFrom",
                "(Ljava/beans/beancontext/BeanContext;)V",
                PUBLIC | SYNCHRONIZED,
            ),
            (
                "getPropagatedFrom",
                "()Ljava/beans/beancontext/BeanContext;",
                PUBLIC | SYNCHRONIZED,
            ),
            ("isPropagated", "()Z", PUBLIC | SYNCHRONIZED),
        ],
        MembershipEvent => &[
            (
                "<init>",
                "(Ljava/beans/beancontext/BeanContext;Ljava/util/Collection;)V",
                PUBLIC,
            ),
            (
                "<init>",
                "(Ljava/beans/beancontext/BeanContext;[Ljava/lang/Object;)V",
                PUBLIC,
            ),
            ("size", "()I", PUBLIC),
            ("contains", "(Ljava/lang/Object;)Z", PUBLIC),
            ("toArray", "()[Ljava/lang/Object;", PUBLIC),
            ("iterator", "()Ljava/util/Iterator;", PUBLIC),
        ],
        MembershipListener => &[
            (
                "childrenAdded",
                "(Ljava/beans/beancontext/BeanContextMembershipEvent;)V",
                PUBLIC | ABSTRACT,
            ),
            (
                "childrenRemoved",
                "(Ljava/beans/beancontext/BeanContextMembershipEvent;)V",
                PUBLIC | ABSTRACT,
            ),
        ],
        Proxy => &[(
            "getBeanContextProxy",
            "()Ljava/beans/beancontext/BeanContextChild;",
            PUBLIC | ABSTRACT,
        )],
        ServiceAvailableEvent => &[
            (
                "<init>",
                "(Ljava/beans/beancontext/BeanContextServices;Ljava/lang/Class;)V",
                PUBLIC,
            ),
            (
                "getSourceAsBeanContextServices",
                "()Ljava/beans/beancontext/BeanContextServices;",
                PUBLIC,
            ),
            ("getServiceClass", "()Ljava/lang/Class;", PUBLIC),
            (
                "getCurrentServiceSelectors",
                "()Ljava/util/Iterator;",
                PUBLIC,
            ),
        ],
        ServiceProvider => &[
            (
                "getService",
                "(Ljava/beans/beancontext/BeanContextServices;Ljava/lang/Object;Ljava/lang/Class;Ljava/lang/Object;)Ljava/lang/Object;",
                PUBLIC | ABSTRACT,
            ),
            (
                "releaseService",
                "(Ljava/beans/beancontext/BeanContextServices;Ljava/lang/Object;Ljava/lang/Object;)V",
                PUBLIC | ABSTRACT,
            ),
            (
                "getCurrentServiceSelectors",
                "(Ljava/beans/beancontext/BeanContextServices;Ljava/lang/Class;)Ljava/util/Iterator;",
                PUBLIC | ABSTRACT,
            ),
        ],
        ServiceProviderBeanInfo => &[(
            "getServicesBeanInfo",
            "()[Ljava/beans/BeanInfo;",
            PUBLIC | ABSTRACT,
        )],
        ServiceRevokedEvent => &[
            (
                "<init>",
                "(Ljava/beans/beancontext/BeanContextServices;Ljava/lang/Class;Z)V",
                PUBLIC,
            ),
            (
                "getSourceAsBeanContextServices",
                "()Ljava/beans/beancontext/BeanContextServices;",
                PUBLIC,
            ),
            ("getServiceClass", "()Ljava/lang/Class;", PUBLIC),
            ("isServiceClass", "(Ljava/lang/Class;)Z", PUBLIC),
            ("isCurrentServiceInvalidNow", "()Z", PUBLIC),
        ],
        ServiceRevokedListener => &[(
            "serviceRevoked",
            "(Ljava/beans/beancontext/BeanContextServiceRevokedEvent;)V",
            PUBLIC | ABSTRACT,
        )],
        Services => &[
            (
                "addService",
                "(Ljava/lang/Class;Ljava/beans/beancontext/BeanContextServiceProvider;)Z",
                PUBLIC | ABSTRACT,
            ),
            (
                "revokeService",
                "(Ljava/lang/Class;Ljava/beans/beancontext/BeanContextServiceProvider;Z)V",
                PUBLIC | ABSTRACT,
            ),
            ("hasService", "(Ljava/lang/Class;)Z", PUBLIC | ABSTRACT),
            (
                "getService",
                "(Ljava/beans/beancontext/BeanContextChild;Ljava/lang/Object;Ljava/lang/Class;Ljava/lang/Object;Ljava/beans/beancontext/BeanContextServiceRevokedListener;)Ljava/lang/Object;",
                PUBLIC | ABSTRACT,
            ),
            (
                "releaseService",
                "(Ljava/beans/beancontext/BeanContextChild;Ljava/lang/Object;Ljava/lang/Object;)V",
                PUBLIC | ABSTRACT,
            ),
            (
                "getCurrentServiceClasses",
                "()Ljava/util/Iterator;",
                PUBLIC | ABSTRACT,
            ),
            (
                "getCurrentServiceSelectors",
                "(Ljava/lang/Class;)Ljava/util/Iterator;",
                PUBLIC | ABSTRACT,
            ),
            (
                "addBeanContextServicesListener",
                "(Ljava/beans/beancontext/BeanContextServicesListener;)V",
                PUBLIC | ABSTRACT,
            ),
            (
                "removeBeanContextServicesListener",
                "(Ljava/beans/beancontext/BeanContextServicesListener;)V",
                PUBLIC | ABSTRACT,
            ),
        ],
        ServicesListener => &[(
            "serviceAvailable",
            "(Ljava/beans/beancontext/BeanContextServiceAvailableEvent;)V",
            PUBLIC | ABSTRACT,
        )],
        ServicesSupport => &[
            (
                "bcsPreSerializationHook",
                "(Ljava/io/ObjectOutputStream;)V",
                PROTECTED | SYNCHRONIZED,
            ),
            (
                "bcsPreDeserializationHook",
                "(Ljava/io/ObjectInputStream;)V",
                PROTECTED | SYNCHRONIZED,
            ),
            (
                "<init>",
                "(Ljava/beans/beancontext/BeanContextServices;Ljava/util/Locale;ZZ)V",
                PUBLIC,
            ),
            (
                "<init>",
                "(Ljava/beans/beancontext/BeanContextServices;Ljava/util/Locale;Z)V",
                PUBLIC,
            ),
            (
                "<init>",
                "(Ljava/beans/beancontext/BeanContextServices;Ljava/util/Locale;)V",
                PUBLIC,
            ),
            (
                "<init>",
                "(Ljava/beans/beancontext/BeanContextServices;)V",
                PUBLIC,
            ),
            ("<init>", "()V", PUBLIC),
            ("initialize", "()V", PUBLIC),
            (
                "getBeanContextServicesPeer",
                "()Ljava/beans/beancontext/BeanContextServices;",
                PUBLIC,
            ),
            (
                "createBCSChild",
                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/beans/beancontext/BeanContextSupport$BCSChild;",
                PROTECTED,
            ),
            (
                "createBCSSServiceProvider",
                "(Ljava/lang/Class;Ljava/beans/beancontext/BeanContextServiceProvider;)Ljava/beans/beancontext/BeanContextServicesSupport$BCSSServiceProvider;",
                PROTECTED,
            ),
            (
                "addBeanContextServicesListener",
                "(Ljava/beans/beancontext/BeanContextServicesListener;)V",
                PUBLIC,
            ),
            (
                "removeBeanContextServicesListener",
                "(Ljava/beans/beancontext/BeanContextServicesListener;)V",
                PUBLIC,
            ),
            (
                "addService",
                "(Ljava/lang/Class;Ljava/beans/beancontext/BeanContextServiceProvider;)Z",
                PUBLIC,
            ),
            (
                "addService",
                "(Ljava/lang/Class;Ljava/beans/beancontext/BeanContextServiceProvider;Z)Z",
                PROTECTED,
            ),
            (
                "revokeService",
                "(Ljava/lang/Class;Ljava/beans/beancontext/BeanContextServiceProvider;Z)V",
                PUBLIC,
            ),
            ("hasService", "(Ljava/lang/Class;)Z", PUBLIC | SYNCHRONIZED),
            (
                "getService",
                "(Ljava/beans/beancontext/BeanContextChild;Ljava/lang/Object;Ljava/lang/Class;Ljava/lang/Object;Ljava/beans/beancontext/BeanContextServiceRevokedListener;)Ljava/lang/Object;",
                PUBLIC,
            ),
            (
                "releaseService",
                "(Ljava/beans/beancontext/BeanContextChild;Ljava/lang/Object;Ljava/lang/Object;)V",
                PUBLIC,
            ),
            ("getCurrentServiceClasses", "()Ljava/util/Iterator;", PUBLIC),
            (
                "getCurrentServiceSelectors",
                "(Ljava/lang/Class;)Ljava/util/Iterator;",
                PUBLIC,
            ),
            (
                "serviceAvailable",
                "(Ljava/beans/beancontext/BeanContextServiceAvailableEvent;)V",
                PUBLIC,
            ),
            (
                "serviceRevoked",
                "(Ljava/beans/beancontext/BeanContextServiceRevokedEvent;)V",
                PUBLIC,
            ),
            (
                "getChildBeanContextServicesListener",
                "(Ljava/lang/Object;)Ljava/beans/beancontext/BeanContextServicesListener;",
                PROTECTED | STATIC | FINAL,
            ),
            (
                "childJustRemovedHook",
                "(Ljava/lang/Object;Ljava/beans/beancontext/BeanContextSupport$BCSChild;)V",
                PROTECTED,
            ),
            (
                "releaseBeanContextResources",
                "()V",
                PROTECTED | SYNCHRONIZED,
            ),
            (
                "initializeBeanContextResources",
                "()V",
                PROTECTED | SYNCHRONIZED,
            ),
            (
                "fireServiceAdded",
                "(Ljava/lang/Class;)V",
                PROTECTED | FINAL,
            ),
            (
                "fireServiceAdded",
                "(Ljava/beans/beancontext/BeanContextServiceAvailableEvent;)V",
                PROTECTED | FINAL,
            ),
            (
                "fireServiceRevoked",
                "(Ljava/beans/beancontext/BeanContextServiceRevokedEvent;)V",
                PROTECTED | FINAL,
            ),
            (
                "fireServiceRevoked",
                "(Ljava/lang/Class;Z)V",
                PROTECTED | FINAL,
            ),
        ],
        Support => &[
            (
                "bcsPreSerializationHook",
                "(Ljava/io/ObjectOutputStream;)V",
                PROTECTED,
            ),
            (
                "bcsPreDeserializationHook",
                "(Ljava/io/ObjectInputStream;)V",
                PROTECTED,
            ),
            (
                "serialize",
                "(Ljava/io/ObjectOutputStream;Ljava/util/Collection;)V",
                PROTECTED | FINAL,
            ),
            (
                "deserialize",
                "(Ljava/io/ObjectInputStream;Ljava/util/Collection;)V",
                PROTECTED | FINAL,
            ),
            (
                "writeChildren",
                "(Ljava/io/ObjectOutputStream;)V",
                PUBLIC | FINAL,
            ),
            (
                "readChildren",
                "(Ljava/io/ObjectInputStream;)V",
                PUBLIC | FINAL,
            ),
            (
                "<init>",
                "(Ljava/beans/beancontext/BeanContext;Ljava/util/Locale;ZZ)V",
                PUBLIC,
            ),
            (
                "<init>",
                "(Ljava/beans/beancontext/BeanContext;Ljava/util/Locale;Z)V",
                PUBLIC,
            ),
            (
                "<init>",
                "(Ljava/beans/beancontext/BeanContext;Ljava/util/Locale;)V",
                PUBLIC,
            ),
            ("<init>", "(Ljava/beans/beancontext/BeanContext;)V", PUBLIC),
            ("<init>", "()V", PUBLIC),
            (
                "getBeanContextPeer",
                "()Ljava/beans/beancontext/BeanContext;",
                PUBLIC,
            ),
            (
                "instantiateChild",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                PUBLIC,
            ),
            ("size", "()I", PUBLIC),
            ("isEmpty", "()Z", PUBLIC),
            ("contains", "(Ljava/lang/Object;)Z", PUBLIC),
            ("containsKey", "(Ljava/lang/Object;)Z", PUBLIC),
            ("iterator", "()Ljava/util/Iterator;", PUBLIC),
            ("toArray", "()[Ljava/lang/Object;", PUBLIC),
            (
                "toArray",
                "([Ljava/lang/Object;)[Ljava/lang/Object;",
                PUBLIC,
            ),
            (
                "createBCSChild",
                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/beans/beancontext/BeanContextSupport$BCSChild;",
                PROTECTED,
            ),
            ("add", "(Ljava/lang/Object;)Z", PUBLIC),
            ("remove", "(Ljava/lang/Object;)Z", PUBLIC),
            ("remove", "(Ljava/lang/Object;Z)Z", PROTECTED),
            ("containsAll", "(Ljava/util/Collection;)Z", PUBLIC),
            ("addAll", "(Ljava/util/Collection;)Z", PUBLIC),
            ("removeAll", "(Ljava/util/Collection;)Z", PUBLIC),
            ("retainAll", "(Ljava/util/Collection;)Z", PUBLIC),
            ("clear", "()V", PUBLIC),
            (
                "addBeanContextMembershipListener",
                "(Ljava/beans/beancontext/BeanContextMembershipListener;)V",
                PUBLIC,
            ),
            (
                "removeBeanContextMembershipListener",
                "(Ljava/beans/beancontext/BeanContextMembershipListener;)V",
                PUBLIC,
            ),
            (
                "getResourceAsStream",
                "(Ljava/lang/String;Ljava/beans/beancontext/BeanContextChild;)Ljava/io/InputStream;",
                PUBLIC,
            ),
            (
                "getResource",
                "(Ljava/lang/String;Ljava/beans/beancontext/BeanContextChild;)Ljava/net/URL;",
                PUBLIC,
            ),
            ("setDesignTime", "(Z)V", PUBLIC | SYNCHRONIZED),
            ("isDesignTime", "()Z", PUBLIC | SYNCHRONIZED),
            ("setLocale", "(Ljava/util/Locale;)V", PUBLIC | SYNCHRONIZED),
            ("getLocale", "()Ljava/util/Locale;", PUBLIC | SYNCHRONIZED),
            ("needsGui", "()Z", PUBLIC | SYNCHRONIZED),
            ("dontUseGui", "()V", PUBLIC | SYNCHRONIZED),
            ("okToUseGui", "()V", PUBLIC | SYNCHRONIZED),
            ("avoidingGui", "()Z", PUBLIC),
            ("isSerializing", "()Z", PUBLIC),
            ("bcsChildren", "()Ljava/util/Iterator;", PROTECTED),
            (
                "childDeserializedHook",
                "(Ljava/lang/Object;Ljava/beans/beancontext/BeanContextSupport$BCSChild;)V",
                PROTECTED,
            ),
            (
                "vetoableChange",
                "(Ljava/beans/PropertyChangeEvent;)V",
                PUBLIC,
            ),
            (
                "propertyChange",
                "(Ljava/beans/PropertyChangeEvent;)V",
                PUBLIC,
            ),
            ("validatePendingAdd", "(Ljava/lang/Object;)Z", PROTECTED),
            ("validatePendingRemove", "(Ljava/lang/Object;)Z", PROTECTED),
            (
                "childJustAddedHook",
                "(Ljava/lang/Object;Ljava/beans/beancontext/BeanContextSupport$BCSChild;)V",
                PROTECTED,
            ),
            (
                "childJustRemovedHook",
                "(Ljava/lang/Object;Ljava/beans/beancontext/BeanContextSupport$BCSChild;)V",
                PROTECTED,
            ),
            (
                "getChildVisibility",
                "(Ljava/lang/Object;)Ljava/beans/Visibility;",
                PROTECTED | STATIC | FINAL,
            ),
            (
                "getChildSerializable",
                "(Ljava/lang/Object;)Ljava/io/Serializable;",
                PROTECTED | STATIC | FINAL,
            ),
            (
                "getChildPropertyChangeListener",
                "(Ljava/lang/Object;)Ljava/beans/PropertyChangeListener;",
                PROTECTED | STATIC | FINAL,
            ),
            (
                "getChildVetoableChangeListener",
                "(Ljava/lang/Object;)Ljava/beans/VetoableChangeListener;",
                PROTECTED | STATIC | FINAL,
            ),
            (
                "getChildBeanContextMembershipListener",
                "(Ljava/lang/Object;)Ljava/beans/beancontext/BeanContextMembershipListener;",
                PROTECTED | STATIC | FINAL,
            ),
            (
                "getChildBeanContextChild",
                "(Ljava/lang/Object;)Ljava/beans/beancontext/BeanContextChild;",
                PROTECTED | STATIC | FINAL,
            ),
            (
                "fireChildrenAdded",
                "(Ljava/beans/beancontext/BeanContextMembershipEvent;)V",
                PROTECTED | FINAL,
            ),
            (
                "fireChildrenRemoved",
                "(Ljava/beans/beancontext/BeanContextMembershipEvent;)V",
                PROTECTED | FINAL,
            ),
            ("initialize", "()V", PROTECTED | SYNCHRONIZED),
            ("copyChildren", "()[Ljava/lang/Object;", PROTECTED | FINAL),
            (
                "classEquals",
                "(Ljava/lang/Class;Ljava/lang/Class;)Z",
                PROTECTED | STATIC | FINAL,
            ),
        ],
        DesignMode => &[
            ("setDesignTime", "(Z)V", PUBLIC | ABSTRACT),
            ("isDesignTime", "()Z", PUBLIC | ABSTRACT),
        ],
        Visibility => &[
            ("needsGui", "()Z", PUBLIC | ABSTRACT),
            ("dontUseGui", "()V", PUBLIC | ABSTRACT),
            ("okToUseGui", "()V", PUBLIC | ABSTRACT),
            ("avoidingGui", "()Z", PUBLIC | ABSTRACT),
        ],
        VetoableChangeListener => &[(
            "vetoableChange",
            "(Ljava/beans/PropertyChangeEvent;)V",
            PUBLIC | ABSTRACT,
        )],
        VetoableChangeSupport => &[
            ("<init>", "(Ljava/lang/Object;)V", PUBLIC),
            (
                "addVetoableChangeListener",
                "(Ljava/beans/VetoableChangeListener;)V",
                PUBLIC,
            ),
            (
                "removeVetoableChangeListener",
                "(Ljava/beans/VetoableChangeListener;)V",
                PUBLIC,
            ),
            (
                "getVetoableChangeListeners",
                "()[Ljava/beans/VetoableChangeListener;",
                PUBLIC,
            ),
            (
                "addVetoableChangeListener",
                "(Ljava/lang/String;Ljava/beans/VetoableChangeListener;)V",
                PUBLIC,
            ),
            (
                "removeVetoableChangeListener",
                "(Ljava/lang/String;Ljava/beans/VetoableChangeListener;)V",
                PUBLIC,
            ),
            (
                "getVetoableChangeListeners",
                "(Ljava/lang/String;)[Ljava/beans/VetoableChangeListener;",
                PUBLIC,
            ),
            (
                "fireVetoableChange",
                "(Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V",
                PUBLIC,
            ),
            ("fireVetoableChange", "(Ljava/lang/String;II)V", PUBLIC),
            ("fireVetoableChange", "(Ljava/lang/String;ZZ)V", PUBLIC),
            (
                "fireVetoableChange",
                "(Ljava/beans/PropertyChangeEvent;)V",
                PUBLIC,
            ),
            ("hasListeners", "(Ljava/lang/String;)Z", PUBLIC),
        ],
        BCSIterator => &[
            ("<init>", "(Ljava/util/Iterator;)V", 0),
            ("hasNext", "()Z", PUBLIC),
            ("next", "()Ljava/lang/Object;", PUBLIC),
            ("remove", "()V", PUBLIC),
        ],
        BCSChild => &[],
        BCSSServiceProvider => &[(
            "getServiceProvider",
            "()Ljava/beans/beancontext/BeanContextServiceProvider;",
            PROTECTED,
        )],
        TooManyListenersException => &[
            ("<init>", "()V", PUBLIC),
            ("<init>", "(Ljava/lang/String;)V", PUBLIC),
        ],
        BCSSProxyServiceProvider => &[
            (
                "getService",
                "(Ljava/beans/beancontext/BeanContextServices;Ljava/lang/Object;Ljava/lang/Class;Ljava/lang/Object;)Ljava/lang/Object;",
                PUBLIC,
            ),
            (
                "releaseService",
                "(Ljava/beans/beancontext/BeanContextServices;Ljava/lang/Object;Ljava/lang/Object;)V",
                PUBLIC,
            ),
            (
                "getCurrentServiceSelectors",
                "(Ljava/beans/beancontext/BeanContextServices;Ljava/lang/Class;)Ljava/util/Iterator;",
                PUBLIC,
            ),
            (
                "serviceRevoked",
                "(Ljava/beans/beancontext/BeanContextServiceRevokedEvent;)V",
                PUBLIC,
            ),
        ],
        BCSSChild => &[],
    }
}
pub(in crate::wasm::bytecode) fn fields(k: Class) -> &'static [(u16, &'static str, &'static str)] {
    match k {
        ChildSupport => &[
            (
                PUBLIC,
                "beanContextChildPeer",
                "Ljava/beans/beancontext/BeanContextChild;",
            ),
            (PROTECTED, "pcSupport", "Ljava/beans/PropertyChangeSupport;"),
            (PROTECTED, "vcSupport", "Ljava/beans/VetoableChangeSupport;"),
            (
                PROTECTED | TRANSIENT,
                "beanContext",
                "Ljava/beans/beancontext/BeanContext;",
            ),
            (PROTECTED | TRANSIENT, "rejectedSetBCOnce", "Z"),
        ],
        Event => &[(
            PROTECTED,
            "propagatedFrom",
            "Ljava/beans/beancontext/BeanContext;",
        )],
        MembershipEvent => &[(PROTECTED, "children", "Ljava/util/Collection;")],
        ServiceAvailableEvent => &[(PROTECTED, "serviceClass", "Ljava/lang/Class;")],
        ServiceRevokedEvent => &[(PROTECTED, "serviceClass", "Ljava/lang/Class;")],
        ServicesSupport => &[
            (PROTECTED | TRANSIENT, "services", "Ljava/util/HashMap;"),
            (PROTECTED | TRANSIENT, "serializable", "I"),
            (
                PROTECTED | TRANSIENT,
                "proxy",
                "Ljava/beans/beancontext/BeanContextServicesSupport$BCSSProxyServiceProvider;",
            ),
            (
                PROTECTED | TRANSIENT,
                "bcsListeners",
                "Ljava/util/ArrayList;",
            ),
        ],
        Support => &[
            (PROTECTED | TRANSIENT, "children", "Ljava/util/HashMap;"),
            (
                PROTECTED | TRANSIENT,
                "bcmListeners",
                "Ljava/util/ArrayList;",
            ),
            (PROTECTED, "locale", "Ljava/util/Locale;"),
            (PROTECTED, "okToUseGui", "Z"),
            (PROTECTED, "designTime", "Z"),
        ],
        BCSSServiceProvider => &[(
            PROTECTED,
            "serviceProvider",
            "Ljava/beans/beancontext/BeanContextServiceProvider;",
        )],
        _ => &[],
    }
}
pub(in crate::wasm::bytecode) fn method_exceptions(
    owner: &str,
    name: &str,
    d: &str,
) -> &'static [&'static str] {
    match (owner, name, d) {
        (_, "bcsPreSerializationHook" | "writeChildren" | "serialize", _) => {
            &["java/io/IOException"]
        }
        (_, "bcsPreDeserializationHook" | "readChildren" | "deserialize", _) => {
            &["java/io/IOException", "java/lang/ClassNotFoundException"]
        }
        (
            "java/beans/beancontext/BeanContext",
            "instantiateChild",
            "(Ljava/lang/String;)Ljava/lang/Object;",
        ) => &["java/io/IOException", "java/lang/ClassNotFoundException"],
        (
            "java/beans/beancontext/BeanContext",
            "getResourceAsStream",
            "(Ljava/lang/String;Ljava/beans/beancontext/BeanContextChild;)Ljava/io/InputStream;",
        ) => &["java/lang/IllegalArgumentException"],
        (
            "java/beans/beancontext/BeanContext",
            "getResource",
            "(Ljava/lang/String;Ljava/beans/beancontext/BeanContextChild;)Ljava/net/URL;",
        ) => &["java/lang/IllegalArgumentException"],
        (
            "java/beans/beancontext/BeanContextChild",
            "setBeanContext",
            "(Ljava/beans/beancontext/BeanContext;)V",
        ) => &["java/beans/PropertyVetoException"],
        (
            "java/beans/beancontext/BeanContextChildSupport",
            "setBeanContext",
            "(Ljava/beans/beancontext/BeanContext;)V",
        ) => &["java/beans/PropertyVetoException"],
        (
            "java/beans/beancontext/BeanContextChildSupport",
            "fireVetoableChange",
            "(Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V",
        ) => &["java/beans/PropertyVetoException"],
        (
            "java/beans/beancontext/BeanContextServices",
            "getService",
            "(Ljava/beans/beancontext/BeanContextChild;Ljava/lang/Object;Ljava/lang/Class;Ljava/lang/Object;Ljava/beans/beancontext/BeanContextServiceRevokedListener;)Ljava/lang/Object;",
        ) => &["java/util/TooManyListenersException"],
        (
            "java/beans/beancontext/BeanContextServicesSupport",
            "getService",
            "(Ljava/beans/beancontext/BeanContextChild;Ljava/lang/Object;Ljava/lang/Class;Ljava/lang/Object;Ljava/beans/beancontext/BeanContextServiceRevokedListener;)Ljava/lang/Object;",
        ) => &["java/util/TooManyListenersException"],
        (
            "java/beans/beancontext/BeanContextSupport",
            "instantiateChild",
            "(Ljava/lang/String;)Ljava/lang/Object;",
        ) => &["java/io/IOException", "java/lang/ClassNotFoundException"],
        ("java/beans/beancontext/BeanContextSupport", "setLocale", "(Ljava/util/Locale;)V") => {
            &["java/beans/PropertyVetoException"]
        }
        (
            "java/beans/beancontext/BeanContextSupport",
            "vetoableChange",
            "(Ljava/beans/PropertyChangeEvent;)V",
        ) => &["java/beans/PropertyVetoException"],
        (
            "java/beans/VetoableChangeListener",
            "vetoableChange",
            "(Ljava/beans/PropertyChangeEvent;)V",
        ) => &["java/beans/PropertyVetoException"],
        (
            "java/beans/VetoableChangeSupport",
            "fireVetoableChange",
            "(Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V",
        ) => &["java/beans/PropertyVetoException"],
        ("java/beans/VetoableChangeSupport", "fireVetoableChange", "(Ljava/lang/String;II)V") => {
            &["java/beans/PropertyVetoException"]
        }
        ("java/beans/VetoableChangeSupport", "fireVetoableChange", "(Ljava/lang/String;ZZ)V") => {
            &["java/beans/PropertyVetoException"]
        }
        (
            "java/beans/VetoableChangeSupport",
            "fireVetoableChange",
            "(Ljava/beans/PropertyChangeEvent;)V",
        ) => &["java/beans/PropertyVetoException"],
        _ => &[],
    }
}
