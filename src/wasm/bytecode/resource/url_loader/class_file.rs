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

    let bytes = linker.classes.load("[B")?;
    let input = linker.builtin_instance(Builtin::DataInputStream);
    let replace = virtual_call(Builtin::String, "replace", "(CC)Ljava/lang/String;", linker)?;
    let find = linker
        .special_call(
            class,
            &MethodRef {
                class: LOADER.name().into(),
                name: "findResource".into(),
                descriptor: RESOURCE.into(),
            },
            false,
        )?
        .0;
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
    code.extend([
        W::LocalGet(0),
        W::LocalGet(NAME),
        W::I32Const(i32::from(b'.')),
        W::I32Const(i32::from(b'/')),
        W::Call(replace),
        W::Call(concat::word(".class", linker)),
        W::Call(linker.concatenate_strings(2)),
        W::Call(find),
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
    code_source_url(RESOURCE_URL, CONNECTION, linker, code)?;
    let dot = virtual_call(Builtin::String, "lastIndexOf", "(I)I", linker)?;
    let substring = virtual_call(
        Builtin::String,
        "substring",
        "(II)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalSet(CODE_SOURCE),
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
        W::LocalGet(CONNECTION),
    ]);
    let jar = linker.classes.load_builtin(JAR_CONNECTION);
    linker.type_test(jar, code);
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
