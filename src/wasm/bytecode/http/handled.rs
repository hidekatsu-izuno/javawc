//! Application handlers and subscribers for the native HTTP response transport.

mod body;
mod buffering;
mod byte_consumer;
mod decorators;
mod file;
mod forwarding;
mod line_subscriber;
mod lines;
mod publishing;
mod streaming;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W};

use crate::wasm::{
    archive_runtime::{HTTP_VERSION_2, Import, future::*, http_layout},
    bytecode::{
        Body, concurrent, enums,
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::{Linker, NULL_REF},
    },
};

use super::{Class, upload::virtual_call};

pub(super) const BUFFERING_FIELDS: &[wasm_encoder::ValType] = buffering::FIELDS;
pub(super) const LINE_ADAPTER_FIELDS: &[wasm_encoder::ValType] = line_subscriber::FIELDS;

const APPLY: &str =
    "(Ljava/net/http/HttpResponse$ResponseInfo;)Ljava/net/http/HttpResponse$BodySubscriber;";
const BODY: &str = "()Ljava/util/concurrent/CompletionStage;";
const SUBSCRIBE: &str = "(Ljava/util/concurrent/Flow$Subscription;)V";
const NEXT: &str = "(Ljava/lang/Object;)V";
const ERROR: &str = "(Ljava/lang/Throwable;)V";
const COMPLETE: &str = "()V";
const VERSION: &str = "()Ljava/net/http/HttpClient$Version;";

const FUTURE: u32 = 0;
const DOWNSTREAM: u32 = 1;
const FINISHER: u32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Factory(Class, bool),
    ApplyForwarding,
    ApplyReplacement,
    RunFinisher,
    Body,
    Subscribe(bool),
    Next(bool),
    Error(bool),
    Complete(bool),
    Info(u32),
    Version(u32),
    VersionValues,
    VersionValueOf,
    Collect(body::Method),
    Buffer(buffering::Method),
    ByteConsumer(byte_consumer::Method),
    Decorate(decorators::Method),
    Publish(publishing::Method),
    Stream(streaming::Method),
    File(file::Method),
    Lines(lines::Method),
    LineAdapter(line_subscriber::Method),
}

use Class::*;

impl Method {
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| body::Method::operation(class, name, descriptor).map(Self::Collect))
            .or_else(|| buffering::Method::operation(class, name, descriptor).map(Self::Buffer))
            .or_else(|| {
                byte_consumer::Method::operation(class, name, descriptor).map(Self::ByteConsumer)
            })
            .or_else(|| decorators::Method::operation(class, name, descriptor).map(Self::Decorate))
            .or_else(|| publishing::Method::operation(class, name, descriptor).map(Self::Publish))
            .or_else(|| streaming::Method::operation(class, name, descriptor).map(Self::Stream))
            .or_else(|| file::Method::operation(class, name, descriptor).map(Self::File))
            .or_else(|| lines::Method::operation(class, name, descriptor).map(Self::Lines))
            .or_else(|| {
                line_subscriber::Method::operation(class, name, descriptor).map(Self::LineAdapter)
            })
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(body::Method::operation_signatures(class))
            .chain(buffering::Method::operation_signatures(class))
            .chain(byte_consumer::Method::operation_signatures(class))
            .chain(decorators::Method::operation_signatures(class))
            .chain(publishing::Method::operation_signatures(class))
            .chain(streaming::Method::operation_signatures(class))
            .chain(file::Method::operation_signatures(class))
            .chain(lines::Method::operation_signatures(class))
            .chain(line_subscriber::Method::operation_signatures(class))
    }

    pub(super) fn is_static(self) -> bool {
        matches!(
            self,
            Self::Factory(_, _) | Self::VersionValues | Self::VersionValueOf
        ) || matches!(self, Self::Collect(method) if method.is_static())
            || matches!(self, Self::Buffer(method) if method.is_static())
            || matches!(self, Self::ByteConsumer(method) if method.is_static())
            || matches!(self, Self::Decorate(method) if method.is_static())
            || matches!(self, Self::Publish(method) if method.is_static())
            || matches!(self, Self::Stream(method) if method.is_static())
            || matches!(self, Self::Lines(method) if method.is_static())
            || matches!(self, Self::LineAdapter(method) if method.is_static())
            || matches!(
                self,
                Self::File(file::Method::Factory { .. } | file::Method::Download)
            )
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Decorate(method) => method.since(),
            Self::Buffer(_)
            | Self::ByteConsumer(_)
            | Self::Publish(_)
            | Self::Stream(_)
            | Self::Lines(_)
            | Self::LineAdapter(_) => 11,
            _ => 8,
        }
    }

    pub(super) fn is_internal(self) -> bool {
        matches!(self, Self::Buffer(method) if method.is_internal())
            || matches!(self, Self::Publish(method) if method.is_internal())
            || matches!(self, Self::Stream(method) if method.is_internal())
            || matches!(self, Self::LineAdapter(method) if method.is_internal())
    }

    pub(super) fn is_varargs(self) -> bool {
        matches!(
            self,
            Self::File(file::Method::Factory { explicit: true, .. } | file::Method::Download)
        )
    }

    runtime_methods! {
        class, name, descriptor => Self;
        (Handler, "apply", APPLY) => Self::Abstract,
        (ForwardingHandler, "apply", APPLY) => Self::ApplyForwarding,
        (ReplacementHandler, "apply", APPLY) => Self::ApplyReplacement,
        (ForwardingFinisher, "run", COMPLETE) => Self::RunFinisher,
        (BodySubscriber, "getBody", BODY) => Self::Abstract,
        (ForwardingSubscriber | ReplacementSubscriber | CollectingSubscriber | ResponseFileSubscriber, "getBody", BODY) => Self::Body,
        (ResponseInfo, "statusCode", "()I") => Self::Abstract,
        (ResponseInfo, "headers", "()Ljava/net/http/HttpHeaders;") => Self::Abstract,
        (ResponseInfo, "version", VERSION) => Self::Abstract,
        (ResponseInfoImpl, "statusCode", "()I") => Self::Info(0),
        (ResponseInfoImpl, "headers", "()Ljava/net/http/HttpHeaders;") => Self::Info(1),
        (Response | ResponseImpl, "version", VERSION) => Self::Version(http_layout::RESPONSE_VERSION),
        (ResponseInfoImpl, "version", VERSION) => Self::Version(2),
        (Version, "values", "()[Ljava/net/http/HttpClient$Version;") => Self::VersionValues,
        (Version, "valueOf", "(Ljava/lang/String;)Ljava/net/http/HttpClient$Version;") => Self::VersionValueOf,
        (Handlers, "fromSubscriber", "(Ljava/util/concurrent/Flow$Subscriber;)Ljava/net/http/HttpResponse$BodyHandler;") => Self::Factory(ForwardingHandler, false),
        (Handlers, "fromSubscriber", "(Ljava/util/concurrent/Flow$Subscriber;Ljava/util/function/Function;)Ljava/net/http/HttpResponse$BodyHandler;") => Self::Factory(ForwardingHandler, true),
        (Handlers, "replacing", "(Ljava/lang/Object;)Ljava/net/http/HttpResponse$BodyHandler;") => Self::Factory(ReplacementHandler, false),
        (BodySubscribers, "fromSubscriber", "(Ljava/util/concurrent/Flow$Subscriber;)Ljava/net/http/HttpResponse$BodySubscriber;") => Self::Factory(ForwardingSubscriber, false),
        (BodySubscribers, "fromSubscriber", "(Ljava/util/concurrent/Flow$Subscriber;Ljava/util/function/Function;)Ljava/net/http/HttpResponse$BodySubscriber;") => Self::Factory(ForwardingSubscriber, true),
        (BodySubscribers, "discarding", "()Ljava/net/http/HttpResponse$BodySubscriber;") => Self::Factory(ReplacementSubscriber, false),
        (BodySubscribers, "replacing", "(Ljava/lang/Object;)Ljava/net/http/HttpResponse$BodySubscriber;") => Self::Factory(ReplacementSubscriber, true),
        (ForwardingSubscriber | ReplacementSubscriber, "onSubscribe", SUBSCRIBE) => Self::Subscribe(class == ForwardingSubscriber),
        (ForwardingSubscriber | ReplacementSubscriber, "onNext", NEXT) => Self::Next(class == ForwardingSubscriber),
        (ForwardingSubscriber | ReplacementSubscriber, "onError", ERROR) => Self::Error(class == ForwardingSubscriber),
        (ForwardingSubscriber | ReplacementSubscriber, "onComplete", COMPLETE) => Self::Complete(class == ForwardingSubscriber),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self {
            Self::Collect(method) => return method.emit(class, linker, code),
            Self::Buffer(method) => return method.emit(class, linker, code),
            Self::ByteConsumer(method) => return method.emit(class, linker, code),
            Self::Decorate(method) => return method.emit(class, linker, code),
            Self::Publish(method) => return method.emit(class, linker, code),
            Self::Stream(method) => return method.emit(class, linker, code),
            Self::Lines(method) => return method.emit(class, linker, code),
            Self::LineAdapter(method) => return method.emit(class, linker, code),
            Self::File(method) => return method.emit(class, linker, code),
            Self::Abstract => code.push(W::Unreachable),
            Self::Info(field) => code.extend(get(class, 0, field)),
            Self::Version(field) => {
                code.extend(get(class, 0, field));
                version_value(linker, &mut code);
            }
            Self::VersionValues => enums::values(Builtin::Http(Version), linker, &mut code)?,
            Self::VersionValueOf => enums::value_of(Builtin::Http(Version), linker, &mut code),
            Self::Factory(result, with_arg) => {
                if matches!(result, ForwardingHandler | ForwardingSubscriber) {
                    nonnull(0, linker, &mut code);
                    if with_arg {
                        nonnull(1, linker, &mut code);
                    }
                }
                if matches!(result, ForwardingSubscriber | ReplacementSubscriber) {
                    code.push(W::StructNewDefault(future(linker)));
                }
                code.push(if result == ReplacementSubscriber && !with_arg {
                    W::RefNull(NULL_REF)
                } else {
                    W::LocalGet(0)
                });
                if matches!(result, ForwardingHandler | ForwardingSubscriber) {
                    code.push(if with_arg {
                        W::LocalGet(1)
                    } else {
                        W::RefNull(NULL_REF)
                    });
                }
                if result == ForwardingSubscriber {
                    code.push(W::RefNull(NULL_REF));
                } else if result == ReplacementSubscriber {
                    code.push(W::I32Const(0));
                }
                code.push(W::StructNew(instance(result, linker)));
            }
            Self::ApplyForwarding | Self::ApplyReplacement => {
                code.push(W::StructNewDefault(future(linker)));
                code.extend(get(class, 0, 0));
                let result = if matches!(self, Self::ApplyForwarding) {
                    code.extend(get(class, 0, 1));
                    ForwardingSubscriber
                } else {
                    ReplacementSubscriber
                };
                code.push(if result == ForwardingSubscriber {
                    W::RefNull(NULL_REF)
                } else {
                    W::I32Const(0)
                });
                code.push(W::StructNew(instance(result, linker)));
            }
            Self::RunFinisher => locals = forwarding::run_finisher(class, linker, &mut code)?,
            Self::Body => code.extend(get(class, 0, FUTURE)),
            Self::Subscribe(forward) => forwarding::subscribe(class, forward, linker, &mut code)?,
            Self::Next(forward) => {
                if forward {
                    locals = forwarding::next(class, linker, &mut code)?;
                } else {
                    nonnull(1, linker, &mut code);
                }
            }
            Self::Error(forward) => {
                nonnull(1, linker, &mut code);
                if forward {
                    exceptions::open_catch(&mut code);
                    code.extend(get(class, 0, DOWNSTREAM));
                    code.extend([
                        W::LocalGet(1),
                        W::Call(downstream(linker, "onError", ERROR)?),
                    ]);
                    finish(class, W::LocalGet(1), true, linker, &mut code)?;
                    code.push(W::Return);
                    exceptions::close_catch(&mut code);
                    code.push(W::LocalSet(2));
                    finish(class, W::LocalGet(1), true, linker, &mut code)?;
                    code.extend([W::LocalGet(2), W::Throw(TAG)]);
                    locals.push(PAYLOAD);
                } else {
                    finish(class, W::LocalGet(1), true, linker, &mut code)?;
                }
            }
            Self::Complete(forward) => {
                if forward {
                    locals = forwarding::complete_body(class, linker, &mut code)?;
                } else {
                    code.extend(get(class, 0, FUTURE));
                    code.extend(get(class, 0, DOWNSTREAM));
                    code.extend([W::Call(complete(false, linker)?), W::Drop]);
                }
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(in crate::wasm::bytecode) fn stage_actions<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let response = instance(ResponseImpl, linker);
    let publisher = instance(ResponsePublisher, linker);
    let subscription = instance(ResponseSubscription, linker);
    let info = instance(ResponseInfoImpl, linker);
    let target = linker.builtin_instance(Builtin::Concurrent(concurrent::Class::HandledHttpFuture));
    let apply = virtual_call(linker, Handler.name(), "apply", APPLY, true)?;
    let body = virtual_call(linker, BodySubscriber.name(), "getBody", BODY, true)?;
    let future_class = concurrent::Class::Stage.name();
    let to_future = virtual_call(
        linker,
        future_class,
        "toCompletableFuture",
        "()Ljava/util/concurrent/CompletableFuture;",
        true,
    )?;
    let bytes = linker.classes.load("[B")?;
    let condition = |kind| {
        [
            W::LocalGet(0),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]
    };

    code.extend(condition(HTTP_HANDLER));
    code.push(W::LocalGet(1));
    code.extend(get(response, 2, 0));
    code.extend(get(response, 2, http_layout::RESPONSE_HEADERS));
    code.extend(get(response, 2, http_layout::RESPONSE_VERSION));
    code.extend([W::StructNew(info), W::Call(apply)]);
    exceptions::check_nonnull(code, 1, linker.exception(Builtin::NullPointerException));
    code.extend([W::Return, W::End]);

    code.extend(condition(HTTP_SUBSCRIBE));
    code.extend(get(publisher, 1, 0));
    code.push(W::LocalGet(2));
    code.extend(get(publisher, 1, 0));
    code.extend([
        W::StructNew(subscription),
        W::ArrayNewFixed {
            array_type_index: bytes,
            array_size: 0,
        },
        W::LocalGet(3),
        cast(target),
        W::Call(linker.import(Import::SubscribeManagedHttpResponse)),
        W::Return,
        W::End,
    ]);

    code.extend(condition(HTTP_BODY_STAGE));
    code.extend([W::LocalGet(1), W::Call(body)]);
    let null = linker.exception(Builtin::NullPointerException);
    exceptions::check_nonnull(code, 1, null);
    code.push(W::Call(to_future));
    exceptions::check_nonnull(code, 1, null);
    code.extend([W::Return, W::End]);

    code.extend(condition(HTTP_BODY));
    code.extend([
        W::LocalGet(1),
        cast(response),
        W::LocalGet(2),
        W::StructSet {
            struct_type_index: response,
            field_index: http_layout::RESPONSE_BODY,
        },
        W::LocalGet(1),
        W::Return,
        W::End,
    ]);

    code.extend(condition(HTTP_ABORT));
    code.extend(get(publisher, 1, 0));
    code.extend([
        W::Call(linker.import(Import::AbortHttpResponse)),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn complete<R: Read + Seek>(
    failure: bool,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let (name, descriptor) = if failure {
        ("completeExceptionally", "(Ljava/lang/Throwable;)Z")
    } else {
        ("complete", "(Ljava/lang/Object;)Z")
    };
    virtual_call(
        linker,
        concurrent::Class::Completable.name(),
        name,
        descriptor,
        false,
    )
}

fn finish<R: Read + Seek>(
    class: u32,
    value: W<'static>,
    failure: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(class, 0, FUTURE));
    code.extend([value, W::Call(complete(failure, linker)?), W::Drop]);
    Ok(())
}

pub(super) fn version_value<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let builtin = Builtin::Http(Version);
    let class = instance(Version, linker);
    code.extend([
        W::Call(linker.initialize(class)),
        W::I32Const(HTTP_VERSION_2),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::GlobalGet(linker.object_constant(builtin, "HTTP_2").index),
        W::Else,
        W::GlobalGet(linker.object_constant(builtin, "HTTP_1_1").index),
        W::End,
    ]);
}

fn downstream<R: Read + Seek>(linker: &mut Linker<R>, name: &str, descriptor: &str) -> Result<u32> {
    virtual_call(linker, FlowSubscriber.name(), name, descriptor, true)
}

fn instance<R: Read + Seek>(class: Class, linker: &mut Linker<R>) -> u32 {
    linker.builtin_instance(Builtin::Http(class))
}

fn future<R: Read + Seek>(linker: &mut Linker<R>) -> u32 {
    linker.builtin_instance(Builtin::Concurrent(concurrent::Class::Completable))
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn get(class: u32, object: u32, field_index: u32) -> [W<'static>; 3] {
    [
        W::LocalGet(object),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]
}

fn nonnull<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(local));
    exceptions::check_nonnull(code, local, linker.exception(Builtin::NullPointerException));
    code.push(W::Drop);
}

pub(super) fn await_response<R: Read + Seek>(
    exchange: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let future = future(linker);
    code.extend([
        W::LocalGet(exchange),
        cast(future),
        W::I64Const(-1),
        W::Call(concurrent::drive(linker)),
    ]);
    code.extend(get(future, exchange, STATE));
    code.extend([W::I32Const(SUCCESS), W::I32Eq, W::If(BlockType::Empty)]);
    code.extend(get(future, exchange, OUTCOME));
    code.extend([W::Return, W::End]);

    code.extend(get(future, exchange, OUTCOME));
    let completion = linker.exception(Builtin::CompletionException);
    code.extend([
        W::LocalTee(exchange),
        W::RefTestNonNull(HeapType::Concrete(completion)),
        W::If(BlockType::Empty),
    ]);
    code.extend(get(completion, exchange, exceptions::CAUSE_FIELD));
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(get(completion, exchange, exceptions::CAUSE_FIELD));
    code.extend([W::LocalSet(exchange), W::End, W::End]);
    let get_message = virtual_call(
        linker,
        Builtin::Throwable.name(),
        "getMessage",
        "()Ljava/lang/String;",
        false,
    )?;
    for exception in [
        Builtin::Http(ConnectTimeout),
        Builtin::Crypto(super::super::crypto::Class::ConnectException),
    ] {
        let connect = linker.exception(exception);
        code.extend([
            W::LocalGet(exchange),
            W::RefTestNonNull(HeapType::Concrete(connect)),
            W::If(BlockType::Empty),
        ]);
        let [cause, suppressed, detail, flags, trace, create] =
            exceptions::new_throwable(connect, W::LocalGet(exchange), W::LocalGet(exchange), true);
        code.extend([
            cause,
            suppressed,
            detail,
            W::Call(get_message),
            flags,
            trace,
            create,
            W::Throw(TAG),
            W::End,
        ]);
    }
    for exception in [Builtin::Http(Timeout), Builtin::InterruptedException] {
        code.extend([
            W::LocalGet(exchange),
            W::RefTestNonNull(HeapType::Concrete(linker.exception(exception))),
            W::If(BlockType::Empty),
            W::LocalGet(exchange),
            W::Throw(TAG),
            W::End,
        ]);
    }
    super::upload::sync_failure(exchange, linker, code)?;
    code.push(W::Throw(TAG));
    Ok(())
}
