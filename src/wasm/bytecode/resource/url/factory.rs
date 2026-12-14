//! A VM-wide stream handler factory and the per-protocol Java handler cache.

use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    http, services,
};

pub(super) const FACTORY: Builtin = Builtin::UrlStreamHandlerFactory;
pub(super) const CREATE: &str = "(Ljava/lang/String;)Ljava/net/URLStreamHandler;";
const CACHE: Builtin = Builtin::Collections(Collection::HashMap);
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

pub(super) fn discovery<R: Read + Seek>(linker: &Linker<R>) -> bool {
    linker.classes.target_release() >= 9
        && linker
            .classes
            .declares_service(Builtin::Http(http::Class::UrlHandlerProvider))
}

pub(super) fn installed<R: Read + Seek>(linker: &mut Linker<R>) -> u32 {
    linker
        .object_constant(Builtin::Url, "streamHandlerFactory")
        .index
}

fn handlers<R: Read + Seek>(linker: &mut Linker<R>) -> u32 {
    linker
        .object_constant(Builtin::Url, "streamHandlerCache")
        .index
}

pub(super) fn set<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let factory = installed(linker);
    let cache = handlers(linker);
    let (map, init) = collections::constructor(class, CACHE, "()V", linker)?;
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
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::StructNewDefault(map),
        W::LocalTee(1),
        W::Call(init),
        W::LocalGet(1),
        W::End,
        W::GlobalSet(cache),
        W::LocalGet(0),
        W::GlobalSet(factory),
        W::End,
    ]);
    Ok(Body::new([PAYLOAD], code))
}

pub(in crate::wasm::bytecode) fn lookup<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let factory = installed(linker);
    let cache = handlers(linker);
    let owner = linker.classes.load_builtin(Builtin::Url);
    let signature = Signature {
        params: vec![Value::Ref(linker.runtime_string())],
        result: Some(Value::Ref(
            linker.classes.load_builtin(Builtin::UrlStreamHandler),
        )),
    };
    let compare = linker.string_equals();
    let get = virtual_call(CACHE, "get", GET, linker)?;
    let put = virtual_call(CACHE, "put", PUT, linker)?;
    let create = linker
        .virtual_call(
            owner,
            &MethodRef {
                class: FACTORY.name().into(),
                name: "createURLStreamHandler".into(),
                descriptor: CREATE.into(),
            },
            true,
        )?
        .0;
    let (cached, candidate) = (1, 2);
    let provider = Builtin::Http(http::Class::UrlHandlerProvider);
    let discovery = discovery(linker);
    let mut code = vec![W::Block(BlockType::Empty)];
    if !discovery {
        code.extend([W::GlobalGet(factory), W::RefIsNull, W::BrIf(0)]);
    }
    if linker.classes.target_release() >= 11 {
        for fixed in ["file", "jrt"] {
            code.extend([
                W::LocalGet(0),
                W::Call(concat::word(fixed, linker)),
                W::Call(compare),
                W::BrIf(0),
            ]);
        }
    }

    if discovery {
        let (map, init) = collections::constructor(owner, CACHE, "()V", linker)?;
        code.extend([
            W::GlobalGet(cache),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::StructNewDefault(map),
            W::LocalTee(cached),
            W::Call(init),
            W::LocalGet(cached),
            W::GlobalSet(cache),
            W::End,
        ]);
    }
    cached_handler(cache, get, cached, &mut code);
    code.extend([
        W::GlobalGet(factory),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::GlobalGet(factory),
        W::LocalGet(0),
        W::Call(create),
        W::LocalSet(candidate),
        W::End,
    ]);
    if discovery {
        // Explicit factories take precedence. Providers are queried in service order
        // and are not consulted for the built-in jar protocol.
        let iter = Builtin::Collections(Collection::Iterator);
        code.extend([
            W::LocalGet(candidate),
            W::RefIsNull,
            W::LocalGet(0),
            W::Call(concat::word("jar", linker)),
            W::Call(compare),
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        services::system_providers(owner, provider, linker, &mut code)?;
        code.extend([
            W::LocalSet(cached),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(cached),
            W::Call(virtual_call(iter, "hasNext", "()Z", linker)?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(cached),
            W::Call(virtual_call(iter, "next", "()Ljava/lang/Object;", linker)?),
            W::LocalGet(0),
            W::Call(create),
            W::LocalTee(candidate),
            W::RefIsNull,
            W::BrIf(0),
            W::End,
            W::End,
            W::End,
        ]);
    }
    // The factory runs outside the cache update and may call back into URL.
    // An already published handler wins even when this call produced another.
    cached_handler(cache, get, cached, &mut code);
    code.extend([
        W::LocalGet(candidate),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    for fallback in ["http", "https", "ftp", "jar", "mailto", "file"] {
        code.extend([
            W::LocalGet(0),
            W::Call(concat::word(fallback, linker)),
            W::Call(compare),
            W::If(BlockType::Empty),
            // The cache itself is a sentinel for the native default handler.
            W::GlobalGet(cache),
            W::LocalGet(0),
            W::GlobalGet(cache),
            W::Call(put),
            W::Drop,
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::Br(1),
        W::End,
        W::GlobalGet(cache),
        W::LocalGet(0),
        W::LocalGet(candidate),
        W::Call(put),
        W::Drop,
        W::LocalGet(candidate),
        W::Return,
        W::End,
        W::RefNull(NULL_REF),
        W::End,
    ]);
    Ok((signature, Body::new([PAYLOAD, PAYLOAD], code)))
}

fn cached_handler(cache: u32, get: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::GlobalGet(cache),
        W::LocalGet(0),
        W::Call(get),
        W::LocalTee(local),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(local),
        W::GlobalGet(cache),
        W::RefEq,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(local),
        W::Return,
        W::End,
    ]);
}
