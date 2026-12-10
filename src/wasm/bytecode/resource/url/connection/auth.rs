//! Call Java authenticators between legacy HTTP response attempts.

use super::*;
use crate::wasm::bytecode::http::authentication::{AUTHENTICATE, CACHE};

const CONNECTION: Builtin = Builtin::LiveHttpUrlConnection;
const AUTHENTICATOR: Builtin = Builtin::Http(http::Class::Authenticator);

pub(super) fn set<R: Read + Seek>(
    live: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if !live {
        code.extend([
            W::Call(concat::word(
                "Supplying an authenticator is not supported by ",
                linker,
            )),
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Object,
                "getClass",
                "()Ljava/lang/Class;",
                linker,
            )?),
            W::Call(virtual_call(Builtin::Object, "toString", STRING, linker)?),
            W::Call(linker.concatenate_strings(2)),
            W::LocalSet(2),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::UnsupportedOperationException),
            W::LocalGet(2),
            code,
        );
        return Ok(());
    }
    number(op::AUTH_STARTED, W::I32Const(0), linker, code);
    code.extend([W::I32WrapI64, W::If(BlockType::Empty)]);
    let message = concat::word("Authenticator must be set before connecting", linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalStateException),
        W::Call(message),
        code,
    );
    code.push(W::End);
    nonnull(1, linker, code);
    let class = linker.classes.load_builtin(CONNECTION);
    store(class, AUTH, W::LocalGet(1), code);
    Ok(())
}

fn load_cache<R: Read + Seek>(
    delegate: u32,
    cache: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.classes.load_builtin(CONNECTION);
    let authenticator = linker.classes.load_builtin(AUTHENTICATOR);
    if linker.classes.target_release() >= 9 {
        field(class, AUTH, 0, code);
        code.extend([
            W::LocalTee(delegate),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        field(authenticator, CACHE, delegate, code);
        code.extend([W::LocalTee(cache), W::RefIsNull, W::If(BlockType::Empty)]);
        code.extend([
            W::LocalGet(delegate),
            cast(authenticator),
            W::Call(linker.import(Import::NewHttpUrlAuthCache)),
            W::LocalTee(cache),
            W::StructSet {
                struct_type_index: authenticator,
                field_index: CACHE,
            },
            W::End,
            W::End,
        ]);
    }
}

pub(super) fn prepare<R: Read + Seek>(
    delegate: u32,
    cache: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> [ValType; 2] {
    load_cache(delegate, cache, linker, code);
    native(linker, code);
    code.extend([
        W::LocalGet(cache),
        W::Call(linker.import(Import::PrepareHttpUrlAuth)),
    ]);
    [PAYLOAD, ValType::Ref(RefType::EXTERNREF)]
}

pub(super) fn response<R: Read + Seek>(
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<[ValType; 7]> {
    let delegate = scratch;
    let cache = scratch + 1;
    let realm = scratch + 2;
    let address = scratch + 3;
    let url = scratch + 4;
    let result = scratch + 5;
    let failure = scratch + 6;
    let class = linker.classes.load_builtin(CONNECTION);
    let chars = linker.classes.load("[C")?;
    let bytes = linker.classes.load("[B")?;
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let list = linker.builtin_instance(Builtin::Collections(collections::Class::ImmutableList));
    let string = linker.runtime_string();
    let release = linker.classes.target_release();
    load_cache(delegate, cache, linker, code);
    linker.http_upload(http::upload::Support::UrlCookies);
    linker.http_upload(http::upload::Support::UrlCookieIoError);

    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    native(linker, code);
    code.push(W::LocalGet(cache));
    field(class, COOKIE_HANDLER, 0, code);
    code.extend([
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::ArrayNewFixed {
            array_type_index: bytes,
            array_size: 0,
        },
        W::ArrayNewFixed {
            array_type_index: objects,
            array_size: 0,
        },
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::StructNew(string),
    ]);
    collections::snapshot_list(linker, code, |_, code| {
        code.push(W::ArrayNewFixed {
            array_type_index: objects,
            array_size: 0,
        });
        Ok(())
    })?;
    code.extend([
        cast(list),
        W::Call(linker.import(Import::HttpUrlAuthWithCookies)),
        W::LocalSet(failure),
        W::LocalSet(address),
        W::LocalSet(realm),
        W::LocalGet(failure),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(failure),
        W::Throw(TAG),
        W::End,
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::UrlConnection,
            "getURL",
            "()Ljava/net/URL;",
            linker,
        )?),
        W::LocalSet(url),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    if release >= 9 {
        code.push(W::LocalGet(delegate));
    }
    let address_factory = linker.call(
        class,
        &MethodRef {
            class: http::Class::InetAddress.name().into(),
            name: "getByAddress".into(),
            descriptor: "([B)Ljava/net/InetAddress;".into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(url),
        W::Call(virtual_call(Builtin::Url, "getHost", STRING, linker)?),
        W::LocalGet(address),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(address),
        W::Call(address_factory),
        W::End,
        W::LocalGet(url),
        W::Call(virtual_call(Builtin::Url, "getPort", "()I", linker)?),
        W::LocalTee(result),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(url),
        W::Call(virtual_call(Builtin::Url, "getDefaultPort", "()I", linker)?),
        W::Else,
        W::LocalGet(result),
        W::End,
        W::LocalGet(url),
        W::Call(virtual_call(Builtin::Url, "getProtocol", STRING, linker)?),
    ]);
    ordinary::optional_text(realm, chars, string, code);
    let requestor = linker.object_constant(Builtin::Http(http::Class::RequestorType), "SERVER");
    code.extend([
        W::Call(concat::word("basic", linker)),
        W::LocalGet(url),
        W::Call(linker.initialize(requestor.owner)),
        W::GlobalGet(requestor.index),
    ]);
    let call = linker.call(
        class,
        &MethodRef {
            class: AUTHENTICATOR.name().into(),
            name: "requestPasswordAuthentication".into(),
            descriptor: if release >= 9 {
                format!("(Ljava/net/Authenticator;{}", &AUTHENTICATE[1..])
            } else {
                AUTHENTICATE.to_owned()
            },
        },
        false,
    )?;
    code.extend([W::Call(call), W::LocalSet(address), W::Br(2)]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(realm));
    native(linker, code);
    code.extend([
        W::RefNull(NULL_REF),
        W::Call(linker.import(Import::HttpUrlAuthRetry)),
        W::Drop,
        W::LocalGet(realm),
        W::Throw(TAG),
        W::End,
    ]);
    native(linker, code);
    code.extend([
        W::LocalGet(address),
        W::Call(linker.import(Import::HttpUrlAuthRetry)),
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    Ok([
        PAYLOAD,
        ValType::Ref(RefType::EXTERNREF),
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}
