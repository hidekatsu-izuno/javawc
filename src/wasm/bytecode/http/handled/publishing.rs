//! Publish a live Java Flow body from an HTTP body subscriber.

use crate::{java::classfile::MethodRef, wasm::bytecode::concat};

use super::*;

const SUBSCRIBER: &str = "()Ljava/net/http/HttpResponse$BodySubscriber;";
const HANDLER: &str = "()Ljava/net/http/HttpResponse$BodyHandler;";
const PUBLISH_SUBSCRIBE: &str = "(Ljava/util/concurrent/Flow$Subscriber;)V";
const REQUEST: &str = "(J)V";
const DELIVER: &str = "(Ljdk/internal/net/http/ResponseSubscribers$PublishingBodySubscriber;)V";

const STAGE: u32 = 0;
const UPSTREAM: u32 = 1;
const CONSUMER: u32 = 2;
const FAILURE: u32 = 3;
const FLAGS: u32 = 4;

const CLAIMED: i32 = 1;
const SUBSCRIBING: i32 = 2;
const TERMINATED: i32 = 4;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create,
    Handler,
    Apply,
    Body,
    Upstream,
    Next,
    End(bool),
    Subscribe,
    Request,
    Cancel,
    Deliver,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (BodySubscribers, "ofPublisher", SUBSCRIBER) => Self::Create,
        (Handlers, "ofPublisher", HANDLER) => Self::Handler,
        (PublishingHandler, "apply", APPLY) => Self::Apply,
        (PublishingSubscriber, "getBody", BODY) => Self::Body,
        (PublishingSubscriber, "onSubscribe", SUBSCRIBE) => Self::Upstream,
        (PublishingSubscriber, "onNext", NEXT) => Self::Next,
        (PublishingSubscriber, "onError", ERROR) => Self::End(true),
        (PublishingSubscriber, "onComplete", COMPLETE) => Self::End(false),
        (PublishedBody, "subscribe", PUBLISH_SUBSCRIBE) => Self::Subscribe,
        (PublishedSubscription, "request", REQUEST) => Self::Request,
        (PublishedSubscription, "cancel", COMPLETE) => Self::Cancel,
        (PublishingSubscriber, "deliverTerminal", DELIVER) => Self::Deliver,
    }

    pub(super) fn is_static(self) -> bool {
        matches!(self, Self::Create | Self::Handler | Self::Deliver)
    }

    pub(super) fn is_internal(self) -> bool {
        matches!(self, Self::Deliver)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Create | Self::Apply => {
                create(linker, &mut code);
                Vec::new()
            }
            Self::Handler => {
                code.push(W::StructNewDefault(instance(PublishingHandler, linker)));
                Vec::new()
            }
            Self::Body => {
                code.extend(get(class, 0, STAGE));
                Vec::new()
            }
            Self::Upstream => {
                nonnull(1, linker, &mut code);
                code.extend(get(class, 0, UPSTREAM));
                code.extend([
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(upstream(linker, "cancel", COMPLETE)?),
                    W::Return,
                    W::End,
                ]);
                set(class, 0, UPSTREAM, [W::LocalGet(1)], &mut code);
                code.extend(get(class, 0, STAGE));
                code.extend([
                    W::LocalGet(0),
                    W::StructNew(instance(PublishedBody, linker)),
                    W::Call(complete(false, linker)?),
                    W::Drop,
                ]);
                Vec::new()
            }
            Self::Next => next(class, linker, &mut code)?,
            Self::End(failed) => {
                end(class, failed, linker, &mut code)?;
                Vec::new()
            }
            Self::Subscribe => subscribe(class, linker, &mut code)?,
            Self::Request | Self::Cancel => {
                let owner = if matches!(self, Self::Request) { 2 } else { 1 };
                let subscriber = instance(PublishingSubscriber, linker);
                code.extend(get(class, 0, 0));
                code.extend([W::LocalTee(owner), W::RefIsNull]);
                return_if(&mut code);
                if matches!(self, Self::Request) {
                    code.extend(get(subscriber, owner, CONSUMER));
                    code.push(W::RefIsNull);
                    return_if(&mut code);
                    code.extend(get(subscriber, owner, UPSTREAM));
                    code.extend([
                        W::LocalGet(1),
                        W::Call(upstream(linker, "request", REQUEST)?),
                    ]);
                } else {
                    cancel(
                        subscriber,
                        owner,
                        upstream(linker, "cancel", COMPLETE)?,
                        &mut code,
                    );
                }
                vec![PAYLOAD]
            }
            Self::Deliver => deliver(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn create<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::StructNewDefault(future(linker)),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::StructNew(instance(PublishingSubscriber, linker)),
    ]);
}

fn subscribe<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<wasm_encoder::ValType>> {
    const OWNER: u32 = 2;
    let subscriber = instance(PublishingSubscriber, linker);
    let subscribed = downstream(linker, "onSubscribe", SUBSCRIBE)?;
    let error = downstream(linker, "onError", ERROR)?;
    let subscription = instance(PublishedSubscription, linker);
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    let null = linker.exception(Builtin::NullPointerException);
    let message = concat::word("subscriber must not be null", linker);
    exceptions::throw_new_with_message(null, W::Call(message), code);
    code.push(W::End);
    code.extend(get(class, 0, 0));
    code.push(W::LocalSet(OWNER));
    has_flag(subscriber, OWNER, CLAIMED, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::StructNewDefault(subscription),
        W::Call(subscribed),
        W::LocalGet(1),
    ]);
    let duplicate = linker.exception(Builtin::IllegalStateException);
    let message = concat::word("This publisher has already one subscriber", linker);
    code.extend(exceptions::new_throwable(
        duplicate,
        W::RefNull(NULL_REF),
        W::Call(message),
        false,
    ));
    code.extend([W::Call(error), W::Return, W::End]);
    mark(subscriber, OWNER, CLAIMED | SUBSCRIBING, 0, code);
    set(subscriber, OWNER, CONSUMER, [W::LocalGet(1)], code);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(OWNER),
        W::StructNew(subscription),
        W::Call(subscribed),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.push(W::Drop);
    let cancel_upstream = upstream(linker, "cancel", COMPLETE)?;
    discard_callback_failure(code, |code| {
        cancel(subscriber, OWNER, cancel_upstream, code)
    });
    code.extend([W::Return, W::End]);
    mark(subscriber, OWNER, 0, SUBSCRIBING, code);
    call_deliver(OWNER, linker, code)?;
    Ok(vec![PAYLOAD])
}

fn next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<wasm_encoder::ValType>> {
    nonnull(1, linker, code);
    has_flag(class, 0, TERMINATED, code);
    return_if(code);
    code.extend(get(class, 0, CONSUMER));
    code.extend([W::LocalTee(2), W::RefIsNull]);
    return_if(code);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(downstream(linker, "onNext", NEXT)?),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(2));
    has_flag(class, 0, TERMINATED, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    set(class, 0, FAILURE, [W::LocalGet(2)], code);
    mark(class, 0, TERMINATED, 0, code);
    call_deliver(0, linker, code)?;
    code.push(W::End);
    let cancel_upstream = upstream(linker, "cancel", COMPLETE)?;
    discard_callback_failure(code, |code| {
        code.extend(get(class, 0, UPSTREAM));
        code.push(W::Call(cancel_upstream));
    });
    Ok(vec![PAYLOAD])
}

fn end<R: Read + Seek>(
    class: u32,
    failed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    has_flag(class, 0, TERMINATED, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    if failed {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        code.extend(terminal_failure(
            Builtin::NullPointerException,
            "null throwable",
            linker,
        ));
        code.extend([W::Else, W::LocalGet(1), W::End, put(class, FAILURE)]);
    } else {
        code.extend(get(class, 0, UPSTREAM));
        code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
        set(
            class,
            0,
            FAILURE,
            terminal_failure(
                Builtin::InternalError,
                "onComplete called before onSubscribed",
                linker,
            ),
            code,
        );
        code.push(W::End);
    }
    mark(class, 0, TERMINATED, 0, code);
    call_deliver(0, linker, code)?;
    code.push(W::End);
    if failed {
        nonnull(1, linker, code);
    }
    Ok(())
}

fn terminal_failure<R: Read + Seek>(
    exception: Builtin,
    message: &str,
    linker: &mut Linker<R>,
) -> [W<'static>; 6] {
    let message = concat::word(message, linker);
    exceptions::new_throwable(
        linker.exception(exception),
        W::RefNull(NULL_REF),
        W::Call(message),
        false,
    )
}

fn deliver<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<wasm_encoder::ValType>> {
    const LISTENER: u32 = 1;
    const ERROR_VALUE: u32 = 2;
    has_flag(class, 0, TERMINATED, code);
    code.push(W::I32Eqz);
    has_flag(class, 0, SUBSCRIBING, code);
    code.push(W::I32Or);
    return_if(code);
    code.extend(get(class, 0, CONSUMER));
    code.extend([W::LocalTee(LISTENER), W::RefIsNull]);
    return_if(code);
    set(class, 0, CONSUMER, [W::RefNull(NULL_REF)], code);
    code.extend(get(class, 0, FAILURE));
    code.extend([
        W::LocalTee(ERROR_VALUE),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(LISTENER),
        W::Call(downstream(linker, "onComplete", COMPLETE)?),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.extend([W::LocalSet(ERROR_VALUE), W::End]);
    let on_error = downstream(linker, "onError", ERROR)?;
    discard_callback_failure(code, |code| {
        code.extend([
            W::LocalGet(LISTENER),
            W::LocalGet(ERROR_VALUE),
            W::Call(on_error),
        ]);
    });
    Ok(vec![PAYLOAD; 2])
}

fn cancel(class: u32, owner: u32, cancel_upstream: u32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, owner, UPSTREAM));
    code.push(W::Call(cancel_upstream));
    set(class, owner, CONSUMER, [W::RefNull(NULL_REF)], code);
}

fn discard_callback_failure(code: &mut Vec<W<'static>>, emit: impl FnOnce(&mut Vec<W<'static>>)) {
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    emit(code);
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.extend([W::Drop, W::End]);
}

fn call_deliver<R: Read + Seek>(
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = instance(PublishingSubscriber, linker);
    let method = MethodRef {
        class: PublishingSubscriber.name().into(),
        name: "deliverTerminal".into(),
        descriptor: DELIVER.into(),
    };
    code.extend([
        W::LocalGet(owner),
        W::Call(linker.call(class, &method, false)?),
    ]);
    Ok(())
}

fn upstream<R: Read + Seek>(linker: &mut Linker<R>, name: &str, descriptor: &str) -> Result<u32> {
    virtual_call(linker, FlowSubscription.name(), name, descriptor, true)
}

fn return_if(code: &mut Vec<W<'static>>) {
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
}

fn has_flag(class: u32, owner: u32, bit: i32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, owner, FLAGS));
    code.extend([W::I32Const(bit), W::I32And, W::I32Eqz, W::I32Eqz]);
}

fn mark(class: u32, owner: u32, set_bits: i32, clear_bits: i32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(owner), cast(class)]);
    code.extend(get(class, owner, FLAGS));
    code.extend([
        W::I32Const(!clear_bits),
        W::I32And,
        W::I32Const(set_bits),
        W::I32Or,
        put(class, FLAGS),
    ]);
}

fn set<const N: usize>(
    class: u32,
    owner: u32,
    field: u32,
    value: [W<'static>; N],
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(owner), cast(class)]);
    code.extend(value);
    code.push(put(class, field));
}

fn put(class: u32, field: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: field,
    }
}
