//! Protocol handlers attached to individual Java URL values.

use super::*;
use crate::java::classfile::{ABSTRACT, PROTECTED, SYNCHRONIZED};
use crate::wasm::bytecode::{
    boxing::Primitive, documents::cast, resource::optional_chars, standard,
};

pub(in crate::wasm::bytecode) const FIELD: u32 = 4;
pub(super) const OPEN_PROXY: &str = "(Ljava/net/URL;Ljava/net/Proxy;)Ljava/net/URLConnection;";
const OPEN: &str = "(Ljava/net/URL;)Ljava/net/URLConnection;";
const PARSE: &str = "(Ljava/net/URL;Ljava/lang/String;II)V";
const EXTERNAL: &str = "(Ljava/net/URL;)Ljava/lang/String;";
const COMPARE: &str = "(Ljava/net/URL;Ljava/net/URL;)Z";
const HASH: &str = "(Ljava/net/URL;)I";
const HOST_ADDRESS: &str = "(Ljava/net/URL;)Ljava/net/InetAddress;";
const SET_PARTS: &str = "(Ljava/net/URL;Ljava/lang/String;Ljava/lang/String;ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
const STRING: &str = "()Ljava/lang/String;";
const PARTS: &str = "[Ljava/lang/Object;";
const INTEGER: Builtin = Builtin::Wrapper(Primitive::Int);
const INET: Builtin = Builtin::Http(super::super::super::http::Class::InetAddress);
const HANDLER: Builtin = Builtin::UrlStreamHandler;
const GET: [&str; 6] = [
    "getHost",
    "getAuthority",
    "getPath",
    "getFile",
    "getQuery",
    "getRef",
];
const GET_USER_INFO: &str = "getUserInfo";
const HASH_SLOT: i32 = 8;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Constructor,
    Open,
    OpenProxy,
    Parse,
    Set(bool),
    External,
    SameFile,
    Equals,
    Hash,
    DefaultPort,
    HostsEqual,
    HostAddress,
}

use Builtin::{self as Class, UrlStreamHandler};

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode) fn] class, name, descriptor => Self;
        (UrlStreamHandler, "<init>", "()V") => Self::Constructor,
        (UrlStreamHandler, "openConnection", OPEN) => Self::Open,
        (UrlStreamHandler, "openConnection", OPEN_PROXY) => Self::OpenProxy,
        (UrlStreamHandler, "parseURL", PARSE) => Self::Parse,
        (UrlStreamHandler, "setURL", "(Ljava/net/URL;Ljava/lang/String;Ljava/lang/String;ILjava/lang/String;Ljava/lang/String;)V") => Self::Set(false),
        (UrlStreamHandler, "setURL", SET_PARTS) => Self::Set(true),
        (UrlStreamHandler, "toExternalForm", EXTERNAL) => Self::External,
        (UrlStreamHandler, "equals", COMPARE) => Self::Equals,
        (UrlStreamHandler, "sameFile", COMPARE) => Self::SameFile,
        (UrlStreamHandler, "hashCode", HASH) => Self::Hash,
        (UrlStreamHandler, "getDefaultPort", "()I") => Self::DefaultPort,
        (UrlStreamHandler, "hostsEqual", COMPARE) => Self::HostsEqual,
        (UrlStreamHandler, "getHostAddress", HOST_ADDRESS) => Self::HostAddress,
    }

    pub(in crate::wasm::bytecode) fn access(self) -> u16 {
        if matches!(self, Self::Constructor) {
            return crate::java::classfile::PUBLIC;
        }
        PROTECTED
            | match self {
                Self::Open => ABSTRACT,
                Self::HostAddress => SYNCHRONIZED,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let url = linker.classes.load_builtin(Builtin::Url);
        let locals = match self {
            Self::Constructor => {
                let parent = linker.classes.load_builtin(Builtin::Object);
                let ctor = linker.construct(
                    class,
                    &reference(Builtin::Object, "<init>", "()V"),
                    parent,
                    class,
                )?;
                if let Some(ctor) = ctor {
                    code.extend([W::LocalGet(0), W::Call(ctor)]);
                }
                Vec::new()
            }
            Self::OpenProxy => {
                for (slot, message) in [(1, "null url"), (2, "null proxy")] {
                    code.extend([W::LocalGet(slot), W::RefIsNull, W::If(BlockType::Empty)]);
                    exceptions::throw_new_with_message(
                        linker.exception(Builtin::IllegalArgumentException),
                        W::Call(concat::word(message, linker)),
                        &mut code,
                    );
                    code.push(W::End);
                }
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::UnsupportedOperationException),
                    W::Call(concat::word("Method not implemented.", linker)),
                    &mut code,
                );
                Vec::new()
            }
            Self::Open => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Parse => {
                parse_default(url, Some(0), 1, 2, 3, 4, 5, linker, &mut code)?;
                parse_locals().to_vec()
            }
            Self::Set(with_parts) => {
                if with_parts {
                    set_parts(url, linker, &mut code)?
                } else {
                    set_file(url, linker, &mut code)?
                }
            }
            Self::External => {
                external(1, 2, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::Equals | Self::SameFile | Self::HostsEqual => {
                comparison(self, linker, &mut code)?
            }
            Self::Hash => hash(linker, &mut code)?,
            Self::DefaultPort => {
                code.push(W::I32Const(-1));
                Vec::new()
            }
            Self::HostAddress => host_address(linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn reference(owner: Builtin, name: &str, descriptor: &str) -> MethodRef {
    MethodRef {
        class: owner.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    }
}

pub(super) fn handler_call<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let caller = linker.classes.load_builtin(Builtin::Url);
    Ok(linker
        .virtual_call(caller, &reference(HANDLER, name, descriptor), false)?
        .0)
}

fn getter<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(local),
        W::Call(virtual_call(Builtin::Url, name, descriptor, linker)?),
    ]);
    Ok(())
}

fn store(class: u32, slot: u32, code: &mut Vec<W<'static>>) {
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: slot,
    });
}

fn assign(class: u32, receiver: u32, slot: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(receiver), cast(class), value]);
    store(class, slot, code);
}

fn check_owner<R: Read + Seek>(url: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    field(url, FIELD, 1, code);
    code.extend([W::LocalGet(0), W::RefEq, W::I32Eqz, W::If(BlockType::Empty)]);
    let detail = W::Call(concat::word(
        "handler for url different from this handler",
        linker,
    ));
    exceptions::throw_new_with_message(linker.exception(Builtin::SecurityException), detail, code);
    code.push(W::End);
}

fn empty<R: Read + Seek>(linker: &mut Linker<R>) -> W<'static> {
    W::Call(linker.string_literal(&[]).1)
}

fn box_port<R: Read + Seek>(from: u32, linker: &mut Linker<R>) -> Result<W<'static>> {
    Ok(W::Call(linker.call(
        from,
        &reference(INTEGER, "valueOf", "(I)Ljava/lang/Integer;"),
        false,
    )?))
}

// Build the component array in getter order. Slot 8 caches the handler's hash.
fn install<R: Read + Seek>(
    class: u32,
    url: u32,
    [host, authority, path, query, reference, user_info, port]: [W<'static>; 7],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load(PARTS)?;
    let value = box_port(class, linker)?;
    code.extend([
        W::LocalGet(url),
        cast(class),
        host,
        authority,
        path.clone(),
        query.clone(),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        path.clone(),
        W::Else,
        path.clone(),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("null", linker)),
        W::Else,
        path,
        W::End,
        W::Call(concat::word("?", linker)),
        query.clone(),
        W::Call(linker.concatenate_strings(3)),
        W::End,
        query,
        reference,
        port,
        value,
        user_info,
        W::RefNull(NULL_REF),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 9,
        },
    ]);
    store(class, 3, code);
    Ok(())
}

fn parse_locals() -> [ValType; 8] {
    [
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ]
}

fn parse_default<R: Read + Seek>(
    class: u32,
    handler: Option<u32>,
    url: u32,
    spec: u32,
    start: u32,
    limit: u32,
    first: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let reference = first;
    let status = first + 1;
    let host = first + 2;
    let authority = first + 3;
    let path = first + 4;
    let query = first + 5;
    let user = first + 6;
    let port = first + 7;
    let chars = linker.classes.load("[C")?;
    let parts = linker.classes.load(PARTS)?;
    let string = linker.runtime_string();
    getter("getRef", STRING, url, linker, code)?;
    code.push(W::LocalSet(reference));
    field(class, 3, url, code);
    code.extend([cast(parts), W::LocalGet(spec)]);
    code.extend(standard::backing(string, chars));
    code.extend([
        W::LocalGet(start),
        W::LocalGet(limit),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::UrlHandlerParse)),
    ]);
    code.extend((status..=port).rev().map(W::LocalSet));
    for local in host..=user {
        ordinary::optional_text(local, chars, string, code);
        code.push(W::LocalSet(local));
    }
    for (failure, kind) in [
        (1, Builtin::IllegalArgumentException),
        (2, Builtin::StringIndexOutOfBoundsException),
    ] {
        code.extend([
            W::LocalGet(status),
            W::I32Const(failure),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(linker.exception(kind), W::LocalGet(host), code);
        code.push(W::End);
    }
    if let Some(handler) = handler {
        code.extend([W::LocalGet(handler), W::LocalGet(url)]);
        getter("getProtocol", STRING, url, linker, code)?;
        code.extend([host, port, authority, user, path, query, reference].map(W::LocalGet));
        code.push(W::Call(handler_call("setURL", SET_PARTS, linker)?));
    } else {
        install(
            class,
            url,
            [host, authority, path, query, reference, user, port].map(W::LocalGet),
            linker,
            code,
        )?;
    }
    Ok(())
}

pub(super) fn construct<R: Read + Seek>(
    class: u32,
    explicit: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let first = if explicit { 4 } else { 3 };
    let (status, start, limit, context) = (first, first + 1, first + 2, first + 3);
    let (protocol, reference, handler, failure) = (first + 4, first + 5, first + 6, first + 7);
    let (host, authority, path, query, user, port) = (
        first + 8,
        first + 9,
        first + 10,
        first + 11,
        first + 12,
        first + 13,
    );
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let ordinary = linker.native_url_constructor();
    optional_chars(2, string, chars, &mut code);
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    for (name, local) in [("getProtocol", protocol), ("getPath", path)] {
        getter(name, STRING, 1, linker, &mut code)?;
        code.push(W::LocalSet(local));
    }
    code.push(W::End);
    optional_chars(protocol, string, chars, &mut code);
    optional_chars(path, string, chars, &mut code);
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::UrlHandlerStart)),
    ]);
    code.extend((status..=reference).rev().map(W::LocalSet));
    code.extend([W::RefNull(NULL_REF), W::LocalSet(path)]);
    ordinary::optional_text(protocol, chars, string, &mut code);
    code.push(W::LocalSet(protocol));
    code.extend([W::LocalGet(status), W::If(BlockType::Empty)]);
    code.extend([
        W::LocalGet(status),
        W::I32Const(2),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::NullPointerException),
        W::RefNull(NULL_REF),
        W::LocalGet(protocol),
        true,
    ));
    code.extend([W::Else, W::RefNull(NULL_REF), W::End, W::LocalSet(failure)]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::MalformedURLException),
        W::LocalGet(failure),
        W::LocalGet(protocol),
        true,
    ));
    code.extend([W::Throw(TAG), W::End]);
    ordinary::optional_text(reference, chars, string, &mut code);
    code.push(W::LocalSet(reference));
    if explicit {
        code.extend([W::LocalGet(3), W::LocalSet(handler)]);
    }
    code.extend([
        W::LocalGet(handler),
        W::RefIsNull,
        W::LocalGet(context),
        W::I32Const(0),
        W::I32Ne,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    field(class, FIELD, 1, &mut code);
    code.extend([W::LocalSet(handler), W::End]);
    code.extend([
        W::LocalGet(handler),
        W::RefIsNull,
        W::LocalGet(context),
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(&mut code);
    code.extend([
        W::LocalGet(protocol),
        W::Call(linker.url_handler_lookup()),
        W::LocalSet(handler),
        W::Br(2),
    ]);
    exceptions::close_catch(&mut code);
    rethrow_malformed(failure, protocol, linker, &mut code)?;
    code.extend([W::End, W::End]);
    code.extend([
        W::LocalGet(handler),
        W::RefIsNull,
        W::LocalGet(context),
        W::I32Const(2),
        W::I32Ne,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(2),
        W::Call(ordinary),
        W::Return,
        W::End,
        W::I32Const(-1),
        W::LocalSet(port),
        W::LocalGet(context),
        W::I32Const(2),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    // A built-in jar handler resolves against the entry, not the outer URL.
    code.extend([
        W::LocalGet(handler),
        W::RefIsNull,
        W::Call(concat::word("jar", linker)),
        W::LocalGet(protocol),
        W::Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    getter("getFile", STRING, 1, linker, &mut code)?;
    code.push(W::LocalSet(path));
    code.push(W::LocalGet(0));
    for local in [path, 2] {
        code.extend(standard::text(local, string, chars));
    }
    code.extend([
        W::LocalGet(start),
        W::Call(linker.import(Import::JarUrlResolve)),
        cast(chars),
        W::StructNew(string),
        W::Call(ordinary),
        W::Return,
        W::End,
    ]);
    for (name, local) in [
        (GET[0], host),
        (GET[1], authority),
        (GET[2], path),
        (GET_USER_INFO, user),
    ] {
        getter(name, STRING, 1, linker, &mut code)?;
        code.push(W::LocalSet(local));
    }
    getter("getPort", "()I", 1, linker, &mut code)?;
    code.extend([
        W::LocalSet(port),
        W::LocalGet(start),
        W::LocalGet(limit),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    getter("getQuery", STRING, 1, linker, &mut code)?;
    code.extend([
        W::LocalSet(query),
        W::LocalGet(reference),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    getter("getRef", STRING, 1, linker, &mut code)?;
    code.extend([W::LocalSet(reference), W::End, W::End, W::End]);
    for (slot, value) in [
        (0, W::I32Const(parts::ENTRY)),
        (2, W::LocalGet(protocol)),
        (FIELD, W::LocalGet(handler)),
    ] {
        assign(class, 0, slot, value, &mut code);
    }
    install(
        class,
        0,
        [host, authority, path, query, reference, user, port].map(W::LocalGet),
        linker,
        &mut code,
    )?;

    let parse = handler_call("parseURL", PARSE, linker)?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(&mut code);
    code.extend([W::LocalGet(handler), W::RefIsNull, W::If(BlockType::Empty)]);
    parse_default(
        class,
        None,
        0,
        2,
        start,
        limit,
        first + 14,
        linker,
        &mut code,
    )?;
    code.extend([W::LocalGet(0), cast(class)]);
    external(0, failure, linker, &mut code)?;
    store(class, 1, &mut code);
    if linker.classes.separate_application_loader() {
        ordinary::protocol(class, "nested", linker, &mut code)?;
        // A reference or query belongs to the URL components and is
        // not an archive entry. Preserve the parsed URL in that case.
        for component in ["getRef", "getQuery"] {
            getter(component, STRING, 0, linker, &mut code)?;
            code.extend([W::RefIsNull, W::I32And]);
        }
        code.extend([W::If(BlockType::Empty), W::LocalGet(0)]);
        field(class, 1, 0, &mut code);
        code.extend([W::Call(ordinary), W::End]);
    }
    code.push(W::Else);
    code.extend([
        W::LocalGet(handler),
        W::LocalGet(0),
        W::LocalGet(2),
        W::LocalGet(start),
        W::LocalGet(limit),
        W::Call(parse),
        W::End,
        W::Br(2),
    ]);
    exceptions::close_catch(&mut code);
    rethrow_malformed(failure, protocol, linker, &mut code)?;
    code.extend([W::End, W::End]);
    let mut locals = vec![ValType::I32; 4];
    locals.extend([PAYLOAD; 9]);
    locals.push(ValType::I32);
    locals.extend(parse_locals());
    Ok(Body::new(locals, code))
}

fn rethrow_malformed<R: Read + Seek>(
    failure: u32,
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let malformed = linker.exception(Builtin::MalformedURLException);
    let exception = linker.exception(Builtin::Exception);
    code.extend([
        W::LocalTee(failure),
        W::RefTestNonNull(HeapType::Concrete(exception)),
        W::LocalGet(failure),
        W::RefTestNonNull(HeapType::Concrete(malformed)),
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(failure),
        W::Call(virtual_call(
            Builtin::Throwable,
            "getMessage",
            STRING,
            linker,
        )?),
        W::LocalSet(message),
    ]);
    code.extend(exceptions::new_throwable(
        malformed,
        W::LocalGet(failure),
        W::LocalGet(message),
        true,
    ));
    code.extend([W::Throw(TAG), W::End, W::LocalGet(failure), W::Throw(TAG)]);
    Ok(())
}

fn external<R: Read + Seek>(
    url: u32,
    text: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    getter("getProtocol", STRING, url, linker, code)?;
    code.push(W::Call(concat::word(":", linker)));
    for (name, prefix) in [
        ("getAuthority", "//"),
        ("getPath", ""),
        ("getQuery", "?"),
        ("getRef", "#"),
    ] {
        getter(name, STRING, url, linker, code)?;
        code.extend([
            W::LocalTee(text),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            empty(linker),
            W::Else,
        ]);
        if name == "getAuthority" {
            let is_empty = virtual_call(Builtin::String, "isEmpty", "()Z", linker)?;
            code.extend([
                W::LocalGet(text),
                W::Call(is_empty),
                W::If(BlockType::Result(PAYLOAD)),
                empty(linker),
                W::Else,
            ]);
        }
        if prefix.is_empty() {
            code.push(W::LocalGet(text));
        } else {
            code.extend([
                W::Call(concat::word(prefix, linker)),
                W::LocalGet(text),
                W::Call(linker.concatenate_strings(2)),
            ]);
        }
        if name == "getAuthority" {
            code.push(W::End);
        }
        code.push(W::End);
    }
    code.push(W::Call(linker.concatenate_strings(6)));
    Ok(())
}

fn set_parts<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check_owner(class, linker, code);
    install(
        class,
        1,
        [3, 5, 7, 8, 9, 6, 4].map(W::LocalGet),
        linker,
        code,
    )?;
    Ok(Vec::new())
}

fn set_file<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const AUTHORITY: u32 = 7;
    const USER: u32 = 8;
    const PATH: u32 = 9;
    const QUERY: u32 = 10;
    const INDEX: u32 = 11;
    let is_empty = virtual_call(Builtin::String, "isEmpty", "()Z", linker)?;
    let last = virtual_call(Builtin::String, "lastIndexOf", "(I)I", linker)?;
    let prefix = virtual_call(
        Builtin::String,
        "substring",
        "(II)Ljava/lang/String;",
        linker,
    )?;
    let suffix = virtual_call(
        Builtin::String,
        "substring",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let render_port = linker.call(
        class,
        &reference(INTEGER, "toString", "(I)Ljava/lang/String;"),
        false,
    )?;
    code.extend([
        W::LocalGet(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::Call(is_empty),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(3),
        W::Else,
        W::LocalGet(3),
        W::Call(concat::word(":", linker)),
        W::LocalGet(4),
        W::Call(render_port),
        W::Call(linker.concatenate_strings(3)),
        W::End,
        W::LocalSet(AUTHORITY),
        W::LocalGet(3),
        W::I32Const(i32::from(b'@')),
        W::Call(last),
        W::LocalTee(INDEX),
        W::I32Const(-1),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::I32Const(0),
        W::LocalGet(INDEX),
        W::Call(prefix),
        W::LocalSet(USER),
        W::LocalGet(3),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::Call(suffix),
        W::LocalSet(3),
        W::End,
        W::End,
        W::End,
        W::LocalGet(5),
        W::LocalTee(PATH),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(5),
        W::I32Const(i32::from(b'?')),
        W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", linker)?),
        W::LocalTee(INDEX),
        W::I32Const(-1),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(5),
        W::I32Const(0),
        W::LocalGet(INDEX),
        W::Call(prefix),
        W::LocalSet(PATH),
        W::LocalGet(5),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::Call(suffix),
        W::LocalSet(QUERY),
        W::End,
        W::End,
    ]);
    code.extend([0, 1, 2, 3, 4, AUTHORITY, USER, PATH, QUERY, 6].map(W::LocalGet));
    code.push(W::Call(handler_call("setURL", SET_PARTS, linker)?));
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}

fn nullable_equals<R: Read + Seek>(
    left: u32,
    right: u32,
    case_insensitive: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (name, descriptor) = if case_insensitive {
        ("equalsIgnoreCase", "(Ljava/lang/String;)Z")
    } else {
        ("equals", "(Ljava/lang/Object;)Z")
    };
    let equals = virtual_call(Builtin::String, name, descriptor, linker)?;
    code.extend([
        W::LocalGet(left),
        W::LocalGet(right),
        W::RefEq,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(left),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(left),
        W::LocalGet(right),
        W::Call(equals),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn comparison<R: Read + Seek>(
    method: Method,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let fields: &[(&str, bool)] = match method {
        Method::Equals => &[("getRef", false)],
        Method::SameFile => &[("getProtocol", true), ("getFile", false)],
        Method::HostsEqual => &[("getHost", true)],
        _ => unreachable!(),
    };
    if matches!(method, Method::HostsEqual) {
        let address = handler_call("getHostAddress", HOST_ADDRESS, linker)?;
        for (url, slot) in [(1, 3), (2, 4)] {
            code.extend([
                W::LocalGet(0),
                W::LocalGet(url),
                W::Call(address),
                W::LocalSet(slot),
            ]);
        }
        code.extend([
            W::LocalGet(3),
            W::RefIsNull,
            W::LocalGet(4),
            W::RefIsNull,
            W::I32Or,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(3),
            W::LocalGet(4),
            W::Call(virtual_call(
                INET,
                "equals",
                "(Ljava/lang/Object;)Z",
                linker,
            )?),
            W::Return,
            W::End,
        ]);
    }
    for &(name, ignore_case) in fields {
        getter(name, STRING, 1, linker, code)?;
        code.push(W::LocalSet(3));
        getter(name, STRING, 2, linker, code)?;
        code.push(W::LocalSet(4));
        nullable_equals(3, 4, ignore_case, linker, code)?;
        if !matches!(method, Method::HostsEqual) {
            code.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
        }
    }
    if matches!(method, Method::Equals) {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(handler_call("sameFile", COMPARE, linker)?),
        ]);
    } else if matches!(method, Method::SameFile) {
        for url in [1, 2] {
            getter("getPort", "()I", url, linker, code)?;
            code.extend([
                W::LocalTee(5),
                W::I32Const(-1),
                W::I32Eq,
                W::If(BlockType::Result(ValType::I32)),
            ]);
            getter("getDefaultPort", "()I", url, linker, code)?;
            code.extend([W::Else, W::LocalGet(5), W::End]);
        }
        code.extend([
            W::I32Ne,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(handler_call("hostsEqual", COMPARE, linker)?),
        ]);
    }
    let mut locals = vec![PAYLOAD; 2];
    if matches!(method, Method::SameFile) {
        locals.push(ValType::I32);
    }
    Ok(locals)
}

fn host_address<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    getter("getHost", STRING, 1, linker, code)?;
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(2),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", linker)?),
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    let from = linker.classes.load_builtin(HANDLER);
    let resolve = linker.call(
        from,
        &reference(
            INET,
            "getByName",
            "(Ljava/lang/String;)Ljava/net/InetAddress;",
        ),
        false,
    )?;
    exceptions::open_catch(code);
    code.extend([W::LocalGet(2), W::Call(resolve), W::Return]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(2));
    let unknown = linker.classes.load_builtin(Builtin::Crypto(
        super::super::super::crypto::Class::UnknownHostException,
    ));
    let denied = linker.classes.load_builtin(Builtin::SecurityException);
    code.extend([
        W::LocalGet(2),
        W::RefTestNonNull(HeapType::Concrete(unknown)),
        W::LocalGet(2),
        W::RefTestNonNull(HeapType::Concrete(denied)),
        W::I32Or,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(2),
        W::Throw(TAG),
    ]);
    Ok(vec![PAYLOAD])
}

pub(super) fn hash_components<R: Read + Seek>(
    url: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let text_hash = virtual_call(Builtin::String, "hashCode", "()I", linker)?;
    code.push(W::I32Const(0));
    for name in ["getProtocol", "getFile", "getRef"] {
        getter(name, STRING, url, linker, code)?;
        code.extend([
            W::LocalTee(scratch),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(0),
            W::Else,
            W::LocalGet(scratch),
            W::Call(text_hash),
            W::End,
            W::I32Add,
        ]);
    }
    Ok(())
}

fn hash<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let text_hash = virtual_call(Builtin::String, "hashCode", "()I", linker)?;
    let addr = handler_call("getHostAddress", HOST_ADDRESS, linker)?;
    let inet_hash = virtual_call(INET, "hashCode", "()I", linker)?;
    hash_components(1, 2, linker, code)?;
    getter("getPort", "()I", 1, linker, code)?;
    code.extend([
        W::LocalTee(3),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(0),
        W::Call(handler_call("getDefaultPort", "()I", linker)?),
        W::Else,
        W::LocalGet(3),
        W::End,
        W::I32Add,
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(addr),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    getter("getHost", STRING, 1, linker, code)?;
    let lowercase = virtual_call(Builtin::String, "toLowerCase", STRING, linker)?;
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(2),
        W::Call(lowercase),
        W::Call(text_hash),
        W::End,
        W::Else,
        W::LocalGet(2),
        W::Call(inet_hash),
        W::End,
        W::I32Add,
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

pub(super) fn dispatch<R: Read + Seek>(
    method: UrlMethod,
    url: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<bool> {
    let (name, descriptor) = match method {
        UrlMethod::FullAddress => ("toExternalForm", EXTERNAL),
        UrlMethod::DefaultPort => ("getDefaultPort", "()I"),
        UrlMethod::OpenStream | UrlMethod::OpenConnection => ("openConnection", OPEN),
        UrlMethod::Equals => ("equals", COMPARE),
        UrlMethod::SameFile => ("sameFile", COMPARE),
        UrlMethod::HashCode => ("hashCode", HASH),
        _ => return Ok(false),
    };
    field(url, FIELD, 0, code);
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    if matches!(method, UrlMethod::Equals) {
        code.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(url)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }
    let array = linker.classes.load(PARTS)?;
    if matches!(method, UrlMethod::HashCode) {
        field(url, 3, 0, code);
        code.extend([
            cast(array),
            W::I32Const(HASH_SLOT),
            W::ArrayGet(array),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        field(url, 3, 0, code);
        code.extend([
            cast(array),
            W::I32Const(HASH_SLOT),
            W::ArrayGet(array),
            W::Call(virtual_call(INTEGER, "intValue", "()I", linker)?),
            W::Return,
            W::End,
        ]);
    }
    field(url, FIELD, 0, code);
    if !matches!(method, UrlMethod::DefaultPort) {
        code.push(W::LocalGet(0));
    }
    if matches!(method, UrlMethod::Equals | UrlMethod::SameFile) {
        code.push(W::LocalGet(1));
    }
    code.push(W::Call(handler_call(name, descriptor, linker)?));
    if matches!(method, UrlMethod::OpenStream) {
        code.push(W::Call(virtual_call(
            Builtin::UrlConnection,
            "getInputStream",
            "()Ljava/io/InputStream;",
            linker,
        )?));
    }
    if matches!(method, UrlMethod::HashCode) {
        code.extend([
            W::LocalTee(1),
            W::I32Const(-1),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        field(url, 3, 0, code);
        code.extend([
            cast(array),
            W::I32Const(HASH_SLOT),
            W::LocalGet(1),
            box_port(url, linker)?,
            W::ArraySet(array),
            W::End,
            W::LocalGet(1),
        ]);
    }
    code.extend([W::Return, W::End]);
    Ok(matches!(method, UrlMethod::HashCode))
}

// URL.of uses URI.toURL for normal lookups so an indexed archive URI keeps its
// resource identity. Explicit handlers receive the original escaped text.
pub(super) fn from_uri<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let uri = Builtin::Http(crate::wasm::bytecode::http::Class::Uri);
    let scheme = virtual_call(uri, "getScheme", STRING, linker)?;
    let text = virtual_call(uri, "toString", STRING, linker)?;
    let equals = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    let illegal = linker.exception(Builtin::IllegalArgumentException);
    crate::wasm::bytecode::documents::nonnull(0, linker, &mut code);
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(uri, "toURL", "()Ljava/net/URL;", linker)?),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(scheme),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        illegal,
        W::Call(concat::word("URI is not absolute", linker)),
        &mut code,
    );
    code.extend([W::End, W::LocalGet(0), W::Call(text), W::LocalSet(3)]);
    // The URL parser accepts a leading "url:" prefix. Apply the same
    // restrictions to the inner scheme before entering application code.
    code.extend([
        W::LocalGet(2),
        W::Call(concat::word("url", linker)),
        W::Call(equals),
        W::If(BlockType::Empty),
    ]);
    let (inner, init) = crate::wasm::bytecode::collections::constructor(
        class,
        uri,
        "(Ljava/lang/String;)V",
        linker,
    )?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(&mut code);
    code.extend([
        W::StructNewDefault(inner),
        W::LocalTee(4),
        W::LocalGet(3),
        W::I32Const(4),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            linker,
        )?),
        W::Call(init),
        W::LocalGet(4),
        W::Call(scheme),
        W::LocalTee(4),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::LocalSet(2),
        W::End,
        W::Br(2),
    ]);
    exceptions::close_catch(&mut code);
    let syntax = linker.exception(Builtin::Http(crate::wasm::bytecode::http::Class::UriSyntax));
    code.extend([
        W::LocalTee(4),
        W::RefTestNonNull(HeapType::Concrete(syntax)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::Throw(TAG),
        W::End,
    ]);
    exceptions::throw_new_with_detail(
        linker.exception(Builtin::MalformedURLException),
        [
            W::LocalGet(4),
            W::Call(virtual_call(
                Builtin::Throwable,
                "getMessage",
                STRING,
                linker,
            )?),
        ],
        &mut code,
    );
    code.extend([W::End, W::End]);
    for protocol in ["file", "jrt"] {
        code.extend([
            W::LocalGet(2),
            W::Call(concat::word(protocol, linker)),
            W::Call(equals),
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_detail(
            illegal,
            [
                W::Call(concat::word(
                    "Can't override URLStreamHandler for protocol ",
                    linker,
                )),
                W::LocalGet(2),
                W::Call(linker.concatenate_strings(2)),
            ],
            &mut code,
        );
        code.push(W::End);
    }
    let (url, init) = crate::wasm::bytecode::collections::constructor(
        class,
        Builtin::Url,
        "(Ljava/net/URL;Ljava/lang/String;Ljava/net/URLStreamHandler;)V",
        linker,
    )?;
    code.extend([
        W::StructNewDefault(url),
        W::LocalTee(4),
        W::RefNull(NULL_REF),
        W::LocalGet(3),
        W::LocalGet(1),
        W::Call(init),
        W::LocalGet(4),
        W::End,
    ]);
    Ok(Body::new([PAYLOAD; 3], code))
}
