//! URL content access and the default stream content handler.

mod flashpix;
mod media;
mod plain;

use super::*;
use crate::wasm::bytecode::collections::{self, Class as Collection};
use crate::wasm::bytecode::documents::{cast, nonnull};

pub(super) const ANY: &str = "()Ljava/lang/Object;";
pub(super) const TYPED: &str = "([Ljava/lang/Class;)Ljava/lang/Object;";

pub(super) const CREATE: &str = "(Ljava/lang/String;)Ljava/net/ContentHandler;";
pub(super) const HANDLE: &str = "(Ljava/net/URLConnection;)Ljava/lang/Object;";
pub(super) const HANDLE_TYPED: &str =
    "(Ljava/net/URLConnection;[Ljava/lang/Class;)Ljava/lang/Object;";

fn installed<R: Read + Seek>(linker: &mut Linker<R>) -> u32 {
    linker
        .object_constant(Builtin::UrlConnection, "contentHandlerFactory")
        .index
}

pub(super) fn install<R: Read + Seek>(
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let factory = installed(linker);
    code.extend([
        W::GlobalGet(factory),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::Error),
        W::Call(concat::word("factory already defined", linker)),
        &mut code,
    );
    code.extend([
        W::End,
        W::LocalGet(0),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    linker.publish_shared_object(0, &mut code);
    code.extend([W::LocalGet(0), W::GlobalSet(factory), W::End, W::End]);
    Ok(Body::new([], code))
}

pub(super) fn handler_typed<R: Read + Seek>(
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::ContentHandler,
            "getContent",
            HANDLE,
            linker,
        )?),
    ]);
    filter(2, linker, code)
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    typed: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let owner = linker.classes.builtin(class);
    let connection = Builtin::UrlConnection;
    if owner == Some(Builtin::Url) {
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Url,
                "openConnection",
                "()Ljava/net/URLConnection;",
                linker,
            )?),
        ]);
        if typed {
            code.push(W::LocalGet(1));
        }
        code.extend([
            W::Call(virtual_call(
                connection,
                "getContent",
                if typed { TYPED } else { ANY },
                linker,
            )?),
            W::End,
        ]);
        return Ok(Body::new([], code));
    }

    let stream = virtual_call(
        connection,
        "getInputStream",
        "()Ljava/io/InputStream;",
        linker,
    )?;
    let factory = installed(linker);
    let mime = if typed { 2 } else { 1 };
    let semi = mime + 1;
    let handler = mime + 2;
    // A custom connection must open its stream before resolving the MIME type.
    // Embedded entries already have a stream and need no second ZIP lookup.
    code.push(W::Block(BlockType::Empty));
    if owner == Some(connection) {
        let jar = linker
            .classes
            .load_builtin(Builtin::ArchiveJarUrlConnection);
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(jar)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(stream),
            W::Drop,
            W::End,
        ]);
    } else if owner == Some(Builtin::ArchiveUrlConnection) {
        code.extend([W::GlobalGet(factory), W::RefIsNull, W::BrIf(0)]);
    }
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            connection,
            "getContentType",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalTee(mime),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::UnknownServiceException),
        W::Call(concat::word("no content-type", linker)),
        &mut code,
    );
    // OpenJDK remembers fallback handlers by MIME type, even when selected
    // before factory registration. Application factory results are not cached.
    let cache = linker
        .object_constant(connection, "contentFallbackTypes")
        .index;
    let map = Builtin::Collections(Collection::HashMap);
    let (map_class, init) = collections::constructor(class, map, "()V", linker)?;
    let get = virtual_call(map, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", linker)?;
    let put = virtual_call(
        map,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    code.extend([
        W::End,
        W::LocalGet(mime),
        W::I32Const(i32::from(b';')),
        W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", linker)?),
        W::LocalTee(semi),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(mime),
        W::I32Const(0),
        W::LocalGet(semi),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(mime),
        W::End,
        W::GlobalGet(cache),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(map_class),
        W::LocalTee(handler),
        W::Call(init),
        W::LocalGet(handler),
        W::GlobalSet(cache),
        W::Else,
        W::GlobalGet(cache),
        W::LocalGet(mime),
        W::Call(get),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(1),
        W::End,
        W::Block(BlockType::Empty),
        W::GlobalGet(factory),
        W::RefIsNull,
        W::BrIf(0),
        W::GlobalGet(factory),
        W::LocalGet(mime),
        W::Call(virtual_call(
            Builtin::ContentHandlerFactory,
            "createContentHandler",
            CREATE,
            linker,
        )?),
        W::LocalTee(handler),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(handler),
        W::LocalGet(0),
    ]);
    if typed {
        code.push(W::LocalGet(1));
    }
    code.extend([
        W::Call(virtual_call(
            Builtin::ContentHandler,
            "getContent",
            if typed { HANDLE_TYPED } else { HANDLE },
            linker,
        )?),
        W::Return,
        W::End,
        W::GlobalGet(cache),
        W::LocalGet(mime),
        W::LocalGet(mime),
        W::Call(put),
        W::Drop,
        W::End,
    ]);
    media::image(class, typed, mime, semi, handler, linker, &mut code)?;
    media::audio(mime, handler, stream, linker, &mut code)?;
    plain::fallback(mime, handler, stream, linker, &mut code)?;
    code.push(W::End);
    if typed {
        return filter(1, linker, code);
    }
    code.push(W::End);
    Ok(Body::new([PAYLOAD, ValType::I32, PAYLOAD], code))
}

fn filter<R: Read + Seek>(
    types: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let (value, index, ty) = (types + 1, types + 2, types + 3);
    code.extend([W::I32Const(0), W::LocalSet(index)]);
    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    let test = virtual_call(
        Builtin::Class,
        "isInstance",
        "(Ljava/lang/Object;)Z",
        linker,
    )?;
    code.push(W::LocalSet(value));
    nonnull(types, linker, &mut code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(types),
        cast(classes),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(types),
        cast(classes),
        W::LocalGet(index),
        W::ArrayGet(classes),
        W::LocalSet(ty),
    ]);
    nonnull(ty, linker, &mut code);
    code.extend([
        W::LocalGet(ty),
        W::LocalGet(value),
        W::Call(test),
        W::If(BlockType::Empty),
        W::LocalGet(value),
        W::Return,
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::RefNull(NULL_REF),
        W::End,
    ]);
    Ok(Body::new([PAYLOAD, ValType::I32, PAYLOAD], code))
}

pub(super) const GET_MAP: &str = "()Ljava/net/FileNameMap;";

fn map_global<R: Read + Seek>(linker: &mut Linker<R>) -> u32 {
    linker
        .object_constant(Builtin::UrlConnection, "fileNameMap")
        .index
}

fn lookup<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(
        Builtin::FileNameMap,
        "getContentTypeFor",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )
}

pub(super) fn set_map<R: Read + Seek>(
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let map = map_global(linker);
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    linker.publish_shared_object(0, &mut code);
    code.extend([W::End, W::LocalGet(0), W::GlobalSet(map), W::End]);
    Ok(Body::new([], code))
}

pub(super) fn get_map<R: Read + Seek>(
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let map = map_global(linker);
    let wrapper = linker.builtin_instance(Builtin::DefaultFileNameMap);
    let init = linker.import(Import::UrlMimeInit);
    let release = i32::from(linker.classes.target_release());
    if linker.classes.target_release() == 8 {
        // Java 8 returns a fresh wrapper capturing the table at lookup time.
        // Once the system table has been loaded, setting null leaves it absent.
        let loaded = linker
            .object_constant(Builtin::UrlConnection, "fileNameMapLoaded")
            .index;
        code.extend([
            W::StructNewDefault(wrapper),
            W::LocalSet(0),
            W::LocalGet(0),
            cast(wrapper),
            W::GlobalGet(map),
            W::StructSet {
                struct_type_index: wrapper,
                field_index: 0,
            },
            W::GlobalGet(map),
            W::RefIsNull,
            W::GlobalGet(loaded),
            W::RefIsNull,
            W::I32And,
            W::If(BlockType::Empty),
            W::I32Const(release),
            W::Call(init),
            W::LocalGet(0),
            cast(wrapper),
            W::I32Const(1),
            W::StructSet {
                struct_type_index: wrapper,
                field_index: 1,
            },
            W::LocalGet(0),
            W::GlobalSet(loaded),
            W::LocalGet(0),
            W::GlobalSet(map),
            W::End,
            W::LocalGet(0),
            W::End,
        ]);
        return Ok(Body::new([PAYLOAD], code));
    }
    code.extend([
        W::GlobalGet(map),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(release),
        W::Call(init),
        W::StructNewDefault(wrapper),
        W::GlobalSet(map),
        W::End,
        W::GlobalGet(map),
        W::End,
    ]);
    Ok(Body::new([], code))
}

pub(super) fn guess_name<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let get = crate::wasm::bytecode::instant::static_call(
        class,
        Builtin::UrlConnection,
        "getFileNameMap",
        GET_MAP,
        linker,
    )?;
    code.extend([
        W::Call(get),
        W::LocalGet(0),
        W::Call(lookup(linker)?),
        W::End,
    ]);
    Ok(Body::new([], code))
}

pub(super) fn guess<R: Read + Seek>(
    stream: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let buffer = if stream { 1 } else { 2 };
    let index = buffer + 1;
    if !stream && linker.classes.target_release() == 8 {
        let wrapper = linker.classes.load_builtin(Builtin::DefaultFileNameMap);
        code.extend([
            W::LocalGet(0),
            cast(wrapper),
            W::StructGet {
                struct_type_index: wrapper,
                field_index: 1,
            },
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            cast(wrapper),
            W::StructGet {
                struct_type_index: wrapper,
                field_index: 0,
            },
            W::LocalSet(buffer),
        ]);
        nonnull(buffer, linker, &mut code);
        code.extend([
            W::LocalGet(buffer),
            W::LocalGet(1),
            W::Call(lookup(linker)?),
            W::Return,
            W::End,
        ]);
    }
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    nonnull(if stream { 0 } else { 1 }, linker, &mut code);
    if stream {
        let input = Builtin::InputStream;
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(input, "markSupported", "()Z", linker)?),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
            W::LocalGet(0),
            W::I32Const(16),
            W::Call(virtual_call(input, "mark", "(I)V", linker)?),
        ]);
        read_prefix(0, buffer, index, linker, &mut code)?;
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(input, "reset", "()V", linker)?),
        ]);
        flashpix::probe(chars, linker, &mut code)?;
        code.extend([
            W::LocalGet(buffer),
            cast(chars),
            W::I32Const(abi::MIME_PREFIX),
        ]);
    } else {
        code.push(W::LocalGet(1));
        code.extend(crate::wasm::bytecode::standard::backing(string, chars));
        code.push(W::I32Const(abi::MIME_NAME));
    }
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::UrlText)),
        W::LocalSet(buffer),
    ]);
    ordinary::optional_text(buffer, chars, string, &mut code);
    code.push(W::End);
    let mut locals = vec![PAYLOAD, ValType::I32];
    if stream {
        locals.extend(flashpix::LOCALS);
    }
    Ok(Body::new(locals, code))
}

// A JAR connection uses a private entry stream, so it can inspect the same
// prefix without requiring mark/reset support on the ZIP stream.
pub(super) fn read_prefix<R: Read + Seek>(
    stream: u32,
    buffer: u32,
    index: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    code.extend([
        // Each read is an int. Preserve EOF as 0xffff, distinct from 0xff.
        W::I32Const(16),
        W::ArrayNewDefault(chars),
        W::LocalSet(buffer),
        W::Loop(BlockType::Empty),
        W::LocalGet(buffer),
        cast(chars),
        W::LocalGet(index),
        W::LocalGet(stream),
        W::Call(virtual_call(Builtin::InputStream, "read", "()I", linker)?),
        W::ArraySet(chars),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(index),
        W::I32Const(16),
        W::I32LtU,
        W::BrIf(0),
        W::End,
    ]);
    Ok(())
}
