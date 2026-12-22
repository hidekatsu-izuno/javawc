//! Ordered URL class paths over resources already embedded in the artifact.

mod archive_streams;
mod boot_connections;
mod class_file;
pub(super) mod permissions;
mod resource_cursor;
mod security;

pub(in crate::wasm::bytecode) use resource_cursor::FIELDS as RESOURCE_CURSOR_FIELDS;
pub(in crate::wasm::bytecode) use security::FIELDS as SECURE_FIELDS;

use super::*;
use crate::java::classfile::{FINAL, PRIVATE, PROTECTED, PUBLIC, STATIC};
use crate::wasm::bytecode::{
    collections, concat,
    documents::{cast, field, nonnull, virtual_call},
};

const SECURE: Builtin = Builtin::SecureClassLoader;
const LOADER: Builtin = Builtin::UrlClassLoader;
const URLS: &str = "[Ljava/net/URL;";
const BOOT_CONNECTION: &str =
    "org/springframework/boot/loader/net/protocol/jar/JarUrlClassLoader$Connection";
const BOOT_CONNECT: &str =
    "(Ljava/net/URL;)Lorg/springframework/boot/loader/net/protocol/jar/JarUrlClassLoader$Connection;";
const GET_URLS: &str = "()[Ljava/net/URL;";
const URL_PARENT: &str = "([Ljava/net/URL;Ljava/lang/ClassLoader;)V";
const PARENT: &str = "(Ljava/lang/ClassLoader;)V";
const NAMED_PARENT: &str = "(Ljava/lang/String;Ljava/lang/ClassLoader;)V";
const STRING: &str = "()Ljava/lang/String;";
const RESOURCE: &str = "(Ljava/lang/String;)Ljava/net/URL;";
const RESOURCES: &str = "(Ljava/lang/String;)Ljava/util/Enumeration;";
const ENUMERATION: Builtin = Builtin::Collections(collections::Class::Enumeration);
const LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);
const BASE: u32 = (super::LOADER_FIELDS.len() + SECURE_FIELDS.len()) as u32;
const URL_PATH: u32 = BASE;
const CLOSED: u32 = BASE + 1;
const JAR_HANDLER: u32 = BASE + 3;

pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    SecureInit(u8),
    Init(u8),
    BootInit(u32),
    BootUrls,
    BootConnect,
    BootClose,
    BootDefineClass,
    InitWithFactory(bool),
    Factory(bool),
    Urls,
    Add,
    Close,
    ClearBootCache,
    Find(bool),
    FindClass,
    ResourceStream,
    Cursor(resource_cursor::Method),
    Security(security::Method),
}

impl Method {
    const METHODS: &[(Builtin, &str, &str, Self)] = &[
        (SECURE, "<init>", "()V", Self::SecureInit(0)),
        (SECURE, "<init>", PARENT, Self::SecureInit(1)),
        (SECURE, "<init>", NAMED_PARENT, Self::SecureInit(2)),
        (LOADER, "<init>", "([Ljava/net/URL;)V", Self::Init(0)),
        (LOADER, "<init>", URL_PARENT, Self::Init(1)),
        (Builtin::BootJarUrlClassLoader, "<init>", URL_PARENT, Self::BootInit(1)),
        (
            Builtin::BootClassLoader,
            "<init>",
            "(Z[Ljava/net/URL;Ljava/lang/ClassLoader;)V",
            Self::BootInit(2),
        ),
        (
            Builtin::BootClassLoader,
            "<init>",
            "(ZLorg/springframework/boot/loader/launch/Archive;[Ljava/net/URL;Ljava/lang/ClassLoader;)V",
            Self::BootInit(3),
        ),
        (
            LOADER,
            "<init>",
            "(Ljava/lang/String;[Ljava/net/URL;Ljava/lang/ClassLoader;)V",
            Self::Init(2),
        ),
        (
            LOADER,
            "<init>",
            "([Ljava/net/URL;Ljava/lang/ClassLoader;Ljava/net/URLStreamHandlerFactory;)V",
            Self::InitWithFactory(false),
        ),
        (
            LOADER,
            "<init>",
            "(Ljava/lang/String;[Ljava/net/URL;Ljava/lang/ClassLoader;Ljava/net/URLStreamHandlerFactory;)V",
            Self::InitWithFactory(true),
        ),
        (
            LOADER,
            "newInstance",
            "([Ljava/net/URL;)Ljava/net/URLClassLoader;",
            Self::Factory(false),
        ),
        (
            LOADER,
            "newInstance",
            "([Ljava/net/URL;Ljava/lang/ClassLoader;)Ljava/net/URLClassLoader;",
            Self::Factory(true),
        ),
        (
            LOADER,
            "getPermissions",
            security::PERMISSIONS_DESCRIPTOR,
            Self::Security(security::Method::UrlPermissions),
        ),
        (LOADER, "getURLs", GET_URLS, Self::Urls),
        (LOADER, "addURL", "(Ljava/net/URL;)V", Self::Add),
        (LOADER, "close", "()V", Self::Close),
        (Builtin::BootJarUrlClassLoader, "connect", BOOT_CONNECT, Self::BootConnect),
        (Builtin::BootJarUrlClassLoader, "urls", GET_URLS, Self::BootUrls),
        (Builtin::BootJarUrlClassLoader, "defineClass", "(Ljava/lang/String;[BLjava/net/URL;)Ljava/lang/Class;", Self::BootDefineClass),
        (Builtin::BootJarUrlClassLoader, "clearCache", "()V", Self::ClearBootCache),
        (Builtin::BootJarUrlClassLoader, "close", "()V", Self::BootClose),
        (Builtin::BootJarUrlClassLoader, "findResource", RESOURCE, Self::Find(false)),
        (Builtin::BootJarUrlClassLoader, "findResources", RESOURCES, Self::Find(true)),
        (LOADER, "findResource", RESOURCE, Self::Find(false)),
        (LOADER, "findResources", RESOURCES, Self::Find(true)),
        (LOADER, "findClass", class_file::CLASS, Self::FindClass),
        (
            LOADER,
            "getResourceAsStream",
            archive_streams::GET,
            Self::ResourceStream,
        ),
    ];

    pub(super) fn find(owner: Builtin, name: &str, descriptor: &str) -> Option<Self> {
        if owner == resource_cursor::CURSOR {
            return resource_cursor::Method::find(name, descriptor).map(Self::Cursor);
        }
        if owner == SECURE
            && let Some(method) =
                security::Method::METHODS
                    .iter()
                    .find_map(|&(method, signature, operation)| {
                        ((method, signature) == (name, descriptor)).then_some(operation)
                    })
        {
            return Some(Self::Security(method));
        }
        Self::METHODS
            .iter()
            .find_map(|&(class, method, signature, operation)| {
                ((class, method, signature) == (owner, name, descriptor)).then_some(operation)
            })
    }

    pub(super) fn signatures(owner: Builtin) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::METHODS
            .iter()
            .filter_map(move |&(class, name, descriptor, _)| {
                (class == owner).then_some((name, descriptor))
            })
            .chain(
                (owner == SECURE)
                    .then_some(security::Method::METHODS)
                    .into_iter()
                    .flatten()
                    .map(|&(name, descriptor, _)| (name, descriptor)),
            )
    }

    pub(super) fn since(self) -> u16 {
        if matches!(
            self,
            Self::Init(2) | Self::InitWithFactory(true) | Self::SecureInit(2)
        ) {
            9
        } else {
            8
        }
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::SecureInit(_) | Self::Add | Self::FindClass => PROTECTED,
            Self::Factory(_) => PUBLIC | STATIC,
            Self::BootUrls | Self::BootDefineClass => FINAL,
            Self::BootConnect => PRIVATE,
            Self::Security(method) => method.access(),
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::SecureInit(arguments) => {
                let descriptor = ["()V", PARENT, NAMED_PARENT][usize::from(arguments)];
                let ctor = constructor(class, Builtin::ClassLoader, descriptor, class, linker)?;
                code.extend((0..=u32::from(arguments)).map(W::LocalGet));
                code.push(W::Call(ctor));
                security::initialize(class, u32::from(arguments) + 1, linker, code)?;
                Ok(vec![PAYLOAD])
            }
            Self::BootInit(urls) => {
                // The Boot constructors pass the caller's URLs and parent to
                // URLClassLoader. These instances never acquire the prelinked
                // application scope reserved for the launcher's singleton.
                let ctor = constructor(class, LOADER, URL_PARENT, class, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(urls),
                    W::LocalGet(urls + 1),
                    W::Call(ctor),
                ]);
                if urls == 3 {
                    code.extend([W::LocalGet(1), W::If(BlockType::Empty)]);
                    store(class, linker.classes.field_index(class, 0), W::LocalGet(2), code);
                    code.push(W::End);
                }
                Ok(Vec::new())
            }
            Self::Init(arguments) => construct(class, arguments, false, linker, code),
            Self::InitWithFactory(named) => {
                construct(class, if named { 2 } else { 1 }, true, linker, code)
            }
            Self::Factory(explicit_parent) => {
                // Before the removal of the security manager, the factory
                // allocated a package-private subclass for package checks.
                let factory = Builtin::FactoryUrlClassLoader;
                let ty = linker.builtin_instance(
                    if factory.available(linker.classes.target_release()) {
                        factory
                    } else {
                        LOADER
                    },
                );
                let descriptor = if explicit_parent {
                    "([Ljava/net/URL;Ljava/lang/ClassLoader;)V"
                } else {
                    "([Ljava/net/URL;)V"
                };
                let init = constructor(class, LOADER, descriptor, ty, linker)?;
                let instance = 1 + u32::from(explicit_parent);
                code.extend([
                    W::StructNewDefault(ty),
                    W::LocalTee(instance),
                    W::LocalGet(0),
                ]);
                if explicit_parent {
                    code.push(W::LocalGet(1));
                }
                code.extend([W::Call(init), W::LocalGet(instance)]);
                Ok(vec![PAYLOAD])
            }
            Self::BootConnect => boot_connections::acquire(class, linker, code),
            Self::BootClose => {
                let close = MethodRef {
                    class: LOADER.name().into(),
                    name: "close".into(),
                    descriptor: "()V".into(),
                };
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.special_call(class, &close, false)?.0),
                ]);
                boot_connections::clear(class, linker, code)
            }
            Self::BootUrls => {
                field(class, URL_PATH, 0, code);
                Ok(vec![])
            }
            Self::BootDefineClass => security::boot_define_class(class, linker, code),
            Self::Urls => {
                let array = linker.classes.load(URLS)?;
                field(class, URL_PATH, 0, code);
                code.push(W::LocalSet(1));
                copy_urls(array, 1, 2, W::I32Const(0), code);
                code.push(W::LocalGet(2));
                Ok(vec![PAYLOAD; 2])
            }
            Self::Add => add(class, linker, code),
            Self::Close => archive_streams::close(class, linker, code),
            Self::ClearBootCache => {
                code.push(W::Call(linker.import(Import::BootJarCacheClear)));
                boot_connections::clear(class, linker, code)
            }
            Self::ResourceStream => archive_streams::get(class, linker, code),
            Self::Find(many) => {
                // Only the launcher-created loader searches the entire
                // deployment. Child loaders must respect their own URL paths.
                if linker.classes.separate_application_loader() {
                    let lookup = if many { Lookup::All } else { Lookup::Url };
                    field(class, LOADER_SCOPE, 0, code);
                    code.extend([
                        W::I32Const(i32::from(APPLICATION)),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::RefNull(NULL_REF),
                        W::I32Const(i32::from(APPLICATION_LOCAL)),
                        W::I32Const(0),
                        W::Call(linker.resources(lookup)),
                        W::Return,
                        W::End,
                    ]);
                }
                resource_cursor::create(class, many, None, linker, code)
            }
            Self::Cursor(method) => method.emit(class, linker, code),
            Self::FindClass => class_file::find(class, linker, code),
            Self::Security(method) => method.emit(class, linker, code),
        }
    }
}

fn constructor<R: Read + Seek>(
    class: u32,
    owner: Builtin,
    descriptor: &str,
    receiver: u32,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let target = MethodRef {
        class: owner.name().to_owned(),
        name: "<init>".into(),
        descriptor: descriptor.into(),
    };
    let owner = linker.classes.load_builtin(owner);
    linker
        .construct(class, &target, owner, receiver)?
        .context("missing class loader constructor")
}

fn construct<R: Read + Seek>(
    class: u32,
    overload: u8,
    factory: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let named = overload == 2;
    let urls = if named { 2 } else { 1 };
    let copy = 2 + u32::from(overload) + u32::from(factory);
    let index = copy + 1;
    let array = linker.classes.load(URLS)?;
    let descriptor = ["()V", PARENT, NAMED_PARENT][usize::from(overload)];
    let parent = constructor(class, SECURE, descriptor, class, linker)?;
    code.push(W::LocalGet(0));
    if named {
        code.push(W::LocalGet(1));
    }
    if overload != 0 {
        code.push(W::LocalGet(urls + 1));
    }
    code.push(W::Call(parent));
    nonnull(urls, linker, code);
    copy_urls(array, urls, copy, W::I32Const(0), code);
    if linker.classes.target_release() > 8 {
        code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
        code.extend([
            W::LocalGet(index),
            W::LocalGet(copy),
            cast(array),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(copy),
            cast(array),
            W::LocalGet(index),
            W::ArrayGet(array),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::NullPointerException),
        ));
        code.push(W::End);
        next(index, code);
    }
    store(class, URL_PATH, W::LocalGet(copy), code);
    if factory {
        // URLClassPath asks once for the jar protocol after validating the path.
        // Keep the result on this loader, independent of URL's global cache.
        let factory = urls + 2;
        let create = virtual_call(
            Builtin::UrlStreamHandlerFactory,
            "createURLStreamHandler",
            "(Ljava/lang/String;)Ljava/net/URLStreamHandler;",
            linker,
        )?;
        code.extend([
            W::LocalGet(factory),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(factory),
            W::Call(concat::word("jar", linker)),
            W::Call(create),
            W::LocalSet(copy),
        ]);
        store(class, JAR_HANDLER, W::LocalGet(copy), code);
        code.push(W::End);
    }
    Ok(vec![PAYLOAD, ValType::I32])
}

fn add<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const URL: u32 = 1;
    const URLS_LOCAL: u32 = 2;
    const COPY: u32 = 3;
    const INDEX: u32 = 4;
    let array = linker.classes.load(URLS)?;
    field(class, CLOSED, 0, code);
    code.extend([
        W::LocalGet(URL),
        W::RefIsNull,
        W::I32Or,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    field(class, URL_PATH, 0, code);
    code.extend([
        W::LocalSet(URLS_LOCAL),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(INDEX),
        W::LocalGet(URLS_LOCAL),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(URL),
        W::LocalGet(URLS_LOCAL),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::Call(virtual_call(
            Builtin::Url,
            "equals",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    next(INDEX, code);
    copy_urls(array, URLS_LOCAL, COPY, W::I32Const(1), code);
    code.extend([
        W::LocalGet(COPY),
        cast(array),
        W::LocalGet(INDEX),
        W::LocalGet(URL),
        W::ArraySet(array),
    ]);
    store(class, URL_PATH, W::LocalGet(COPY), code);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

fn archive_prefix<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let application = application_location(linker);
    if let Some((location, prefix)) = &application {
        code.extend([
            W::LocalGet(local),
            W::Call(concat::word(location, linker)),
            W::Call(linker.string_equals()),
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(concat::word(prefix, linker)),
            W::Else,
        ]);
    }
    code.extend([
        W::Call(concat::word("jar:", linker)),
        W::LocalGet(local),
        W::Call(concat::word("!/", linker)),
        W::Call(linker.concatenate_strings(3)),
    ]);
    if application.is_some() {
        code.push(W::End);
    }
}

fn application_location<R: Read + Seek>(linker: &Linker<R>) -> Option<(String, String)> {
    let root = linker.classes.archive_location(0);
    let deployment = crate::wasm::archive_runtime::web::deployment_address(None);
    let path = root.strip_prefix(&deployment)?.strip_prefix('/')?;
    let prefix = format!("jar:{deployment}!/{path}");
    Some((root, prefix))
}

fn copy_urls(array: u32, original: u32, copy: u32, growth: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(original),
        cast(array),
        W::ArrayLen,
        growth,
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalTee(copy),
        cast(array),
        W::I32Const(0),
        W::LocalGet(original),
        cast(array),
        W::I32Const(0),
        W::LocalGet(original),
        cast(array),
        W::ArrayLen,
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
    ]);
}

fn store(class: u32, field: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: field,
        },
    ]);
}

fn next(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
}
