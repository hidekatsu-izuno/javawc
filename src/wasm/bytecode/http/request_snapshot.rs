//! Snapshot an application-defined HttpRequest before handing it to the transport.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::{
    archive_runtime::{self as abi, Import},
    bytecode::{
        concat,
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::{Linker, NULL_REF},
    },
};

use super::{
    Class, HEADERS, OPTIONAL, STRING, URI,
    emit::{cast, empty_array, get, http_version, instance, nonnull, string_chars},
    upload::virtual_call,
};

const METHOD: u32 = 1;
const ADDRESS: u32 = 2;
const TIMEOUT: u32 = 3;
const FIELDS: u32 = 4;
const EXPECT: u32 = 5;
const BODY: u32 = 6;
const TEMP: u32 = 7;
const INDEX: u32 = 8;
const USER_HEADERS: u32 = 9;

pub(super) const NULL_VERSION: i32 = -1;

pub(super) fn emit<R: Read + Seek>(
    request: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<[ValType; 9]> {
    accessor("method", STRING, linker, code)?;
    code.push(W::LocalSet(METHOD));
    validate_method(linker, code)?;

    accessor("uri", URI, linker, code)?;
    code.extend([W::LocalTee(ADDRESS), W::RefIsNull, W::If(BlockType::Empty)]);
    throw(
        Builtin::NullPointerException,
        "uri must be non null",
        linker,
        code,
    );
    code.push(W::End);

    accessor("timeout", OPTIONAL, linker, code)?;
    optional_value(TIMEOUT, Builtin::Http(Class::Duration), linker, code);
    accessor("headers", HEADERS, linker, code)?;
    code.push(W::LocalSet(USER_HEADERS));
    nonnull(USER_HEADERS, linker, code);
    let headers = instance(Class::Headers, linker);
    code.extend(get(headers, 0, USER_HEADERS));
    code.push(W::LocalSet(FIELDS));
    validate_headers(linker, code)?;
    validate_uri(ADDRESS, TEMP, linker, code)?;
    validate_timeout(TIMEOUT, TEMP, linker, code)?;

    accessor("expectContinue", "()Z", linker, code)?;
    code.push(W::LocalSet(EXPECT));
    accessor("bodyPublisher", OPTIONAL, linker, code)?;
    optional_value(BODY, Builtin::Http(Class::Publisher), linker, code);
    accessor("version", OPTIONAL, linker, code)?;
    code.push(W::LocalSet(TEMP));
    code.extend(is_connect(linker)?);
    code.push(W::If(BlockType::Empty));
    throw(
        Builtin::IllegalArgumentException,
        "Unsupported method CONNECT",
        linker,
        code,
    );
    code.push(W::End);

    let expect = if linker.classes.target_release() >= 24 {
        abi::HTTP_EXPECT_FALLBACK
    } else {
        abi::HTTP_EXPECT_CONTINUE
    };
    code.extend([
        W::LocalGet(ADDRESS),
        W::LocalGet(METHOD),
        W::LocalGet(BODY),
        W::LocalGet(FIELDS),
        W::LocalGet(TIMEOUT),
        W::LocalGet(TEMP),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(NULL_VERSION),
        W::Else,
    ]);
    let optional = instance(Class::Optional, linker);
    let version = instance(Class::Version, linker);
    code.extend(get(optional, 0, TEMP));
    linker.checked_cast(version, TEMP, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(abi::HTTP_VERSION_UNSPECIFIED),
        W::Else,
    ]);
    http_version(TEMP, linker, code);
    code.extend([
        W::End,
        W::End,
        W::I32Const(expect),
        W::I32Const(abi::HTTP_EXPECT_DISABLED),
        W::LocalGet(EXPECT),
        W::Select,
        W::LocalGet(USER_HEADERS),
        cast(headers),
        empty_array(linker.classes.load("[Ljava/lang/Object;")?),
        W::Call(linker.import(Import::CopyHttpRequestViews)),
        W::StructNew(request),
    ]);
    Ok([
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}

fn accessor<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let call = virtual_call(linker, Class::Request.name(), name, descriptor, false)?;
    code.extend([W::LocalGet(0), W::Call(call)]);
    Ok(())
}

fn optional_value<R: Read + Seek>(
    local: u32,
    value_type: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalSet(local));
    nonnull(local, linker, code);
    let optional = instance(Class::Optional, linker);
    let value_type = linker.classes.load_builtin(value_type);
    code.extend(get(optional, 0, local));
    linker.checked_cast(value_type, local, code);
    code.push(W::LocalSet(local));
}

fn throw<R: Read + Seek>(
    exception: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let message = concat::word(message, linker);
    exceptions::throw_new_with_message(linker.exception(exception), W::Call(message), code);
}

fn is_connect<R: Read + Seek>(linker: &mut Linker<R>) -> Result<[W<'static>; 3]> {
    let equals = virtual_call(
        linker,
        Builtin::String.name(),
        "equals",
        "(Ljava/lang/Object;)Z",
        false,
    )?;
    Ok([
        W::LocalGet(METHOD),
        W::Call(concat::word("CONNECT", linker)),
        W::Call(equals),
    ])
}

fn validate_method<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(METHOD),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(concat::word("GET", linker)),
        W::LocalSet(METHOD),
        W::Else,
    ]);
    check_method(METHOD, TEMP, false, linker, code)?;
    code.push(W::End);
    Ok(())
}

pub(super) fn check_method<R: Read + Seek>(
    method: u32,
    scratch: u32,
    builder: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    string_chars(method, linker, code)?;
    code.extend([
        W::I32Const(i32::from(builder)),
        W::Call(linker.import(Import::HttpMethodError)),
        W::LocalTee(scratch),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(scratch),
        cast(linker.classes.load("[C")?),
        W::StructNew(linker.runtime_string()),
        W::LocalSet(scratch),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(scratch),
        code,
    );
    code.push(W::End);
    Ok(())
}

fn validate_headers<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let pairs = linker.classes.load("[[C")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend([
        W::Call(linker.import(Import::InitializeHttpHeaders)),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(FIELDS),
        cast(pairs),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        empty_array(pairs),
    ]);
    for offset in [0, 1] {
        code.extend([
            W::LocalGet(FIELDS),
            cast(pairs),
            W::LocalGet(INDEX),
            W::I32Const(offset),
            W::I32Add,
            W::ArrayGet(pairs),
            cast(chars),
        ]);
    }
    code.extend([
        W::I32Const(0),
        W::Call(linker.import(Import::WriteHttpRequestHeader)),
        W::LocalSet(TEMP),
        W::Drop,
        W::LocalGet(TEMP),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEMP),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(TEMP),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(TEMP),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

// Request construction checks the Java URI components. Host transport
// requirements (for example, a routable port) apply only when sending.
pub(super) fn validate_uri<R: Read + Seek>(
    uri: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let error = linker.exception(Builtin::IllegalArgumentException);
    let scheme = virtual_call(linker, Class::Uri.name(), "getScheme", STRING, false)?;
    let equals = virtual_call(
        linker,
        Builtin::String.name(),
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        false,
    )?;
    code.extend([
        W::LocalGet(uri),
        W::Call(scheme),
        W::LocalTee(scratch),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    throw(
        Builtin::IllegalArgumentException,
        "URI with undefined scheme",
        linker,
        code,
    );
    code.push(W::End);
    for protocol in ["http", "https"] {
        code.extend([
            W::LocalGet(scratch),
            W::Call(concat::word(protocol, linker)),
            W::Call(equals),
        ]);
    }
    code.extend([W::I32Or, W::I32Eqz, W::If(BlockType::Empty)]);
    let locale = Builtin::Collections(super::super::collections::Class::Locale);
    let root = linker.object_constant(locale, "ROOT");
    let lowercase = virtual_call(
        linker,
        Builtin::String.name(),
        "toLowerCase",
        "(Ljava/util/Locale;)Ljava/lang/String;",
        false,
    )?;
    code.extend([
        W::Call(concat::word("invalid URI scheme ", linker)),
        W::LocalGet(scratch),
        W::Call(linker.initialize(root.owner)),
        W::GlobalGet(root.index),
        W::Call(lowercase),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(scratch),
    ]);
    exceptions::throw_new_with_message(error, W::LocalGet(scratch), code);
    code.push(W::End);
    let host = virtual_call(linker, Class::Uri.name(), "getHost", STRING, false)?;
    code.extend([
        W::LocalGet(uri),
        W::Call(host),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let address = virtual_call(linker, Class::Uri.name(), "toString", STRING, false)?;
    if linker.classes.target_release() >= 25 {
        code.extend([
            W::Call(linker.import(Import::IncludeHttpExceptionDetails)),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        throw(
            Builtin::IllegalArgumentException,
            "unsupported URI",
            linker,
            code,
        );
        code.push(W::End);
    }
    code.extend([
        W::Call(concat::word("unsupported URI ", linker)),
        W::LocalGet(uri),
        W::Call(address),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(scratch),
    ]);
    exceptions::throw_new_with_message(error, W::LocalGet(scratch), code);
    code.push(W::End);
    Ok(())
}

pub(super) fn validate_timeout<R: Read + Seek>(
    duration: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(duration),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    for name in ["isNegative", "isZero"] {
        let method = virtual_call(linker, Class::Duration.name(), name, "()Z", false)?;
        code.extend([W::LocalGet(duration), W::Call(method)]);
    }
    let text = virtual_call(linker, Class::Duration.name(), "toString", STRING, false)?;
    code.extend([
        W::I32Or,
        W::If(BlockType::Empty),
        W::Call(concat::word("Invalid duration: ", linker)),
        W::LocalGet(duration),
        W::Call(text),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(scratch),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(scratch),
        code,
    );
    code.extend([W::End, W::End]);
    Ok(())
}

pub(super) fn null_version_failure<R: Read + Seek>(
    request: u32,
    scratch: u32,
    asynchronous: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::{archive_runtime::http_layout, bytecode::concurrent};

    code.extend(get(request, http_layout::REQUEST_VERSION, 1));
    code.extend([W::I32Const(NULL_VERSION), W::I32Eq, W::If(BlockType::Empty)]);
    let message = if linker.classes.target_release() < 14 {
        W::RefNull(NULL_REF)
    } else {
        W::Call(concat::word(
            "Cannot invoke \"java.util.Optional.orElse(Object)\" because the return value of \"jdk.internal.net.http.HttpRequestImpl.version()\" is null",
            linker,
        ))
    };
    let failure = linker.exception(Builtin::NullPointerException);
    code.extend(exceptions::new_throwable(
        failure,
        W::RefNull(NULL_REF),
        message,
        false,
    ));
    code.push(W::LocalSet(scratch));
    if asynchronous {
        code.extend([W::I32Const(2), W::LocalGet(scratch)]);
        concurrent::empty_links(code);
        code.push(W::StructNew(linker.builtin_instance(Builtin::Concurrent(
            concurrent::Class::Completable,
        ))));
        code.push(W::Return);
    } else {
        super::upload::sync_failure(scratch, linker, code)?;
        code.push(W::Throw(TAG));
    }
    code.push(W::End);
    Ok(())
}
