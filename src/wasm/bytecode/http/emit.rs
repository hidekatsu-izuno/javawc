mod duration;
use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::archive_runtime::{self as abi, Import, crypto as jca, http_layout},
};

use super::{Class, Method, Operation};
use crate::wasm::bytecode::{
    Body, concat, concurrent, crypto, enums,
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    standard,
};

use http_layout::{
    REQUEST_EXPECT_CONTINUE, REQUEST_HEADERS as HEADERS, REQUEST_METHOD as METHOD,
    REQUEST_PUBLISHER as PUBLISHER, REQUEST_TIMEOUT as TIMEOUT, REQUEST_URI as ADDRESS,
    REQUEST_VERSION,
};

pub(super) fn buffer_size<R: Read + Seek>(linker: &mut Linker<R>) -> [W<'static>; 2] {
    [
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::HttpBufferSize)),
    ]
}

const CLIENT_BUILDER_VERSION: u32 = 4;
const CLIENT_BUILDER_COOKIE_HANDLER: u32 = 5;
const CLIENT_BUILDER_PROXY: u32 = 6;
const CLIENT_BUILDER_AUTHENTICATOR: u32 = 7;
const CLIENT_BUILDER_EXECUTOR: u32 = 8;
const CLIENT_BUILDER_LOCAL_ADDRESS: u32 = 9;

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
            Op::UnixAddress(operation) => locals = operation.emit(class, linker, &mut code)?,
            Op::DatagramSocket(operation) => locals = operation.emit(class, linker, &mut code)?,
            Op::DatagramPacket(operation) => locals = operation.emit(class, linker, &mut code)?,
            Op::InetAddress(operation) => locals = operation.emit(class, linker, &mut code)?,
            Op::NetworkInterface(operation) => locals = operation.emit(class, linker, &mut code)?,
            Op::Uri(operation) => locals = operation.emit(class, linker, &mut code)?,
            Op::WebSocket(operation) => locals = operation.emit(class, linker, &mut code)?,
            Op::RequestEquals | Op::RequestHash => super::request_value::emit(
                class,
                matches!(self.operation, Op::RequestEquals),
                linker,
                &mut code,
            )?,
            Op::RequestText => locals = super::request_value::text(linker, &mut code)?,
            // Instant and Duration use the same (seconds, nanos) representation
            // and the same comparison and hash algorithms.
            Op::DurationValue(method) => return method.emit(class, linker, code),
            Op::DurationGet => locals = duration::get_unit(class, linker, &mut code)?,
            Op::DurationUnits => {
                super::super::period::units(&["SECONDS", "NANOS"], linker, &mut code)?
            }
            Op::DurationPositive => duration::positive(class, &mut code),
            Op::DurationWith(nanos) => locals = duration::with(class, nanos, linker, &mut code)?,
            Op::DurationShift(scale, minus) => {
                locals = duration::shift(class, scale, minus, linker, &mut code)?
            }
            Op::DurationFrom => locals = duration::from(linker, &mut code)?,
            Op::DurationAdjust(minus) => duration::adjust(class, minus, linker, &mut code)?,
            Op::DurationTruncate => {
                locals = super::super::instant::truncate(class, false, linker, &mut code)?
            }
            Op::DurationUnit => locals = duration::unit(class, linker, &mut code)?,
            Op::DurationParse => locals = duration::parse(linker, &mut code)?,
            Op::DurationNegate(abs) => locals = duration::negate(class, abs, linker, &mut code),
            Op::DurationAdd(subtract) => duration::add(class, subtract, linker, &mut code)?,
            Op::DurationArithmetic(op) => {
                locals = duration::arithmetic(class, op, linker, &mut code)?
            }
            Op::DurationBetween => {
                locals = super::super::chrono::duration_between(class, linker, &mut code)?
            }
            Op::DurationWhole(scale) => {
                let math = Builtin::Language(super::super::language::Class::Math);
                let multiply = super::super::instant::static_call(
                    class,
                    math,
                    "multiplyExact",
                    "(JJ)J",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::I64Const(scale),
                    W::Call(multiply),
                    W::LocalSet(0),
                ]);
                locals.push(ValType::I32);
                create_duration(0, 1, linker, &mut code);
            }
            Op::DurationOf(per_second) => {
                let nanos = if per_second == 1 {
                    code.extend([W::I32Const(0), W::LocalSet(1)]);
                    1
                } else {
                    duration_parts(0, 1, per_second, &mut code);
                    locals.push(ValType::I64);
                    code.extend([W::LocalSet(2), W::LocalSet(0)]);
                    2
                };
                locals.push(ValType::I32);
                create_duration(0, nanos, linker, &mut code);
            }
            Op::DurationAdjusted => {
                const SECONDS: u32 = 0;
                const ADJUSTMENT: u32 = 1;
                const REMAINDER: u32 = 2;
                const NANOS: u32 = 3;
                duration_parts(ADJUSTMENT, REMAINDER, 1_000_000_000, &mut code);
                code.extend([W::LocalSet(NANOS), W::LocalSet(ADJUSTMENT)]);
                checked_duration_sum(SECONDS, ADJUSTMENT, REMAINDER, linker, &mut code);
                code.push(W::LocalSet(SECONDS));
                create_duration(SECONDS, NANOS, linker, &mut code);
                locals.extend([ValType::I64, ValType::I32]);
            }
            Op::DurationPart(0, divisor) => {
                code.extend(get(class, 1, 0));
                if divisor != 1 {
                    code.extend([W::I32Const(divisor as i32), W::I32DivS]);
                }
            }
            Op::DurationTotal(scale) | Op::DurationPart(scale, _) => {
                code.extend(get(class, 0, 0));
                if scale != 1 {
                    code.extend([W::I64Const(scale), W::I64DivS]);
                }
                if let Op::DurationPart(_, modulus @ 1..) = self.operation {
                    code.extend([W::I64Const(modulus), W::I64RemS, W::I32WrapI64]);
                }
            }
            Op::DurationSubsecond(scale) => {
                duration_subsecond(class, scale, linker, &mut code);
                locals.extend([ValType::I64; 3]);
            }
            Op::DurationText => {
                code.extend(get(class, 0, 0));
                code.push(W::I64Eqz);
                code.extend(get(class, 1, 0));
                code.extend([
                    W::I32Eqz,
                    W::I32And,
                    W::If(BlockType::Empty),
                    W::Call(concat::word("PT0S", linker)),
                    W::Return,
                    W::End,
                ]);
                let chars = linker.classes.load("[C")?;
                code.extend([W::I32Const(0), W::ArrayNewDefault(chars)]);
                code.extend(get(class, 0, 0));
                code.extend(get(class, 1, 0));
                code.extend([
                    W::I32Const(i32::from(linker.classes.target_release())),
                    W::Call(linker.import(Import::DurationFormat)),
                    W::StructNew(linker.runtime_string()),
                ]);
            }
            Op::DurationSign(negative) => {
                code.extend(get(class, 0, 0));
                if negative {
                    code.extend([W::I64Const(0), W::I64LtS]);
                } else {
                    code.push(W::I64Eqz);
                    code.extend(get(class, 1, 0));
                    code.extend([W::I32Eqz, W::I32And]);
                }
            }
            Op::OptionalEmpty => {
                let class = instance(Class::Optional, linker);
                // A response getter can run in a different image from its
                // caller. Both must use the same Optional.EMPTY instance.
                let global = linker.builtin_global(
                    "java/util/Optional/EMPTY",
                    crate::wasm::bytecode::Value::Ref(class),
                );
                locals.push(PAYLOAD);
                code.extend([
                    W::GlobalGet(global),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::StructNew(class),
                    W::LocalTee(0),
                    W::GlobalSet(global),
                ]);
                linker.publish_shared_object(0, &mut code);
                code.extend([W::End, W::GlobalGet(global)]);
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
                code.extend(buffer_size(linker));
                code.push(W::Drop);
                code.push(W::Call(linker.import(Import::InitializeHttpHeaders)));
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
                if default_client {
                    code.push(W::RefNull(NULL_REF));
                } else {
                    code.extend(get(class, CLIENT_BUILDER_COOKIE_HANDLER, 0));
                }
                if default_client {
                    code.push(W::RefNull(NULL_REF));
                } else {
                    code.extend(get(class, CLIENT_BUILDER_PROXY, 0));
                }
                super::proxy::default::effective_selector(
                    class,
                    default_client,
                    CLIENT_BUILDER_PROXY,
                    linker,
                    &mut code,
                )?;
                linker.http_upload(super::upload::Support::Proxy);
                if default_client {
                    code.push(W::RefNull(NULL_REF));
                } else {
                    code.extend(get(class, CLIENT_BUILDER_AUTHENTICATOR, 0));
                }
                code.push(W::I32Const(i32::from(linker.classes.target_release())));
                if default_client {
                    code.push(W::RefNull(NULL_REF));
                } else {
                    code.extend(get(class, CLIENT_BUILDER_EXECUTOR, 0));
                }
                if default_client {
                    code.push(W::RefNull(NULL_REF));
                } else {
                    code.extend(get(class, CLIENT_BUILDER_LOCAL_ADDRESS, 0));
                }
                code.push(W::StructNew(instance(Class::ClientImpl, linker)));
            }
            Op::ClientExecutor => {
                let context = linker
                    .classes
                    .load_builtin(Builtin::Http(Class::ExecutorContext));
                code.extend(get(class, http_layout::CLIENT_EXECUTOR, 0));
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                ]);
                code.extend(get(context, 0, 1));
                code.extend([
                    W::End,
                    W::Call(super::optional::of_nullable(class, linker)?),
                ]);
                locals.push(PAYLOAD);
            }
            Op::SetClientExecutor => {
                nonnull(1, linker, &mut code);
                linker.publish_shared_object(1, &mut code);
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::StructNew(instance(Class::ExecutorContext, linker)),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: CLIENT_BUILDER_EXECUTOR,
                    },
                    W::LocalGet(0),
                ]);
            }
            Op::SetClientLocalAddress => {
                if class
                    == linker
                        .classes
                        .load_builtin(Builtin::Http(Class::ClientBuilder))
                {
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::UnsupportedOperationException),
                    ));
                } else {
                    assign(
                        class,
                        CLIENT_BUILDER_LOCAL_ADDRESS,
                        W::LocalGet(1),
                        &mut code,
                    );
                    code.push(W::LocalGet(0));
                }
            }
            Op::SetClientPriority => {
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::I32LtS,
                    W::LocalGet(1),
                    W::I32Const(256),
                    W::I32GtS,
                    W::I32Or,
                    W::If(BlockType::Empty),
                ]);
                let error = linker.exception(Builtin::IllegalArgumentException);
                let message = concat::word("priority must be between 1 and 256", linker);
                exceptions::throw_new_with_message(error, W::Call(message), &mut code);
                // OpenJDK's built client does not use this builder setting through Java 25.
                code.extend([W::End, W::LocalGet(0)]);
            }
            Op::ExecutorRun(admission) => {
                super::executor::run(class, admission, linker, &mut code)?
            }
            Op::ExecutorAwait => locals = super::executor::await_cooperatively(linker, &mut code)?,
            Op::SetClientProxy => {
                nonnull(1, linker, &mut code);
                linker.publish_shared_object(1, &mut code);
                assign(class, CLIENT_BUILDER_PROXY, W::LocalGet(1), &mut code);
                code.push(W::LocalGet(0));
            }
            Op::ProxyMethod(method) => locals = method.emit(class, linker, &mut code)?,
            Op::SetClientAuthenticator => {
                linker.http_upload(super::upload::Support::Authentication);
                linker.http_upload(super::upload::Support::ProxyAuthentication);
                nonnull(1, linker, &mut code);
                linker.publish_shared_object(1, &mut code);
                assign(
                    class,
                    CLIENT_BUILDER_AUTHENTICATOR,
                    W::LocalGet(1),
                    &mut code,
                );
                code.push(W::LocalGet(0));
            }
            Op::Authentication(method) => locals = method.emit(class, linker, &mut code)?,
            Op::SetClientCookieHandler => {
                linker.http_upload(super::upload::Support::Cookies);
                nonnull(1, linker, &mut code);
                linker.publish_shared_object(1, &mut code);
                assign(
                    class,
                    CLIENT_BUILDER_COOKIE_HANDLER,
                    W::LocalGet(1),
                    &mut code,
                );
                code.push(W::LocalGet(0));
            }
            Op::PublicConstructor => {}
            Op::CacheDefault(set) => {
                let global = linker.response_cache_default();
                if set {
                    code.extend([W::LocalGet(0), W::GlobalSet(global)]);
                } else {
                    code.push(W::GlobalGet(global));
                }
            }
            Op::CacheSession => code.push(W::Call(super::optional::empty(class, linker)?)),
            Op::Idn(ascii, flags) => {
                crate::wasm::bytecode::documents::nonnull(0, linker, &mut code);
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                let output = if flags { 2 } else { 1 };
                locals.push(PAYLOAD);
                code.extend(standard::text(0, string, chars));
                code.extend([
                    if flags {
                        W::LocalGet(1)
                    } else {
                        W::I32Const(0)
                    },
                    W::I32Const(i32::from(ascii)),
                    W::Call(linker.import(Import::Idn)),
                    W::LocalTee(output),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::IllegalArgumentException),
                ));
                code.extend([
                    W::End,
                    W::LocalGet(output),
                    W::RefCastNonNull(HeapType::Concrete(chars)),
                    W::StructNew(string),
                ]);
            }
            Op::CookieValue(method) => locals = method.emit(class, linker, &mut code)?,
            Op::CookieManager(method) => locals = method.emit(class, linker, &mut code)?,
            Op::CookieStore(method) => locals = method.emit(class, linker, &mut code)?,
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
                code.extend([W::LocalGet(0), cast(class)]);
                http_version(1, linker, &mut code);
                code.extend([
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
                nonnull(1, linker, &mut code);
                locals.push(PAYLOAD);
                super::request_snapshot::validate_timeout(1, 2, linker, &mut code)?;
                let field = if matches!(self.operation, Op::ClientTimeout) {
                    0
                } else {
                    TIMEOUT
                };
                assign(class, field, W::LocalGet(1), &mut code);
                code.push(W::LocalGet(0));
            }
            Op::Shutdown(operation) => {
                if operation == Some(abi::HTTP_TASKS_WAIT) {
                    locals = super::lifecycle::close(class, linker, &mut code)?;
                } else {
                    super::lifecycle::shutdown(
                        class,
                        operation.unwrap_or(abi::HTTP_TASKS_SHUTDOWN),
                        linker,
                        &mut code,
                    );
                }
            }
            Op::Terminated => super::lifecycle::terminated(class, linker, &mut code),
            Op::AwaitTermination => {
                locals = super::lifecycle::await_termination(class, linker, &mut code)?;
            }
            Op::DefaultLifecycle(method) => locals = method.emit(class, linker, &mut code)?,
            Op::PushFactory => code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::StructNew(instance(Class::PushMap, linker)),
            ]),
            Op::PushApply => locals = super::push::apply(class, linker, &mut code)?,
            Op::AcceptPush => {
                accept_push(class, linker, &mut code)?;
                locals.extend([ValType::I32, PAYLOAD, ValType::Ref(RefType::EXTERNREF)]);
            }
            Op::Send { .. } | Op::SendManaged | Op::SendWithPush => {
                let push = matches!(self.operation, Op::SendWithPush);
                if push {
                    // Save the extra argument before reusing slot 3 as scratch.
                    code.extend([W::LocalGet(3), W::LocalSet(7)]);
                }
                let asynchronous = !matches!(
                    self.operation,
                    Op::Send {
                        asynchronous: false
                    }
                );
                let submit = push || matches!(self.operation, Op::Send { asynchronous: true });
                send(class, asynchronous, submit, push, linker, &mut code)?;
                if !push {
                    locals.push(PAYLOAD);
                }
                locals.push(ValType::I32);
                if push {
                    locals.extend([ValType::Ref(RefType::EXTERNREF), PAYLOAD, PAYLOAD]);
                } else if asynchronous {
                    locals.extend([ValType::Ref(RefType::EXTERNREF), PAYLOAD]);
                }
            }
            Op::RequestBuilder { has_uri } => {
                if has_uri {
                    locals.push(PAYLOAD);
                    validate_request_uri(0, linker, &mut code)?;
                    code.push(W::LocalGet(0));
                } else {
                    code.push(W::RefNull(NULL_REF));
                }
                let headers = linker.classes.load("[Ljava/lang/Object;")?;
                code.extend([
                    W::Call(literal("GET", linker)),
                    W::RefNull(NULL_REF),
                    empty_array(headers),
                    W::RefNull(NULL_REF),
                    W::I32Const(abi::HTTP_VERSION_UNSPECIFIED),
                    W::I32Const(abi::HTTP_EXPECT_DISABLED),
                    W::StructNew(instance(Class::RequestBuilderImpl, linker)),
                ]);
            }
            Op::RequestUri => {
                locals.push(PAYLOAD);
                validate_request_uri(1, linker, &mut code)?;
                assign(class, ADDRESS, W::LocalGet(1), &mut code);
                code.push(W::LocalGet(0));
            }
            Op::ProtectedConstructor => {}
            Op::RequestSnapshot => {
                locals.extend(super::request_snapshot::emit(class, linker, &mut code)?);
            }
            Op::RequestFrom => locals = super::request_builder::copy(class, linker, &mut code)?,
            Op::RequestExpectContinue => {
                code.extend(get(class, REQUEST_EXPECT_CONTINUE, 0));
                code.extend([W::I32Const(abi::HTTP_EXPECT_DISABLED), W::I32Ne]);
            }
            Op::SetExpectContinue => {
                let enabled = if linker.classes.target_release() >= 24 {
                    abi::HTTP_EXPECT_FALLBACK
                } else {
                    abi::HTTP_EXPECT_CONTINUE
                };
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(enabled),
                    W::I32Const(abi::HTTP_EXPECT_DISABLED),
                    W::LocalGet(1),
                    W::Select,
                    W::StructSet {
                        struct_type_index: class,
                        field_index: REQUEST_EXPECT_CONTINUE,
                    },
                    W::LocalGet(0),
                ]);
            }
            Op::RequestHeaderPairs => {
                locals = super::request_builder::add_pairs(linker, &mut code)?
            }
            Op::DefaultHead => {
                // The interface default calls the application's method override.
                // The JDK builder has its own override with an absent publisher.
                let empty = super::super::instant::static_call(
                    class,
                    Builtin::Http(Class::Publishers),
                    "noBody",
                    "()Ljava/net/http/HttpRequest$BodyPublisher;",
                    linker,
                )?;
                let method = super::upload::virtual_call(
                    linker,
                    Class::RequestBuilder.name(),
                    "method",
                    super::REQUEST_METHOD,
                    true,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(literal("HEAD", linker)),
                    W::Call(empty),
                    W::Call(method),
                ]);
            }
            Op::RequestMethod(name, has_body) => {
                if name.is_none() {
                    nonnull(1, linker, &mut code);
                    locals.push(PAYLOAD);
                    super::request_snapshot::check_method(1, 3, true, linker, &mut code)?;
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
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                let null = linker.exception(Builtin::NullPointerException);
                for (argument, label) in [(1, "name"), (2, "value")] {
                    code.extend([W::LocalGet(argument), W::RefIsNull, W::If(BlockType::Empty)]);
                    exceptions::throw_new_with_message(
                        null,
                        W::Call(literal(label, linker)),
                        &mut code,
                    );
                    code.push(W::End);
                }
                let headers = linker.classes.load("[Ljava/lang/Object;")?;
                code.extend(get(class, HEADERS, 0));
                code.push(cast(headers));
                code.extend([
                    W::LocalGet(1),
                    cast(string),
                    W::LocalGet(2),
                    cast(string),
                    W::I32Const(i32::from(replace)),
                    W::Call(linker.import(Import::SetHttpRequestHeader)),
                    W::LocalSet(4),
                    W::LocalSet(3),
                    W::LocalGet(4),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(4),
                    cast(chars),
                    W::StructNew(string),
                    W::LocalSet(4),
                ]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalArgumentException),
                    W::LocalGet(4),
                    &mut code,
                );
                code.push(W::End);
                assign(class, HEADERS, W::LocalGet(3), &mut code);
                code.push(W::LocalGet(0));
                locals.extend([PAYLOAD, PAYLOAD]);
            }
            Op::RequestBuild | Op::RequestCopy => {
                let building = matches!(self.operation, Op::RequestBuild);
                if building {
                    code.extend(get(class, ADDRESS, 0));
                    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                    exceptions::throw_new_with_message(
                        linker.exception(Builtin::IllegalStateException),
                        W::Call(literal("uri is null", linker)),
                        &mut code,
                    );
                    code.push(W::End);
                    code.push(W::Call(linker.import(Import::InitializeHttpHeaders)));
                }
                if building {
                    locals.extend([PAYLOAD; 3]);
                    super::request_builder::snapshot_headers(class, linker, &mut code)?;
                }
                for field in ADDRESS..=REQUEST_EXPECT_CONTINUE {
                    if building && field == HEADERS {
                        code.push(W::LocalGet(1));
                    } else {
                        code.extend(get(class, field, 0));
                    }
                }
                let result = if building {
                    code.push(W::LocalGet(3));
                    Class::ImmutableRequest
                } else {
                    Class::RequestBuilderImpl
                };
                code.push(W::StructNew(instance(result, linker)));
            }
            // Clients and sent requests store nullable settings directly.
            // Optional.ofNullable shares only the empty result.
            Op::NullableField(field) => {
                code.extend(get(class, field, 0));
                code.push(W::Call(super::optional::of_nullable(class, linker)?));
            }
            Op::RequestVersion | Op::RequestHeaders | Op::RequestOptional(_) => {
                // Keep the raw transport fields intact. The trailing reference,
                // holds Java views shared by requests in a redirect chain.
                const VIEW: u32 = http_layout::REQUEST_HEADERS_VIEW;
                let field = match self.operation {
                    Op::RequestVersion => REQUEST_VERSION,
                    Op::RequestHeaders => HEADERS,
                    Op::RequestOptional(field) => field,
                    _ => unreachable!(),
                };
                let views = linker.classes.load("[Ljava/lang/Object;")?;
                let slot = (field - PUBLISHER) as i32;
                locals.extend([PAYLOAD, PAYLOAD]);
                code.extend(get(class, VIEW, 0));
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::I32Const((REQUEST_VERSION - PUBLISHER + 1) as i32),
                    W::ArrayNewDefault(views),
                    W::LocalSet(1),
                ]);
                assign(class, VIEW, W::LocalGet(1), &mut code);
                code.extend([
                    W::End,
                    W::LocalGet(1),
                    cast(views),
                    W::I32Const(slot),
                    W::ArrayGet(views),
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                code.extend(get(class, field, 0));
                if field == HEADERS {
                    super::headers::wrap_pairs(2, linker, &mut code)?;
                } else {
                    if field == REQUEST_VERSION {
                        code.extend([
                            W::I32Eqz,
                            W::If(BlockType::Result(PAYLOAD)),
                            W::RefNull(NULL_REF),
                            W::Else,
                        ]);
                        code.extend(get(class, REQUEST_VERSION, 0));
                        super::handled::version_value(linker, &mut code);
                        code.push(W::End);
                    }
                    code.push(W::Call(super::optional::of_nullable(class, linker)?));
                }
                code.extend([
                    W::LocalSet(2),
                    W::LocalGet(1),
                    cast(views),
                    W::I32Const(slot),
                    W::LocalGet(2),
                    W::ArraySet(views),
                    W::End,
                    W::LocalGet(2),
                ]);
            }
            // With an application CharsetProvider, response headers must be
            // resolved in the guest. A null charset means choose it at apply().
            Op::Handler(abi::HTTP_TEXT) if linker.classes.declares_charset_provider() => {
                code.push(W::StructNewDefault(instance(Class::CharsetHandler, linker)));
            }
            Op::Handler(mode) => {
                code.extend([
                    W::I32Const(mode),
                    W::StructNew(instance(Class::BufferedHandler, linker)),
                ]);
            }
            Op::Incoming(method) => return super::incoming::emit(method, class, linker, code),
            Op::Flow(method) => return method.emit(class, linker, code),
            Op::Aggregate(method) => return method.emit(class, linker, code),
            Op::StreamPublisherFlow(method) => return method.emit(class, linker, code),
            Op::File(method) => return method.emit(class, linker, code),
            Op::Iterable(method) => return method.emit(class, linker, code),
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
                        publisher_content(None, linker, &mut code);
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
                        publisher_content(Some(range), linker, &mut code);
                        if range {
                            let check = linker.call(
                                class,
                                &MethodRef {
                                    class: "java/util/Objects".into(),
                                    name: "checkFromIndexSize".into(),
                                    descriptor: "(III)I".into(),
                                },
                                false,
                            )?;
                            code.extend([
                                W::LocalGet(0),
                                W::LocalGet(1),
                                W::LocalGet(2),
                                W::LocalGet(0),
                                cast(bytes),
                                W::ArrayLen,
                                W::Call(check),
                                W::LocalGet(2),
                            ]);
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
                let publisher = match self.operation {
                    Op::PublisherEmpty => Class::EmptyPublisher,
                    Op::PublisherString { .. } => Class::StringPublisher,
                    _ => Class::BytePublisher,
                };
                // Snapshot the property before subscribers can change it.
                if publisher != Class::EmptyPublisher {
                    code.extend(buffer_size(linker));
                    code.push(W::Drop);
                }
                code.push(W::StructNew(instance(publisher, linker)));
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
            Op::ResponseText => {
                let request = instance(Class::RequestImpl, linker);
                let uri_text = super::super::documents::virtual_call(
                    Builtin::Http(Class::Uri),
                    "toString",
                    "()Ljava/lang/String;",
                    linker,
                )?;
                let decimal = super::super::instant::static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(I)Ljava/lang/String;",
                    linker,
                )?;
                code.push(W::Call(concat::word("(", linker)));
                code.extend(get(class, 2, 0));
                code.extend([
                    cast(request),
                    field(request, METHOD),
                    W::Call(concat::word(" ", linker)),
                ]);
                code.extend(get(class, 2, 0));
                code.extend([
                    cast(request),
                    field(request, ADDRESS),
                    W::Call(uri_text),
                    W::Call(concat::word(") ", linker)),
                ]);
                code.extend(get(class, 0, 0));
                code.extend([W::Call(decimal), W::Call(linker.concatenate_strings(6))]);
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
                // The host supplies a raw previous response or SSL session.
                // Once delivered, only this getter reads the slot. Replace it
                // with the Java Optional on first access, preserving the wire
                // layout for response templates and older Wasm artifacts.
                let optional = instance(Class::Optional, linker);
                locals.push(PAYLOAD);
                code.extend(get(class, field, 0));
                code.extend([
                    W::LocalTee(1),
                    W::RefTestNonNull(HeapType::Concrete(optional)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(super::optional::of_nullable(class, linker)?),
                    W::LocalSet(1),
                ]);
                assign(class, field, W::LocalGet(1), &mut code);
                code.extend([W::End, W::LocalGet(1)]);
            }
            Op::ResponseConnectionLabel => {
                if linker.classes.builtin(class) == Some(Builtin::Http(Class::ResponseImpl)) {
                    let format = super::super::instant::static_call(
                        class,
                        Builtin::String,
                        "valueOf",
                        "(J)Ljava/lang/String;",
                        linker,
                    )?;
                    code.extend(get(class, http_layout::RESPONSE_CONNECTION_LABEL, 0));
                    code.extend([
                        W::LocalTee(1),
                        W::I64Eqz,
                        W::If(BlockType::Result(PAYLOAD)),
                        W::RefNull(NULL_REF),
                        W::Else,
                        W::LocalGet(1),
                        W::Call(format),
                        W::End,
                    ]);
                    locals.push(ValType::I64);
                } else {
                    code.push(W::RefNull(NULL_REF));
                }
                code.push(W::Call(super::optional::of_nullable(class, linker)?));
            }
            Op::Headers(method) => locals = method.emit(class, linker, &mut code)?,
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn http_version<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let version = instance(Class::Version, linker);
    code.extend(get(version, 1, local));
    code.extend([W::I32Const(abi::HTTP_VERSION_1_1), W::I32Add]);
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
    let layout = crypto::Class::SslParameters;
    let parameters = linker.builtin_instance(Builtin::Crypto(layout));
    let legacy_client_auth = linker.classes.target_release() < 25;
    // The parameter object's arrays are private. Setters replace them, and getters copy them.
    for field in 0..layout.fields().len() {
        if matches!(field, jca::PARAMETERS_APPLICATION_PROTOCOLS | jca::PARAMETERS_SCHEMES | jca::PARAMETERS_GROUPS) {
            // OpenJDK HttpClient's SSLParameters copy omits these provider
            // settings. ALPN is selected from the requested HTTP version.
            code.push(W::RefNull(NULL_REF));
            continue;
        }
        code.extend(get(parameters, field as u32, source));
        if field == jca::PARAMETERS_CLIENT_AUTH && legacy_client_auth {
            // Legacy HttpClient applies setWantClientAuth last, which clears needClientAuth.
            code.extend([W::I32Const(jca::CLIENT_AUTH_WANT), W::I32Eq]);
        }
    }
    code.push(W::StructNew(parameters));
}

fn accept_push<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const MODE: u32 = 2;
    const FUTURE: u32 = 3;
    nonnull(1, linker, code);
    let interface = linker.classes.load_builtin(Builtin::Http(Class::Handler));
    code.push(W::LocalGet(1));
    linker.checked_cast(interface, 1, code);
    code.push(W::Drop);
    let buffered = instance(Class::BufferedHandler, linker);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(buffered)),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    code.extend(get(buffered, 0, 1));
    code.extend([
        W::Else,
        W::I32Const(abi::HTTP_PUBLISH),
        W::End,
        W::LocalSet(MODE),
    ]);
    code.extend([W::I32Const(0), W::RefNull(NULL_REF)]);
    concurrent::empty_links(code);
    code.extend(get(class, 0, 0));
    code.extend([
        W::RefAsNonNull,
        W::LocalGet(MODE),
        W::Call(linker.import(Import::AcceptHttpPush)),
        W::LocalTee(4),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let message = concat::word("non-null bodyHandler", linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalStateException),
        W::Call(message),
        code,
    );
    code.extend([W::End, W::LocalGet(4)]);
    code.extend(get(class, 1, 0));
    response_template(
        instance(Class::ResponseImpl, linker),
        instance(Class::Headers, linker),
        MODE,
        instance(Class::ResponsePublisher, linker),
        (
            linker.builtin_instance(Builtin::Crypto(crypto::Class::HttpSessionImpl)),
            linker.builtin_instance(Builtin::Crypto(crypto::Class::SslSessionValues)),
        ),
        code,
    );
    code.push(empty_array(linker.classes.load("[B")?));
    code.extend(get(class, 2, 0));
    code.extend([
        W::RefNull(RefType::EXTERNREF.heap_type),
        W::StructNew(linker.builtin_instance(Builtin::Concurrent(concurrent::Class::HttpFuture))),
        W::LocalSet(FUTURE),
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(buffered)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    concurrent::stages::attach_http_handler(FUTURE, 1, linker, code);
    code.extend([W::End, W::LocalGet(FUTURE)]);
    Ok(())
}

fn send<R: Read + Seek>(
    client: u32,
    asynchronous: bool,
    submit: bool,
    push: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const SCRATCH: u32 = 3;
    const STATUS: u32 = 4;
    const TASK: u32 = 5;
    const EXECUTOR: u32 = 6;
    let request = instance(Class::RequestImpl, linker);
    let response = instance(Class::ResponseImpl, linker);
    let headers = instance(Class::Headers, linker);
    let session = linker.builtin_instance(Builtin::Crypto(crypto::Class::HttpSessionImpl));
    let bindings = linker.builtin_instance(Builtin::Crypto(crypto::Class::SslSessionValues));
    for &(support, _) in super::upload::Support::EXPORTS {
        use super::upload::Support;
        match support {
            Support::Push if !push => continue,
            Support::UrlCookies | Support::UrlCookieIoError => continue,
            // The builder may live in another image. Its callbacks must be
            // callable from the image that actually submits the request.
            Support::Cookies | Support::Proxy if !linker.classes.shared_builtin_state() => continue,
            _ => {}
        }
        linker.http_upload(support);
    }
    linker.future_support(concurrent::stages::Support::Tick);
    let handler = linker
        .classes
        .load_builtin(Builtin::Http(Class::BufferedHandler));
    let publisher = instance(Class::ResponsePublisher, linker);
    let redirect = linker.classes.load_builtin(Builtin::Http(Class::Redirect));
    let bytes = linker.classes.load("[B")?;
    linker.runtime_string();
    instance(Class::Uri, linker);
    // Since Java 16 send checks and clears interruption before validating
    // the request. Java 11 observes it only when waiting for the response.
    if !asynchronous && linker.classes.target_release() >= 16 {
        code.extend([
            W::Call(super::lifecycle::interrupted(client, linker)?),
            W::If(BlockType::Empty),
            W::StructNewDefault(linker.exception(Builtin::InterruptedException)),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
    }
    nonnull(1, linker, code);
    nonnull(2, linker, code);
    if !asynchronous {
        code.extend([
            W::LocalGet(2),
            W::RefTestNonNull(HeapType::Concrete(handler)),
            W::I32Eqz,
        ]);
        code.extend(get(client, http_layout::CLIENT_EXECUTOR, 0));
        code.extend([W::RefIsNull, W::I32Eqz, W::I32Or]);
        // Closed clients return an already failed future. Use the same
        // synchronous exception wrapper as a shutdown during the exchange.
        code.extend(get(client, http_layout::CLIENT_SHUTDOWN, 0));
        code.push(W::I32Or);
        // A blocking host call would prevent other Java threads from
        // interrupting this send. Use the managed exchange when they exist.
        super::super::threads::scheduler::first_group_member(linker, SCRATCH, code);
        code.extend([W::LocalGet(SCRATCH), W::RefIsNull, W::I32Eqz, W::I32Or]);
        if linker.classes.target_release() == 11 {
            let interrupted = super::upload::virtual_call(
                linker,
                Builtin::Thread.name(),
                "isInterrupted",
                "()Z",
                false,
            )?;
            code.extend([
                W::Call(linker.current_thread()),
                W::Call(interrupted),
                W::I32Or,
            ]);
        }
        code.push(W::If(BlockType::Empty));
        let (start, _) = linker.special_call(
            client,
            &MethodRef {
                class: Class::ClientImpl.name().into(),
                name: super::SEND_MANAGED.into(),
                descriptor: super::SEND_ASYNC.into(),
            },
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
    if asynchronous {
        code.extend(get(client, http_layout::CLIENT_SHUTDOWN, 0));
        code.extend([W::If(BlockType::Empty), W::I32Const(2)]);
        code.extend(super::lifecycle::failure("closed", linker));
        concurrent::empty_links(code);
        code.push(W::StructNew(linker.builtin_instance(Builtin::Concurrent(
            concurrent::Class::Completable,
        ))));
        code.extend([W::Return, W::End]);
    }

    let immutable = instance(Class::ImmutableRequest, linker);
    let snapshot = linker.call(
        request,
        &MethodRef {
            class: Class::RequestImpl.name().into(),
            name: "snapshotRequest".into(),
            descriptor: super::REQUEST_SNAPSHOT.into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(immutable)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(snapshot),
        W::LocalSet(1),
    ]);
    super::request_snapshot::null_version_failure(request, SCRATCH, asynchronous, linker, code)?;
    // Even a built-in immutable request has a distinct per-send identity
    // exposed by HttpResponse.request(), including the first redirect hop.
    code.push(W::Else);
    for index in ADDRESS..=REQUEST_EXPECT_CONTINUE {
        code.extend(get(immutable, index, 1));
    }
    let user_headers = super::upload::virtual_call(
        linker, Class::Request.name(), "headers", super::HEADERS, false,
    )?;
    code.extend([
        W::LocalGet(1),
        W::Call(user_headers),
        cast(headers),
        empty_array(linker.classes.load("[Ljava/lang/Object;")?),
        W::Call(linker.import(Import::CopyHttpRequestViews)),
        W::StructNew(request),
        W::LocalSet(1),
        W::End,
    ]);

    // Materialize version() once before the host creates redirect requests.
    // These share its Optional even when a change of origin filters headers.
    let version = super::super::documents::virtual_call(
        Builtin::Http(Class::RequestImpl),
        "version",
        "()Ljava/util/Optional;",
        linker,
    )?;
    code.extend(get(client, 2, 0));
    code.extend([
        cast(redirect),
        field(redirect, 1),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(version),
        W::Drop,
        W::End,
    ]);

    if asynchronous {
        code.extend(get(client, http_layout::CLIENT_EXECUTOR, 0));
        code.push(W::LocalSet(EXECUTOR));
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
    code.extend([
        cast(redirect),
        field(redirect, 1),
        W::I32Const(
            abi::HTTP_ENFORCE_RETRY_LIMIT
                | abi::HTTP_ENFORCE_INTERIM_LIMIT
                | abi::HTTP_REPLAY_EMPTY_HEAD
                | abi::HTTP_OBSERVE_CHUNK_CONTROL
                | abi::HTTP_RETRY_CONNECT
                | abi::HTTP_RETRY_UNPROCESSED
                | abi::HTTP_REPORT_EARLY_UPGRADE,
        ),
        W::I32Or,
    ]);
    if asynchronous {
        let scheduling = if submit {
            abi::HTTP_EXECUTOR_DEFERRED
        } else {
            abi::HTTP_EXECUTOR_IMMEDIATE
        };
        code.extend([
            W::I32Const(scheduling),
            W::I32Const(0),
            W::LocalGet(EXECUTOR),
            W::RefIsNull,
            W::I32Eqz,
            W::Select,
        ]);
        if push {
            code.extend([
                W::LocalGet(7),
                W::RefNull(RefType::EXTERNREF.heap_type),
                W::RefNull(NULL_REF),
                W::LocalGet(EXECUTOR),
                W::StructNew(instance(Class::PushAcceptor, linker)),
                W::Call(linker.import(Import::PrepareHttpPush)),
            ]);
        } else {
            code.push(W::Call(linker.import(Import::PrepareHttp)));
        }
        code.extend([W::LocalTee(TASK), W::LocalGet(1)]);
        response_template(
            response,
            headers,
            STATUS,
            publisher,
            (session, bindings),
            code,
        );
        code.extend([
            empty_array(bytes),
            W::LocalGet(EXECUTOR),
            W::RefNull(RefType::EXTERNREF.heap_type),
            W::StructNew(
                linker.builtin_instance(Builtin::Concurrent(concurrent::Class::HttpFuture)),
            ),
        ]);
        code.push(W::LocalSet(SCRATCH));
        if submit {
            code.extend([
                W::LocalGet(EXECUTOR),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            super::executor::start(EXECUTOR, TASK, linker, code)?;
            code.push(W::End);
        }
        code.extend([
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
        // Construct the same cause as sendAsync and emit the send wrapper once.
        W::Block(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::LocalGet(STATUS),
        W::I32Const(abi::HTTP_UPLOAD_FAILURE),
        W::I32Eq,
        W::BrIf(0),
        W::LocalGet(STATUS),
        W::I32Const(abi::HTTP_COOKIE_CALLBACK_FAILURE),
        W::I32Eq,
        W::BrIf(0),
    ]);
    for status in [
        abi::HTTP_TLS_FAILURE,
        abi::HTTP_PROTOCOL_FAILURE,
        abi::HTTP_RETRY_LIMIT,
        abi::HTTP_CLIENT_CLOSED,
        abi::HTTP_CLIENT_ABORTED,
    ]
    .into_iter()
    .chain(EXCHANGE_FAILURES)
    {
        code.extend([
            W::LocalGet(STATUS),
            W::I32Const(status),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        match status {
            abi::HTTP_TLS_FAILURE => code.push(W::StructNewDefault(
                linker.exception(Builtin::Crypto(crypto::Class::HandshakeException)),
            )),
            abi::HTTP_PROTOCOL_FAILURE => code.extend(protocol_failure(SCRATCH, linker)),
            abi::HTTP_RETRY_LIMIT => {
                code.extend(super::lifecycle::failure("Too many retries", linker))
            }
            abi::HTTP_CLIENT_CLOSED => code.extend(super::lifecycle::failure("closed", linker)),
            abi::HTTP_CLIENT_ABORTED => code.extend(super::lifecycle::failure("shutdownNow", linker)),
            _ => exchange_failure(status, SCRATCH, linker, code)?,
        }
        code.extend([W::LocalSet(SCRATCH), W::Br(1), W::End]);
    }
    code.extend([W::Br(1), W::End]);
    super::upload::sync_failure(SCRATCH, linker, code)?;
    code.extend([W::Throw(exceptions::TAG), W::End]);
    code.extend([
        W::LocalGet(STATUS),
        W::I32Const(abi::HTTP_BIND_FAILURE),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    super::inet_address::bind_failure(SCRATCH, true, linker, code);
    code.extend([W::Throw(exceptions::TAG), W::End]);
    code.extend([
        W::LocalGet(STATUS),
        W::I32Const(abi::HTTP_TIMEOUT),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(request_timeout(linker));
    code.extend([W::Throw(exceptions::TAG), W::End]);
    code.extend([
        W::LocalGet(STATUS),
        W::I32Const(abi::HTTP_CONNECT_TIMEOUT),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    connect_timeout(linker, code, true);
    code.extend([W::Throw(exceptions::TAG), W::End]);
    code.extend([
        W::LocalGet(STATUS),
        W::I32Const(abi::HTTP_IO_ERROR),
        W::I32Ne,
    ]);
    require(linker.exception(Builtin::IOException), code);
    code.push(W::LocalGet(SCRATCH));
    Ok(())
}

pub(in crate::wasm::bytecode) fn connect_timeout<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    synchronous: bool,
) {
    let detail = concat::word("HTTP connect timed out", linker);
    let connect = linker.exception(Builtin::Crypto(crypto::Class::ConnectException));
    code.extend(exceptions::new_throwable(
        connect,
        W::RefNull(NULL_REF),
        W::Call(detail),
        false,
    ));
    let timeout = linker.exception(Builtin::Http(Class::ConnectTimeout));
    // send() wraps the asynchronous failure in a second exception of the same type.
    for _ in 0..=usize::from(synchronous) {
        code.extend(
            exceptions::new_throwable(timeout, W::Nop, W::Call(detail), true)
                .into_iter()
                .skip(1),
        );
    }
}

pub(in crate::wasm::bytecode) fn request_timeout<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> [W<'static>; 6] {
    let timeout = linker.exception(Builtin::Http(Class::Timeout));
    let detail = concat::word("request timed out", linker);
    exceptions::new_throwable(timeout, W::RefNull(NULL_REF), W::Call(detail), false)
}

pub(in crate::wasm::bytecode) const EXCHANGE_FAILURES: [i32; 13] = [
    abi::HTTP_CONNECT_REFUSED,
    abi::HTTP_CONNECT_CLOSED,
    abi::HTTP_CONNECT_RETRY_LIMIT,
    abi::HTTP_NO_RESPONSE_HEAD,
    abi::HTTP_NO_HEAD_RETRY_LIMIT,
    abi::HTTP_MISSING_LOCATION,
    abi::HTTP_MALFORMED_LOCATION,
    abi::HTTP_MISSING_REDIRECT_AUTHORITY,
    abi::HTTP_INVALID_ENDPOINT,
    abi::HTTP_UNPROCESSED,
    abi::HTTP_UNPROCESSED_RETRY_LIMIT,
    abi::HTTP_EARLY_UPGRADE,
    abi::HTTP_UNEXPECTED_CONTENT_204,
];

pub(super) fn unprocessed<R: Read + Seek>(linker: &mut Linker<R>) -> [W<'static>; 6] {
    let io = linker.exception(Builtin::IOException);
    let detail = concat::word("request not processed by peer", linker);
    exceptions::new_throwable(io, W::RefNull(NULL_REF), W::Call(detail), false)
}

pub(in crate::wasm::bytecode) fn exchange_failure<R: Read + Seek>(
    status: i32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if matches!(
        status,
        abi::HTTP_EARLY_UPGRADE | abi::HTTP_UNEXPECTED_CONTENT_204
    ) {
        let io = linker.exception(Builtin::IOException);
        let message = if status == abi::HTTP_EARLY_UPGRADE {
            "Unable to handle 101 while waiting for 100"
        } else {
            "unexpected content length header with 204 response"
        };
        let detail = concat::word(message, linker);
        code.extend(exceptions::new_throwable(
            io,
            W::RefNull(NULL_REF),
            W::Call(detail),
            false,
        ));
        return Ok(());
    }
    if matches!(
        status,
        abi::HTTP_UNPROCESSED | abi::HTTP_UNPROCESSED_RETRY_LIMIT
    ) {
        code.extend(unprocessed(linker));
        if status == abi::HTTP_UNPROCESSED_RETRY_LIMIT {
            let io = linker.exception(Builtin::IOException);
            let detail = concat::word("Too many retries", linker);
            let [_, suppressed, detail, flags, trace, make] =
                exceptions::new_throwable(io, W::Nop, W::Call(detail), true);
            code.extend([suppressed, detail, flags, trace, make]);
        }
        return Ok(());
    }
    if matches!(
        status,
        abi::HTTP_CONNECT_REFUSED | abi::HTTP_CONNECT_CLOSED | abi::HTTP_CONNECT_RETRY_LIMIT
    ) {
        let closed = status == abi::HTTP_CONNECT_CLOSED
            || (status == abi::HTTP_CONNECT_RETRY_LIMIT && linker.classes.target_release() >= 17);
        let detail = if closed {
            let channel =
                linker.exception(Builtin::IoException(exceptions::io::Class::ClosedChannel));
            code.extend(exceptions::new_throwable(
                channel,
                W::RefNull(NULL_REF),
                W::RefNull(NULL_REF),
                false,
            ));
            W::RefNull(NULL_REF)
        } else {
            code.push(W::RefNull(NULL_REF));
            W::Call(concat::word("Connection refused", linker))
        };
        let connect = linker.exception(Builtin::Crypto(crypto::Class::ConnectException));
        code.extend(
            exceptions::new_throwable(connect, W::Nop, detail, closed)
                .into_iter()
                .skip(1),
        );
        if status == abi::HTTP_CONNECT_RETRY_LIMIT {
            let io = linker.exception(Builtin::IOException);
            let message = concat::word("Too many retries", linker);
            code.extend(
                exceptions::new_throwable(io, W::Nop, W::Call(message), true)
                    .into_iter()
                    .skip(1),
            );
        }
        return Ok(());
    }
    if status == abi::HTTP_INVALID_ENDPOINT {
        code.extend(exceptions::new_throwable(
            linker.exception(Builtin::IllegalArgumentException),
            W::RefNull(NULL_REF),
            W::LocalGet(scratch),
            false,
        ));
        return Ok(());
    }
    if matches!(
        status,
        abi::HTTP_MISSING_LOCATION
            | abi::HTTP_MALFORMED_LOCATION
            | abi::HTTP_MISSING_REDIRECT_AUTHORITY
    ) {
        let io = linker.exception(Builtin::IOException);
        if status == abi::HTTP_MISSING_REDIRECT_AUTHORITY {
            let detail = if linker.classes.target_release() >= 17 {
                W::Call(concat::word(
                    r#"Cannot invoke "String.equals(Object)" because the return value of "java.net.URI.getRawAuthority()" is null"#,
                    linker,
                ))
            } else {
                W::RefNull(NULL_REF)
            };
            code.extend(exceptions::new_throwable(
                linker.exception(Builtin::NullPointerException),
                W::RefNull(NULL_REF),
                detail,
                false,
            ));
        } else if status == abi::HTTP_MALFORMED_LOCATION {
            // The host returned the original Location rejected by UriCheck.
            // Reuse URI.create to retain the checked cause and UTF-16 index.
            let uri = Builtin::Http(Class::Uri);
            let caller = linker.classes.load_builtin(uri);
            let create = super::super::instant::static_call(
                caller,
                uri,
                "create",
                "(Ljava/lang/String;)Ljava/net/URI;",
                linker,
            )?;
            exceptions::open_catch(code);
            code.extend([W::LocalGet(scratch), W::Call(create), W::Drop]);
            code.extend(exceptions::throw_new(io));
            exceptions::close_catch(code);
        } else {
            code.extend(exceptions::new_throwable(
                io,
                W::RefNull(NULL_REF),
                W::Call(concat::word("Invalid redirection", linker)),
                false,
            ));
            code.push(W::LocalSet(scratch));
            let unchecked = linker.exception(Builtin::UncheckedIOException);
            exceptions::wrap_cause(unchecked, scratch, linker, code)?;
        }
        if linker.classes.target_release() >= 25 {
            code.push(W::LocalSet(scratch));
            exceptions::wrap_cause(io, scratch, linker, code)?;
        }
        return Ok(());
    }
    let eof = linker.exception(Builtin::EOFException);
    let reason = concat::word("EOF reached while reading", linker);
    code.extend(exceptions::new_throwable(
        eof,
        W::RefNull(NULL_REF),
        W::Call(reason),
        false,
    ));
    let io = linker.exception(Builtin::IOException);
    let detail = concat::word("HTTP/1.1 header parser received no bytes", linker);
    let [_, suppressed, detail, flags, trace, make] =
        exceptions::new_throwable(io, W::Nop, W::Call(detail), true);
    code.extend([suppressed, detail, flags, trace, make]);
    if status == abi::HTTP_NO_HEAD_RETRY_LIMIT {
        // The previous failed exchange is the cause of budget exhaustion.
        let text = concat::word("Too many retries", linker);
        let [_, suppressed, detail, flags, trace, make] =
            exceptions::new_throwable(io, W::Nop, W::Call(text), true);
        code.extend([suppressed, detail, flags, trace, make]);
    }
    Ok(())
}

pub(in crate::wasm::bytecode) fn protocol_failure<R: Read + Seek>(
    message: u32,
    linker: &mut Linker<R>,
) -> [W<'static>; 6] {
    let protocol = linker.exception(Builtin::ProtocolException);
    exceptions::new_throwable(protocol, W::RefNull(NULL_REF), W::LocalGet(message), false)
}

fn response_template(
    response: u32,
    headers: u32,
    mode: u32,
    publisher: u32,
    session: (u32, u32),
    code: &mut Vec<W<'static>>,
) {
    // The witnesses supply concrete GC layouts to the host for this response.
    code.push(W::I32Const(0));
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
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(headers),
        W::RefNull(NULL_REF),
    ]);
    crypto::session::witness(session.0, session.1, code);
    code.extend([
        W::I32Const(abi::HTTP_VERSION_1_1),
        W::I64Const(0),
        W::StructNew(response),
    ]);
}

fn create_duration<R: Read + Seek>(
    seconds: u32,
    nanos: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let duration = instance(Class::Duration, linker);
    let zero = linker.object_constant(Builtin::Http(Class::Duration), "ZERO");
    code.extend([
        W::LocalGet(seconds),
        W::I64Eqz,
        W::LocalGet(nanos),
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(linker.initialize(zero.owner)),
        W::GlobalGet(zero.index),
        W::Else,
        W::LocalGet(seconds),
        W::LocalGet(nanos),
        W::StructNew(duration),
        W::End,
    ]);
}

fn duration_parts(value: u32, remainder: u32, per_second: i64, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(value),
        W::I64Const(per_second),
        W::I64RemS,
        W::LocalSet(remainder),
        W::LocalGet(value),
        W::I64Const(per_second),
        W::I64DivS,
        W::LocalGet(remainder),
        W::I64Const(0),
        W::I64LtS,
        W::I64ExtendI32U,
        W::I64Sub,
        W::LocalGet(remainder),
        W::LocalGet(remainder),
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

fn duration_subsecond<R: Read + Seek>(
    class: u32,
    scale: i64,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    const WHOLE: u32 = 1;
    const FRACTION: u32 = 2;
    const RESULT: u32 = 3;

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
        W::I64Const(i64::MIN / scale),
        W::I64LtS,
        W::LocalGet(WHOLE),
        W::I64Const(i64::MAX / scale),
        W::I64GtS,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(overflow, message, code);
    code.extend([
        W::End,
        W::LocalGet(WHOLE),
        W::I64Const(scale),
        W::I64Mul,
        W::LocalSet(WHOLE),
        W::LocalGet(FRACTION),
        W::I64Const(1_000_000_000 / scale),
        W::I64DivS,
        W::LocalSet(FRACTION),
    ]);
    checked_duration_sum(WHOLE, FRACTION, RESULT, linker, code);
}

fn checked_duration_sum<R: Read + Seek>(
    whole: u32,
    fraction: u32,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(whole),
        W::LocalGet(fraction),
        W::I64Add,
        W::LocalSet(result),
        W::LocalGet(whole),
        W::LocalGet(result),
        W::I64Xor,
        W::LocalGet(fraction),
        W::LocalGet(result),
        W::I64Xor,
        W::I64And,
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
    ]);
    let overflow = linker.exception(Builtin::ArithmeticException);
    let message = W::Call(literal("long overflow", linker));
    exceptions::throw_new_with_message(overflow, message, code);
    code.extend([W::End, W::LocalGet(result)]);
}

pub(super) fn deadline<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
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

fn publisher_content<R: Read + Seek>(
    byte_range: Option<bool>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let release = linker.classes.target_release();
    if release < 17 {
        return nonnull(0, linker, code);
    }
    let name = match (release, byte_range) {
        (17, _) => "<parameter1>",
        (_, Some(true)) => "buf",
        _ => "content",
    };
    let operation = if byte_range.is_some() {
        "read the array length"
    } else {
        r#"invoke "String.getBytes(java.nio.charset.Charset)""#
    };
    let message = literal(
        &format!(r#"Cannot {operation} because "{name}" is null"#),
        linker,
    );
    code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(message),
        code,
    );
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
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(literal("uri must be non-null", linker)),
        code,
    );
    code.push(W::End);
    super::request_snapshot::validate_uri(local, local + 1, linker, code)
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

pub(super) fn assign(class: u32, field: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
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
