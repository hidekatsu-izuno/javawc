//! Guest callbacks for the input stream that supplies one HTTP request attempt.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime as abi,
        bytecode::{
            Body, Signature, Value,
            classes::OBJECT,
            crypto,
            exceptions::{self, Builtin, PAYLOAD, TAG},
            link::{Linker, NULL_REF},
        },
    },
};

use super::{Class, flow, response};

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Support {
    Open,
    Read,
    Close,
    Wrap,
    Kind,
    TlsEngine,
    TlsConstraints,
    TlsTask,
    Cookies,
    Push,
    UrlCookies,
    UrlCookieIoError,
    Proxy,
    Authentication,
    ProxyAuthentication,
    Flow(flow::Support),
    Response(response::Support),
}

impl Support {
    pub const EXPORTS: &[(Self, &str)] = &[
        (Self::Open, abi::HTTP_UPLOAD_OPEN),
        (Self::Read, abi::HTTP_UPLOAD_READ),
        (Self::Close, abi::HTTP_UPLOAD_CLOSE),
        (Self::Wrap, abi::HTTP_UPLOAD_WRAP),
        (Self::Kind, abi::HTTP_UPLOAD_KIND),
        (Self::TlsEngine, abi::HTTP_TLS_ENGINE),
        (Self::TlsConstraints, abi::HTTP_TLS_CONSTRAINTS),
        (Self::TlsTask, abi::HTTP_TLS_TASK),
        (Self::Push, abi::HTTP_PUSH_CALLBACK),
        (Self::Cookies, abi::HTTP_COOKIE_CALLBACK),
        (Self::UrlCookies, abi::HTTP_URL_COOKIE_CALLBACK),
        (Self::UrlCookieIoError, abi::HTTP_URL_COOKIE_IO_ERROR),
        (Self::Proxy, abi::HTTP_PROXY_CALLBACK),
        (Self::Authentication, abi::HTTP_AUTH_CALLBACK),
        (Self::ProxyAuthentication, abi::HTTP_PROXY_AUTH_CALLBACK),
        (Self::Flow(flow::Support::Template), abi::HTTP_FLOW_TEMPLATE),
        (Self::Flow(flow::Support::Length), abi::HTTP_FLOW_LENGTH),
        (
            Self::Flow(flow::Support::Subscribe),
            abi::HTTP_FLOW_SUBSCRIBE,
        ),
        (Self::Flow(flow::Support::Request), abi::HTTP_FLOW_REQUEST),
        (Self::Flow(flow::Support::Cancel), abi::HTTP_FLOW_CANCEL),
        (
            Self::Response(response::Support::Subscribed),
            abi::HTTP_RESPONSE_SUBSCRIBED,
        ),
        (
            Self::Response(response::Support::Next),
            abi::HTTP_RESPONSE_NEXT,
        ),
        (
            Self::Response(response::Support::End),
            abi::HTTP_RESPONSE_END,
        ),
        (
            Self::Response(response::Support::Error),
            abi::HTTP_RESPONSE_ERROR,
        ),
        (
            Self::Response(response::Support::BodyEof),
            abi::HTTP_RESPONSE_BODY_EOF,
        ),
        (
            Self::Response(response::Support::ChunkControl),
            abi::HTTP_RESPONSE_CHUNK_CONTROL,
        ),
        (
            Self::Response(response::Support::Fail),
            abi::HTTP_RESPONSE_FAIL,
        ),
        (
            Self::Response(response::Support::InvalidRequest),
            abi::HTTP_RESPONSE_INVALID_REQUEST,
        ),
    ];

    pub fn emit<R: Read + Seek>(self, linker: &mut Linker<R>) -> Result<(Signature, Body)> {
        if self == Self::Push {
            return super::push::callback(linker);
        }
        if let Self::Flow(support) = self {
            return support.emit(linker);
        }
        if let Self::Response(support) = self {
            return support.emit(linker);
        }
        if matches!(self, Self::Cookies | Self::UrlCookies) {
            return super::cookies::callback(self == Self::UrlCookies, linker);
        }
        if self == Self::UrlCookieIoError {
            return Ok(super::cookies::io_error(linker));
        }
        if self == Self::Proxy {
            return super::proxy::callback(linker);
        }
        if matches!(self, Self::Authentication | Self::ProxyAuthentication) {
            return super::authentication::callback(self == Self::ProxyAuthentication, linker);
        }
        if self == Self::TlsConstraints {
            let mut code = Vec::new();
            let client = linker.builtin_instance(Builtin::Http(Class::ClientImpl));
            let locals = crypto::engine::http_constraints(client, linker, &mut code)?;
            code.push(W::End);
            return Ok((
                Signature {
                    params: vec![Value::Ref(OBJECT), Value::Ref(OBJECT)],
                    result: None,
                },
                Body::new(locals, code),
            ));
        }
        if matches!(self, Self::TlsEngine | Self::TlsTask) {
            let mut code = Vec::new();
            let (params, result, locals) = if self == Self::TlsEngine {
                let client = linker.builtin_instance(Builtin::Http(Class::ClientImpl));
                let context = linker.builtin_instance(Builtin::Crypto(crypto::Class::SslContext));
                crate::wasm::bytecode::documents::field(
                    client,
                    abi::http_layout::CLIENT_SSL_CONTEXT,
                    0,
                    &mut code,
                );
                code.push(W::LocalSet(3));
                crypto::engine::http_engine(context, 3, linker, &mut code)?;
                (
                    vec![Value::Ref(OBJECT), Value::Ref(OBJECT), Value::Int],
                    Some(Value::Ref(OBJECT)),
                    vec![PAYLOAD],
                )
            } else {
                (
                    vec![Value::Ref(OBJECT)],
                    None,
                    crypto::engine::http_tls_task(linker, &mut code)?,
                )
            };
            code.push(W::End);
            return Ok((Signature { params, result }, Body::new(locals, code)));
        }

        let upload = linker.builtin_instance(Builtin::Http(Class::Upload));
        let bytes = linker.classes.load("[B")?;
        let stream = Builtin::InputStream.name();
        let field = |class, field_index| {
            [
                W::LocalGet(0),
                W::RefCastNonNull(HeapType::Concrete(class)),
                W::StructGet {
                    struct_type_index: class,
                    field_index,
                },
            ]
        };
        let mut code = Vec::new();
        let mut locals = Vec::new();
        let result = match self {
            Self::Open => {
                let publisher = linker.builtin_instance(Builtin::Http(Class::StreamPublisher));
                let get = virtual_call(
                    linker,
                    "java/util/function/Supplier",
                    "get",
                    "()Ljava/lang/Object;",
                    true,
                )?;
                let input_stream = linker.classes.load_builtin(Builtin::InputStream);
                code.extend(field(publisher, 0));
                code.extend([
                    W::Call(get),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                let message = linker
                    .string_literal(
                        &"streamSupplier returned null"
                            .encode_utf16()
                            .collect::<Vec<_>>(),
                    )
                    .1;
                code.extend(exceptions::new_throwable(
                    linker.exception(Builtin::IOException),
                    W::RefNull(NULL_REF),
                    W::Call(message),
                    false,
                ));
                code.extend([
                    W::Throw(TAG),
                    W::End,
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(input_stream)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::ClassCastException),
                ));
                code.extend([W::End, W::LocalGet(1)]);
                code.extend(super::emit::buffer_size(linker));
                code.extend([W::ArrayNewDefault(bytes), W::StructNew(upload)]);
                locals.push(PAYLOAD);
                Some(Value::Ref(upload))
            }
            Self::Read => {
                let read = virtual_call(linker, stream, "read", "([BII)I", false)?;
                let read_byte = virtual_call(linker, stream, "read", "()I", false)?;
                code.extend(field(upload, 0));
                code.extend(field(upload, 1));
                code.extend([W::I32Const(0)]);
                code.extend(field(upload, 1));
                code.extend([
                    W::RefCastNonNull(HeapType::Concrete(bytes)),
                    W::ArrayLen,
                    W::Call(read),
                    W::LocalTee(1),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                // A zero-length read on a nonempty buffer must still let the upload progress.
                code.extend(field(upload, 0));
                code.extend([
                    W::Call(read_byte),
                    W::LocalTee(1),
                    W::I32Const(0),
                    W::I32GeS,
                    W::If(BlockType::Empty),
                ]);
                code.extend(field(upload, 1));
                code.extend([
                    W::RefCastNonNull(HeapType::Concrete(bytes)),
                    W::I32Const(0),
                    W::LocalGet(1),
                    W::ArraySet(bytes),
                    W::I32Const(1),
                    W::LocalSet(1),
                    W::End,
                    W::End,
                    W::LocalGet(1),
                ]);
                locals.push(ValType::I32);
                Some(Value::Int)
            }
            Self::Close => {
                let close = virtual_call(linker, stream, "close", "()V", false)?;
                code.extend(field(upload, 0));
                code.push(W::Call(close));
                None
            }
            Self::Wrap => {
                let io = linker.exception(Builtin::IOException);
                let unchecked = linker.exception(Builtin::UncheckedIOException);
                code.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(HeapType::Concrete(io)),
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                exceptions::wrap_cause(unchecked, 0, linker, &mut code)?;
                code.extend([W::Else, W::LocalGet(0), W::End]);
                Some(Value::Ref(OBJECT))
            }
            Self::Kind => {
                for (class, kind) in [
                    (Class::BytePublisher, abi::HTTP_UPLOAD_BYTES),
                    (Class::EmptyPublisher, abi::HTTP_UPLOAD_BYTES),
                    (Class::StreamPublisher, abi::HTTP_UPLOAD_STREAM),
                ] {
                    let class = linker.classes.load_builtin(Builtin::Http(class));
                    code.extend([
                        W::LocalGet(0),
                        W::RefTestNonNull(HeapType::Concrete(class)),
                        W::If(BlockType::Empty),
                        W::I32Const(kind),
                        W::Return,
                        W::End,
                    ]);
                }
                code.push(W::I32Const(abi::HTTP_UPLOAD_FLOW));
                Some(Value::Int)
            }
            Self::Flow(_)
            | Self::Response(_)
            | Self::TlsEngine
            | Self::TlsConstraints
            | Self::TlsTask
            | Self::Cookies
            | Self::Push
            | Self::UrlCookies
            | Self::UrlCookieIoError
            | Self::Proxy
            | Self::Authentication
            | Self::ProxyAuthentication => {
                unreachable!("handled by the dedicated callback emitters")
            }
        };
        code.push(W::End);
        Ok((
            Signature {
                params: vec![Value::Ref(OBJECT)],
                result,
            },
            Body::new(locals, code),
        ))
    }
}

pub(super) fn virtual_call<R: Read + Seek>(
    linker: &mut Linker<R>,
    class: &str,
    name: &str,
    descriptor: &str,
    interface: bool,
) -> Result<u32> {
    let method = MethodRef {
        class: class.into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(0, &method, interface)?.0)
}

pub(super) fn sync_failure<R: Read + Seek>(
    cause: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let message = virtual_call(
        linker,
        Builtin::Throwable.name(),
        "getMessage",
        "()Ljava/lang/String;",
        false,
    )?;
    // HttpClient.send rethrows selected failures in a fresh exception. Subtypes
    // must precede their parents (connect timeout and TLS handshake in particular).
    let mut kinds = vec![
        Builtin::IllegalArgumentException,
        Builtin::SecurityException,
        Builtin::Http(Class::ConnectTimeout),
        Builtin::Http(Class::Timeout),
        Builtin::Crypto(crypto::Class::ConnectException),
    ];
    if linker.classes.target_release() >= 17 {
        kinds.extend([
            Builtin::Crypto(crypto::Class::HandshakeException),
            Builtin::Crypto(crypto::Class::SslException),
        ]);
    }
    kinds.extend([Builtin::ProtocolException, Builtin::IOException]);
    let branches = kinds.len() - 1;
    for exception in kinds {
        let specialized = exception != Builtin::IOException;
        if specialized {
            code.extend([
                W::LocalGet(cause),
                W::RefTestNonNull(HeapType::Concrete(linker.exception(exception))),
                W::If(BlockType::Result(PAYLOAD)),
            ]);
        }
        // Request timeouts and OpenJDK 21 protocol errors copy just the message.
        let message_only = exception == Builtin::Http(Class::Timeout)
            || (exception == Builtin::ProtocolException && linker.classes.target_release() == 21);
        let [cause, suppressed, detail, flags, trace, create] = exceptions::new_throwable(
            linker.exception(exception),
            if message_only {
                W::RefNull(NULL_REF)
            } else {
                W::LocalGet(cause)
            },
            W::LocalGet(cause),
            !message_only,
        );
        code.extend([
            cause,
            suppressed,
            detail,
            W::Call(message),
            flags,
            trace,
            create,
        ]);
        if specialized {
            code.push(W::Else);
        }
    }
    code.extend((0..branches).map(|_| W::End));
    Ok(())
}
