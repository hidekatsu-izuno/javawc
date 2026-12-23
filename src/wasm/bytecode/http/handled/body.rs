//! Buffered response body subscribers in the owning Java store.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::{
    archive_runtime::{HTTP_BYTES, HTTP_DISCARD, HTTP_PUBLISH, HTTP_TEXT, Import},
    bytecode::{collections, concat, documents, nio},
};

use super::*;

const BUFFER: u32 = 1;
const CHARSET: u32 = 2;
const SUBSCRIPTION: u32 = 3;
const SUBSCRIBER_CHARSET: &str =
    "(Ljava/nio/charset/Charset;)Ljava/net/http/HttpResponse$BodySubscriber;";
const LIST: collections::Class = collections::Class::ArrayList;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    CharsetHandler,
    Subscriber(bool),
    ApplyCharset,
    ApplyBuffered,
    Subscribe,
    Next,
    Error,
    Complete,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Handlers, "ofString", "(Ljava/nio/charset/Charset;)Ljava/net/http/HttpResponse$BodyHandler;") => Self::CharsetHandler,
        (BodySubscribers, "ofString", SUBSCRIBER_CHARSET) => Self::Subscriber(true),
        (BodySubscribers, "ofByteArray", "()Ljava/net/http/HttpResponse$BodySubscriber;") => Self::Subscriber(false),
        (CharsetHandler, "apply", APPLY) => Self::ApplyCharset,
        (BufferedHandler, "apply", APPLY) => Self::ApplyBuffered,
        (CollectingSubscriber, "onSubscribe", SUBSCRIBE) => Self::Subscribe,
        (CollectingSubscriber, "onNext", NEXT) => Self::Next,
        (CollectingSubscriber, "onError", ERROR) => Self::Error,
        (CollectingSubscriber, "onComplete", COMPLETE) => Self::Complete,
    }

    pub(super) fn is_static(self) -> bool {
        matches!(self, Self::CharsetHandler | Self::Subscriber(_))
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::CharsetHandler => {
                nonnull(0, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::StructNew(instance(CharsetHandler, linker)),
                ]);
                Vec::new()
            }
            Self::Subscriber(has_charset) => {
                if has_charset {
                    nonnull(0, linker, &mut code);
                }
                let charset = if has_charset {
                    W::LocalGet(0)
                } else {
                    W::RefNull(NULL_REF)
                };
                collector([charset], linker, &mut code);
                Vec::new()
            }
            Self::ApplyCharset if linker.classes.declares_charset_provider() => {
                code.extend(get(class, 0, 0));
                code.extend([W::LocalTee(2), W::RefIsNull, W::If(BlockType::Empty)]);
                response_charset(1, 2, linker, &mut code)?;
                code.extend([W::LocalSet(2), W::End]);
                collector([W::LocalGet(2)], linker, &mut code);
                vec![PAYLOAD]
            }
            Self::ApplyCharset => {
                collector(get(class, 0, 0), linker, &mut code);
                Vec::new()
            }
            Self::ApplyBuffered => {
                apply_buffered(class, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::Subscribe => {
                nonnull(1, linker, &mut code);
                let cancel = virtual_call(linker, FlowSubscription.name(), "cancel", "()V", true)?;
                let request =
                    virtual_call(linker, FlowSubscription.name(), "request", "(J)V", true)?;
                code.extend(get(class, 0, SUBSCRIPTION));
                code.extend([W::RefIsNull, W::I32Eqz]);
                code.extend(get(class, 0, BUFFER));
                code.extend([
                    W::RefIsNull,
                    W::I32Or,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(cancel),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: SUBSCRIPTION,
                    },
                    W::LocalGet(1),
                    W::I64Const(i64::MAX),
                    W::Call(request),
                ]);
                Vec::new()
            }
            Self::Next => {
                // Snapshot the list while keeping each buffer live until onComplete.
                let list = linker
                    .classes
                    .load_builtin(Builtin::Collections(collections::Class::List));
                code.push(W::LocalGet(1));
                linker.checked_cast(list, 1, &mut code);
                code.push(W::Drop);
                nonnull(1, linker, &mut code);
                let add_all = virtual_call(
                    linker,
                    LIST.name(),
                    "addAll",
                    "(Ljava/util/Collection;)Z",
                    false,
                )?;
                code.extend(get(class, 0, BUFFER));
                code.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(add_all),
                    W::Drop,
                ]);
                vec![PAYLOAD]
            }
            Self::Error => {
                nonnull(1, linker, &mut code);
                release(class, &mut code);
                finish(class, W::LocalGet(1), true, linker, &mut code)?;
                Vec::new()
            }
            Self::Complete => {
                complete_body(class, linker, &mut code)?;
                vec![
                    PAYLOAD,
                    PAYLOAD,
                    PAYLOAD,
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                ]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn collector<R: Read + Seek>(
    charset: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::StructNewDefault(future(linker)),
        W::StructNewDefault(linker.builtin_instance(Builtin::Collections(LIST))),
    ]);
    code.extend(charset);
    code.extend([
        W::RefNull(NULL_REF),
        W::StructNew(instance(CollectingSubscriber, linker)),
    ]);
}

fn apply_buffered<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    for mode in [HTTP_DISCARD, HTTP_BYTES, HTTP_TEXT, HTTP_PUBLISH] {
        code.extend(get(class, 0, 0));
        code.extend([W::I32Const(mode), W::I32Eq, W::If(BlockType::Empty)]);
        match mode {
            HTTP_DISCARD => code.extend([
                W::StructNewDefault(future(linker)),
                W::RefNull(NULL_REF),
                W::I32Const(0),
                W::StructNew(instance(ReplacementSubscriber, linker)),
            ]),
            HTTP_BYTES => collector([W::RefNull(NULL_REF)], linker, code),
            HTTP_PUBLISH => super::publishing::create(linker, code),
            HTTP_TEXT => {
                response_charset(1, 2, linker, code)?;
                code.push(W::LocalSet(2));
                collector([W::LocalGet(2)], linker, code);
            }
            _ => unreachable!("buffered response mode"),
        }
        code.extend([W::Return, W::End]);
    }
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::UnsupportedOperationException),
    ));
    Ok(())
}

pub(super) fn response_charset<R: Read + Seek>(
    info: u32,
    headers_local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let headers = virtual_call(
        linker,
        ResponseInfo.name(),
        "headers",
        "()Ljava/net/http/HttpHeaders;",
        true,
    )?;
    code.extend([
        W::LocalGet(info),
        W::Call(headers),
        W::LocalSet(headers_local),
    ]);
    nonnull(headers_local, linker, code);
    code.extend(get(instance(Headers, linker), headers_local, 0));
    code.push(cast(linker.classes.load("[[C")?));
    let name = concat::word("Content-Type", linker);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend([
        W::Call(name),
        cast(string),
        W::StructGet {
            struct_type_index: string,
            field_index: 0,
        },
        cast(chars),
        W::Call(linker.import(Import::FirstHttpHeader)),
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
    ]);
    let charset = Builtin::Document(documents::Class::Charset);
    if linker.classes.declares_charset_provider() {
        // Resolve the original label in the application so provider aliases work.
        // HttpClient falls back to UTF-8 even if a provider throws during lookup.
        let lookup = crate::wasm::bytecode::instant::static_call(
            string,
            charset,
            "forName",
            "(Ljava/lang/String;)Ljava/nio/charset/Charset;",
            linker,
        )?;
        code.extend([
            W::Call(linker.import(Import::HttpResponseCharsetLabel)),
            W::StructNew(string),
            W::LocalSet(headers_local),
            W::Block(BlockType::Empty),
        ]);
        exceptions::open_catch(code);
        code.extend([
            W::LocalGet(headers_local),
            W::Call(lookup),
            W::LocalSet(headers_local),
            W::Br(2),
        ]);
        exceptions::close_catch(code);
        code.extend([
            W::Drop,
            W::Call(concat::word("UTF-8", linker)),
            W::RefNull(NULL_REF),
            W::StructNew(linker.builtin_instance(charset)),
            W::LocalSet(headers_local),
            W::End,
            W::LocalGet(headers_local),
        ]);
    } else {
        code.extend([
            W::I32Const(i32::from(linker.classes.target_release())),
            W::Call(linker.import(Import::HttpResponseCharsetForRelease)),
            W::StructNew(string),
            W::RefNull(NULL_REF),
            W::StructNew(linker.builtin_instance(charset)),
        ]);
    }
    Ok(())
}

fn complete_body<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const RESULT: u32 = 1;
    const RECEIVED: u32 = 2;
    const ITEM: u32 = 3;
    const INDEX: u32 = 4;
    const SIZE: u32 = 5;
    const OFFSET: u32 = 6;
    const COUNT: u32 = 7;
    let layout = nio::Layout::load(linker)?;
    let size = virtual_call(linker, LIST.name(), "size", "()I", false)?;
    let at = virtual_call(linker, LIST.name(), "get", "(I)Ljava/lang/Object;", false)?;
    let read = read_bytes(linker)?;
    let buffer = linker
        .classes
        .load_builtin(Builtin::Nio(nio::Class::ByteBuffer));
    let illegal = linker.exception(Builtin::IllegalArgumentException);
    code.extend(get(class, 0, BUFFER));
    code.extend([
        W::LocalTee(RECEIVED),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    exceptions::open_catch(code);
    code.extend([W::LocalGet(RECEIVED), W::Call(size), W::LocalSet(SIZE)]);
    // Measure before draining. Repeated references to a buffer count toward
    // the allocation on each occurrence, even after its first get drains it.
    for drain in [false, true] {
        if drain {
            code.extend([
                W::LocalGet(OFFSET),
                W::ArrayNewDefault(layout.array),
                W::LocalSet(RESULT),
                W::I32Const(0),
                W::LocalSet(INDEX),
                W::I32Const(0),
                W::LocalSet(OFFSET),
            ]);
        }
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
            W::LocalGet(SIZE),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(RECEIVED),
            W::LocalGet(INDEX),
            W::Call(at),
        ]);
        linker.checked_cast(buffer, ITEM, code);
        code.push(W::Drop);
        nonnull(ITEM, linker, code);
        layout.remaining(ITEM, code);
        code.push(W::LocalSet(COUNT));
        if drain {
            code.extend([
                W::LocalGet(ITEM),
                W::LocalGet(RESULT),
                W::LocalGet(OFFSET),
                W::LocalGet(COUNT),
                W::Call(read),
                W::Drop,
            ]);
        }
        code.extend([
            W::LocalGet(OFFSET),
            W::LocalGet(COUNT),
            W::I32Add,
            W::LocalSet(OFFSET),
        ]);
        if !drain {
            code.extend([
                W::LocalGet(OFFSET),
                W::I32Const(0),
                W::I32LtS,
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_message(
                illegal,
                W::Call(concat::word("too many bytes", linker)),
                code,
            );
            code.push(W::End);
        }
        code.extend([
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    let string = linker.runtime_string();
    let constructor = linker
        .construct(
            class,
            &crate::java::classfile::MethodRef {
                class: "java/lang/String".into(),
                name: "<init>".into(),
                descriptor: "([BLjava/nio/charset/Charset;)V".into(),
            },
            string,
            string,
        )?
        .expect("String charset constructor");
    code.extend(get(class, 0, CHARSET));
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::StructNewDefault(string),
        W::LocalTee(ITEM),
        W::LocalGet(RESULT),
    ]);
    code.extend(get(class, 0, CHARSET));
    code.extend([
        W::Call(constructor),
        W::LocalGet(ITEM),
        W::LocalSet(RESULT),
        W::End,
    ]);
    release(class, code);
    finish(class, W::LocalGet(RESULT), false, linker, code)?;
    code.push(W::Return);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(RESULT),
        W::RefTestNonNull(HeapType::Concrete(illegal)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::Throw(TAG),
        W::End,
    ]);
    release(class, code);
    finish(class, W::LocalGet(RESULT), true, linker, code)
}

fn release(class: u32, code: &mut Vec<W<'static>>) {
    for field in [BUFFER, SUBSCRIPTION] {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::RefNull(NULL_REF),
            W::StructSet {
                struct_type_index: class,
                field_index: field,
            },
        ]);
    }
}
