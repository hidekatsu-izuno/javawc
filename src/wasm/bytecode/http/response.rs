//! The Flow publisher returned by HttpResponse.BodyHandlers.ofPublisher().

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{self as abi, Import},
        bytecode::{
            Body, Signature, Value,
            classes::OBJECT,
            collections,
            exceptions::{self, Builtin, PAYLOAD},
            link::{Linker, NULL_REF},
        },
    },
};

#[path = "body_eof.rs"]
mod body_eof;
#[path = "chunk_control.rs"]
mod chunk_control;

use super::{Class, upload::virtual_call};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Subscribe,
    Request,
    Cancel,
}

impl Method {
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    runtime_methods! {
        class, name, descriptor => Self;
        (Class::ResponsePublisher, "subscribe", "(Ljava/util/concurrent/Flow$Subscriber;)V") => Self::Subscribe,
        (Class::ResponseSubscription, "request", "(J)V") => Self::Request,
        (Class::ResponseSubscription, "cancel", "()V") => Self::Cancel,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let token = || {
            [
                W::LocalGet(0),
                W::RefCastNonNull(HeapType::Concrete(class)),
                W::StructGet {
                    struct_type_index: class,
                    field_index: 0,
                },
            ]
        };
        match self {
            Self::Subscribe => {
                code.push(W::LocalGet(1));
                exceptions::check_nonnull(
                    &mut code,
                    1,
                    linker.exception(Builtin::NullPointerException),
                );
                code.push(W::Drop);
                let subscription =
                    linker.builtin_instance(Builtin::Http(Class::ResponseSubscription));
                let bytes = linker.classes.load("[B")?;
                code.extend(token());
                code.push(W::LocalGet(1));
                code.extend(token());
                code.extend([
                    W::StructNew(subscription),
                    W::ArrayNewFixed {
                        array_type_index: bytes,
                        array_size: 0,
                    },
                    W::Call(linker.import(Import::SubscribeHttpResponse)),
                ]);
            }
            Self::Request => {
                code.extend(token());
                code.extend([
                    W::LocalGet(1),
                    W::Call(linker.import(Import::RequestHttpResponse)),
                ]);
            }
            Self::Cancel => {
                code.extend(token());
                code.push(W::Call(linker.import(Import::CancelHttpResponse)));
            }
        }
        code.push(W::End);
        Ok(Body::new([], code))
    }
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Support {
    Subscribed,
    Next,
    End,
    Error,
    BodyEof,
    ChunkControl,
    Fail,
    InvalidRequest,
}

impl Support {
    pub(super) fn emit<R: Read + Seek>(self, linker: &mut Linker<R>) -> Result<(Signature, Body)> {
        let reference = Value::Ref(OBJECT);
        let mut code = Vec::new();
        let params = match self {
            Self::Subscribed => {
                let subscribed = downstream(
                    linker,
                    "onSubscribe",
                    "(Ljava/util/concurrent/Flow$Subscription;)V",
                )?;
                code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(subscribed)]);
                vec![reference, reference]
            }
            Self::Next => {
                let bytes = linker.classes.load("[B")?;
                let class = "java/nio/ByteBuffer";
                let wrap = linker.call(
                    OBJECT,
                    &MethodRef {
                        class: class.into(),
                        name: "wrap".into(),
                        descriptor: "([B)Ljava/nio/ByteBuffer;".into(),
                    },
                    false,
                )?;
                let readonly = virtual_call(
                    linker,
                    class,
                    "asReadOnlyBuffer",
                    "()Ljava/nio/ByteBuffer;",
                    false,
                )?;
                let next = downstream(linker, "onNext", "(Ljava/lang/Object;)V")?;
                code.push(W::LocalGet(0));
                collections::singleton_list(linker, &mut code, |code| {
                    code.extend([
                        W::LocalGet(1),
                        W::RefCastNonNull(HeapType::Concrete(bytes)),
                        W::Call(wrap),
                        W::Call(readonly),
                    ])
                })?;
                code.push(W::Call(next));
                vec![reference, reference]
            }
            Self::End => {
                let complete = downstream(linker, "onComplete", "()V")?;
                let error = downstream(linker, "onError", "(Ljava/lang/Throwable;)V")?;
                code.extend([
                    W::LocalGet(1),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Call(complete),
                    W::Return,
                    W::End,
                ]);
                code.push(W::LocalGet(0));
                emit_error(1, W::LocalGet(2), linker, &mut code);
                code.push(W::Call(error));
                vec![reference, Value::Int, reference]
            }
            Self::Error => {
                emit_error(0, W::RefNull(NULL_REF), linker, &mut code);
                vec![Value::Int]
            }
            Self::BodyEof => {
                body_eof::throwable(linker, &mut code)?;
                vec![Value::Int, Value::Long, Value::Long]
            }
            Self::ChunkControl => {
                chunk_control::throwable(linker, &mut code)?;
                vec![Value::Int, Value::Int]
            }
            Self::Fail => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(super::handled::complete(true, linker)?),
                    W::Drop,
                ]);
                vec![reference, reference]
            }
            Self::InvalidRequest => {
                invalid_request(linker, &mut code)?;
                vec![Value::Long]
            }
        };
        code.push(W::End);
        Ok((
            Signature {
                params,
                result: matches!(
                    self,
                    Self::Error | Self::BodyEof | Self::ChunkControl | Self::InvalidRequest
                )
                .then_some(reference),
            },
            Body::new([], code),
        ))
    }
}

fn invalid_request<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let message = linker.call(
        OBJECT,
        &MethodRef {
            class: Builtin::String.name().into(),
            name: "valueOf".into(),
            descriptor: "(J)Ljava/lang/String;".into(),
        },
        false,
    )?;
    let exception = linker.exception(Builtin::IllegalArgumentException);
    let [cause, suppressed, _, flags, trace, create] =
        exceptions::new_throwable(exception, W::RefNull(NULL_REF), W::Nop, false);
    code.extend([cause, suppressed]);
    if linker.classes.target_release() <= 11 {
        code.extend([W::LocalGet(0), W::Call(message)]);
    } else {
        let prefix =
            crate::wasm::bytecode::concat::word("non-positive subscription request: ", linker);
        let concat = virtual_call(
            linker,
            Builtin::String.name(),
            "concat",
            "(Ljava/lang/String;)Ljava/lang/String;",
            false,
        )?;
        code.extend([
            W::Call(prefix),
            W::LocalGet(0),
            W::Call(message),
            W::Call(concat),
        ]);
    }
    code.extend([flags, trace, create]);
    Ok(())
}

fn emit_error<R: Read + Seek>(
    status: u32,
    detail: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    for (event, exception, message) in [
        (
            abi::HTTP_RESPONSE_IO_ERROR,
            Builtin::IOException,
            "HTTP response body closed",
        ),
        (
            abi::HTTP_RESPONSE_BAD_DEMAND,
            Builtin::IllegalArgumentException,
            "non-positive subscription request",
        ),
        (
            abi::HTTP_RESPONSE_DUPLICATE,
            Builtin::IllegalStateException,
            "This publisher has already one subscriber",
        ),
    ] {
        code.extend([
            W::LocalGet(status),
            W::I32Const(event),
            W::I32Eq,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        let message = linker
            .string_literal(&message.encode_utf16().collect::<Vec<_>>())
            .1;
        code.extend(exceptions::new_throwable(
            linker.exception(exception),
            W::RefNull(NULL_REF),
            W::Call(message),
            false,
        ));
        code.push(W::Else);
    }
    code.extend([detail, W::End, W::End, W::End]);
}

fn downstream<R: Read + Seek>(linker: &mut Linker<R>, name: &str, descriptor: &str) -> Result<u32> {
    virtual_call(linker, Class::FlowSubscriber.name(), name, descriptor, true)
}
