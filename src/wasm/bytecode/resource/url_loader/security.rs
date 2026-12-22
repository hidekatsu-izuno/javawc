//! Code sources and cached protection domains for SecureClassLoader.

use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive, builder::TextBuilder, instant::static_call, security_domain,
};

pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[PAYLOAD];
const DOMAINS: u32 = super::super::LOADER_FIELDS.len() as u32;
const SOURCE: Builtin = Builtin::SecurityDomain(security_domain::Class::CodeSource);
const DOMAIN: Builtin = Builtin::SecurityDomain(security_domain::Class::ProtectionDomain);
const PERMISSIONS: Builtin = Builtin::SecurityDomain(security_domain::Class::Permissions);
const MAP: Builtin = Builtin::Collections(collections::Class::ConcurrentHashMap);
const SET: Builtin = Builtin::Collections(collections::Class::HashSet);
const ARRAYS: Builtin = Builtin::Streams(crate::wasm::bytecode::streams::Class::Arrays);
const AS_LIST: &str = "([Ljava/lang/Object;)Ljava/util/List;";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
pub(super) const PERMISSIONS_DESCRIPTOR: &str =
    "(Ljava/security/CodeSource;)Ljava/security/PermissionCollection;";
const DOMAIN_DESCRIPTOR: &str = "(Ljava/security/CodeSource;)Ljava/security/ProtectionDomain;";
const DOMAIN_CONSTRUCTOR: &str = "(Ljava/security/CodeSource;Ljava/security/PermissionCollection;Ljava/lang/ClassLoader;[Ljava/security/Principal;)V";

pub(super) const BYTE_SOURCE: &str =
    "(Ljava/lang/String;[BIILjava/security/CodeSource;)Ljava/lang/Class;";
pub(super) const BUFFER_SOURCE: &str =
    "(Ljava/lang/String;Ljava/nio/ByteBuffer;Ljava/security/CodeSource;)Ljava/lang/Class;";

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    cache: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (map, init) = collections::constructor(class, MAP, "(I)V", linker)?;
    code.extend([
        W::StructNewDefault(map),
        W::LocalTee(cache),
        W::I32Const(11),
        W::Call(init),
    ]);
    store(class, DOMAINS, W::LocalGet(cache), code);
    Ok(())
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Define(bool),
    Permissions,
    UrlPermissions,
    Domain,
}

impl Method {
    pub(super) const METHODS: &[(&str, &str, Self)] = &[
        ("defineClass", BYTE_SOURCE, Self::Define(false)),
        ("defineClass", BUFFER_SOURCE, Self::Define(true)),
        ("getPermissions", PERMISSIONS_DESCRIPTOR, Self::Permissions),
        ("getProtectionDomain", DOMAIN_DESCRIPTOR, Self::Domain),
    ];

    pub(super) fn access(self) -> u16 {
        use crate::java::classfile::{FINAL, PRIVATE};
        match self {
            Self::Define(_) => PROTECTED | FINAL,
            Self::Permissions | Self::UrlPermissions => PROTECTED,
            Self::Domain => PRIVATE,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Define(buffer) => {
                let domain = invoke(
                    class,
                    SECURE,
                    "getProtectionDomain",
                    DOMAIN_DESCRIPTOR,
                    linker,
                )?;
                let descriptor = if buffer {
                    "(Ljava/lang/String;Ljava/nio/ByteBuffer;Ljava/security/ProtectionDomain;)Ljava/lang/Class;"
                } else {
                    "(Ljava/lang/String;[BIILjava/security/ProtectionDomain;)Ljava/lang/Class;"
                };
                let define = invoke(
                    class,
                    Builtin::ClassLoader,
                    "defineClass",
                    descriptor,
                    linker,
                )?;
                let source = if buffer { 3 } else { 5 };
                code.extend((0..source).map(W::LocalGet));
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(source),
                    W::Call(domain),
                    W::Call(define),
                ]);
                Ok(Vec::new())
            }
            Self::UrlPermissions => super::permissions::loader(class, linker, code),
            Self::Permissions => {
                let (permissions, ctor) =
                    collections::constructor(class, PERMISSIONS, "()V", linker)?;
                code.extend([
                    W::StructNewDefault(permissions),
                    W::LocalTee(2),
                    W::Call(ctor),
                    W::LocalGet(2),
                ]);
                Ok(vec![PAYLOAD])
            }
            Self::Domain => domain(class, linker, code),
        }
    }
}

/// The nested loader supplies the archive URL. Preserve the same domain
/// caching and permission lookup as SecureClassLoader.defineClass.
pub(super) fn boot_define_class<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(2, linker, code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::I32Const(0),
        W::LocalGet(2),
        cast(linker.classes.load("[B")?),
        W::ArrayLen,
        W::LocalGet(3),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(SOURCE)),
        W::Call(invoke(class, SECURE, "defineClass", BYTE_SOURCE, linker)?),
    ]);
    Ok(vec![])
}

fn invoke<R: Read + Seek>(
    caller: u32,
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let target = MethodRef {
        class: owner.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.special_call(caller, &target, false)?.0)
}

fn domain<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const KEY: u32 = 2;
    const VALUE: u32 = 3;
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    source_key(class, linker, code)?;
    code.push(W::LocalSet(KEY));
    field(class, DOMAINS, 0, code);
    code.extend([
        W::LocalGet(KEY),
        W::Call(virtual_call(MAP, "get", GET, linker)?),
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        W::Return,
        W::End,
    ]);
    let (domain, init) = collections::constructor(class, DOMAIN, DOMAIN_CONSTRUCTOR, linker)?;
    let permissions = MethodRef {
        class: SECURE.name().into(),
        name: "getPermissions".into(),
        descriptor: PERMISSIONS_DESCRIPTOR.into(),
    };
    let get_permissions = linker.virtual_call(class, &permissions, false)?.0;
    code.extend([
        W::StructNewDefault(domain),
        W::LocalTee(VALUE),
        W::LocalGet(1),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(get_permissions),
        W::LocalGet(0),
        W::RefNull(NULL_REF),
        W::Call(init),
    ]);
    field(class, DOMAINS, 0, code);
    code.extend([
        W::LocalGet(KEY),
        W::LocalGet(VALUE),
        W::Call(virtual_call(MAP, "putIfAbsent", PUT, linker)?),
        W::LocalTee(KEY),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(VALUE),
        W::Else,
        W::LocalGet(KEY),
        W::End,
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn source_key<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const CERTIFICATES: u32 = 4;
    const LOCATION: u32 = 5;
    const COUNT: u32 = 8;
    const CERT_SET: u32 = 9;
    let certificate_array = linker.classes.load("[Ljava/security/cert/Certificate;")?;
    let key_array = linker.classes.load("[Ljava/lang/Object;")?;
    let array_list = static_call(caller, ARRAYS, "asList", AS_LIST, linker)?;
    let integer_string = static_call(
        caller,
        Builtin::Wrapper(Primitive::Int),
        "toString",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let (set, init_set) =
        collections::constructor(caller, SET, "(Ljava/util/Collection;)V", linker)?;
    let certificates = virtual_call(
        SOURCE,
        "getCertificates",
        "()[Ljava/security/cert/Certificate;",
        linker,
    )?;
    let location = virtual_call(SOURCE, "getLocation", "()Ljava/net/URL;", linker)?;
    code.extend([W::LocalGet(1), W::Call(location), W::LocalSet(LOCATION)]);
    location_key(caller, LOCATION, linker, code)?;
    code.extend([
        W::LocalSet(LOCATION),
        W::RefNull(NULL_REF),
        W::LocalSet(COUNT),
        W::LocalGet(1),
        W::Call(certificates),
        W::LocalTee(CERTIFICATES),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CERTIFICATES),
        cast(certificate_array),
        W::ArrayLen,
        W::Call(integer_string),
        W::LocalSet(COUNT),
        W::StructNewDefault(set),
        W::LocalTee(CERT_SET),
        W::LocalGet(CERTIFICATES),
        W::Call(array_list),
        W::Call(init_set),
        W::End,
        W::LocalGet(LOCATION),
        W::LocalGet(COUNT),
        W::LocalGet(CERT_SET),
        W::ArrayNewFixed {
            array_type_index: key_array,
            array_size: 3,
        },
        W::Call(array_list),
    ]);
    Ok(())
}

fn location_key<R: Read + Seek>(
    caller: u32,
    url: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const PORT: u32 = 6;
    const BUILDER: u32 = 7;
    const TEXT: u32 = 8;
    let get_protocol = virtual_call(Builtin::Url, "getProtocol", STRING, linker)?;
    let get_host = virtual_call(Builtin::Url, "getHost", STRING, linker)?;
    let get_file = virtual_call(Builtin::Url, "getFile", STRING, linker)?;
    let get_port = virtual_call(Builtin::Url, "getPort", "()I", linker)?;
    let get_default_port = virtual_call(Builtin::Url, "getDefaultPort", "()I", linker)?;
    let to_string = static_call(
        caller,
        Builtin::Wrapper(Primitive::Int),
        "toString",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let locale = Builtin::Collections(collections::Class::Locale);
    let root = linker.object_constant(locale, "ROOT");
    let lowercase = virtual_call(
        Builtin::String,
        "toLowerCase",
        "(Ljava/util/Locale;)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalGet(url),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    let builder = TextBuilder::start(BUILDER, linker, code)?;
    for (getter, prefix) in [(get_protocol, true), (get_host, false)] {
        code.extend([
            W::LocalGet(url),
            W::Call(getter),
            W::LocalTee(TEXT),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        builder.append(
            [
                W::LocalGet(TEXT),
                W::Call(linker.initialize(root.owner)),
                W::GlobalGet(root.index),
                W::Call(lowercase),
            ],
            code,
        );
        if prefix {
            builder.append([W::Call(concat::word("://", linker))], code);
        }
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(url),
        W::Call(get_port),
        W::LocalTee(PORT),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(url),
        W::Call(get_default_port),
        W::LocalSet(PORT),
        W::End,
        W::LocalGet(PORT),
        W::I32Const(-1),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    builder.append([W::Call(concat::word(":", linker))], code);
    builder.append([W::LocalGet(PORT), W::Call(to_string)], code);
    code.extend([
        W::End,
        W::LocalGet(url),
        W::Call(get_file),
        W::LocalTee(TEXT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    builder.append([W::LocalGet(TEXT)], code);
    code.push(W::End);
    if linker.classes.target_release() == 8 {
        // Java 8 caches by CodeSource, which includes the URL fragment.
        let reference = virtual_call(Builtin::Url, "getRef", STRING, linker)?;
        code.extend([
            W::LocalGet(url),
            W::Call(reference),
            W::LocalTee(TEXT),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        builder.append([W::Call(concat::word("#", linker))], code);
        builder.append([W::LocalGet(TEXT)], code);
        code.push(W::End);
    }
    builder.finish(code);
    code.push(W::End);
    Ok(())
}
