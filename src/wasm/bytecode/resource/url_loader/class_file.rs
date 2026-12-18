//! Define a separate class identity from an indexed archive's real class bytes.

use super::*;
use crate::wasm::bytecode::{exceptions::TAG, resource::packages, security_domain};

pub(super) const CLASS: &str = "(Ljava/lang/String;)Ljava/lang/Class;";
const DEFINE: &str = "(Ljava/lang/String;[BIILjava/security/ProtectionDomain;)Ljava/lang/Class;";
const SOURCE: Builtin = Builtin::SecurityDomain(security_domain::Class::CodeSource);
const DOMAIN: Builtin = Builtin::SecurityDomain(security_domain::Class::ProtectionDomain);
const JAR_CONNECTION: Builtin = Builtin::JarUrlConnection;

pub(super) fn find<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const NAME: u32 = 1;
    const RESOURCE_URL: u32 = 2;
    const CONNECTION: u32 = 3;
    const STREAM: u32 = 4;
    const DATA: u32 = 5;
    const BYTE_COUNT: u32 = 6;
    const FAILURE: u32 = 7;
    const CODE_SOURCE: u32 = 8;
    const MANIFEST: u32 = 9;
    const PACKAGE: u32 = 10;
    const EXISTING: u32 = 11;
    const ATTRIBUTE: u32 = 12;
    const SEPARATOR: u32 = 13;
    const CURSOR: u32 = 14;

    let bytes = linker.classes.load("[B")?;
    let input = linker.builtin_instance(Builtin::DataInputStream);
    let replace = virtual_call(Builtin::String, "replace", "(CC)Ljava/lang/String;", linker)?;
    let define = linker
        .special_call(
            class,
            &MethodRef {
                class: Builtin::ClassLoader.name().into(),
                name: "defineClass".into(),
                descriptor: DEFINE.into(),
            },
            false,
        )?
        .0;
    let close = virtual_call(Builtin::InputStream, "close", "()V", linker)?;
    nonnull(NAME, linker, code);
    // Use the defining package for manifest and sealing checks as well.
    lookup::remap_name(NAME, false, linker, code)?;
    code.extend([
        W::LocalGet(NAME),
        W::I32Const(i32::from(b'.')),
        W::I32Const(i32::from(b'/')),
        W::Call(replace),
        W::Call(concat::word(".class", linker)),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(RESOURCE_URL),
    ]);
    resource_cursor::create(class, false, Some((RESOURCE_URL, CURSOR)), linker, code)?;
    code.extend([
        W::LocalTee(RESOURCE_URL),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    class_not_found(NAME, W::RefNull(NULL_REF), linker, code);
    code.push(W::End);

    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(RESOURCE_URL),
        W::Call(virtual_call(
            Builtin::Url,
            "openConnection",
            "()Ljava/net/URLConnection;",
            linker,
        )?),
        W::LocalTee(CONNECTION),
        W::I32Const(0),
        W::Call(virtual_call(
            Builtin::UrlConnection,
            "setUseCaches",
            "(Z)V",
            linker,
        )?),
        W::LocalGet(CONNECTION),
        W::Call(virtual_call(
            Builtin::UrlConnection,
            "getContentLength",
            "()I",
            linker,
        )?),
        W::LocalTee(BYTE_COUNT),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    class_not_found(NAME, W::RefNull(NULL_REF), linker, code);
    let ctor = constructor(
        class,
        Builtin::DataInputStream,
        "(Ljava/io/InputStream;)V",
        input,
        linker,
    )?;
    code.extend([
        W::End,
        W::LocalGet(BYTE_COUNT),
        W::ArrayNewDefault(bytes),
        W::LocalSet(DATA),
        W::LocalGet(CONNECTION),
        W::Call(virtual_call(
            Builtin::UrlConnection,
            "getInputStream",
            "()Ljava/io/InputStream;",
            linker,
        )?),
        W::LocalSet(STREAM),
    ]);
    // The search root selects the loader kind. A JAR subdirectory
    // still opens JarURLConnection, but has no manifest of its own.
    let cursor = linker.builtin_instance(resource_cursor::CURSOR);
    field(cursor, resource_cursor::ROOT, CURSOR, code);
    code.extend([
        W::LocalTee(CODE_SOURCE),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    code_source_url(RESOURCE_URL, CONNECTION, linker, code)?;
    code.extend([W::LocalSet(CODE_SOURCE), W::End]);
    if linker.web_payload.is_some() {
        field(cursor, resource_cursor::WEB_SOURCE, CURSOR, code);
        code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
        field(cursor, resource_cursor::WEB_SOURCE, CURSOR, code);
        code.extend([W::LocalSet(CODE_SOURCE), W::End]);
    }
    // An agent path owns the URLs, but the application loader owns the
    // package, sealing checks, protection domain and class definition.
    if linker.classes.has_launcher_agent() && linker.classes.system_loader().is_none() {
        code.extend([
            W::LocalGet(0),
            W::GlobalGet(super::super::agent_path::path(true, linker)),
            W::RefEq,
            W::If(BlockType::Empty),
            W::Call(linker.loader(SYSTEM)),
            W::LocalSet(0),
            W::End,
        ]);
    }

    let dot = virtual_call(Builtin::String, "lastIndexOf", "(I)I", linker)?;
    let substring = virtual_call(
        Builtin::String,
        "substring",
        "(II)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalGet(NAME),
        W::I32Const(i32::from(b'.')),
        W::Call(dot),
        W::LocalTee(SEPARATOR),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::LocalGet(NAME),
        W::I32Const(0),
        W::LocalGet(SEPARATOR),
        W::Call(substring),
        W::LocalSet(PACKAGE),
    ]);
    field(cursor, resource_cursor::ROOT, CURSOR, code);
    code.push(W::RefIsNull);
    // Boot treats a jar:nested:...!/ search root as an archive, even
    // though URLClassLoader normally treats trailing slashes as directories.
    // Its own manifest takes precedence over an exploded loader's fallback.
    if let Some(boot) = linker.classes.loaded(Builtin::BootJarUrlClassLoader.name()) {
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(boot)),
            W::LocalGet(CONNECTION),
            W::RefTestNonNull(HeapType::Concrete(linker.classes.load_builtin(JAR_CONNECTION))),
            W::I32And,
            W::If(BlockType::Result(ValType::I32)),
            W::LocalGet(CODE_SOURCE),
            W::Call(virtual_call(Builtin::Url, "getFile", STRING, linker)?),
            W::Call(concat::word("nested:", linker)),
            W::Call(virtual_call(
                Builtin::String,
                "startsWith",
                "(Ljava/lang/String;)Z",
                linker,
            )?),
            W::LocalGet(CODE_SOURCE),
            W::Call(virtual_call(Builtin::Url, "getFile", STRING, linker)?),
            W::Call(concat::word("!/", linker)),
            W::Call(virtual_call(
                Builtin::String,
                "endsWith",
                "(Ljava/lang/String;)Z",
                linker,
            )?),
            W::I32And,
            W::Else,
            W::I32Const(0),
            W::End,
            W::I32Or,
        ]);
    }
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(CONNECTION),
        W::Call(virtual_call(
            JAR_CONNECTION,
            "getManifest",
            "()Ljava/util/jar/Manifest;",
            linker,
        )?),
        W::LocalSet(MANIFEST),
        W::End,
    ]);
    packages::prepare_url_package(
        PACKAGE,
        MANIFEST,
        CODE_SOURCE,
        EXISTING,
        ATTRIBUTE,
        linker,
        code,
    )?;
    code.extend([
        W::End,
        W::StructNewDefault(input),
        W::LocalTee(FAILURE),
        W::LocalGet(STREAM),
        W::Call(ctor),
        W::LocalGet(FAILURE),
        W::LocalGet(DATA),
        W::Call(virtual_call(
            Builtin::DataInputStream,
            "readFully",
            "([B)V",
            linker,
        )?),
        W::LocalGet(STREAM),
        W::RefNull(NULL_REF),
        W::LocalSet(STREAM),
        W::Call(close),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(FAILURE),
        W::LocalGet(STREAM),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([W::LocalGet(STREAM), W::Call(close), W::Br(2)]);
    exceptions::close_catch(code);
    code.extend([W::Drop, W::End, W::End]);
    code.extend([
        W::LocalGet(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::IOException))),
        W::If(BlockType::Empty),
    ]);
    class_not_found(NAME, W::LocalGet(FAILURE), linker, code);
    code.extend([W::End, W::LocalGet(FAILURE), W::Throw(TAG), W::End]);

    code.extend([
        W::LocalGet(0),
        W::LocalGet(NAME),
        W::LocalGet(DATA),
        W::I32Const(0),
        W::LocalGet(BYTE_COUNT),
        W::LocalGet(CODE_SOURCE),
    ]);
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(SOURCE)),
        W::LocalGet(0),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::StructNew(linker.builtin_instance(DOMAIN)),
        W::Call(define),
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
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}

fn code_source_url<R: Read + Seek>(
    resource_url: u32,
    connection: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let application = application_location(linker);
    if let Some((location, prefix)) = &application {
        code.extend([
            W::LocalGet(resource_url),
            W::Call(virtual_call(
                Builtin::Url,
                "toExternalForm",
                STRING,
                linker,
            )?),
            W::Call(concat::word(prefix, linker)),
            W::Call(virtual_call(
                Builtin::String,
                "startsWith",
                "(Ljava/lang/String;)Z",
                linker,
            )?),
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        location_url(location, linker, code);
        code.push(W::Else);
    }
    code.extend([
        W::LocalGet(connection),
        W::Call(virtual_call(
            JAR_CONNECTION,
            "getJarFileURL",
            "()Ljava/net/URL;",
            linker,
        )?),
    ]);
    if application.is_some() {
        code.push(W::End);
    }
    Ok(())
}

fn class_not_found<R: Read + Seek>(
    name: u32,
    cause: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::ClassNotFoundException),
        cause,
        W::LocalGet(name),
        true,
    ));
    code.push(W::Throw(TAG));
}
