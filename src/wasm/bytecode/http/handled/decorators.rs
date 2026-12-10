//! Java response subscribers that map the result or limit the received body.

use crate::wasm::bytecode::{collections, concat, nio};

use super::*;

const DELEGATE: u32 = 0;
const MAPPER: u32 = 1;
const CAPACITY: u32 = 1;
const SUBSCRIPTION: u32 = 2;
const TERMINATED: u32 = 3;
const LENGTH: u32 = 4;

const MAPPING: &str = "(Ljava/net/http/HttpResponse$BodySubscriber;Ljava/util/function/Function;)Ljava/net/http/HttpResponse$BodySubscriber;";
const LIMIT_HANDLER: &str =
    "(Ljava/net/http/HttpResponse$BodyHandler;J)Ljava/net/http/HttpResponse$BodyHandler;";
const LIMIT_SUBSCRIBER: &str =
    "(Ljava/net/http/HttpResponse$BodySubscriber;J)Ljava/net/http/HttpResponse$BodySubscriber;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Mapping,
    MappedBody,
    Forward(Callback),
    Limiting(bool),
    ApplyLimit,
    LimitedBody,
    Subscribe,
    Next,
    End(Callback),
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Callback {
    Subscribe,
    Next,
    Error,
    Complete,
}

impl Callback {
    pub(super) fn forward<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let (name, descriptor) = match self {
            Self::Subscribe => ("onSubscribe", SUBSCRIBE),
            Self::Next => ("onNext", NEXT),
            Self::Error => ("onError", ERROR),
            Self::Complete => ("onComplete", COMPLETE),
        };
        code.extend(get(class, 0, DELEGATE));
        if !matches!(self, Self::Complete) {
            code.push(W::LocalGet(1));
        }
        code.push(W::Call(downstream(linker, name, descriptor)?));
        Ok(())
    }
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (BodySubscribers, "mapping", MAPPING) => Self::Mapping,
        (MappingSubscriber, "getBody", BODY) => Self::MappedBody,
        (MappingSubscriber, "onSubscribe", SUBSCRIBE) => Self::Forward(Callback::Subscribe),
        (MappingSubscriber, "onNext", NEXT) => Self::Forward(Callback::Next),
        (MappingSubscriber, "onError", ERROR) => Self::Forward(Callback::Error),
        (MappingSubscriber, "onComplete", COMPLETE) => Self::Forward(Callback::Complete),
        (Handlers, "limiting", LIMIT_HANDLER) => Self::Limiting(true),
        (BodySubscribers, "limiting", LIMIT_SUBSCRIBER) => Self::Limiting(false),
        (LimitingHandler, "apply", APPLY) => Self::ApplyLimit,
        (LimitingSubscriber, "getBody", BODY) => Self::LimitedBody,
        (LimitingSubscriber, "onSubscribe", SUBSCRIBE) => Self::Subscribe,
        (LimitingSubscriber, "onNext", NEXT) => Self::Next,
        (LimitingSubscriber, "onError", ERROR) => Self::End(Callback::Error),
        (LimitingSubscriber, "onComplete", COMPLETE) => Self::End(Callback::Complete),
    }

    pub(super) fn is_static(self) -> bool {
        matches!(self, Self::Mapping | Self::Limiting(_))
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Mapping | Self::MappedBody | Self::Forward(_) => 11,
            _ => 25,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Mapping => {
                nonnull(0, linker, &mut code);
                nonnull(1, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::StructNew(instance(MappingSubscriber, linker)),
                ]);
                Vec::new()
            }
            Self::MappedBody | Self::LimitedBody => {
                code.extend(get(class, 0, DELEGATE));
                code.push(W::Call(virtual_call(
                    linker,
                    BodySubscriber.name(),
                    "getBody",
                    BODY,
                    true,
                )?));
                if matches!(self, Self::MappedBody) {
                    code.extend(get(class, 0, MAPPER));
                    code.push(W::Call(virtual_call(
                        linker,
                        concurrent::Class::Stage.name(),
                        "thenApply",
                        "(Ljava/util/function/Function;)Ljava/util/concurrent/CompletionStage;",
                        true,
                    )?));
                }
                Vec::new()
            }
            Self::Forward(callback) => {
                callback.forward(class, linker, &mut code)?;
                Vec::new()
            }
            Self::Limiting(handler) => {
                let name = if handler {
                    "downstreamHandler"
                } else {
                    "downstreamSubscriber"
                };
                nonnull_named(0, name, linker, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::I64Const(0),
                    W::I64LtS,
                    W::If(BlockType::Empty),
                ]);
                let illegal = linker.exception(Builtin::IllegalArgumentException);
                number_message(
                    "capacity must not be negative: ",
                    [W::LocalGet(1)],
                    linker,
                    &mut code,
                )?;
                code.push(W::LocalSet(2));
                code.extend(exceptions::new_throwable(
                    illegal,
                    W::RefNull(NULL_REF),
                    W::LocalGet(2),
                    false,
                ));
                code.extend([W::Throw(TAG), W::End, W::LocalGet(0), W::LocalGet(1)]);
                if handler {
                    code.push(W::StructNew(instance(LimitingHandler, linker)));
                } else {
                    limit(linker, &mut code);
                }
                vec![PAYLOAD]
            }
            Self::ApplyLimit => {
                let apply = virtual_call(linker, Handler.name(), "apply", APPLY, true)?;
                code.extend(get(class, 0, DELEGATE));
                code.extend([W::LocalGet(1), W::Call(apply), W::LocalSet(2)]);
                nonnull_named(2, "downstreamSubscriber", linker, &mut code);
                code.push(W::LocalGet(2));
                code.extend(get(class, 0, CAPACITY));
                limit(linker, &mut code);
                vec![PAYLOAD]
            }
            Self::Subscribe => {
                nonnull_named(1, "subscription", linker, &mut code);
                code.extend(get(class, 0, SUBSCRIPTION));
                code.extend([W::RefIsNull, W::I32Eqz]);
                code.extend(get(class, 0, TERMINATED));
                code.extend([
                    W::I32Or,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(cancel(linker)?),
                    W::Return,
                    W::End,
                ]);
                set(class, SUBSCRIPTION, [W::LocalGet(1)], &mut code);
                Callback::Subscribe.forward(class, linker, &mut code)?;
                Vec::new()
            }
            Self::Next => next(class, linker, &mut code)?,
            Self::End(callback) => {
                if matches!(callback, Callback::Error) {
                    nonnull_named(1, "throwable", linker, &mut code);
                }
                code.extend(get(class, 0, SUBSCRIPTION));
                code.extend([W::RefIsNull, W::If(BlockType::Empty), W::Return, W::End]);
                terminate(class, &mut code);
                callback.forward(class, linker, &mut code)?;
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<wasm_encoder::ValType>> {
    const SOURCE: u32 = 2;
    const ITERATOR: u32 = 3;
    const ITEM: u32 = 4;
    const AVAILABLE: u32 = 5;
    let iterate = virtual_call(
        linker,
        collections::Class::List.name(),
        "iterator",
        "()Ljava/util/Iterator;",
        true,
    )?;
    let iterator = collections::Class::Iterator.name();
    let has_next = virtual_call(linker, iterator, "hasNext", "()Z", true)?;
    let next = virtual_call(linker, iterator, "next", "()Ljava/lang/Object;", true)?;
    let remaining = virtual_call(
        linker,
        nio::Class::ByteBuffer.name(),
        "remaining",
        "()I",
        false,
    )?;
    let buffer = linker
        .classes
        .load_builtin(Builtin::Nio(nio::Class::ByteBuffer));
    nonnull_named(1, "buffers", linker, code);
    code.extend(get(class, 0, SUBSCRIPTION));
    code.extend([
        W::LocalTee(SOURCE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    code.extend(get(class, 0, CAPACITY));
    code.extend(get(class, 0, LENGTH));
    code.extend([
        W::I64Sub,
        W::LocalSet(AVAILABLE),
        W::LocalGet(1),
        W::Call(iterate),
        W::LocalSet(ITERATOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITERATOR),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(AVAILABLE),
        W::LocalGet(ITERATOR),
        W::Call(next),
    ]);
    linker.checked_cast(buffer, ITEM, code);
    code.extend([
        W::Call(remaining),
        W::I64ExtendI32U,
        W::I64Sub,
        W::LocalTee(AVAILABLE),
        W::I64Const(0),
        W::I64GeS,
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    // Only commit the new length after admitting the entire list. No buffer
    // positions or limits change as a result of the capacity check.
    code.extend([
        W::LocalGet(AVAILABLE),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
    ]);
    terminate(class, code);
    number_message(
        "body exceeds capacity: ",
        get(class, 0, CAPACITY),
        linker,
        code,
    )?;
    code.push(W::LocalSet(ITEM));
    code.extend(get(class, 0, DELEGATE));
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IOException),
        W::RefNull(NULL_REF),
        W::LocalGet(ITEM),
        false,
    ));
    code.extend([
        W::Call(downstream(linker, "onError", ERROR)?),
        W::LocalGet(SOURCE),
        W::Call(cancel(linker)?),
        W::Return,
        W::End,
        W::LocalGet(0),
        cast(class),
    ]);
    code.extend(get(class, 0, CAPACITY));
    code.extend([W::LocalGet(AVAILABLE), W::I64Sub, set_field(class, LENGTH)]);
    Callback::Next.forward(class, linker, code)?;
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, wasm_encoder::ValType::I64])
}

fn limit<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::I64Const(0),
        W::StructNew(instance(LimitingSubscriber, linker)),
    ]);
}

fn terminate(class: u32, code: &mut Vec<W<'static>>) {
    set(class, SUBSCRIPTION, [W::RefNull(NULL_REF)], code);
    set(class, TERMINATED, [W::I32Const(1)], code);
}

fn set<const N: usize>(class: u32, field: u32, value: [W<'static>; N], code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(value);
    code.push(set_field(class, field));
}

fn set_field(class: u32, field: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: field,
    }
}

fn nonnull_named<R: Read + Seek>(
    local: u32,
    label: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    let null = linker.exception(Builtin::NullPointerException);
    let message = concat::word(label, linker);
    exceptions::throw_new_with_message(null, W::Call(message), code);
    code.push(W::End);
}

pub(super) fn number_message<R: Read + Seek>(
    prefix: &str,
    value: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Call(concat::word(prefix, linker)));
    code.extend(value);
    code.extend([
        W::Call(linker.integral_chars()),
        cast(linker.classes.load("[C")?),
        W::StructNew(linker.runtime_string()),
        W::Call(linker.concatenate_strings(2)),
    ]);
    Ok(())
}

fn cancel<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(linker, FlowSubscription.name(), "cancel", "()V", true)
}
