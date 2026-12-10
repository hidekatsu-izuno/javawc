//! Deliver each response buffer to a Consumer as a fresh byte array.

use wasm_encoder::ValType;

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{collections, nio},
};

use super::*;

const HANDLER: &str = "(Ljava/util/function/Consumer;)Ljava/net/http/HttpResponse$BodyHandler;";
const SUBSCRIBER: &str =
    "(Ljava/util/function/Consumer;)Ljava/net/http/HttpResponse$BodySubscriber;";
const OBJECT: &str = "()Ljava/lang/Object;";
const REQUEST: &str = "(J)V";

const RESULT: u32 = 0;
const CONSUMER: u32 = 1;
const UPSTREAM: u32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory(bool),
    Apply,
    Body,
    Subscribe,
    Next,
    End(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Handlers, "ofByteArrayConsumer", HANDLER) => Self::Factory(true),
        (BodySubscribers, "ofByteArrayConsumer", SUBSCRIBER) => Self::Factory(false),
        (ByteConsumerHandler, "apply", APPLY) => Self::Apply,
        (ByteConsumerSubscriber, "getBody", BODY) => Self::Body,
        (ByteConsumerSubscriber, "onSubscribe", SUBSCRIBE) => Self::Subscribe,
        (ByteConsumerSubscriber, "onNext", NEXT) => Self::Next,
        (ByteConsumerSubscriber, "onError", ERROR) => Self::End(true),
        (ByteConsumerSubscriber, "onComplete", COMPLETE) => Self::End(false),
    }

    pub(super) fn is_static(self) -> bool {
        matches!(self, Self::Factory(_))
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Factory(handler) => {
                nonnull(0, linker, &mut code);
                if handler {
                    code.extend([
                        W::LocalGet(0),
                        W::StructNew(instance(ByteConsumerHandler, linker)),
                    ]);
                } else {
                    create([W::LocalGet(0)], linker, &mut code);
                }
                Vec::new()
            }
            Self::Apply => {
                create(get(class, 0, 0), linker, &mut code);
                Vec::new()
            }
            Self::Body => {
                code.extend(get(class, 0, RESULT));
                Vec::new()
            }
            Self::Subscribe => {
                nonnull(1, linker, &mut code);
                code.extend(get(class, 0, UPSTREAM));
                code.extend([
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(subscription(linker, "cancel", COMPLETE)?),
                    W::Return,
                    W::End,
                ]);
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: UPSTREAM,
                    },
                    W::LocalGet(1),
                    W::I64Const(1),
                    W::Call(subscription(linker, "request", REQUEST)?),
                ]);
                Vec::new()
            }
            Self::Next => deliver(class, linker, &mut code)?,
            Self::End(failed) => {
                if failed {
                    nonnull(1, linker, &mut code);
                } else {
                    let empty = linker.call(
                        class,
                        &MethodRef {
                            class: Optional.name().into(),
                            name: "empty".into(),
                            descriptor: "()Ljava/util/Optional;".into(),
                        },
                        false,
                    )?;
                    code.extend(get(class, 0, CONSUMER));
                    code.extend([W::Call(empty), W::Call(accept(linker)?)]);
                }
                code.extend(get(class, 0, RESULT));
                code.extend([
                    if failed {
                        W::LocalGet(1)
                    } else {
                        W::RefNull(NULL_REF)
                    },
                    W::Call(complete(failed, linker)?),
                    W::Drop,
                ]);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn create<R: Read + Seek>(
    consumer: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::StructNewDefault(future(linker)));
    code.extend(consumer);
    code.extend([
        W::RefNull(NULL_REF),
        W::StructNew(instance(ByteConsumerSubscriber, linker)),
    ]);
}

fn deliver<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITER: u32 = 2;
    const BUFFER: u32 = 3;
    const COUNT: u32 = 4;
    const COPY: u32 = 5;
    let list = collections::Class::List.name();
    let iterator = collections::Class::Iterator.name();
    let iterate = virtual_call(linker, list, "iterator", "()Ljava/util/Iterator;", true)?;
    let has_next = virtual_call(linker, iterator, "hasNext", "()Z", true)?;
    let next = virtual_call(linker, iterator, "next", OBJECT, true)?;
    let byte_buffer = linker
        .classes
        .load_builtin(Builtin::Nio(nio::Class::ByteBuffer));
    let layout = nio::Layout::load(linker)?;
    let optional = instance(Optional, linker);
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::Call(iterate),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(next),
    ]);
    linker.checked_cast(byte_buffer, BUFFER, code);
    code.push(W::Drop);
    nonnull(BUFFER, linker, code);
    layout.remaining(BUFFER, code);
    code.extend([
        W::LocalTee(COUNT),
        W::ArrayNewDefault(layout.array),
        W::LocalTee(COPY),
        cast(layout.array),
        W::I32Const(0),
    ]);
    layout.positioned_contents(BUFFER, code);
    code.extend([
        W::LocalGet(COUNT),
        W::ArrayCopy {
            array_type_index_dst: layout.array,
            array_type_index_src: layout.array,
        },
    ]);
    layout.set(BUFFER, nio::POSITION, code, |code| {
        layout.get(BUFFER, nio::LIMIT, code)
    });
    code.extend(get(class, 0, CONSUMER));
    code.extend([
        W::LocalGet(COPY),
        W::StructNew(optional),
        W::Call(accept(linker)?),
        W::Br(0),
        W::End,
        W::End,
    ]);
    code.extend(get(class, 0, UPSTREAM));
    code.extend([
        W::I64Const(1),
        W::Call(subscription(linker, "request", REQUEST)?),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

fn accept<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(linker, "java/util/function/Consumer", "accept", NEXT, true)
}

fn subscription<R: Read + Seek>(
    linker: &mut Linker<R>,
    method: &str,
    descriptor: &str,
) -> Result<u32> {
    virtual_call(linker, FlowSubscription.name(), method, descriptor, true)
}
