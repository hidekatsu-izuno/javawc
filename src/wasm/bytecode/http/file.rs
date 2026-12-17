//! Java Flow adapters for requests that read a file through WASI.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{Import, http_file as abi},
        bytecode::{
            Body, concat,
            documents::{field, nonnull},
            exceptions::{self, Builtin, PAYLOAD, TAG},
            filesystem::path,
            link::{Linker, NULL_REF},
            standard,
        },
    },
};

use super::{Class, upload::virtual_call};

const SUBSCRIBER: u32 = 0;
const INPUT: u32 = 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create,
    Length,
    Subscribe,
    Request,
    Cancel,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Publishers, "ofFile", "(Ljava/nio/file/Path;)Ljava/net/http/HttpRequest$BodyPublisher;") => Self::Create,
        (Class::FilePublisher, "contentLength", "()J") => Self::Length,
        (Class::FilePublisher, "subscribe", "(Ljava/util/concurrent/Flow$Subscriber;)V") => Self::Subscribe,
        (Class::FileSubscription, "request", "(J)V") => Self::Request,
        (Class::FileSubscription, "cancel", "()V") => Self::Cancel,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Create => create(linker, &mut code)?,
            Self::Length => {
                if linker.classes.target_release() <= 11 {
                    field(class, 0, 0, &mut code);
                    code.extend([
                        W::RefCastNonNull(HeapType::Concrete(linker.classes.load("[C")?)),
                        W::Call(linker.import(Import::HttpFileLength)),
                        W::LocalTee(1),
                        W::I64Const(0),
                        W::LocalGet(1),
                        W::I64Const(0),
                        W::I64GeS,
                        W::Select,
                    ]);
                    vec![ValType::I64]
                } else {
                    field(class, 1, 0, &mut code);
                    Vec::new()
                }
            }
            Self::Subscribe => {
                nonnull(1, linker, &mut code);
                let subscription = linker.builtin_instance(Builtin::Http(Class::FileSubscription));
                let subscribed = callback(
                    linker,
                    "onSubscribe",
                    "(Ljava/util/concurrent/Flow$Subscription;)V",
                )?;
                code.push(W::LocalGet(1));
                field(class, 0, 0, &mut code);
                code.extend([
                    W::RefCastNonNull(HeapType::Concrete(linker.classes.load("[C")?)),
                    W::Call(linker.import(Import::OpenHttpFile)),
                    W::LocalSet(3),
                    W::StructNew(subscription),
                    W::LocalSet(2),
                ]);
                if linker.classes.target_release() <= 11 {
                    code.extend([W::LocalGet(3), W::If(BlockType::Empty)]);
                    code.extend([
                        W::StructNewDefault(linker.exception(Builtin::FileNotFoundException)),
                        W::LocalSet(4),
                    ]);
                    let unchecked = linker.exception(Builtin::UncheckedIOException);
                    exceptions::wrap_cause(unchecked, 4, linker, &mut code)?;
                    code.extend([W::Throw(TAG), W::End]);
                }
                exceptions::open_catch(&mut code);
                code.extend([W::LocalGet(1), W::LocalGet(2), W::Call(subscribed)]);
                drain(subscription, 2, None, 3, linker, &mut code)?;
                exceptions::close_catch(&mut code);
                close_and_rethrow(subscription, 2, 4, linker, &mut code);
                vec![PAYLOAD, ValType::I32, PAYLOAD, ValType::I32]
            }
            Self::Request => {
                exceptions::open_catch(&mut code);
                drain(class, 0, Some(1), 2, linker, &mut code)?;
                exceptions::close_catch(&mut code);
                close_and_rethrow(class, 0, 3, linker, &mut code);
                vec![ValType::I32, PAYLOAD, ValType::I32]
            }
            Self::Cancel => {
                file_handle(class, 0, &mut code);
                code.push(W::Call(linker.import(Import::CloseHttpFile)));
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn create<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let path = linker.builtin_instance(Builtin::NioPath(path::Class::UnixPath));
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let publisher = linker.builtin_instance(Builtin::Http(Class::FilePublisher));
    nonnull(0, linker, code);
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(path)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::UnsupportedOperationException),
    ));
    code.push(W::End);
    field(path, 0, 0, code);
    code.extend(standard::backing(string, chars));
    code.extend([
        W::LocalTee(1),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::Call(linker.import(Import::HttpFileLength)),
        W::LocalTee(2),
        W::I64Const(abi::MISSING),
        W::I64Eq,
        W::If(BlockType::Empty),
    ]);
    field(path, 0, 0, code);
    code.extend([
        W::Call(concat::word(" not found", linker)),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(1),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::FileNotFoundException),
        W::RefNull(NULL_REF),
        W::LocalGet(1),
        false,
    ));
    code.extend([
        W::Throw(TAG),
        W::End,
        W::LocalGet(1),
        W::LocalGet(2),
        W::StructNew(publisher),
    ]);
    Ok(vec![PAYLOAD, ValType::I64])
}

fn drain<R: Read + Seek>(
    class: u32,
    subscription: u32,
    amount: Option<u32>,
    event: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let data = event + 1;
    let count = data + 1;
    let bytes = linker.classes.load("[B")?;
    let wrap = linker.call(
        class,
        &MethodRef {
            class: "java/nio/ByteBuffer".into(),
            name: "wrap".into(),
            descriptor: "([BII)Ljava/nio/ByteBuffer;".into(),
        },
        false,
    )?;
    let next = callback(linker, "onNext", "(Ljava/lang/Object;)V")?;
    let end = callback(linker, "onComplete", "()V")?;
    let error = callback(linker, "onError", "(Ljava/lang/Throwable;)V")?;
    file_handle(class, subscription, code);
    code.extend([
        amount.map_or(W::I64Const(0), W::LocalGet),
        W::I32Const(i32::from(amount.is_none())),
        W::Call(linker.import(Import::RequestHttpFile)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::Loop(BlockType::Empty),
    ]);
    file_handle(class, subscription, code);
    code.extend(super::emit::buffer_size(linker));
    code.extend([
        W::ArrayNewDefault(bytes),
        W::LocalTee(data),
        W::RefCastNonNull(HeapType::Concrete(bytes)),
        W::Call(linker.import(Import::ReadHttpFileInto)),
        W::LocalSet(count),
        W::LocalTee(event),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(event),
        W::I32Const(abi::DATA),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(class, SUBSCRIBER, subscription, code);
    code.extend([
        W::LocalGet(data),
        W::I32Const(0),
        W::LocalGet(count),
        W::Call(wrap),
        W::Call(next),
        W::Br(1),
        W::End,
    ]);
    code.extend([W::LocalGet(event), W::I32Const(abi::END), W::I32Eq]);
    if linker.classes.target_release() <= 11 {
        code.extend([
            W::LocalGet(event),
            W::I32Const(abi::READ_FAILED),
            W::I32Eq,
            W::I32Or,
        ]);
    }
    code.push(W::If(BlockType::Empty));
    field(class, SUBSCRIBER, subscription, code);
    code.extend([W::Call(end), W::Return, W::End]);
    for (status, exception) in [
        (abi::OPEN_FAILED, Builtin::FileNotFoundException),
        (abi::READ_FAILED, Builtin::IOException),
        (abi::BAD_DEMAND, Builtin::IllegalArgumentException),
    ] {
        code.extend([
            W::LocalGet(event),
            W::I32Const(status),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        field(class, SUBSCRIBER, subscription, code);
        code.extend([
            W::StructNewDefault(linker.exception(exception)),
            W::Call(error),
            W::Return,
            W::End,
        ]);
    }
    code.extend([W::Unreachable, W::End, W::Unreachable]);
    Ok(())
}

fn close_and_rethrow<R: Read + Seek>(
    class: u32,
    subscription: u32,
    error: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalSet(error));
    file_handle(class, subscription, code);
    code.extend([
        W::Call(linker.import(Import::CloseHttpFile)),
        W::LocalGet(error),
        W::Throw(TAG),
    ]);
}

fn file_handle(class: u32, local: u32, code: &mut Vec<W<'static>>) {
    field(class, INPUT, local, code);
    code.push(W::RefAsNonNull);
}

fn callback<R: Read + Seek>(linker: &mut Linker<R>, name: &str, descriptor: &str) -> Result<u32> {
    virtual_call(linker, Class::FlowSubscriber.name(), name, descriptor, true)
}
