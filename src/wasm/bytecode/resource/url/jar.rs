//! JarURLConnection over classpath archives and capability-mounted files.

use super::connection::{self, USE_CACHES};
use super::*;
use crate::{
    java::classfile::{ABSTRACT, PROTECTED, PUBLIC},
    wasm::bytecode::{
        documents::{cast, nonnull, throw},
        standard,
        zip_reader::{Class, STREAM_OWNER},
    },
};
use wasm_encoder::RefType;

const BASE: Builtin = Builtin::JarUrlConnection;
const LIVE: Builtin = Builtin::ArchiveJarUrlConnection;
const JAR: Builtin = Builtin::ZipReader(Class::JarFile);
const ZIP: Builtin = Builtin::ZipReader(Class::File);
const MANIFEST: Builtin = Builtin::ZipReader(Class::Manifest);
const URL: &str = "()Ljava/net/URL;";
const STRING: &str = "()Ljava/lang/String;";
const CONSTRUCTOR: &str = "(Ljava/net/URL;)V";
const FILE_METHOD: &str = "()Ljava/util/jar/JarFile;";
const ENTRY_METHOD: &str = "()Ljava/util/jar/JarEntry;";
const FIND_ENTRY: &str = "(Ljava/lang/String;)Ljava/util/jar/JarEntry;";
const MANIFEST_METHOD: &str = "()Ljava/util/jar/Manifest;";
const ATTRIBUTES: &str = "()Ljava/util/jar/Attributes;";
const INPUT: &str = "()Ljava/io/InputStream;";

const ARCHIVE_URL: u32 = super::connection::FIELDS.len() as u32;
const ENTRY: u32 = ARCHIVE_URL + 1;
const FILE: u32 = ENTRY + 1;
// ZipFile's name, native handle and count are the inherited fields of JarFile.
const HANDLE: u32 = 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Constructor,
    AbstractFile,
    ArchiveUrl,
    EntryName,
    JarEntry,
    Manifest,
    Attributes(bool),
    OpenFile,
    Connect,
    Stream,
    Content,
    ContentType,
    ContentLength(bool),
}

impl Method {
    const BASE_METHODS: &[(&str, &str, Self)] = &[
        ("<init>", CONSTRUCTOR, Self::Constructor),
        ("getJarFile", FILE_METHOD, Self::AbstractFile),
        ("getJarFileURL", URL, Self::ArchiveUrl),
        ("getEntryName", STRING, Self::EntryName),
        ("getJarEntry", ENTRY_METHOD, Self::JarEntry),
        ("getManifest", MANIFEST_METHOD, Self::Manifest),
        ("getMainAttributes", ATTRIBUTES, Self::Attributes(true)),
        ("getAttributes", ATTRIBUTES, Self::Attributes(false)),
    ];
    const LIVE_METHODS: &[(&str, &str, Self)] = &[
        ("getJarFile", FILE_METHOD, Self::OpenFile),
        ("getContent", content::ANY, Self::Content),
        ("getContentType", STRING, Self::ContentType),
        ("connect", "()V", Self::Connect),
        ("getInputStream", INPUT, Self::Stream),
        ("getContentLength", "()I", Self::ContentLength(false)),
        ("getContentLengthLong", "()J", Self::ContentLength(true)),
    ];

    fn methods(owner: Builtin) -> &'static [(&'static str, &'static str, Self)] {
        match owner {
            BASE => Self::BASE_METHODS,
            LIVE => Self::LIVE_METHODS,
            _ => &[],
        }
    }

    pub(super) fn find(owner: Builtin, name: &str, descriptor: &str) -> Option<Self> {
        Self::methods(owner)
            .iter()
            .find_map(|&(n, d, method)| ((n, d) == (name, descriptor)).then_some(method))
    }

    pub(super) fn signatures(owner: Builtin) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::methods(owner)
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub(in crate::wasm::bytecode) fn access(self) -> u16 {
        match self {
            Self::Constructor => PROTECTED,
            Self::AbstractFile => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Constructor => construct(class, linker, &mut code)?,
            Self::AbstractFile => {
                throw(Builtin::AbstractMethodError, linker, &mut code);
                vec![]
            }
            Self::ArchiveUrl | Self::EntryName => {
                field(
                    class,
                    if matches!(self, Self::ArchiveUrl) {
                        ARCHIVE_URL
                    } else {
                        ENTRY
                    },
                    0,
                    &mut code,
                );
                vec![]
            }
            Self::JarEntry => {
                field(class, ENTRY, 0, &mut code);
                code.push(W::LocalTee(1));
                return_null_if_null(&mut code);
                file(linker, &mut code)?;
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(JAR, "getJarEntry", FIND_ENTRY, linker)?),
                ]);
                vec![PAYLOAD]
            }
            Self::Manifest => {
                file(linker, &mut code)?;
                code.push(W::Call(virtual_call(
                    JAR,
                    "getManifest",
                    MANIFEST_METHOD,
                    linker,
                )?));
                vec![]
            }
            Self::Attributes(main) => {
                let (name, descriptor, owner) = if main {
                    ("getManifest", MANIFEST_METHOD, MANIFEST)
                } else {
                    (
                        "getJarEntry",
                        ENTRY_METHOD,
                        Builtin::ZipReader(Class::JarEntry),
                    )
                };
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(BASE, name, descriptor, linker)?),
                    W::LocalTee(1),
                ]);
                return_null_if_null(&mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        owner,
                        if main {
                            "getMainAttributes"
                        } else {
                            "getAttributes"
                        },
                        ATTRIBUTES,
                        linker,
                    )?),
                ]);
                vec![PAYLOAD]
            }
            Self::OpenFile => open_file(class, linker, &mut code)?,
            Self::Connect => {
                file(linker, &mut code)?;
                code.push(W::Drop);
                vec![]
            }
            Self::ContentType => content_type(class, linker, &mut code)?,
            Self::Content => {
                field(class, ENTRY, 0, &mut code);
                code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                file(linker, &mut code)?;
                code.extend([W::Return, W::End]);
                return content::emit(class, false, linker, code);
            }
            Self::Stream => {
                file(linker, &mut code)?;
                code.extend([
                    W::LocalSet(2),
                    W::LocalGet(0),
                    W::Call(virtual_call(BASE, "getJarEntry", ENTRY_METHOD, linker)?),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                io_error("no entry name specified", linker, &mut code);
                code.extend([
                    W::End,
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        ZIP,
                        "getInputStream",
                        "(Ljava/util/zip/ZipEntry;)Ljava/io/InputStream;",
                        linker,
                    )?),
                    W::LocalSet(3),
                ]);
                field(class, USE_CACHES, 0, &mut code);
                let stream = linker
                    .classes
                    .load_builtin(Builtin::ZipReader(Class::FileInput));
                code.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    cast(stream),
                    W::LocalGet(2),
                    W::StructSet {
                        struct_type_index: stream,
                        field_index: STREAM_OWNER,
                    },
                    W::End,
                    W::LocalGet(3),
                ]);
                vec![PAYLOAD; 3]
            }
            Self::ContentLength(true) => content_length(class, linker, &mut code)?,
            Self::ContentLength(false) => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        Builtin::UrlConnection,
                        "getContentLengthLong",
                        "()J",
                        linker,
                    )?),
                    W::LocalTee(1),
                    W::I64Const(i64::from(i32::MAX)),
                    W::I64GtS,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(-1),
                    W::Else,
                    W::LocalGet(1),
                    W::I32WrapI64,
                    W::End,
                ]);
                vec![ValType::I64]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn construct<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ARCHIVE: u32 = 2;
    const PROTOCOL: u32 = 3;
    const PATH: u32 = 4;
    const MEMBER: u32 = 5;
    const ORIGIN: u32 = 6;

    nonnull(1, linker, code);
    connection::initialize(class, false, linker, code)?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let url = linker.builtin_instance(Builtin::Url);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Url,
            "toExternalForm",
            STRING,
            linker,
        )?),
    ]);
    code.extend(standard::backing(string, chars));
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::JarUrlParts)),
        W::LocalSet(MEMBER),
        W::LocalSet(PATH),
        W::LocalSet(PROTOCOL),
        W::LocalTee(ARCHIVE),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let malformed = linker.exception(Builtin::MalformedURLException);
    let detail = concat::word("no !/ found in url spec", linker);
    exceptions::throw_new_with_message(malformed, W::Call(detail), code);
    code.extend([
        W::End,
        W::LocalGet(0),
        cast(class),
        W::Call(concat::word("javawc", linker)),
    ]);
    ordinary::optional_text(PROTOCOL, chars, string, code);
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([W::Call(equals), W::Call(concat::word("nested", linker))]);
    ordinary::optional_text(PROTOCOL, chars, string, code);
    code.extend([W::Call(equals), W::I32Or, W::If(BlockType::Result(PAYLOAD))]);
    if linker.classes.separate_application_loader() {
        code.push(W::LocalGet(ARCHIVE));
        ordinary::nested_index(url, ORIGIN, linker, code)?;
    } else {
        code.push(W::I32Const(-1));
    }
    for local in [ARCHIVE, PROTOCOL, PATH] {
        ordinary::optional_text(local, chars, string, code);
    }
    let url_constructor = linker
        .construct(
            url,
            &MethodRef {
                class: Builtin::Url.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/lang/String;)V".into(),
            },
            url,
            url,
        )?
        .expect("URL constructor");
    code.extend([
        W::RefNull(NULL_REF),
        W::StructNew(url),
        W::Else,
        W::StructNewDefault(url),
        W::LocalTee(ORIGIN),
    ]);
    ordinary::optional_text(ARCHIVE, chars, string, code);
    code.extend([
        W::Call(url_constructor),
        W::LocalGet(ORIGIN),
        W::End,
        W::StructSet {
            struct_type_index: class,
            field_index: ARCHIVE_URL,
        },
        W::LocalGet(0),
        cast(class),
    ]);
    ordinary::optional_text(MEMBER, chars, string, code);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: ENTRY,
    });
    Ok(vec![PAYLOAD; 5])
}

fn content_type<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MIME: u32 = FILE + 1;
    const NAME: u32 = 1;
    const BUFFER: u32 = 2;
    const STREAM: u32 = 3;
    const INDEX: u32 = 4;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    field(class, MIME, 0, code);
    code.extend([
        W::LocalTee(BUFFER),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(BUFFER),
        W::Return,
        W::End,
    ]);
    field(class, ENTRY, 0, code);
    code.extend([
        W::LocalTee(NAME),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(concat::word("x-java/jar", linker)),
        W::Return,
        W::End,
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    // Use the JarFile directly. Closing the probe stream must not close the
    // owning archive when setUseCaches(false) was requested.
    file(linker, code)?;
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(BASE, "getJarEntry", ENTRY_METHOD, linker)?),
        W::Call(virtual_call(
            ZIP,
            "getInputStream",
            "(Ljava/util/zip/ZipEntry;)Ljava/io/InputStream;",
            linker,
        )?),
        W::LocalSet(STREAM),
    ]);
    content::read_prefix(STREAM, BUFFER, INDEX, linker, code)?;
    code.extend([
        W::LocalGet(STREAM),
        W::Call(virtual_call(Builtin::InputStream, "close", "()V", linker)?),
        W::LocalGet(BUFFER),
        cast(chars),
        W::I32Const(abi::MIME_PREFIX),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::UrlText)),
        W::LocalSet(BUFFER),
    ]);
    ordinary::optional_text(BUFFER, chars, string, code);
    code.extend([W::LocalSet(BUFFER), W::Br(2)]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(BUFFER));
    if linker.classes.separate_application_loader() {
        // Spring Boot's missing-entry connection has no entry name. Its
        // content type follows the JAR root path, bypassing the name map.
        code.extend([
            W::LocalGet(BUFFER),
            W::RefTestNonNull(HeapType::Concrete(
                linker.exception(Builtin::FileNotFoundException),
            )),
            W::If(BlockType::Empty),
        ]);
        field(class, ARCHIVE_URL, 0, code);
        code.extend([
            W::Call(virtual_call(Builtin::Url, "getProtocol", STRING, linker)?),
            W::Call(concat::word("nested", linker)),
            W::Call(virtual_call(
                Builtin::String,
                "equals",
                "(Ljava/lang/Object;)Z",
                linker,
            )?),
            W::If(BlockType::Empty),
            W::Call(concat::word("x-java/jar", linker)),
            W::LocalSet(BUFFER),
            W::Br(2),
            W::End,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(BUFFER),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::IOException))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(BUFFER),
        W::Throw(TAG),
        W::End,
        W::RefNull(NULL_REF),
        W::LocalSet(BUFFER),
        W::End,
        W::LocalGet(BUFFER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(NAME),
        W::Call(crate::wasm::bytecode::instant::static_call(
            class,
            Builtin::UrlConnection,
            "guessContentTypeFromName",
            "(Ljava/lang/String;)Ljava/lang/String;",
            linker,
        )?),
        W::LocalTee(BUFFER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(concat::word("content/unknown", linker)),
        W::LocalSet(BUFFER),
        W::End,
        W::End,
        W::LocalGet(0),
        cast(class),
        W::LocalGet(BUFFER),
        W::StructSet {
            struct_type_index: class,
            field_index: MIME,
        },
        W::LocalGet(BUFFER),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}

fn content_length<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ARCHIVE: u32 = 1;
    const MEMBER: u32 = 2;
    let zip = linker.classes.load_builtin(ZIP);
    exceptions::open_catch(code);
    file(linker, code)?;
    code.push(W::LocalSet(ARCHIVE));
    field(class, ENTRY, 0, code);
    code.extend([W::LocalTee(MEMBER), W::RefIsNull, W::If(BlockType::Empty)]);
    field(zip, HANDLE, ARCHIVE, code);
    code.extend([
        W::RefAsNonNull,
        W::Call(linker.import(Import::ZipFileArchiveSize)),
        W::Return,
        W::End,
        W::LocalGet(ARCHIVE),
        W::LocalGet(MEMBER),
        W::Call(virtual_call(JAR, "getJarEntry", FIND_ENTRY, linker)?),
        W::Call(virtual_call(
            Builtin::ZipReader(Class::Entry),
            "getSize",
            "()J",
            linker,
        )?),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(ARCHIVE),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::IOException))),
        W::If(BlockType::Empty),
        W::I64Const(-1),
        W::Return,
        W::End,
        W::LocalGet(ARCHIVE),
        W::Throw(TAG),
    ]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn open<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::Call(concat::word("jar", linker)),
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::Url, "getProtocol", STRING, linker)?),
        W::Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::If(BlockType::Empty),
    ]);
    let base = linker.classes.load_builtin(BASE);
    let live = linker.builtin_instance(LIVE);
    let constructor = linker
        .construct(
            base,
            &MethodRef {
                class: BASE.name().into(),
                name: "<init>".into(),
                descriptor: CONSTRUCTOR.into(),
            },
            base,
            base,
        )?
        .expect("JarURLConnection constructor");
    code.extend([
        W::StructNewDefault(live),
        W::LocalTee(1),
        W::LocalGet(0),
        W::Call(constructor),
        W::LocalGet(1),
        W::Return,
        W::End,
    ]);
    Ok(())
}

fn open_file<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ADDRESS: u32 = 1;
    const OPENED: u32 = 2;
    const COUNT: u32 = 3;
    const NATIVE: u32 = 4;

    let jar = linker.builtin_instance(JAR);
    field(class, FILE, 0, code);
    code.extend([
        W::LocalTee(OPENED),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(OPENED),
        W::Return,
        W::End,
    ]);
    field(class, ARCHIVE_URL, 0, code);
    code.extend([
        W::Call(virtual_call(
            Builtin::Url,
            "toExternalForm",
            STRING,
            linker,
        )?),
        W::LocalSet(ADDRESS),
    ]);
    let equal = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    for (source, key) in linker.classes.resource_archives(&mut linker.resources)? {
        let address = web::deployment_address(source.as_deref());
        let version = if linker.classes.separate_application_loader()
            && linker.classes.target_release() >= 9
            && source.as_deref().is_some_and(web::boot_nested_archive)
        {
            W::Call(crate::wasm::bytecode::instant::static_call(
                class,
                JAR,
                "runtimeVersion",
                "()Ljava/lang/Runtime$Version;",
                linker,
            )?)
        } else {
            W::RefNull(NULL_REF)
        };
        code.extend([
            W::LocalGet(ADDRESS),
            W::Call(concat::word(&address, linker)),
            W::Call(equal),
        ]);
        // PropertiesLauncher can place application archives outside the
        // default BOOT-INF and WEB-INF directories.
        if linker.classes.separate_application_loader()
            && let Some(path) = source.as_deref()
        {
            code.extend([
                W::LocalGet(ADDRESS),
                W::Call(concat::word(&web::nested_address(path), linker)),
                W::Call(equal),
                W::I32Or,
            ]);
        }
        code.push(W::If(BlockType::Empty));
        let cached = linker.global(Value::Ref(jar));
        field(class, USE_CACHES, 0, code);
        code.extend([
            W::If(BlockType::Empty),
            W::GlobalGet(cached),
            W::LocalTee(OPENED),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(OPENED),
            cast(jar),
            W::StructGet {
                struct_type_index: jar,
                field_index: HANDLE,
            },
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        // A cache hit validates the archive handle, not the requested entry.
        check_entry(class, true, linker, code)?;
        set(class, connection::CONNECTED, W::I32Const(1), code);
        set(class, FILE, W::LocalGet(OPENED), code);
        code.extend([W::LocalGet(OPENED), W::Return, W::End, W::End, W::End]);
        code.extend([
            W::I64Const(key),
            W::Call(linker.import(Import::ResourceZipOpen)),
            W::LocalSet(COUNT),
            W::LocalTee(NATIVE),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        io_error("cannot open embedded JAR", linker, code);
        code.extend([
            W::End,
            W::LocalGet(ADDRESS),
            W::LocalGet(NATIVE),
            W::LocalGet(COUNT),
            W::RefNull(NULL_REF),
            W::I32Const(1),
            version,
            W::I32Const(0),
            W::RefNull(HeapType::EXTERN),
            W::StructNew(jar),
            W::LocalSet(OPENED),
        ]);
        check_entry(class, false, linker, code)?;
        set(class, connection::CONNECTED, W::I32Const(1), code);
        set(class, FILE, W::LocalGet(OPENED), code);
        field(class, USE_CACHES, 0, code);
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(OPENED),
            cast(jar),
            W::GlobalSet(cached),
            W::End,
            W::LocalGet(OPENED),
            W::Return,
            W::End,
        ]);
    }

    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.push(W::Call(concat::word("file", linker)));
    field(class, ARCHIVE_URL, 0, code);
    code.extend([
        W::Call(virtual_call(Builtin::Url, "getProtocol", STRING, linker)?),
        W::Call(equal),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    io_error("JAR URL requires a local or indexed archive", linker, code);
    code.push(W::End);
    code.push(W::LocalGet(ADDRESS));
    code.extend(standard::backing(string, chars));
    code.extend([
        W::I32Const(abi::LOCAL_FILE),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::UrlText)),
        W::LocalTee(ADDRESS),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    io_error("JAR URL requires a local or indexed archive", linker, code);
    code.push(W::End);
    let constructor = linker
        .construct(
            class,
            &MethodRef {
                class: JAR.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/lang/String;)V".into(),
            },
            jar,
            jar,
        )?
        .expect("JarFile constructor");
    code.extend([W::StructNewDefault(jar), W::LocalTee(OPENED)]);
    ordinary::optional_text(ADDRESS, chars, string, code);
    code.push(W::Call(constructor));
    check_entry(class, false, linker, code)?;
    set(class, connection::CONNECTED, W::I32Const(1), code);
    set(class, FILE, W::LocalGet(OPENED), code);
    code.push(W::LocalGet(OPENED));
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::Ref(RefType::EXTERNREF),
    ])
}

fn check_entry<R: Read + Seek>(
    class: u32,
    shared: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, ENTRY, 0, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
    ]);
    field(class, ENTRY, 0, code);
    code.extend([
        W::Call(virtual_call(JAR, "getJarEntry", FIND_ENTRY, linker)?),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    if !shared {
        code.extend([
            W::LocalGet(2),
            W::Call(virtual_call(ZIP, "close", "()V", linker)?),
        ]);
    }
    throw(Builtin::FileNotFoundException, linker, code);
    code.extend([W::End, W::End]);
    Ok(())
}

fn file<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(BASE, "getJarFile", FILE_METHOD, linker)?),
    ]);
    Ok(())
}

fn set(class: u32, slot: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: slot,
        },
    ]);
}

fn return_null_if_null(code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
}

fn io_error<R: Read + Seek>(message: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let exception = linker.exception(Builtin::IOException);
    let detail = concat::word(message, linker);
    exceptions::throw_new_with_message(exception, W::Call(detail), code);
}
