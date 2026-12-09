use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::archive_runtime::{self as abi, Import, crypto as jca, http_layout},
};

use super::{Class, Method, Operation};
use crate::wasm::bytecode::{
    Body, concurrent, crypto, enums,
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    standard,
};

use http_layout::{
    REQUEST_HEADERS as HEADERS, REQUEST_METHOD as METHOD, REQUEST_PUBLISHER as PUBLISHER,
    REQUEST_TIMEOUT as TIMEOUT, REQUEST_URI as ADDRESS, REQUEST_VERSION,
};

const CLIENT_BUILDER_VERSION: u32 = 4;

impl Method {
    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        use Operation as Op;
        let mut locals = Vec::new();
        match self.operation {
            Op::Abstract => code.push(W::Unreachable),
            Op::Field(field) => code.extend(get(class, field, 0)),
            Op::Uri(operation) => locals = operation.emit(class, linker, &mut code)?,
            Op::DurationOf(per_second) => {
                if per_second == 1 {
                    code.extend([W::LocalGet(0), W::I32Const(0)]);
                } else {
                    duration_parts(per_second, &mut code);
                    locals.push(ValType::I64);
                }
                code.push(W::StructNew(instance(Class::Duration, linker)));
            }
            Op::DurationToMillis => {
                duration_to_millis(class, linker, &mut code);
                locals.extend([ValType::I64; 3]);
            }
            Op::OptionalEmpty => {
                let class = instance(Class::Optional, linker);
                let global = linker.global(crate::wasm::bytecode::Value::Ref(class));
                return Ok(crate::wasm::bytecode::resource::singleton(
                    class,
                    global,
                    [W::RefNull(NULL_REF)],
                ));
            }
            Op::OptionalCreate { nullable } => {
                super::optional::create(class, nullable, linker, &mut code)?;
            }
            Op::OptionalMap => {
                let function = crate::wasm::bytecode::sam::FUNCTION;
                let (apply, _) = linker.virtual_call(
                    class,
                    &MethodRef {
                        class: function.name.into(),
                        name: function.method.into(),
                        descriptor: function.descriptor.into(),
                    },
                    true,
                )?;
                crate::wasm::bytecode::documents::nonnull(1, linker, &mut code);
                code.extend(get(class, 0, 0));
                code.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Call(super::optional::empty(class, linker)?),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(apply),
                    W::Call(super::optional::of_nullable(class, linker)?),
                ]);
                locals.push(PAYLOAD);
            }
            Op::OptionalPresent(present) => {
                code.extend(get(class, 0, 0));
                code.push(W::RefIsNull);
                if present {
                    code.push(W::I32Eqz);
                }
            }
            Op::OptionalGet => {
                locals = super::optional::Method::ThrowEmpty.emit(class, linker, &mut code)?;
            }
            Op::Optional(operation) => locals = operation.emit(class, linker, &mut code)?,
            Op::OptionalStream => {
                let stream = linker.call(
                    class,
                    &MethodRef {
                        class: "java/util/stream/Stream".into(),
                        name: "ofNullable".into(),
                        descriptor: "(Ljava/lang/Object;)Ljava/util/stream/Stream;".into(),
                    },
                    true,
                )?;
                code.extend(get(class, 0, 0));
                code.push(W::Call(stream));
            }
            Op::OptionalOrElse => {
                code.extend(get(class, 0, 0));
                code.extend([
                    W::LocalTee(0),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(1),
                    W::Else,
                    W::LocalGet(0),
                    W::End,
                ]);
            }
            Op::ClientBuilder => code.push(W::StructNewDefault(instance(
                Class::ClientBuilderImpl,
                linker,
            ))),
            Op::ClientBuild => {
                let default_client = self.flags & crate::java::classfile::STATIC != 0;
                if default_client {
                    code.push(W::RefNull(NULL_REF));
                } else {
                    code.extend(get(class, 0, 0));
                }
                code.push(W::I32Const(0));
                let never = linker.object_constant(Builtin::Http(Class::Redirect), "NEVER");
                if !default_client {
                    code.extend(get(class, 1, 0));
                    code.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
                }
                code.extend([
                    W::Call(linker.initialize(never.owner)),
                    W::GlobalGet(never.index),
                ]);
                if !default_client {
                    code.push(W::Else);
                    code.extend(get(class, 1, 0));
                    code.push(W::End);
                }
                code.push(W::RefNull(RefType::EXTERNREF.heap_type));
                locals.push(PAYLOAD);
                client_tls(class, default_client, linker, &mut code)?;
                if !default_client {
                    code.extend(get(class, CLIENT_BUILDER_VERSION, 0));
                    code.extend([W::I32Eqz, W::If(BlockType::Result(ValType::I32))]);
                }
                code.push(W::I32Const(abi::HTTP_VERSION_2));
                if !default_client {
                    code.push(W::Else);
                    code.extend(get(class, CLIENT_BUILDER_VERSION, 0));
                    code.push(W::End);
                }
                code.push(W::StructNew(instance(Class::ClientImpl, linker)));
            }
            Op::ClientRedirect => {
                nonnull(1, linker, &mut code);
                assign(class, 1, W::LocalGet(1), &mut code);
                code.push(W::LocalGet(0));
            }
            Op::ClientTlsContext => code.extend(get(class, http_layout::CLIENT_SSL_CONTEXT, 0)),
            Op::ClientVersion => {
                code.extend(get(class, http_layout::CLIENT_VERSION, 0));
                super::handled::version_value(linker, &mut code);
            }
            Op::SetVersion(field_index) => {
                nonnull(1, linker, &mut code);
                let version = instance(Class::Version, linker);
                code.extend([W::LocalGet(0), cast(class)]);
                code.extend(get(version, 1, 1));
                code.extend([
                    W::I32Const(abi::HTTP_VERSION_1_1),
                    W::I32Add,
                    W::StructSet {
                        struct_type_index: class,
                        field_index,
                    },
                    W::LocalGet(0),
                ]);
            }
            Op::ClientTlsParameters => {
                locals.push(PAYLOAD);
                code.extend(get(class, http_layout::CLIENT_SSL_PARAMETERS, 0));
                code.push(W::LocalSet(1));
                copy_ssl_parameters(1, linker, &mut code);
            }
            Op::SetClientTls(parameters) => {
                nonnull(1, linker, &mut code);
                if parameters {
                    code.extend([W::LocalGet(0), cast(class)]);
                    copy_ssl_parameters(1, linker, &mut code);
                    code.push(W::StructSet {
                        struct_type_index: class,
                        field_index: 3,
                    });
                } else {
                    assign(class, 2, W::LocalGet(1), &mut code);
                }
                code.push(W::LocalGet(0));
            }
            Op::RedirectValues => enums::values(Builtin::Http(Class::Redirect), linker, &mut code)?,
            Op::RedirectValueOf => {
                enums::value_of(Builtin::Http(Class::Redirect), linker, &mut code)
            }
            Op::ClientTimeout | Op::RequestTimeout => {
                positive_duration(1, linker, &mut code);
                let field = if matches!(self.operation, Op::ClientTimeout) {
                    0
                } else {
                    TIMEOUT
                };
                assign(class, field, W::LocalGet(1), &mut code);
                code.push(W::LocalGet(0));
            }
            Op::ClientConnectTimeout => {
                code.extend(get(class, 0, 0));
                code.push(W::StructNew(instance(Class::Optional, linker)));
            }
            Op::Shutdown(operation) => {
                assign(
                    class,
                    http_layout::CLIENT_SHUTDOWN,
                    W::I32Const(1),
                    &mut code,
                );
                if operation != Some(abi::HTTP_TASKS_CANCEL) {
                    client_tasks(class, abi::HTTP_TASKS_SHUTDOWN, 0, linker, &mut code);
                    code.push(W::Drop);
                }
                if let Some(operation) = operation {
                    client_tasks(class, operation, -1, linker, &mut code);
                    code.push(W::Drop);
                }
            }
            Op::Terminated => {
                code.extend(get(class, http_layout::CLIENT_SHUTDOWN, 0));
                code.push(W::If(BlockType::Result(ValType::I32)));
                client_tasks(class, abi::HTTP_TASKS_WAIT, 0, linker, &mut code);
                code.extend([W::Else, W::I32Const(0), W::End]);
            }
            Op::AwaitTermination => {
                nonnull(1, linker, &mut code);
                let duration = instance(Class::Duration, linker);
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(abi::HTTP_TASKS_AWAIT_TERMINATION),
                ]);
                code.extend(get(duration, 0, 1));
                code.extend([
                    W::I64Const(0),
                    W::I64LtS,
                    W::If(BlockType::Result(ValType::I64)),
                ]);
                code.extend([W::I64Const(0), W::Else, W::LocalGet(1)]);
                deadline(1, linker, &mut code);
                code.extend([W::End, W::Call(linker.import(Import::HttpClientTasks))]);
            }
            Op::Send { asynchronous } => {
                send(class, asynchronous, linker, &mut code)?;
                locals.extend([PAYLOAD, ValType::I32]);
            }
            Op::RequestBuilder { has_uri } => {
                if has_uri {
                    validate_request_uri(0, linker, &mut code)?;
                    code.push(W::LocalGet(0));
                } else {
                    code.push(W::RefNull(NULL_REF));
                }
                let headers = linker.classes.load("[[C")?;
                code.extend([
                    W::Call(literal("GET", linker)),
                    W::RefNull(NULL_REF),
                    empty_array(headers),
                    W::RefNull(NULL_REF),
                    W::I32Const(abi::HTTP_VERSION_UNSPECIFIED),
                    W::StructNew(instance(Class::RequestBuilderImpl, linker)),
                ]);
            }
            Op::RequestUri => {
                validate_request_uri(1, linker, &mut code)?;
                assign(class, ADDRESS, W::LocalGet(1), &mut code);
                code.push(W::LocalGet(0));
            }
            Op::RequestMethod(name, has_body) => {
                if name.is_none() {
                    nonnull(1, linker, &mut code);
                    string_chars(1, linker, &mut code)?;
                    code.push(W::Call(linker.import(Import::ValidateHttpMethod)));
                    require(
                        linker.exception(Builtin::IllegalArgumentException),
                        &mut code,
                    );
                }
                let body = if has_body {
                    let local = if name.is_some() { 1 } else { 2 };
                    nonnull(local, linker, &mut code);
                    W::LocalGet(local)
                } else {
                    W::RefNull(NULL_REF)
                };
                let method = name.map_or(W::LocalGet(1), |name| W::Call(literal(name, linker)));
                assign(class, METHOD, method, &mut code);
                assign(class, PUBLISHER, body, &mut code);
                code.push(W::LocalGet(0));
            }
            Op::RequestHeader { replace } => {
                nonnull(1, linker, &mut code);
                nonnull(2, linker, &mut code);
                let headers = linker.classes.load("[[C")?;
                code.extend(get(class, HEADERS, 0));
                code.push(cast(headers));
                string_chars(1, linker, &mut code)?;
                string_chars(2, linker, &mut code)?;
                code.extend([
                    W::I32Const(i32::from(replace)),
                    W::Call(linker.import(Import::AddHttpHeader)),
                    W::LocalTee(3),
                    W::RefIsNull,
                    W::I32Eqz,
                ]);
                require(
                    linker.exception(Builtin::IllegalArgumentException),
                    &mut code,
                );
                assign(class, HEADERS, W::LocalGet(3), &mut code);
                code.push(W::LocalGet(0));
                locals.push(PAYLOAD);
            }
            Op::RequestBuild | Op::RequestCopy => {
                let building = matches!(self.operation, Op::RequestBuild);
                if building {
                    code.extend(get(class, ADDRESS, 0));
                    code.extend([W::RefIsNull, W::I32Eqz]);
                    require(linker.exception(Builtin::IllegalStateException), &mut code);
                }
                for field in ADDRESS..=REQUEST_VERSION {
                    code.extend(get(class, field, 0));
                }
                let result = if building {
                    Class::RequestImpl
                } else {
                    Class::RequestBuilderImpl
                };
                code.push(W::StructNew(instance(result, linker)));
            }
            Op::RequestVersion => {
                code.extend(get(class, REQUEST_VERSION, 0));
                code.extend([
                    W::I32Eqz,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                ]);
                code.extend(get(class, REQUEST_VERSION, 0));
                super::handled::version_value(linker, &mut code);
                code.extend([W::End, W::StructNew(instance(Class::Optional, linker))]);
            }
            Op::RequestHeaders | Op::RequestOptional(_) => {
                let (field, result) = match self.operation {
                    Op::RequestOptional(field) => (field, Class::Optional),
                    _ => (HEADERS, Class::Headers),
                };
                code.extend(get(class, field, 0));
                if result == Class::Headers {
                    code.push(W::RefNull(NULL_REF));
                }
                code.push(W::StructNew(instance(result, linker)));
            }
            Op::Handler(mode) => {
                code.extend([
                    W::I32Const(mode),
                    W::StructNew(instance(Class::BufferedHandler, linker)),
                ]);
            }
            Op::Incoming(method) => return super::incoming::emit(method, class, linker, code),
            Op::Flow(method) => return method.emit(class, linker, code),
            Op::File(method) => return method.emit(class, linker, code),
            Op::PublisherResponse(method) => return method.emit(class, linker, code),
            Op::Handled(method) => return method.emit(class, linker, code),
            Op::PublisherStream => {
                nonnull(0, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::StructNew(instance(Class::StreamPublisher, linker)),
                ]);
            }
            Op::PublisherEmpty | Op::PublisherString { .. } | Op::PublisherBytes { .. } => {
                let bytes = linker.classes.load("[B")?;
                match self.operation {
                    Op::PublisherString { charset } => {
                        nonnull(0, linker, &mut code);
                        if charset {
                            nonnull(1, linker, &mut code);
                            let encode = super::upload::virtual_call(
                                linker,
                                Builtin::String.name(),
                                "getBytes",
                                "(Ljava/nio/charset/Charset;)[B",
                                false,
                            )?;
                            code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(encode)]);
                        } else {
                            string_chars(0, linker, &mut code)?;
                            code.extend([
                                empty_array(bytes),
                                W::Call(linker.import(Import::EncodeUtf8)),
                            ]);
                        }
                        let encoded = 1 + u32::from(charset);
                        code.extend([
                            W::LocalTee(encoded),
                            W::I32Const(0),
                            W::LocalGet(encoded),
                            cast(bytes),
                            W::ArrayLen,
                        ]);
                        locals.push(PAYLOAD);
                    }
                    Op::PublisherBytes { range } => {
                        nonnull(0, linker, &mut code);
                        if range {
                            code.extend([
                                W::LocalGet(1),
                                W::LocalGet(0),
                                cast(bytes),
                                W::ArrayLen,
                                W::I32LeU,
                                W::LocalGet(2),
                                W::LocalGet(0),
                                cast(bytes),
                                W::ArrayLen,
                                W::LocalGet(1),
                                W::I32Sub,
                                W::I32LeU,
                                W::I32And,
                            ]);
                            require(
                                linker.exception(Builtin::IndexOutOfBoundsException),
                                &mut code,
                            );
                            code.extend([W::LocalGet(0), W::LocalGet(1), W::LocalGet(2)]);
                        } else {
                            code.extend([
                                W::LocalGet(0),
                                W::I32Const(0),
                                W::LocalGet(0),
                                cast(bytes),
                                W::ArrayLen,
                            ]);
                        }
                    }
                    _ => code.extend([empty_array(bytes), W::I32Const(0), W::I32Const(0)]),
                }
                code.push(W::StructNew(instance(Class::BytePublisher, linker)));
            }
            Op::PublisherLength => {
                if class == instance(Class::StreamPublisher, linker) {
                    code.push(W::I64Const(-1));
                } else if class == instance(Class::FlowAdapter, linker) {
                    code.extend(get(class, 1, 0));
                } else {
                    code.extend(get(class, 2, 0));
                    code.push(W::I64ExtendI32U);
                }
            }
            Op::ResponseUri => {
                let request = linker
                    .classes
                    .load_builtin(Builtin::Http(Class::RequestImpl));
                code.extend(get(class, 2, 0));
                code.extend([cast(request), field(request, ADDRESS)]);
            }
            Op::ResponsePrevious | Op::ResponseSession => {
                let field = if matches!(self.operation, Op::ResponseSession) {
                    http_layout::RESPONSE_SSL_SESSION
                } else {
                    http_layout::RESPONSE_PREVIOUS
                };
                code.extend(get(class, field, 0));
                code.push(W::StructNew(instance(Class::Optional, linker)));
            }
            Op::Headers(method) => locals = method.emit(class, linker, &mut code)?,
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn client_tls<R: Read + Seek>(
    class: u32,
    default_client: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let context = u32::from(!default_client);
    let ssl_class = crypto::Class::SslContext.name();
    let default = linker.call(
        class,
        &MethodRef {
            class: ssl_class.into(),
            name: "getDefault".into(),
            descriptor: "()Ljavax/net/ssl/SSLContext;".into(),
        },
        false,
    )?;
    if !default_client {
        code.extend(get(class, 2, 0));
        code.extend([
            W::LocalTee(context),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
    }
    code.push(W::Call(default));
    if !default_client {
        code.extend([W::Else, W::LocalGet(context), W::End]);
    }
    code.push(W::LocalTee(context));

    if !default_client {
        code.extend(get(class, 3, 0));
        code.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
    }
    let default_parameters = super::upload::virtual_call(
        linker,
        ssl_class,
        "getDefaultSSLParameters",
        "()Ljavax/net/ssl/SSLParameters;",
        false,
    )?;
    code.extend([W::LocalGet(context), W::Call(default_parameters)]);
    if !default_client {
        code.push(W::Else);
        code.extend(get(class, 3, 0));
        code.push(W::End);
    }
    Ok(())
}

fn copy_ssl_parameters<R: Read + Seek>(
    source: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let parameters = linker.builtin_instance(Builtin::Crypto(crypto::Class::SslParameters));
    // The parameter object's arrays are private. Setters replace them, and getters copy them.
    for field in [
        jca::PARAMETERS_PROTOCOLS,
        jca::PARAMETERS_ENDPOINT,
        jca::PARAMETERS_CIPHERS,
        jca::PARAMETERS_APPLICATION_PROTOCOLS,
        jca::PARAMETERS_CLIENT_AUTH,
        jca::PARAMETERS_SERVER_NAMES,
        jca::PARAMETERS_SNI_MATCHERS,
    ] {
        code.extend(get(parameters, field as u32, source));
    }
    code.push(W::StructNew(parameters));
}

fn send<R: Read + Seek>(
    client: u32,
    asynchronous: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const SCRATCH: u32 = 3;
    const STATUS: u32 = 4;
    let request = instance(Class::RequestImpl, linker);
    let response = instance(Class::ResponseImpl, linker);
    let headers = instance(Class::Headers, linker);
    let session = linker.builtin_instance(Builtin::Crypto(crypto::Class::HttpSessionImpl));
    let bindings = linker.builtin_instance(Builtin::Crypto(crypto::Class::SslSessionValues));
    for &(support, _) in super::upload::Support::EXPORTS {
        linker.http_upload(support);
    }
    linker.future_support(concurrent::stages::Support::Tick);
    let handler = linker
        .classes
        .load_builtin(Builtin::Http(Class::BufferedHandler));
    let incoming = instance(Class::IncomingStream, linker);
    let publisher = instance(Class::ResponsePublisher, linker);
    let redirect = linker.classes.load_builtin(Builtin::Http(Class::Redirect));
    let bytes = linker.classes.load("[B")?;
    linker.runtime_string();
    instance(Class::Uri, linker);
    nonnull(1, linker, code);
    nonnull(2, linker, code);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(request)),
    ]);
    require(
        linker.exception(Builtin::UnsupportedOperationException),
        code,
    );
    if !asynchronous {
        code.extend([
            W::LocalGet(2),
            W::RefTestNonNull(HeapType::Concrete(handler)),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        let start = super::upload::virtual_call(
            linker,
            Class::Client.name(),
            "sendAsync",
            super::SEND_ASYNC,
            false,
        )?;
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(start),
            W::LocalSet(SCRATCH),
        ]);
        super::handled::await_response(SCRATCH, linker, code)?;
        code.push(W::End);
    }
    code.extend(get(client, http_layout::CLIENT_SHUTDOWN, 0));
    if asynchronous {
        code.extend([W::If(BlockType::Empty), W::I32Const(2)]);
        code.push(W::StructNewDefault(linker.exception(Builtin::IOException)));
        concurrent::empty_links(code);
        code.push(W::StructNew(linker.builtin_instance(Builtin::Concurrent(
            concurrent::Class::Completable,
        ))));
        code.extend([W::Return, W::End]);
    } else {
        code.push(W::I32Eqz);
        require(linker.exception(Builtin::IOException), code);
    }

    if asynchronous {
        code.extend([W::I32Const(0), W::RefNull(NULL_REF)]);
        concurrent::empty_links(code);
        code.extend([W::LocalGet(0), cast(client)]);
    }
    code.extend([
        W::LocalGet(2),
        W::RefTestNonNull(HeapType::Concrete(handler)),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    code.extend(get(handler, 0, 2));
    code.extend([
        W::Else,
        W::I32Const(abi::HTTP_PUBLISH),
        W::End,
        W::LocalSet(STATUS),
    ]);
    code.extend([W::LocalGet(1), cast(request)]);
    if !asynchronous {
        response_template(
            response,
            headers,
            STATUS,
            incoming,
            publisher,
            (session, bindings),
            code,
        );
    }
    code.push(W::LocalGet(STATUS));
    code.extend(get(request, TIMEOUT, 1));
    deadline(SCRATCH, linker, code);
    code.extend(get(client, 0, 0));
    deadline(SCRATCH, linker, code);
    code.extend(get(client, 2, 0));
    code.extend([cast(redirect), field(redirect, 1)]);
    if asynchronous {
        code.extend([W::Call(linker.import(Import::StartHttp)), W::LocalGet(1)]);
        response_template(
            response,
            headers,
            STATUS,
            incoming,
            publisher,
            (session, bindings),
            code,
        );
        code.extend([
            empty_array(bytes),
            W::StructNew(
                linker.builtin_instance(Builtin::Concurrent(concurrent::Class::HttpFuture)),
            ),
        ]);
        code.extend([
            W::LocalSet(SCRATCH),
            W::LocalGet(2),
            W::RefTestNonNull(HeapType::Concrete(handler)),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        concurrent::stages::attach_http_handler(SCRATCH, 2, linker, code);
        code.extend([W::End, W::LocalGet(SCRATCH)]);
        return Ok(());
    }
    code.extend([
        empty_array(bytes),
        W::LocalGet(0),
        cast(client),
        W::Call(linker.import(Import::SendHttpWithClient)),
        W::LocalSet(SCRATCH),
        W::LocalSet(STATUS),
    ]);
    code.extend([
        W::LocalGet(STATUS),
        W::I32Const(abi::HTTP_TLS_CALLBACK_FAILURE),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(SCRATCH),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(STATUS),
        W::I32Const(abi::HTTP_UPLOAD_FAILURE),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    super::upload::sync_failure(SCRATCH, linker, code)?;
    code.extend([W::Throw(exceptions::TAG), W::End]);
    for (error, exception) in [
        (abi::HTTP_IO_ERROR, Builtin::IOException),
        (
            abi::HTTP_TLS_FAILURE,
            Builtin::Crypto(crypto::Class::HandshakeException),
        ),
        (abi::HTTP_TIMEOUT, Builtin::Http(Class::Timeout)),
        (
            abi::HTTP_CONNECT_TIMEOUT,
            Builtin::Http(Class::ConnectTimeout),
        ),
    ] {
        code.extend([W::LocalGet(STATUS), W::I32Const(error), W::I32Ne]);
        require(linker.exception(exception), code);
    }
    code.push(W::LocalGet(SCRATCH));
    Ok(())
}

fn response_template(
    response: u32,
    headers: u32,
    mode: u32,
    incoming: u32,
    publisher: u32,
    session: (u32, u32),
    code: &mut Vec<W<'static>>,
) {
    // The witnesses supply concrete GC layouts to the host for this response.
    code.push(W::I32Const(0));
    code.push(W::LocalGet(mode));
    code.extend([
        W::I32Const(abi::HTTP_STREAM),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(RefType::EXTERNREF.heap_type),
        W::StructNew(incoming),
        W::Else,
    ]);
    code.push(W::LocalGet(mode));
    code.extend([
        W::I32Const(abi::HTTP_PUBLISH),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(RefType::EXTERNREF.heap_type),
        W::StructNew(publisher),
        W::Else,
        W::RefNull(NULL_REF),
        W::End,
        W::End,
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(headers),
        W::RefNull(NULL_REF),
    ]);
    crypto::session::witness(session.0, session.1, code);
    code.extend([W::I32Const(abi::HTTP_VERSION_1_1), W::StructNew(response)]);
}

fn client_tasks<R: Read + Seek>(
    class: u32,
    operation: i32,
    timeout: i64,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::I32Const(operation),
        W::I64Const(timeout),
        W::Call(linker.import(Import::HttpClientTasks)),
    ]);
}

fn duration_parts(per_second: i64, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::I64Const(per_second),
        W::I64RemS,
        W::LocalSet(1),
        W::LocalGet(0),
        W::I64Const(per_second),
        W::I64DivS,
        W::LocalGet(1),
        W::I64Const(0),
        W::I64LtS,
        W::I64ExtendI32U,
        W::I64Sub,
        W::LocalGet(1),
        W::LocalGet(1),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(per_second),
        W::Else,
        W::I64Const(0),
        W::End,
        W::I64Add,
        W::I64Const(1_000_000_000 / per_second),
        W::I64Mul,
        W::I32WrapI64,
    ]);
}

fn duration_to_millis<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    const WHOLE: u32 = 1;
    const FRACTION: u32 = 2;
    const RESULT: u32 = 3;
    const MILLIS_PER_SECOND: i64 = 1_000;

    code.extend(get(class, 0, 0));
    code.push(W::LocalSet(WHOLE));
    code.extend(get(class, 1, 0));
    code.extend([W::I64ExtendI32U, W::LocalSet(FRACTION)]);
    if linker.classes.target_release() >= 9 {
        // Keep the whole and fractional parts the same sign before rounding toward zero.
        code.extend([
            W::LocalGet(WHOLE),
            W::I64Const(0),
            W::I64LtS,
            W::If(BlockType::Empty),
            W::LocalGet(WHOLE),
            W::I64Const(1),
            W::I64Add,
            W::LocalSet(WHOLE),
            W::LocalGet(FRACTION),
            W::I64Const(1_000_000_000),
            W::I64Sub,
            W::LocalSet(FRACTION),
            W::End,
        ]);
    }
    let overflow = linker.exception(Builtin::ArithmeticException);
    let message = W::Call(literal("long overflow", linker));
    code.extend([
        W::LocalGet(WHOLE),
        W::I64Const(i64::MIN / MILLIS_PER_SECOND),
        W::I64LtS,
        W::LocalGet(WHOLE),
        W::I64Const(i64::MAX / MILLIS_PER_SECOND),
        W::I64GtS,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(overflow, message.clone(), code);
    code.extend([
        W::End,
        W::LocalGet(WHOLE),
        W::I64Const(MILLIS_PER_SECOND),
        W::I64Mul,
        W::LocalTee(WHOLE),
        W::LocalGet(FRACTION),
        W::I64Const(1_000_000),
        W::I64DivS,
        W::LocalTee(FRACTION),
        W::I64Add,
        W::LocalSet(RESULT),
        W::LocalGet(WHOLE),
        W::LocalGet(RESULT),
        W::I64Xor,
        W::LocalGet(FRACTION),
        W::LocalGet(RESULT),
        W::I64Xor,
        W::I64And,
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(overflow, message, code);
    code.extend([W::End, W::LocalGet(RESULT)]);
}

fn positive_duration<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnull(local, linker, code);
    let duration = linker.classes.load_builtin(Builtin::Http(Class::Duration));
    code.extend(get(duration, 0, local));
    code.extend([W::I64Const(0), W::I64LtS, W::I32Eqz]);
    code.extend(get(duration, 0, local));
    code.push(W::I64Eqz);
    code.extend(get(duration, 1, local));
    code.extend([W::I32Eqz, W::I32And, W::I32Eqz, W::I32And]);
    require(linker.exception(Builtin::IllegalArgumentException), code);
}

fn deadline<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let duration = linker.classes.load_builtin(Builtin::Http(Class::Duration));
    const NANOS: i64 = 1_000_000_000;
    code.extend([
        W::LocalTee(local),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(0),
        W::Else,
    ]);
    code.extend(get(duration, 0, local));
    code.extend([W::I64Const(i64::MAX / NANOS), W::I64GtU]);
    code.extend(get(duration, 0, local));
    code.extend([W::I64Const(i64::MAX / NANOS), W::I64Eq]);
    code.extend(get(duration, 1, local));
    code.extend([
        W::I32Const((i64::MAX % NANOS) as i32),
        W::I32GtU,
        W::I32And,
        W::I32Or,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(i64::MAX),
        W::Else,
    ]);
    code.extend(get(duration, 0, local));
    code.extend([W::I64Const(NANOS), W::I64Mul]);
    code.extend(get(duration, 1, local));
    code.extend([W::I64ExtendI32U, W::I64Add, W::End, W::End]);
}

pub(super) fn instance<R: Read + Seek>(class: Class, linker: &mut Linker<R>) -> u32 {
    linker.builtin_instance(Builtin::Http(class))
}

fn require(exception: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(exception));
    code.push(W::End);
}

pub(super) fn nonnull<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalGet(local));
    exceptions::check_nonnull(code, local, linker.exception(Builtin::NullPointerException));
    code.push(W::Drop);
}

fn literal<R: Read + Seek>(value: &str, linker: &mut Linker<R>) -> u32 {
    linker
        .string_literal(&value.encode_utf16().collect::<Vec<_>>())
        .1
}

fn validate_request_uri<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(local, linker, code);
    super::uri::read_text(local, linker, code)?;
    code.push(W::Call(linker.import(Import::ValidateHttpUri)));
    require(linker.exception(Builtin::IllegalArgumentException), code);
    Ok(())
}

pub(super) fn string_chars<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend(standard::text(local, string, chars));
    Ok(())
}

pub(super) fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

pub(super) fn empty_array(class: u32) -> W<'static> {
    W::ArrayNewFixed {
        array_type_index: class,
        array_size: 0,
    }
}

fn field(class: u32, index: u32) -> W<'static> {
    W::StructGet {
        struct_type_index: class,
        field_index: index,
    }
}

pub(super) fn get(class: u32, index: u32, local: u32) -> [W<'static>; 3] {
    [W::LocalGet(local), cast(class), field(class, index)]
}

fn assign(class: u32, field: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: field,
        },
    ]);
}
