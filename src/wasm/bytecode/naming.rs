//! Local JNDI references, addresses and exception values.

mod address;
mod error;
mod pair;
mod reference;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{HeapType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, INTERFACE, MethodRef, PRIVATE, PROTECTED, PUBLIC};

use super::{
    Body,
    classes::OBJECT,
    exceptions::{Builtin, PAYLOAD, THROWABLE_FIELDS},
    link::Linker,
};

const STR: &str = "Ljava/lang/String;";
const CLASS_NAME: u32 = 0;
const ADDRESSES: u32 = 1;
const FACTORY: u32 = 2;
const LOCATION: u32 = 3;
const ADDRESS_TYPE: u32 = 0;
const CONTENT: u32 = 1;
const RESOLVED_NAME: u32 = THROWABLE_FIELDS.len() as u32;
const RESOLVED_OBJECT: u32 = RESOLVED_NAME + 1;
const REMAINING_NAME: u32 = RESOLVED_NAME + 2;
const ROOT_CAUSE: u32 = RESOLVED_NAME + 3;

const GET_STRING: &str = "()Ljava/lang/String;";
const GET_OBJECT: &str = "()Ljava/lang/Object;";
const GET_NAME: &str = "()Ljavax/naming/Name;";
const SET_NAME: &str = "(Ljavax/naming/Name;)V";
const GET_CAUSE: &str = "()Ljava/lang/Throwable;";
const SET_CAUSE: &str = "(Ljava/lang/Throwable;)V";
const GET_ENUMERATION: &str = "()Ljava/util/Enumeration;";
const EQUALS: &str = "(Ljava/lang/Object;)Z";
const GET_ADDRESS: &str = "(I)Ljavax/naming/RefAddr;";
const ADD_ADDRESS: &str = "(Ljavax/naming/RefAddr;)V";
const FACTORY_METHOD: &str = "(Ljava/lang/Object;Ljavax/naming/Name;Ljavax/naming/Context;Ljava/util/Hashtable;)Ljava/lang/Object;";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Referenceable,
    Reference,
    RefAddr,
    StringRefAddr,
    BinaryRefAddr,
    NamingException,
    Name,
    AuthenticationException,
    AuthenticationNotSupportedException,
    CannotProceedException,
    CommunicationException,
    ConfigurationException,
    ContextNotEmptyException,
    InsufficientResourcesException,
    InterruptedNamingException,
    LimitExceededException,
    LinkException,
    LinkLoopException,
    MalformedLinkException,
    NameAlreadyBoundException,
    NameNotFoundException,
    NamingSecurityException,
    NoInitialContextException,
    NoPermissionException,
    NotContextException,
    OperationNotSupportedException,
    PartialResultException,
    ReferralException,
    ServiceUnavailableException,
    SizeLimitExceededException,
    TimeLimitExceededException,
    AttributeInUseException,
    AttributeModificationException,
    InvalidAttributeIdentifierException,
    InvalidAttributeValueException,
    InvalidAttributesException,
    InvalidSearchControlsException,
    InvalidSearchFilterException,
    NoSuchAttributeException,
    SchemaViolationException,
    LdapReferralException,
    InvalidNameException,
    Context,
    NameParser,
    NamingEnumeration,
    ObjectFactory,
    NameClassPair,
    Binding,
}

use Class::*;

impl Class {
    pub const ALL: &[Self] = &[
        Referenceable,
        Reference,
        RefAddr,
        StringRefAddr,
        BinaryRefAddr,
        NamingException,
        Name,
        AuthenticationException,
        AuthenticationNotSupportedException,
        CannotProceedException,
        CommunicationException,
        ConfigurationException,
        ContextNotEmptyException,
        InsufficientResourcesException,
        InterruptedNamingException,
        LimitExceededException,
        LinkException,
        LinkLoopException,
        MalformedLinkException,
        NameAlreadyBoundException,
        NameNotFoundException,
        NamingSecurityException,
        NoInitialContextException,
        NoPermissionException,
        NotContextException,
        OperationNotSupportedException,
        PartialResultException,
        ReferralException,
        ServiceUnavailableException,
        SizeLimitExceededException,
        TimeLimitExceededException,
        AttributeInUseException,
        AttributeModificationException,
        InvalidAttributeIdentifierException,
        InvalidAttributeValueException,
        InvalidAttributesException,
        InvalidSearchControlsException,
        InvalidSearchFilterException,
        NoSuchAttributeException,
        SchemaViolationException,
        LdapReferralException,
        InvalidNameException,
        Context,
        NameParser,
        NamingEnumeration,
        ObjectFactory,
        NameClassPair,
        Binding,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Referenceable => "javax/naming/Referenceable",
            Reference => "javax/naming/Reference",
            RefAddr => "javax/naming/RefAddr",
            StringRefAddr => "javax/naming/StringRefAddr",
            BinaryRefAddr => "javax/naming/BinaryRefAddr",
            NamingException => "javax/naming/NamingException",
            Name => "javax/naming/Name",
            AuthenticationException => "javax/naming/AuthenticationException",
            AuthenticationNotSupportedException => {
                "javax/naming/AuthenticationNotSupportedException"
            }
            CannotProceedException => "javax/naming/CannotProceedException",
            CommunicationException => "javax/naming/CommunicationException",
            ConfigurationException => "javax/naming/ConfigurationException",
            ContextNotEmptyException => "javax/naming/ContextNotEmptyException",
            InsufficientResourcesException => "javax/naming/InsufficientResourcesException",
            InterruptedNamingException => "javax/naming/InterruptedNamingException",
            LimitExceededException => "javax/naming/LimitExceededException",
            LinkException => "javax/naming/LinkException",
            LinkLoopException => "javax/naming/LinkLoopException",
            MalformedLinkException => "javax/naming/MalformedLinkException",
            NameAlreadyBoundException => "javax/naming/NameAlreadyBoundException",
            NameNotFoundException => "javax/naming/NameNotFoundException",
            NamingSecurityException => "javax/naming/NamingSecurityException",
            NoInitialContextException => "javax/naming/NoInitialContextException",
            NoPermissionException => "javax/naming/NoPermissionException",
            NotContextException => "javax/naming/NotContextException",
            OperationNotSupportedException => "javax/naming/OperationNotSupportedException",
            PartialResultException => "javax/naming/PartialResultException",
            ReferralException => "javax/naming/ReferralException",
            ServiceUnavailableException => "javax/naming/ServiceUnavailableException",
            SizeLimitExceededException => "javax/naming/SizeLimitExceededException",
            TimeLimitExceededException => "javax/naming/TimeLimitExceededException",
            AttributeInUseException => "javax/naming/directory/AttributeInUseException",
            AttributeModificationException => {
                "javax/naming/directory/AttributeModificationException"
            }
            InvalidAttributeIdentifierException => {
                "javax/naming/directory/InvalidAttributeIdentifierException"
            }
            InvalidAttributeValueException => {
                "javax/naming/directory/InvalidAttributeValueException"
            }
            InvalidAttributesException => "javax/naming/directory/InvalidAttributesException",
            InvalidSearchControlsException => {
                "javax/naming/directory/InvalidSearchControlsException"
            }
            InvalidSearchFilterException => "javax/naming/directory/InvalidSearchFilterException",
            NoSuchAttributeException => "javax/naming/directory/NoSuchAttributeException",
            SchemaViolationException => "javax/naming/directory/SchemaViolationException",
            LdapReferralException => "javax/naming/ldap/LdapReferralException",
            InvalidNameException => "javax/naming/InvalidNameException",
            Context => "javax/naming/Context",
            NameParser => "javax/naming/NameParser",
            NamingEnumeration => "javax/naming/NamingEnumeration",
            ObjectFactory => "javax/naming/spi/ObjectFactory",
            NameClassPair => "javax/naming/NameClassPair",
            Binding => "javax/naming/Binding",
        }
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Referenceable | Name | Context | NameParser | NamingEnumeration | ObjectFactory => {
                    ABSTRACT | INTERFACE
                }
                RefAddr | ReferralException | LdapReferralException => ABSTRACT,
                _ => 0,
            }
    }

    pub fn parent(self) -> Builtin {
        match self {
            StringRefAddr | BinaryRefAddr => Builtin::Naming(RefAddr),
            NamingException => Builtin::Exception,
            AuthenticationException => Builtin::Naming(NamingSecurityException),
            AuthenticationNotSupportedException => Builtin::Naming(NamingSecurityException),
            CannotProceedException => Builtin::Naming(NamingException),
            CommunicationException => Builtin::Naming(NamingException),
            ConfigurationException => Builtin::Naming(NamingException),
            ContextNotEmptyException => Builtin::Naming(NamingException),
            InsufficientResourcesException => Builtin::Naming(NamingException),
            InterruptedNamingException => Builtin::Naming(NamingException),
            LimitExceededException => Builtin::Naming(NamingException),
            LinkException => Builtin::Naming(NamingException),
            LinkLoopException => Builtin::Naming(LinkException),
            MalformedLinkException => Builtin::Naming(LinkException),
            NameAlreadyBoundException => Builtin::Naming(NamingException),
            NameNotFoundException => Builtin::Naming(NamingException),
            NamingSecurityException => Builtin::Naming(NamingException),
            NoInitialContextException => Builtin::Naming(NamingException),
            NoPermissionException => Builtin::Naming(NamingSecurityException),
            NotContextException => Builtin::Naming(NamingException),
            OperationNotSupportedException => Builtin::Naming(NamingException),
            PartialResultException => Builtin::Naming(NamingException),
            ReferralException => Builtin::Naming(NamingException),
            ServiceUnavailableException => Builtin::Naming(NamingException),
            SizeLimitExceededException => Builtin::Naming(LimitExceededException),
            TimeLimitExceededException => Builtin::Naming(LimitExceededException),
            AttributeInUseException => Builtin::Naming(NamingException),
            AttributeModificationException => Builtin::Naming(NamingException),
            InvalidAttributeIdentifierException => Builtin::Naming(NamingException),
            InvalidAttributeValueException => Builtin::Naming(NamingException),
            InvalidAttributesException => Builtin::Naming(NamingException),
            InvalidSearchControlsException => Builtin::Naming(NamingException),
            InvalidSearchFilterException => Builtin::Naming(NamingException),
            NoSuchAttributeException => Builtin::Naming(NamingException),
            SchemaViolationException => Builtin::Naming(NamingException),
            LdapReferralException => Builtin::Naming(ReferralException),
            InvalidNameException => Builtin::Naming(NamingException),
            Binding => Builtin::Naming(NameClassPair),
            _ => Builtin::Object,
        }
    }

    pub fn interfaces(self) -> &'static [Builtin] {
        match self {
            Reference => &[Builtin::Cloneable, Builtin::Serializable],
            RefAddr | NameClassPair => &[Builtin::Serializable],
            NamingEnumeration => &[Builtin::Collections(super::collections::Class::Enumeration)],
            Name => &[
                Builtin::Cloneable,
                Builtin::Serializable,
                Builtin::Sam(super::sam::COMPARABLE),
            ],
            _ => &[],
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            CannotProceedException => &[PAYLOAD; 4],
            LinkException => &[PAYLOAD; 4],
            AttributeModificationException => &[PAYLOAD; 1],
            Reference | NamingException => &[PAYLOAD; 4],
            RefAddr | StringRefAddr | BinaryRefAddr => &[PAYLOAD],
            NameClassPair => &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32],
            Binding => &[PAYLOAD],
            _ => &[],
        }
    }

    pub fn instance_fields(self) -> &'static [(u32, u16, &'static str, &'static str)] {
        match self {
            Reference => &[
                (CLASS_NAME, PROTECTED, "className", STR),
                (ADDRESSES, PROTECTED, "addrs", "Ljava/util/Vector;"),
                (FACTORY, PROTECTED, "classFactory", STR),
                (LOCATION, PROTECTED, "classFactoryLocation", STR),
            ],
            RefAddr => &[(ADDRESS_TYPE, PROTECTED, "addrType", STR)],
            StringRefAddr => &[(CONTENT, PRIVATE, "contents", STR)],
            BinaryRefAddr => &[(CONTENT, PRIVATE, "buf", "[B")],
            NameClassPair => &pair::FIELDS,
            Binding => &pair::BINDING_FIELDS,
            CannotProceedException => &[
                (
                    ROOT_CAUSE + 1,
                    PROTECTED,
                    "remainingNewName",
                    "Ljavax/naming/Name;",
                ),
                (
                    ROOT_CAUSE + 2,
                    PROTECTED,
                    "environment",
                    "Ljava/util/Hashtable;",
                ),
                (ROOT_CAUSE + 3, PROTECTED, "altName", "Ljavax/naming/Name;"),
                (
                    ROOT_CAUSE + 4,
                    PROTECTED,
                    "altNameCtx",
                    "Ljavax/naming/Context;",
                ),
            ],
            LinkException => &[
                (
                    ROOT_CAUSE + 1,
                    PROTECTED,
                    "linkResolvedName",
                    "Ljavax/naming/Name;",
                ),
                (
                    ROOT_CAUSE + 2,
                    PROTECTED,
                    "linkResolvedObj",
                    "Ljava/lang/Object;",
                ),
                (
                    ROOT_CAUSE + 3,
                    PROTECTED,
                    "linkRemainingName",
                    "Ljavax/naming/Name;",
                ),
                (
                    ROOT_CAUSE + 4,
                    PROTECTED,
                    "linkExplanation",
                    "Ljava/lang/String;",
                ),
            ],
            NamingException => &[
                (
                    RESOLVED_NAME,
                    PROTECTED,
                    "resolvedName",
                    "Ljavax/naming/Name;",
                ),
                (
                    RESOLVED_OBJECT,
                    PROTECTED,
                    "resolvedObj",
                    "Ljava/lang/Object;",
                ),
                (
                    REMAINING_NAME,
                    PROTECTED,
                    "remainingName",
                    "Ljavax/naming/Name;",
                ),
                (
                    ROOT_CAUSE,
                    PROTECTED,
                    "rootException",
                    "Ljava/lang/Throwable;",
                ),
            ],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Abstract,
    Field(u32),
    Store(u32),
    Reference(reference::Method),
    Address(address::Method),
    Error(error::Method),
    Pair(pair::Method),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (CannotProceedException, "getRemainingNewName", "()Ljavax/naming/Name;") => Self::Field(ROOT_CAUSE + 1),
        (CannotProceedException, "setRemainingNewName", "(Ljavax/naming/Name;)V") => Self::Error(error::Method::SetName(ROOT_CAUSE + 1)),
        (CannotProceedException, "getEnvironment", "()Ljava/util/Hashtable;") => Self::Field(ROOT_CAUSE + 2),
        (CannotProceedException, "setEnvironment", "(Ljava/util/Hashtable;)V") => Self::Store(ROOT_CAUSE + 2),
        (CannotProceedException, "getAltName", "()Ljavax/naming/Name;") => Self::Field(ROOT_CAUSE + 3),
        (CannotProceedException, "setAltName", "(Ljavax/naming/Name;)V") => Self::Store(ROOT_CAUSE + 3),
        (CannotProceedException, "getAltNameCtx", "()Ljavax/naming/Context;") => Self::Field(ROOT_CAUSE + 4),
        (CannotProceedException, "setAltNameCtx", "(Ljavax/naming/Context;)V") => Self::Store(ROOT_CAUSE + 4),
        (LinkException, "getLinkResolvedName", "()Ljavax/naming/Name;") => Self::Field(ROOT_CAUSE + 1),
        (LinkException, "setLinkResolvedName", "(Ljavax/naming/Name;)V") => Self::Error(error::Method::SetName(ROOT_CAUSE + 1)),
        (LinkException, "getLinkResolvedObj", "()Ljava/lang/Object;") => Self::Field(ROOT_CAUSE + 2),
        (LinkException, "setLinkResolvedObj", "(Ljava/lang/Object;)V") => Self::Store(ROOT_CAUSE + 2),
        (LinkException, "getLinkRemainingName", "()Ljavax/naming/Name;") => Self::Field(ROOT_CAUSE + 3),
        (LinkException, "setLinkRemainingName", "(Ljavax/naming/Name;)V") => Self::Error(error::Method::SetName(ROOT_CAUSE + 3)),
        (LinkException, "getLinkExplanation", "()Ljava/lang/String;") => Self::Field(ROOT_CAUSE + 4),
        (LinkException, "setLinkExplanation", "(Ljava/lang/String;)V") => Self::Store(ROOT_CAUSE + 4),
        (AttributeModificationException, "getUnexecutedModifications", "()[Ljavax/naming/directory/ModificationItem;") => Self::Field(ROOT_CAUSE + 1),
        (AttributeModificationException, "setUnexecutedModifications", "([Ljavax/naming/directory/ModificationItem;)V") => Self::Store(ROOT_CAUSE + 1),
        (ReferralException,"getReferralInfo",GET_OBJECT)=>Self::Abstract,
        (ReferralException,"retryReferral","()V")=>Self::Abstract,
        (ReferralException,"skipReferral","()Z")=>Self::Abstract,
        (ReferralException|LdapReferralException,"getReferralContext","()Ljavax/naming/Context;"|"(Ljava/util/Hashtable;)Ljavax/naming/Context;")=>Self::Abstract,
        (LdapReferralException,"getReferralContext","(Ljava/util/Hashtable;[Ljavax/naming/ldap/Control;)Ljavax/naming/Context;")=>Self::Abstract,
        (Referenceable, "getReference", "()Ljavax/naming/Reference;") => Self::Abstract,
        (ObjectFactory, "getObjectInstance", FACTORY_METHOD) => Self::Abstract,
        (NameParser, "parse", "(Ljava/lang/String;)Ljavax/naming/Name;") => Self::Abstract,
        (NamingEnumeration, "next", GET_OBJECT) => Self::Abstract,
        (NamingEnumeration, "hasMore", "()Z") => Self::Abstract,
        (NamingEnumeration, "close", "()V") => Self::Abstract,
        (Context, "lookup" | "lookupLink" | "removeFromEnvironment", "(Ljava/lang/String;)Ljava/lang/Object;") => Self::Abstract,
        (Context, "lookup" | "lookupLink", "(Ljavax/naming/Name;)Ljava/lang/Object;") => Self::Abstract,
        (Context, "bind" | "rebind", "(Ljava/lang/String;Ljava/lang/Object;)V" | "(Ljavax/naming/Name;Ljava/lang/Object;)V") => Self::Abstract,
        (Context, "unbind" | "destroySubcontext", "(Ljava/lang/String;)V" | SET_NAME) => Self::Abstract,
        (Context, "rename", "(Ljava/lang/String;Ljava/lang/String;)V" | "(Ljavax/naming/Name;Ljavax/naming/Name;)V") => Self::Abstract,
        (Context, "list" | "listBindings", "(Ljava/lang/String;)Ljavax/naming/NamingEnumeration;" | "(Ljavax/naming/Name;)Ljavax/naming/NamingEnumeration;") => Self::Abstract,
        (Context, "createSubcontext", "(Ljava/lang/String;)Ljavax/naming/Context;" | "(Ljavax/naming/Name;)Ljavax/naming/Context;") => Self::Abstract,
        (Context, "getNameParser", "(Ljava/lang/String;)Ljavax/naming/NameParser;" | "(Ljavax/naming/Name;)Ljavax/naming/NameParser;") => Self::Abstract,
        (Context, "composeName", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;" | "(Ljavax/naming/Name;Ljavax/naming/Name;)Ljavax/naming/Name;") => Self::Abstract,
        (Context, "addToEnvironment", "(Ljava/lang/String;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract,
        (Context, "getEnvironment", "()Ljava/util/Hashtable;") => Self::Abstract,
        (Context, "getNameInNamespace", GET_STRING) => Self::Abstract,
        (Context, "close", "()V") => Self::Abstract,
        (Name, "clone", GET_OBJECT) => Self::Abstract,
        (Name, "compareTo", "(Ljava/lang/Object;)I") => Self::Abstract,
        (Name, "size", "()I") => Self::Abstract,
        (Name, "isEmpty", "()Z") => Self::Abstract,
        (Name, "getAll", GET_ENUMERATION) => Self::Abstract,
        (Name, "get", "(I)Ljava/lang/String;") => Self::Abstract,
        (Name, "getPrefix" | "getSuffix", "(I)Ljavax/naming/Name;") => Self::Abstract,
        (Name, "startsWith" | "endsWith", "(Ljavax/naming/Name;)Z") => Self::Abstract,
        (Name, "addAll", "(Ljavax/naming/Name;)Ljavax/naming/Name;" | "(ILjavax/naming/Name;)Ljavax/naming/Name;") => Self::Abstract,
        (Name, "add", "(Ljava/lang/String;)Ljavax/naming/Name;" | "(ILjava/lang/String;)Ljavax/naming/Name;") => Self::Abstract,
        (Name, "remove", "(I)Ljava/lang/Object;") => Self::Abstract,
        (Reference, "<init>", "(Ljava/lang/String;)V") => Self::Reference(reference::Method::Construct { address: false, factory: false }),
        (Reference, "<init>", "(Ljava/lang/String;Ljavax/naming/RefAddr;)V") => Self::Reference(reference::Method::Construct { address: true, factory: false }),
        (Reference, "<init>", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V") => Self::Reference(reference::Method::Construct { address: false, factory: true }),
        (Reference, "<init>", "(Ljava/lang/String;Ljavax/naming/RefAddr;Ljava/lang/String;Ljava/lang/String;)V") => Self::Reference(reference::Method::Construct { address: true, factory: true }),
        (Reference, "getClassName", GET_STRING) => Self::Field(CLASS_NAME),
        (Reference, "getFactoryClassName", GET_STRING) => Self::Field(FACTORY),
        (Reference, "getFactoryClassLocation", GET_STRING) => Self::Field(LOCATION),
        (Reference, "get", GET_ADDRESS) => Self::Reference(reference::Method::At),
        (Reference, "get", "(Ljava/lang/String;)Ljavax/naming/RefAddr;") => Self::Reference(reference::Method::Find),
        (Reference, "getAll", GET_ENUMERATION) => Self::Reference(reference::Method::Addresses),
        (Reference, "size", "()I") => Self::Reference(reference::Method::Size),
        (Reference, "add", ADD_ADDRESS) => Self::Reference(reference::Method::Add(false)),
        (Reference, "add", "(ILjavax/naming/RefAddr;)V") => Self::Reference(reference::Method::Add(true)),
        (Reference, "remove", "(I)Ljava/lang/Object;") => Self::Reference(reference::Method::Remove),
        (Reference, "clear", "()V") => Self::Reference(reference::Method::Clear),
        (Reference, "equals", EQUALS) => Self::Reference(reference::Method::Equals),
        (Reference, "hashCode", "()I") => Self::Reference(reference::Method::Hash),
        (Reference, "toString", GET_STRING) => Self::Reference(reference::Method::Text),
        (Reference, "clone", GET_OBJECT) => Self::Reference(reference::Method::Clone),
        (RefAddr, "<init>", "(Ljava/lang/String;)V") => Self::Address(address::Method::Type),
        (RefAddr, "getType", GET_STRING) => Self::Field(ADDRESS_TYPE),
        (RefAddr, "getContent", GET_OBJECT) => Self::Abstract,
        (RefAddr, "equals", EQUALS) => Self::Address(address::Method::Equals(false)),
        (RefAddr, "hashCode", "()I") => Self::Address(address::Method::Hash(false)),
        (RefAddr, "toString", GET_STRING) => Self::Address(address::Method::Text(false)),
        (StringRefAddr, "<init>", "(Ljava/lang/String;Ljava/lang/String;)V") => Self::Address(address::Method::String),
        (BinaryRefAddr, "<init>", "(Ljava/lang/String;[B)V") => Self::Address(address::Method::Binary(false)),
        (BinaryRefAddr, "<init>", "(Ljava/lang/String;[BII)V") => Self::Address(address::Method::Binary(true)),
        (BinaryRefAddr | StringRefAddr, "getContent", GET_OBJECT) => Self::Field(CONTENT),
        (BinaryRefAddr, "equals", EQUALS) => Self::Address(address::Method::Equals(true)),
        (BinaryRefAddr, "hashCode", "()I") => Self::Address(address::Method::Hash(true)),
        (BinaryRefAddr, "toString", GET_STRING) => Self::Address(address::Method::Text(true)),
        (NamingException | AuthenticationException | AuthenticationNotSupportedException | CannotProceedException | CommunicationException | ConfigurationException | ContextNotEmptyException | InsufficientResourcesException | InterruptedNamingException | LimitExceededException | LinkException | LinkLoopException | MalformedLinkException | NameAlreadyBoundException | NameNotFoundException | NamingSecurityException | NoInitialContextException | NoPermissionException | NotContextException | OperationNotSupportedException | PartialResultException | ReferralException | ServiceUnavailableException | SizeLimitExceededException | TimeLimitExceededException | AttributeInUseException | AttributeModificationException | InvalidAttributeIdentifierException | InvalidAttributeValueException | InvalidAttributesException | InvalidSearchControlsException | InvalidSearchFilterException | NoSuchAttributeException | SchemaViolationException | LdapReferralException | InvalidNameException, "<init>", "()V" | "(Ljava/lang/String;)V") => Self::Error(error::Method::Construct(descriptor != "()V")),
        (NamingException, "getResolvedName", GET_NAME) => Self::Field(RESOLVED_NAME),
        (NamingException, "getRemainingName", GET_NAME) => Self::Field(REMAINING_NAME),
        (NamingException, "getResolvedObj", GET_OBJECT) => Self::Field(RESOLVED_OBJECT),
        (NamingException, "getRootCause", GET_CAUSE) => Self::Field(ROOT_CAUSE),
        (NamingException, "setResolvedName", SET_NAME) => Self::Error(error::Method::SetName(RESOLVED_NAME)),
        (NamingException, "setRemainingName", SET_NAME) => Self::Error(error::Method::SetName(REMAINING_NAME)),
        (NamingException, "setResolvedObj", "(Ljava/lang/Object;)V") => Self::Error(error::Method::SetObject),
        (NamingException, "appendRemainingName", SET_NAME) => Self::Error(error::Method::AppendName(false)),
        (NamingException, "appendRemainingComponent", "(Ljava/lang/String;)V") => Self::Error(error::Method::AppendName(true)),
        (NamingException, "setRootCause", SET_CAUSE) => Self::Error(error::Method::SetRootCause),
        (NamingException, "getCause", GET_CAUSE) => Self::Error(error::Method::Cause),
        (NamingException, "initCause", "(Ljava/lang/Throwable;)Ljava/lang/Throwable;") => Self::Error(error::Method::InitCause),
        (NamingException, "getExplanation", GET_STRING) => Self::Error(error::Method::Explanation),
        (NamingException | LinkException | AttributeModificationException, "toString", GET_STRING) => Self::Error(error::Method::Text(false)),
        (NamingException | LinkException, "toString", "(Z)Ljava/lang/String;") => Self::Error(error::Method::Text(true)),
        (NameClassPair, "<init>", "(Ljava/lang/String;Ljava/lang/String;)V" | "(Ljava/lang/String;Ljava/lang/String;Z)V") => Self::Pair(pair::Method::PairInit(descriptor.ends_with("Z)V"))),
        (NameClassPair, "getName", GET_STRING) => Self::Field(pair::NAME),
        (NameClassPair, "getClassName", GET_STRING) => Self::Field(pair::CLASS),
        (NameClassPair, "isRelative", "()Z") => Self::Field(pair::RELATIVE),
        (NameClassPair, "getNameInNamespace", GET_STRING) => Self::Pair(pair::Method::FullName),
        (NameClassPair, "setName", "(Ljava/lang/String;)V") => Self::Pair(pair::Method::Set(pair::NAME)),
        (NameClassPair, "setClassName", "(Ljava/lang/String;)V") => Self::Pair(pair::Method::Set(pair::CLASS)),
        (NameClassPair, "setRelative", "(Z)V") => Self::Pair(pair::Method::Set(pair::RELATIVE)),
        (NameClassPair, "setNameInNamespace", "(Ljava/lang/String;)V") => Self::Pair(pair::Method::Set(pair::FULL_NAME)),
        (NameClassPair, "toString", GET_STRING) => Self::Pair(pair::Method::PairText),
        (Binding, "<init>", "(Ljava/lang/String;Ljava/lang/Object;)V" | "(Ljava/lang/String;Ljava/lang/Object;Z)V") => Self::Pair(pair::Method::BindingInit { named: false, relative: descriptor.ends_with("Z)V") }),
        (Binding, "<init>", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Object;)V" | "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Object;Z)V") => Self::Pair(pair::Method::BindingInit { named: true, relative: descriptor.ends_with("Z)V") }),
        (Binding, "getClassName", GET_STRING) => Self::Pair(pair::Method::BindingClass),
        (Binding, "getObject", GET_OBJECT) => Self::Field(pair::OBJECT_FIELD),
        (Binding, "setObject", "(Ljava/lang/Object;)V") => Self::Pair(pair::Method::Set(pair::OBJECT_FIELD)),
        (Binding, "toString", GET_STRING) => Self::Pair(pair::Method::BindingText),
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Address(address::Method::Type) => PROTECTED,
            _ => PUBLIC,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        owner: Class,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Store(index) => {
                code.extend(set(class, index, W::LocalGet(1)));
                Vec::new()
            }
            Self::Field(index) => {
                code.extend(get(class, index, 0));
                Vec::new()
            }
            Self::Reference(method) => method.emit(class, linker, &mut code)?,
            Self::Address(method) => method.emit(class, linker, &mut code)?,
            Self::Error(method) => method.emit(owner, class, linker, &mut code)?,
            Self::Pair(method) => method.emit(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn class_signature(owner: &str) -> Option<&'static str> {
    match owner {
        "javax/naming/Name" => Some(
            "Ljava/lang/Object;Ljava/lang/Cloneable;Ljava/io/Serializable;Ljava/lang/Comparable<Ljava/lang/Object;>;",
        ),
        "javax/naming/NamingEnumeration" => {
            Some("<T:Ljava/lang/Object;>Ljava/lang/Object;Ljava/util/Enumeration<TT;>;")
        }
        _ => None,
    }
}

pub(super) fn signature(owner: &str, name: &str, descriptor: &str) -> Option<&'static str> {
    match (owner, name, descriptor) {
        ("javax/naming/Reference", "getAll", GET_ENUMERATION) => {
            Some("()Ljava/util/Enumeration<Ljavax/naming/RefAddr;>;")
        }
        ("javax/naming/Name", "getAll", GET_ENUMERATION) => {
            Some("()Ljava/util/Enumeration<Ljava/lang/String;>;")
        }
        ("javax/naming/NamingEnumeration", "next", GET_OBJECT) => Some("()TT;"),
        ("javax/naming/Context", "getEnvironment", "()Ljava/util/Hashtable;") => {
            Some("()Ljava/util/Hashtable<**>;")
        }
        (
            "javax/naming/Context",
            "list",
            "(Ljava/lang/String;)Ljavax/naming/NamingEnumeration;",
        ) => Some(
            "(Ljava/lang/String;)Ljavax/naming/NamingEnumeration<Ljavax/naming/NameClassPair;>;",
        ),
        (
            "javax/naming/Context",
            "list",
            "(Ljavax/naming/Name;)Ljavax/naming/NamingEnumeration;",
        ) => Some(
            "(Ljavax/naming/Name;)Ljavax/naming/NamingEnumeration<Ljavax/naming/NameClassPair;>;",
        ),
        (
            "javax/naming/Context",
            "listBindings",
            "(Ljava/lang/String;)Ljavax/naming/NamingEnumeration;",
        ) => Some("(Ljava/lang/String;)Ljavax/naming/NamingEnumeration<Ljavax/naming/Binding;>;"),
        (
            "javax/naming/Context",
            "listBindings",
            "(Ljavax/naming/Name;)Ljavax/naming/NamingEnumeration;",
        ) => Some("(Ljavax/naming/Name;)Ljavax/naming/NamingEnumeration<Ljavax/naming/Binding;>;"),
        ("javax/naming/spi/ObjectFactory", "getObjectInstance", FACTORY_METHOD) => Some(
            "(Ljava/lang/Object;Ljavax/naming/Name;Ljavax/naming/Context;Ljava/util/Hashtable<**>;)Ljava/lang/Object;",
        ),
        _ => None,
    }
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    match (owner, name, descriptor) {
        ("javax/naming/spi/ObjectFactory", "getObjectInstance", FACTORY_METHOD) => {
            Some(&["java/lang/Exception"])
        }
        (
            "javax/naming/Context" | "javax/naming/NameParser" | "javax/naming/NamingEnumeration",
            _,
            _,
        ) if Class::ALL
            .iter()
            .find(|class| class.name() == owner)
            .is_some_and(|class| Method::operation(*class, name, descriptor).is_some()) =>
        {
            Some(&["javax/naming/NamingException"])
        }
        ("javax/naming/Referenceable", "getReference", "()Ljavax/naming/Reference;") => {
            Some(&["javax/naming/NamingException"])
        }
        (
            "javax/naming/Name",
            "add",
            "(Ljava/lang/String;)Ljavax/naming/Name;" | "(ILjava/lang/String;)Ljavax/naming/Name;",
        )
        | (
            "javax/naming/Name",
            "addAll",
            "(Ljavax/naming/Name;)Ljavax/naming/Name;"
            | "(ILjavax/naming/Name;)Ljavax/naming/Name;",
        )
        | ("javax/naming/Name", "remove", "(I)Ljava/lang/Object;") => {
            Some(&["javax/naming/InvalidNameException"])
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

fn call<R: Read + Seek>(
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    super::documents::virtual_call(owner, name, descriptor, linker)
}

fn static_call<R: Read + Seek>(
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        OBJECT,
        &method(owner, name, descriptor),
        owner.is_interface(),
    )
}

fn method(owner: Builtin, name: &str, descriptor: &str) -> MethodRef {
    MethodRef {
        class: owner.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    }
}
