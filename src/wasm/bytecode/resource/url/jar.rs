//! JarURLConnection over classpath archives and capability-mounted files.

use super::connection::{self, USE_CACHES};
use super::*;
use crate::{
    java::classfile::{ABSTRACT, PROTECTED, PUBLIC},
    wasm::bytecode::{
        documents::{cast, nonnull, throw},
        standard,
        zip_reader::{CONFIGURED_VERSION, Class, STREAM_CONNECTION, URL_FILE, url_version},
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
const CERTIFICATES: &str = "()[Ljava/security/cert/Certificate;";
const ATTRIBUTES: &str = "()Ljava/util/jar/Attributes;";
const INPUT: &str = "()Ljava/io/InputStream;";

const ARCHIVE_URL: u32 = super::connection::FIELDS.len() as u32;
const ENTRY: u32 = ARCHIVE_URL + 1;
pub(super) const DELEGATE: u32 = ENTRY + 1;
const FILE: u32 = DELEGATE + 1;
const MIME: u32 = FILE + 1;
const RESOLVED_ENTRY: u32 = MIME + 1;
const ARCHIVE_LENGTH: u32 = RESOLVED_ENTRY + 1;
// ZipFile's name, native handle and count are the inherited fields of JarFile.
const HANDLE: u32 = 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Constructor,
    AbstractFile,
    ArchiveUrl,
    EntryName,
    JarEntry,
    ConnectedEntry,
    Manifest,
    Attributes(bool),
    Certificates,
    OpenFile,
    Connect,
    Stream,
    Content,
    ContentType,
    ContentLength(bool),
    LastModified,
    Header,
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
        ("getCertificates", CERTIFICATES, Self::Certificates),
    ];
    const LIVE_METHODS: &[(&str, &str, Self)] = &[
        (
            "getHeaderField",
            "(Ljava/lang/String;)Ljava/lang/String;",
            Self::Header,
        ),
        ("getJarFile", FILE_METHOD, Self::OpenFile),
        ("getJarEntry", ENTRY_METHOD, Self::ConnectedEntry),
        ("getContent", content::ANY, Self::Content),
        ("getContentType", STRING, Self::ContentType),
        ("connect", "()V", Self::Connect),
        ("getInputStream", INPUT, Self::Stream),
        ("getLastModified", "()J", Self::LastModified),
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
            Self::ConnectedEntry => {
                // The concrete JAR handler connects even for an archive root.
                // Custom JarURLConnection subclasses retain the base lookup.
                file(linker, &mut code)?;
                code.push(W::Drop);
                field(class, RESOLVED_ENTRY, 0, &mut code);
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
            Self::Attributes(_) | Self::Certificates => {
                let main = matches!(self, Self::Attributes(true));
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
                        match self {
                            Self::Certificates => "getCertificates",
                            Self::Attributes(true) => "getMainAttributes",
                            _ => "getAttributes",
                        },
                        if matches!(self, Self::Certificates) {
                            CERTIFICATES
                        } else {
                            ATTRIBUTES
                        },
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
            Self::LastModified => last_modified(class, linker, &mut code)?,
            Self::Header => header(class, linker, &mut code)?,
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
                let stream = linker
                    .classes
                    .load_builtin(Builtin::ZipReader(Class::FileInput));
                code.extend([
                    W::LocalGet(3),
                    cast(stream),
                    W::LocalGet(0),
                    W::StructSet {
                        struct_type_index: stream,
                        field_index: STREAM_CONNECTION,
                    },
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
    // On a failed JarUrlParts call, MEMBER is the optional exception
    // detail. Older runtimes return four nulls for a malformed URL.
    ordinary::optional_text(MEMBER, chars, string, code);
    code.push(W::LocalSet(MEMBER));
    let bounds = if linker.classes.target_release() == 8 {
        Builtin::StringIndexOutOfBoundsException
    } else {
        Builtin::IndexOutOfBoundsException
    };
    for (marker, exception) in [
        (PROTOCOL, Builtin::IllegalArgumentException),
        (PATH, bounds),
    ] {
        code.extend([
            W::LocalGet(marker),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(linker.exception(exception), W::LocalGet(MEMBER), code);
        code.push(W::End);
    }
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

fn archive_index<R: Read + Seek>(linker: &mut Linker<R>) -> Result<(i64, Option<i64>)> {
    if let Some(index) = linker.jar_url_index {
        return Ok(index);
    }
    let boot = linker.classes.separate_application_loader();
    let lengths = if boot {
        Some(linker.resources.jar_urls(
            linker.classes.boot_lengths()?, true, &Default::default(), |_| false,
        )?)
    } else {
        None
    };
    let archives = linker.classes.resource_archives(&mut linker.resources)?;
    let index = linker.resources.jar_urls(
        archives,
        boot,
        &linker.classes.boot_versioned_paths(),
        |path| linker.classes.boot_container_versioned(path),
    )?;
    let index = (index, lengths);
    linker.jar_url_index = Some(index);
    Ok(index)
}

// Only jar:nested: connections use the Boot handler. A regular jar:file:
// connection opened by the same application still follows JDK rules.
fn begin_nested<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, ARCHIVE_URL, 0, code);
    code.extend([
        W::Call(virtual_call(Builtin::Url, "getProtocol", STRING, linker)?),
        W::Call(concat::word("nested", linker)),
        W::Call(linker.string_equals()),
        W::If(BlockType::Empty),
    ]);
    Ok(())
}

fn nested_length<R: Read + Seek>(
    class: u32,
    index: i64,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    // This import returns the raw i64 stored for a URL in a metadata table.
    code.push(W::I64Const(index));
    field(class, ARCHIVE_URL, 0, code);
    code.push(W::Call(virtual_call(Builtin::Url, "toExternalForm", STRING, linker)?));
    code.extend(standard::backing(linker.runtime_string(), linker.classes.load("[C")?));
    code.push(W::Call(linker.import(Import::JarUrlModified)));
    Ok(())
}

fn last_modified<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if linker.classes.separate_application_loader() {
        begin_nested(class, linker, code)?;
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(LIVE, "getContentLengthLong", "()J", linker)?),
            W::I64Const(0),
            W::I64GeS,
            W::If(BlockType::Empty),
            W::I64Const(linker.classes.deployment_modified()),
            W::Return,
            W::End,
            W::I64Const(0),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::Call(concat::word("last-modified", linker)),
        W::I64Const(0),
        W::Call(virtual_call(Builtin::UrlConnection, "getHeaderFieldDate", "(Ljava/lang/String;J)J", linker)?),
    ]);
    Ok(vec![])
}

// Named headers describe the outer archive even for missing entries.
// Probing them must not open the member or change the JAR cache.
fn header<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const URL_LOCAL: u32 = 2;
    const LENGTH: u32 = 3;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let equals = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    if let Some(index) = archive_index(linker)?.1 {
        begin_nested(class, linker, code)?;
        // Boot's missing-entry connection has no backing header map.
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(LIVE, "getContentLengthLong", "()J", linker)?),
            W::I64Const(0),
            W::I64GeS,
            W::If(BlockType::Empty),
            W::Call(concat::word("last-modified", linker)),
            W::LocalGet(1),
            W::Call(linker.string_equals()),
            W::If(BlockType::Empty),
            W::I64Const(linker.classes.deployment_modified()),
        ]);
        connection::modified_date(linker, code)?;
        code.extend([
            W::End,
            W::Call(concat::word("content-length", linker)),
            W::LocalGet(1),
            W::Call(linker.string_equals()),
            W::If(BlockType::Empty),
        ]);
        nested_length(class, index, linker, code)?;
        code.extend([
            W::LocalTee(LENGTH),
            W::I64Const(0),
            W::I64GtS,
            W::If(BlockType::Empty),
            W::LocalGet(LENGTH),
            W::Call(crate::wasm::bytecode::instant::static_call(
                class, Builtin::String, "valueOf", "(J)Ljava/lang/String;", linker,
            )?),
            W::Return,
            W::End,
            W::End,
            W::End,
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
    }
    // Timestamps belong to loader origins. Identical archive bytes may
    // share a payload key while exposing different file modification times.
    let times = linker.resources.jar_urls(
        linker.classes.archive_times(),
        linker.classes.separate_application_loader(),
        &Default::default(),
        |_| false,
    )?;
    field(class, ARCHIVE_URL, 0, code);
    code.extend([
        W::LocalSet(URL_LOCAL),
        W::I64Const(archive_index(linker)?.0),
        W::LocalGet(URL_LOCAL),
        W::Call(virtual_call(
            Builtin::Url,
            "toExternalForm",
            STRING,
            linker,
        )?),
    ]);
    code.extend(standard::backing(string, chars));
    code.extend([
        W::Call(linker.import(Import::JarUrlLength)),
        W::LocalTee(LENGTH),
        W::I64Const(0),
        W::I64GeS,
        W::If(BlockType::Empty),
        W::Call(concat::word("last-modified", linker)),
        W::LocalGet(1),
        W::Call(equals),
        W::If(BlockType::Empty),
        W::I64Const(times),
        W::LocalGet(URL_LOCAL),
        W::Call(virtual_call(Builtin::Url, "toExternalForm", STRING, linker)?),
    ]);
    code.extend(standard::backing(string, chars));
    code.push(W::Call(linker.import(Import::JarUrlModified)));
    connection::modified_date(linker, code)?;
    code.extend([
        W::End,
        W::Call(concat::word("content-length", linker)),
        W::LocalGet(1),
        W::Call(equals),
        W::If(BlockType::Empty),
        W::LocalGet(LENGTH),
        W::Call(crate::wasm::bytecode::instant::static_call(
            class,
            Builtin::String,
            "valueOf",
            "(J)Ljava/lang/String;",
            linker,
        )?),
        W::Return,
        W::End,
        W::Call(concat::word("content-type", linker)),
        W::LocalGet(1),
        W::Call(equals),
        W::If(BlockType::Empty),
        W::LocalGet(URL_LOCAL),
        W::Call(virtual_call(Builtin::Url, "getPath", STRING, linker)?),
        W::Call(concat::word("/deployment", linker)),
        W::Call(equals),
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("deployment.jar", linker)),
        W::Else,
        W::LocalGet(URL_LOCAL),
        W::Call(virtual_call(Builtin::Url, "getPath", STRING, linker)?),
        W::End,
        W::Call(crate::wasm::bytecode::instant::static_call(
            class,
            Builtin::UrlConnection,
            "guessContentTypeFromName",
            "(Ljava/lang/String;)Ljava/lang/String;",
            linker,
        )?),
        W::Return,
        W::End,
        W::Else,
        W::Call(concat::word("file", linker)),
        W::LocalGet(URL_LOCAL),
        W::Call(virtual_call(Builtin::Url, "getProtocol", STRING, linker)?),
        W::Call(equals),
        W::If(BlockType::Empty),
    ]);
    field(class, DELEGATE, 0, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(URL_LOCAL),
        W::Call(virtual_call(
            Builtin::Url,
            "openConnection",
            "()Ljava/net/URLConnection;",
            linker,
        )?),
        W::StructSet {
            struct_type_index: class,
            field_index: DELEGATE,
        },
        W::End,
    ]);
    field(class, DELEGATE, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::UrlConnection,
            "getHeaderField",
            "(Ljava/lang/String;)Ljava/lang/String;",
            linker,
        )?),
        W::Return,
        W::End,
        W::End,
        W::RefNull(NULL_REF),
    ]);
    Ok(vec![PAYLOAD, ValType::I64])
}

fn content_length<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ERROR: u32 = 1;
    const MEMBER: u32 = 2;
    exceptions::open_catch(code);
    file(linker, code)?;
    code.push(W::Drop);
    field(class, RESOLVED_ENTRY, 0, code);
    code.extend([W::LocalTee(MEMBER), W::RefIsNull, W::If(BlockType::Empty)]);
    if let Some(index) = archive_index(linker)?.1 {
        begin_nested(class, linker, code)?;
        nested_length(class, index, linker, code)?;
        code.extend([
            W::LocalTee(3),
            W::I64Const(0),
            W::I64GtS,
            W::If(BlockType::Empty),
            W::LocalGet(3),
            W::Return,
            W::End,
            W::End,
        ]);
    }
    field(class, ARCHIVE_LENGTH, 0, code);
    code.extend([
        W::Return,
        W::End,
        W::LocalGet(MEMBER),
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
        W::LocalTee(ERROR),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::IOException))),
        W::If(BlockType::Empty),
        W::I64Const(-1),
        W::Return,
        W::End,
        W::LocalGet(ERROR),
        W::Throw(TAG),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I64])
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
    const RUNTIME: u32 = 5;
    const VERSION: u32 = 6;
    const CACHE_URL: u32 = 7;
    const RESOURCE: u32 = 8;
    const EMBEDDED: u32 = 9;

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
        W::LocalTee(CACHE_URL),
        W::LocalSet(ADDRESS),
    ]);
    let equal = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    let versioned = linker.classes.target_release() >= 9;
    if versioned {
        // The cache key includes #runtime, while the deployment index and
        // JarFile.getName() refer to the underlying archive without it.
        code.push(W::Call(concat::word("runtime", linker)));
        field(class, ARCHIVE_URL, 0, code);
        code.extend([
            W::Call(virtual_call(Builtin::Url, "getRef", STRING, linker)?),
            W::Call(equal),
            W::LocalTee(RUNTIME),
            W::If(BlockType::Empty),
            W::LocalGet(ADDRESS),
            W::I32Const(0),
            W::LocalGet(ADDRESS),
            W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
            W::I32Const("#runtime".len() as i32),
            W::I32Sub,
            W::Call(virtual_call(
                Builtin::String,
                "substring",
                "(II)Ljava/lang/String;",
                linker,
            )?),
            W::LocalSet(ADDRESS),
            W::End,
        ]);
        url_version(class, RUNTIME, linker, code)?;
        code.push(W::LocalSet(VERSION));
    }
    // Resolve the deployment address once, independently of the number
    // of dependencies. A miss continues through the mounted-file path.
    let boot = linker.classes.separate_application_loader();
    let index = archive_index(linker)?.0;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.push(W::I64Const(index));
    code.extend(standard::text(ADDRESS, string, chars));
    code.extend([
        W::Call(linker.import(Import::JarUrlLookup)),
        W::LocalSet(EMBEDDED),
        W::LocalSet(RESOURCE),
    ]);
    if boot && versioned {
        code.extend([
            W::LocalGet(EMBEDDED),
            W::I32Const(7),
            W::I32And,
            W::I32Const(2),
            W::I32Eq,
            W::LocalGet(EMBEDDED),
            W::I32Const(5),
            W::I32Eq,
            W::I32Or,
            W::If(BlockType::Empty),
            W::Call(crate::wasm::bytecode::instant::static_call(
                class,
                JAR,
                "runtimeVersion",
                "()Ljava/lang/Runtime$Version;",
                linker,
            )?),
            W::LocalSet(VERSION),
            W::End,
            // An explicit jar:file:...!/ root opens the external archive
            // itself with the JDK runtime view. Only its children use the
            // nested JarFile implementation.
            W::LocalGet(EMBEDDED),
            W::I32Const(5),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::LocalSet(EMBEDDED),
            W::End,
        ]);
    }
    field(class, USE_CACHES, 0, code);
    code.push(W::If(BlockType::Empty));
    code.extend(standard::text(CACHE_URL, string, chars));
    code.extend([
        W::LocalGet(RESOURCE),
        W::StructNewDefault(jar),
        W::Call(linker.import(Import::JarUrlCacheGet)),
        W::LocalTee(OPENED),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    // A cached archive can still lack the requested entry. Keep it alive for
    // other connections when reporting that failure.
    check_entry(class, true, linker, code)?;
    set(class, connection::CONNECTED, W::I32Const(1), code);
    set(class, FILE, W::LocalGet(OPENED), code);
    code.extend([
        W::LocalGet(OPENED),
        W::Return,
        W::End,
        W::End,
        W::LocalGet(EMBEDDED),
        W::If(BlockType::Empty),
    ]);
    if boot {
        // URL_FILE kinds 2 and 3 are nested libraries, with or without
        // multi-release lookup. Bit 3 belongs to the enclosing archive.
        code.extend([
            W::LocalGet(EMBEDDED),
            W::I32Const(7),
            W::I32And,
            W::I32Const(2),
            W::I32Sub,
            W::I32Const(1),
            W::I32LeU,
            W::If(BlockType::Empty),
            W::LocalGet(RESOURCE),
            W::Call(linker.import(Import::ResourceZipOpenNested)),
            W::LocalSet(COUNT),
            W::LocalSet(NATIVE),
            W::Else,
        ]);
    }
    code.extend([
        W::LocalGet(RESOURCE),
        W::Call(linker.import(Import::ResourceZipOpen)),
        W::LocalSet(COUNT),
        W::LocalSet(NATIVE),
    ]);
    if boot {
        code.push(W::End);
    }
    code.extend([W::LocalGet(NATIVE), W::RefIsNull, W::If(BlockType::Empty)]);
    io_error("cannot open embedded JAR", linker, code);
    code.extend([
        W::End,
        W::LocalGet(ADDRESS),
        W::LocalGet(NATIVE),
        W::LocalGet(COUNT),
        W::RefNull(NULL_REF),
        W::I32Const(1),
        W::LocalGet(VERSION),
        W::I32Const(0),
        W::RefNull(HeapType::EXTERN),
        // Keep the URL handler kind so Boot can resolve logical entries
        // independently of the version reported by the public JarFile API.
        W::LocalGet(EMBEDDED),
        W::StructNew(jar),
        W::LocalSet(OPENED),
        W::Else,
    ]);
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
        W::I32Const(abi::LOCAL_JAR_FILE),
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
    if versioned {
        code.extend([
            W::LocalGet(OPENED),
            cast(jar),
            W::LocalGet(VERSION),
            W::StructSet {
                struct_type_index: jar,
                field_index: CONFIGURED_VERSION,
            },
            W::LocalGet(OPENED),
            cast(jar),
            W::I32Const(1),
            W::StructSet {
                struct_type_index: jar,
                field_index: URL_FILE,
            },
        ]);
    }
    code.push(W::End);
    check_entry(class, false, linker, code)?;
    field(class, USE_CACHES, 0, code);
    code.push(W::If(BlockType::Empty));
    linker.publish_shared_object(OPENED, code);
    code.extend(standard::text(CACHE_URL, string, chars));
    code.extend([W::LocalGet(RESOURCE), W::LocalGet(OPENED), cast(jar)]);
    field(jar, HANDLE, OPENED, code);
    code.extend([
        W::RefAsNonNull,
        W::Call(linker.import(Import::JarUrlCachePut)),
        W::End,
    ]);
    set(class, connection::CONNECTED, W::I32Const(1), code);
    set(class, FILE, W::LocalGet(OPENED), code);
    code.push(W::LocalGet(OPENED));
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::Ref(RefType::EXTERNREF),
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I64,
        ValType::I32,
    ])
}

// JarURLInputStream consults the connection on each close, including
// repeated closes after the caller changes the delegated cache setting.
pub(in crate::wasm::bytecode) fn close_jar_stream<R: Read + Seek>(
    connection: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.classes.load_builtin(LIVE);
    field(class, USE_CACHES, connection, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    field(class, FILE, connection, code);
    code.extend([W::Call(virtual_call(ZIP, "close", "()V", linker)?), W::End]);
    Ok(())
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
        W::LocalGet(0),
        cast(class),
        W::LocalGet(2),
    ]);
    field(class, ENTRY, 0, code);
    code.extend([
        W::Call(virtual_call(JAR, "getJarEntry", FIND_ENTRY, linker)?),
        W::StructSet {
            struct_type_index: class,
            field_index: RESOLVED_ENTRY,
        },
    ]);
    field(class, RESOLVED_ENTRY, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    if !shared {
        code.extend([
            W::LocalGet(2),
            W::Call(virtual_call(ZIP, "close", "()V", linker)?),
        ]);
    }
    throw(Builtin::FileNotFoundException, linker, code);
    // Root metadata must survive JarFile.close(), which clears HANDLE.
    code.extend([W::End, W::Else, W::LocalGet(0), cast(class)]);
    field(linker.classes.load_builtin(ZIP), HANDLE, 2, code);
    code.extend([
        W::RefAsNonNull,
        W::Call(linker.import(Import::ZipFileArchiveSize)),
        W::StructSet {
            struct_type_index: class,
            field_index: ARCHIVE_LENGTH,
        },
        W::End,
    ]);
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
