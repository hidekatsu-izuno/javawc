//! Code provenance for class mirrors and explicit CodeSource values.

mod archive_signers;
pub(super) use archive_signers::{SignerChains, archive_code_signers, encode_signers};
pub(super) mod context;
pub(super) mod manager;
pub(super) mod permission;
mod permissions;
mod values;
mod identity;
mod views;
mod platform_provider;
pub(super) use platform_provider::default_security_property;
pub(super) const KEY_STORE_TYPE_PROPERTY: &str = "keystore.type";
pub(super) const KEY_MANAGER_ALGORITHM: &str = "ssl.KeyManagerFactory.algorithm";
pub(super) const TRUST_MANAGER_ALGORITHM: &str = "ssl.TrustManagerFactory.algorithm";
pub(super) mod policy;
pub(super) mod privileged;
mod provider;
mod registry;
mod service;
pub(super) use service::change_case as algorithm_case;
mod signer;
mod source;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, PUBLIC, STATIC};

use super::{
    Body,
    documents::{field, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    resource,
};

pub(super) const MIRROR_DOMAIN: u32 = 7;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    ProtectionDomain,
    CodeSource,
    CodeSigner,
    Timestamp,
    Security,
    SunProvider,
    SunJsse,
    SunRsaSign,
    SunEc,
    SunJce,
    LegacySunJsse,
    SunSha1Prng,
    SunNativePrng,
    Guard,
    SecurityPermission,
    GuardedObject,
    UriParameter,
    UnresolvedPermission,
    UnresolvedPermissionCollection,
    Permission,
    BasicPermission,
    RuntimePermission,
    ReflectPermission,
    SerializablePermission,
    NetPermission,
    SslPermission,
    LinkPermission,
    ManagementPermission,
    MBeanTrustPermission,
    MBeanServerPermission,
    MBeanPermission,
    MBeanServerPermissionCollection,
    PermissionCollection,
    BasicPermissionCollection,
    AccessContext,
    DomainCombiner,
    AccessException,
    SecurityManager,
    PrivilegedException,
    PropertyPermission,
    PropertyPermissionCollection,
    SocketPermission,
    UrlPermission,
    FilePermission,
    FilePermissionCollection,
    Policy,
    DefaultPolicy,
    PolicySpi,
    PolicyDelegate,
    Identity, IdentityScope, Signer, LegacyCertificate,
    AuthProvider,
    PolicyParameters,
    EmptyPolicyPermissions,
    Provider,
    ProviderService,
    ServiceAttribute,
    ServiceKey,
    Permissions,
    PermissionsHash,
    AllPermission,
    AllPermissionCollection,
}

impl Class {
    pub const ALL: [Self; 64] = [
        Self::ProtectionDomain,
        Self::CodeSource,
        Self::CodeSigner,
        Self::Timestamp,
        Self::Security,
        Self::SunProvider,
        Self::SunJsse,
        Self::SunRsaSign,
        Self::SunEc,
        Self::SunJce,
        Self::LegacySunJsse,
        Self::SunSha1Prng,
        Self::SunNativePrng,
        Self::Guard,
        Self::SecurityPermission,
        Self::GuardedObject,
        Self::UriParameter,
        Self::UnresolvedPermission,
        Self::UnresolvedPermissionCollection,
        Self::Permission,
        Self::BasicPermission,
        Self::RuntimePermission,
        Self::ReflectPermission,
        Self::SerializablePermission,
        Self::NetPermission,
        Self::SslPermission,
        Self::LinkPermission,
        Self::ManagementPermission,
        Self::MBeanTrustPermission,
        Self::MBeanServerPermission,
        Self::MBeanPermission,
        Self::MBeanServerPermissionCollection,
        Self::PermissionCollection,
        Self::BasicPermissionCollection,
        Self::AccessContext,
        Self::DomainCombiner,
        Self::AccessException,
        Self::SecurityManager,
        Self::PrivilegedException,
        Self::PropertyPermission,
        Self::PropertyPermissionCollection,
        Self::SocketPermission,
        Self::UrlPermission,
        Self::FilePermission,
        Self::FilePermissionCollection,
        Self::Policy,
        Self::DefaultPolicy,
        Self::PolicySpi,
        Self::PolicyDelegate,
        Self::Identity, Self::IdentityScope, Self::Signer, Self::LegacyCertificate,
        Self::AuthProvider,
        Self::PolicyParameters,
        Self::EmptyPolicyPermissions,
        Self::Provider,
        Self::ProviderService,
        Self::ServiceAttribute,
        Self::ServiceKey,
        Self::Permissions,
        Self::PermissionsHash,
        Self::AllPermission,
        Self::AllPermissionCollection,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::ProtectionDomain => "java/security/ProtectionDomain",
            Self::CodeSource => "java/security/CodeSource",
            Self::CodeSigner => "java/security/CodeSigner",
            Self::Timestamp => "java/security/Timestamp",
            Self::Security => "java/security/Security",
            Self::SunProvider => "sun/security/provider/Sun",
            Self::SunRsaSign => "sun/security/rsa/SunRsaSign",
            Self::SunEc => "sun/security/ec/SunEC",
            Self::SunJce => "com/sun/crypto/provider/SunJCE",
            Self::SunJsse => "sun/security/ssl/SunJSSE",
            Self::LegacySunJsse => "com/sun/net/ssl/internal/ssl/Provider",
            Self::SunSha1Prng => "sun/security/provider/SecureRandom",
            Self::SunNativePrng => "sun/security/provider/NativePRNG",
            Self::SecurityPermission => "java/security/SecurityPermission",
            Self::GuardedObject => "java/security/GuardedObject",
            Self::UriParameter => "java/security/URIParameter",
            Self::UnresolvedPermission => "java/security/UnresolvedPermission",
            Self::UnresolvedPermissionCollection => "java/security/UnresolvedPermissionCollection",
            Self::Guard => "java/security/Guard",
            Self::Permission => "java/security/Permission",
            Self::BasicPermission => "java/security/BasicPermission",
            Self::SslPermission => "javax/net/ssl/SSLPermission",
            Self::NetPermission => "java/net/NetPermission",
            Self::LinkPermission => "java/nio/file/LinkPermission",
            Self::ManagementPermission => "java/lang/management/ManagementPermission",
            Self::MBeanTrustPermission => "javax/management/MBeanTrustPermission",
            Self::MBeanServerPermission => "javax/management/MBeanServerPermission",
            Self::MBeanPermission => "javax/management/MBeanPermission",
            Self::MBeanServerPermissionCollection => "javax/management/MBeanServerPermissionCollection",
            Self::SerializablePermission => "java/io/SerializablePermission",
            Self::RuntimePermission => "java/lang/RuntimePermission",
            Self::ReflectPermission => "java/lang/reflect/ReflectPermission",
            Self::PermissionCollection => "java/security/PermissionCollection",
            Self::BasicPermissionCollection => "java/security/BasicPermissionCollection",
            Self::AccessContext => "java/security/AccessControlContext",
            Self::DomainCombiner => "java/security/DomainCombiner",
            Self::AccessException => "java/security/AccessControlException",
            Self::SecurityManager => "java/lang/SecurityManager",
            Self::PrivilegedException => "java/security/PrivilegedActionException",
            Self::PropertyPermission => "java/util/PropertyPermission",
            Self::PropertyPermissionCollection => "java/util/PropertyPermissionCollection",
            Self::UrlPermission => "java/net/URLPermission",
            Self::SocketPermission => "java/net/SocketPermission",
            Self::FilePermission => "java/io/FilePermission",
            Self::FilePermissionCollection => "java/io/FilePermissionCollection",
            Self::Policy => "java/security/Policy",
            Self::DefaultPolicy => "java/security/Policy$1",
            Self::Identity => "java/security/Identity",
            Self::IdentityScope => "java/security/IdentityScope",
            Self::Signer => "java/security/Signer",
            Self::LegacyCertificate => "java/security/Certificate",
            Self::AuthProvider => "java/security/AuthProvider",
            Self::PolicySpi => "java/security/PolicySpi",
            Self::PolicyDelegate => "java/security/Policy$PolicyDelegate",
            Self::PolicyParameters => "java/security/Policy$Parameters",
            Self::EmptyPolicyPermissions => "java/security/Policy$UnsupportedEmptyCollection",
            Self::Provider => "java/security/Provider",
            Self::ProviderService => "java/security/Provider$Service",
            Self::ServiceAttribute => "java/security/Provider$UString",
            Self::ServiceKey => "java/security/Provider$ServiceKey",
            Self::Permissions => "java/security/Permissions",
            Self::PermissionsHash => "java/security/PermissionsHash",
            Self::AllPermission => "java/security/AllPermission",
            Self::AllPermissionCollection => "java/security/AllPermissionCollection",
        }
    }

    pub fn builtin(self) -> Builtin {
        Builtin::SecurityDomain(self)
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::Identity => &[PAYLOAD; 5],
            Self::Signer => &[PAYLOAD],
            Self::IdentityScope | Self::LegacyCertificate => &[],
            Self::SecurityPermission => &[],
            Self::GuardedObject => &[PAYLOAD; 2],
            Self::UriParameter | Self::UnresolvedPermissionCollection => &[PAYLOAD],
            Self::UnresolvedPermission => &[PAYLOAD; 3],
            Self::ProtectionDomain => context::DOMAIN_FIELDS,
            Self::CodeSource => &[PAYLOAD; 3],
            Self::CodeSigner | Self::Timestamp => signer::FIELDS,
            Self::MBeanTrustPermission => &[],
            Self::MBeanServerPermission => &[ValType::I32],
            Self::MBeanPermission => &[PAYLOAD, ValType::I32],
            Self::MBeanServerPermissionCollection => &[PAYLOAD],
            Self::Permission => permission::PERMISSION_FIELDS,
            Self::BasicPermission => permission::BASIC_FIELDS,
            Self::PermissionCollection => permission::COLLECTION_FIELDS,
            Self::BasicPermissionCollection => permission::BASIC_COLLECTION_FIELDS,
            Self::PropertyPermission => permission::PROPERTY_FIELDS,
            Self::PropertyPermissionCollection => permission::PROPERTY_COLLECTION_FIELDS,
            Self::SocketPermission | Self::UrlPermission => &[
                ValType::Ref(wasm_encoder::RefType::EXTERNREF),
                PAYLOAD,
                ValType::I32,
            ],
            Self::FilePermission => permission::FILE_FIELDS,
            Self::FilePermissionCollection => permission::FILE_COLLECTION_FIELDS,
            Self::PolicyDelegate => &[PAYLOAD;4],
            Self::Provider => provider::FIELDS,
            Self::SunSha1Prng | Self::SunNativePrng => &[PAYLOAD],
            Self::ProviderService => service::FIELDS,
            Self::ServiceAttribute => service::ATTRIBUTE_FIELDS,
            Self::ServiceKey => &[PAYLOAD; 2],
            Self::Permissions => &[PAYLOAD; 2],
            Self::PermissionsHash => &[PAYLOAD],
            Self::AllPermissionCollection => &[ValType::I32],
            Self::Guard
            | Self::Security
            | Self::SunProvider
            | Self::SunRsaSign | Self::SunEc | Self::SunJce
            | Self::SunJsse
            | Self::LegacySunJsse
            | Self::DomainCombiner
            | Self::RuntimePermission
            | Self::ReflectPermission | Self::NetPermission | Self::SslPermission | Self::LinkPermission | Self::ManagementPermission | Self::SerializablePermission
            | Self::SecurityManager
            | Self::Policy
            | Self::DefaultPolicy
            | Self::PolicySpi | Self::AuthProvider
            | Self::AllPermission
            | Self::PolicyParameters
            | Self::EmptyPolicyPermissions
            | Self::PrivilegedException => &[],
            Self::AccessContext => context::CONTEXT_FIELDS,
            Self::AccessException => context::EXCEPTION_FIELDS,
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::UnresolvedPermission | Self::MBeanPermission
            | Self::BasicPermission
            | Self::FilePermission
            | Self::SocketPermission
            | Self::UrlPermission
            | Self::AllPermission => Self::Permission.builtin(),
            Self::SecurityPermission | Self::MBeanTrustPermission | Self::MBeanServerPermission | Self::RuntimePermission | Self::ReflectPermission | Self::NetPermission | Self::SslPermission | Self::LinkPermission | Self::ManagementPermission | Self::SerializablePermission | Self::PropertyPermission => Self::BasicPermission.builtin(),
            Self::UnresolvedPermissionCollection | Self::MBeanServerPermissionCollection
            | Self::BasicPermissionCollection
            | Self::PropertyPermissionCollection
            | Self::FilePermissionCollection
            | Self::Permissions
            | Self::PermissionsHash
            | Self::AllPermissionCollection
            | Self::EmptyPolicyPermissions => Self::PermissionCollection.builtin(),
            Self::DefaultPolicy | Self::PolicyDelegate => Self::Policy.builtin(),
            Self::Signer | Self::IdentityScope => Self::Identity.builtin(),
            Self::AuthProvider => Self::Provider.builtin(),
            Self::Provider => Builtin::Collections(super::collections::Class::Properties),
            Self::SunProvider | Self::SunRsaSign | Self::SunEc | Self::SunJce | Self::SunJsse => Self::Provider.builtin(),
            Self::LegacySunJsse => Self::SunJsse.builtin(),
            Self::SunSha1Prng | Self::SunNativePrng => {
                Builtin::Crypto(super::crypto::Class::SecureRandomSpi)
            }
            Self::AccessException => Builtin::SecurityException,
            Self::PrivilegedException => Builtin::Exception,
            _ => Builtin::Object,
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::LegacyCertificate | Self::Guard | Self::DomainCombiner | Self::PolicyParameters => {
                PUBLIC | ABSTRACT | INTERFACE
            }
            Self::Permission
            | Self::BasicPermission
            | Self::PermissionCollection
            | Self::Policy
            | Self::Identity | Self::IdentityScope | Self::Signer
            | Self::AuthProvider | Self::PolicySpi | Self::Provider => PUBLIC | ABSTRACT,
            Self::PolicyDelegate => FINAL,
            Self::DefaultPolicy => 0,
            Self::EmptyPolicyPermissions | Self::ServiceAttribute | Self::ServiceKey => {
                crate::java::classfile::PRIVATE
            }
            Self::SecurityPermission | Self::UnresolvedPermission | Self::RuntimePermission
            | Self::ReflectPermission | Self::NetPermission | Self::SslPermission | Self::LinkPermission | Self::ManagementPermission | Self::SerializablePermission
            | Self::CodeSigner
            | Self::Timestamp
            | Self::Security
            | Self::SunProvider
            | Self::SunRsaSign | Self::SunEc | Self::SunJce
            | Self::LegacySunJsse
            | Self::SunSha1Prng
            | Self::SunNativePrng
            | Self::SocketPermission
            | Self::UrlPermission
            | Self::FilePermission
            | Self::PropertyPermission
            | Self::Permissions
            | Self::AllPermission
            | Self::AccessContext => PUBLIC | FINAL,
            Self::UnresolvedPermissionCollection | Self::MBeanServerPermissionCollection
            | Self::BasicPermissionCollection
            | Self::PropertyPermissionCollection
            | Self::FilePermissionCollection
            | Self::PermissionsHash
            | Self::AllPermissionCollection => FINAL,
            _ => PUBLIC,
        }
    }

    pub fn interfaces(self) -> &'static [Builtin] {
        match self {
            Self::Identity => &[Builtin::Crypto(super::crypto::Class::Principal), Builtin::Serializable],
            Self::UriParameter => &[Builtin::SecurityDomain(Self::PolicyParameters), Builtin::Login(super::login::Class::Parameters)],
            Self::GuardedObject | Self::UnresolvedPermission | Self::UnresolvedPermissionCollection => &[Builtin::Serializable],
            Self::Permission => &[Builtin::SecurityDomain(Self::Guard), Builtin::Serializable],
            Self::CodeSource
            | Self::CodeSigner
            | Self::Timestamp
            | Self::BasicPermission
            | Self::PermissionCollection
            | Self::BasicPermissionCollection
            | Self::PropertyPermissionCollection
            | Self::FilePermission
            | Self::FilePermissionCollection
            | Self::Permissions
            | Self::PermissionsHash
            | Self::AllPermissionCollection => &[Builtin::Serializable],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Field(u32),
    Source(source::Method),
    LocationHash,
    Permission(permission::Method),
    Context(context::Method),
    Manager(manager::Method),
    PrivilegedException(privileged::ExceptionMethod),
    Policy(policy::Method),
    Provider(provider::Method),
    Service(service::Method),
    Registry(registry::Method),
    Permissions(permissions::Method),
    Views(views::Method),
    Identity(identity::Method),
    Value(values::Method),
    Signer(signer::Method),
    PlatformProvider(platform_provider::Method),
    PlatformRandom(Class, platform_provider::random::Method),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::ProtectionDomain, "getCodeSource", "()Ljava/security/CodeSource;") => Self::Field(0),
        (Class::ProtectionDomain, "getClassLoader", "()Ljava/lang/ClassLoader;") => Self::Field(1),
        (Class::CodeSource, "getLocation", "()Ljava/net/URL;") => Self::Field(0),
        (Class::CodeSource, "hashCode", "()I") => Self::LocationHash,
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| views::Method::operation(class,name,descriptor).map(Self::Views))
            .or_else(|| identity::Method::operation(class, name, descriptor).map(Self::Identity))
            .or_else(|| values::Method::operation(class, name, descriptor).map(Self::Value))
            .or_else(|| permission::Method::find(class, name, descriptor).map(Self::Permission))
            .or_else(|| context::Method::operation(class, name, descriptor).map(Self::Context))
            .or_else(|| manager::Method::operation(class, name, descriptor).map(Self::Manager))
            .or_else(|| policy::Method::operation(class, name, descriptor).map(Self::Policy))
            .or_else(|| provider::Method::operation(class, name, descriptor).map(Self::Provider))
            .or_else(|| service::Method::operation(class, name, descriptor).map(Self::Service))
            .or_else(|| registry::Method::operation(class, name, descriptor).map(Self::Registry))
            .or_else(|| signer::Method::operation(class, name, descriptor).map(Self::Signer))
            .or_else(|| source::Method::operation(class, name, descriptor).map(Self::Source))
            .or_else(|| {
                platform_provider::Method::operation(class, name, descriptor)
                    .map(Self::PlatformProvider)
            })
            .or_else(|| {
                platform_provider::random::Method::operation(class, name, descriptor)
                    .map(|method| Self::PlatformRandom(class, method))
            })
            .or_else(|| {
                permissions::Method::operation(class, name, descriptor).map(Self::Permissions)
            })
            .or_else(|| {
                privileged::ExceptionMethod::operation(class, name, descriptor)
                    .map(Self::PrivilegedException)
            })
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(views::Method::operation_signatures(class))
            .chain(identity::Method::operation_signatures(class))
            .chain(values::Method::operation_signatures(class))
            .chain(permission::Method::signatures(class))
            .chain(context::Method::operation_signatures(class))
            .chain(manager::Method::operation_signatures(class))
            .chain(policy::Method::operation_signatures(class))
            .chain(provider::Method::operation_signatures(class))
            .chain(service::Method::operation_signatures(class))
            .chain(registry::Method::operation_signatures(class))
            .chain(permissions::Method::operation_signatures(class))
            .chain(signer::Method::operation_signatures(class))
            .chain(source::Method::operation_signatures(class))
            .chain(platform_provider::Method::operation_signatures(class))
            .chain(platform_provider::random::Method::signatures(class))
            .chain(privileged::ExceptionMethod::operation_signatures(class))
    }

    pub fn access(self) -> u16 {
        if let Self::Identity(method) = self { return method.access(); }
        if let Self::PlatformRandom(owner, method) = self {
            return method.access(owner);
        }
        if matches!(self, Self::PlatformProvider(_)) {
            return PUBLIC | STATIC;
        }
        if let Self::Permission(method) = self {
            return method.access();
        }
        if let Self::Context(method) = self {
            return method.access();
        }
        if let Self::Policy(method) = self {
            return method.access();
        }
        if let Self::Provider(method) = self {
            return method.access();
        }
        if let Self::Service(method) = self {
            return method.access();
        }
        if let Self::Registry(method) = self {
            return method.access();
        }
        if let Self::Permissions(method) = self {
            return method.access();
        }
        if let Self::Source(method) = self {
            return method.access();
        }
        if matches!(self, Self::Manager(manager::Method::ClassContext)) {
            return crate::java::classfile::PROTECTED;
        }
        if matches!(
            self,
            Self::Views(_) | Self::Value(_) | Self::Manager(_) | Self::PrivilegedException(_) | Self::Signer(_)
        ) {
            return PUBLIC;
        }
        PUBLIC
            | if matches!(self, Self::LocationHash) {
                0
            } else {
                FINAL
            }
    }

    pub fn since(self) -> u16 {
        if let Self::PlatformRandom(_, method) = self {
            return method.since();
        }
        if let Self::Manager(method) = self {
            return method.since();
        }
        if let Self::Provider(method) = self {
            return method.since();
        }
        if matches!(self, Self::Context(context::Method::DomainStatic) | Self::Views(views::Method::Stream)) {
            9
        } else {
            8
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self {
            Self::Views(method) => locals = method.emit(class, linker, &mut code)?,
            Self::Identity(method) => locals = method.emit(class, linker, &mut code)?,
            Self::Value(method) => locals = method.emit(class, linker, &mut code)?,
            Self::Permission(method) => locals = method.emit(class, linker, &mut code)?,
            Self::Context(method) => locals = method.emit(class, linker, &mut code)?,
            Self::Manager(method) => locals = method.emit(class, linker, &mut code)?,
            Self::Policy(method) => locals = method.emit(class, linker, &mut code)?,
            Self::Provider(method) => locals = method.emit(class, linker, &mut code)?,
            Self::Service(method) => locals = method.emit(class, linker, &mut code)?,
            Self::Registry(method) => locals = method.emit(class, linker, &mut code)?,
            Self::Permissions(method) => locals = method.emit(class, linker, &mut code)?,
            Self::Signer(method) => locals = method.emit(class, linker, &mut code)?,
            Self::Source(method) => locals = method.emit(class, linker, &mut code)?,
            Self::PlatformProvider(method) => locals = method.emit(class, linker, &mut code)?,
            Self::PlatformRandom(owner, method) => method.emit(class, owner, linker, &mut code)?,
            Self::PrivilegedException(method) => locals = method.emit(class, linker, &mut code)?,
            Self::Field(index) => field(class, index, 0, &mut code),
            Self::LocationHash => {
                let hash = virtual_call(Builtin::Url, "hashCode", "()I", linker)?;
                field(class, 0, 0, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                    W::LocalGet(1),
                    W::Call(hash),
                    W::End,
                ]);
                locals.push(PAYLOAD);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn copy_certificates(array: u32, local: u32, code: &mut Vec<W<'static>>) {
    let heap = HeapType::Concrete(array);
    code.extend([
        W::LocalTee(local),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(local),
        W::RefCastNonNull(heap),
        W::ArrayLen,
        W::ArrayNewDefault(array),
        W::LocalTee(local + 1),
        W::RefCastNonNull(heap),
    ]);
    // The original array is kept in the caller-supplied scratch local.
    code.extend([
        W::I32Const(0),
        W::LocalGet(local),
        W::RefCastNonNull(heap),
        W::I32Const(0),
        W::LocalGet(local),
        W::RefCastNonNull(heap),
        W::ArrayLen,
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(local + 1),
        W::End,
    ]);
}

pub(super) fn domain_fields<R: Read + Seek>(
    scope: u8,
    location: Option<&str>,
    signers: Option<u32>,
    linker: &mut Linker<R>,
) -> Vec<W<'static>> {
    let mut code = Vec::new();
    if let Some(location) = location {
        resource::location_url(location, linker, &mut code);
        code.extend([
            W::RefNull(NULL_REF),
            signers.map_or(W::RefNull(NULL_REF), W::Call),
            W::StructNew(linker.builtin_instance(Class::CodeSource.builtin())),
        ]);
    } else {
        code.push(W::RefNull(NULL_REF));
    }
    if scope == 0 {
        code.push(W::RefNull(NULL_REF));
    } else {
        code.push(W::Call(linker.loader(scope)));
    }
    code.extend([W::RefNull(NULL_REF), W::RefNull(NULL_REF), W::I32Const(0)]);
    code
}
