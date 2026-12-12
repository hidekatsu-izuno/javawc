//! Buffered response body subscribers in the owning Java store.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W};

use crate::wasm::{
    archive_runtime::{HTTP_BYTES, HTTP_DISCARD, HTTP_PUBLISH, HTTP_STREAM, HTTP_TEXT, Import},
    bytecode::{collections, concat, documents, nio},
};

use super::*;

const BUFFER: u32 = 1;
const CHARSET: u32 = 2;
const SUBSCRIPTION: u32 = 3;
const SUBSCRIBER_CHARSET: &str =
    "(Ljava/nio/charset/Charset;)Ljava/net/http/HttpResponse$BodySubscriber;";
const CHARSET_STRING: &str = "(Ljava/nio/charset/Charset;)Ljava/lang/String;";
const OUTPUT: documents::Class = documents::Class::ByteArrayOutput;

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
                collector(u32::from(has_charset), [charset], linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::ApplyCharset => {
                collector(2, get(class, 0, 0), linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::ApplyBuffered => {
                apply_buffered(class, linker, &mut code)?;
                vec![PAYLOAD; 2]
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
                write_batch(class, BUFFER, OUTPUT.name(), linker, &mut code)?;
                vec![PAYLOAD; 3]
            }
            Self::Error => {
                nonnull(1, linker, &mut code);
                release(class, &mut code);
                finish(class, W::LocalGet(1), true, linker, &mut code)?;
                Vec::new()
            }
            Self::Complete => {
                complete_body(class, linker, &mut code)?;
                vec![PAYLOAD]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn collector<R: Read + Seek>(
    storage: u32,
    charset: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let buffer = linker.builtin_instance(Builtin::Document(OUTPUT));
    let constructor = linker
        .construct(
            buffer,
            &crate::java::classfile::MethodRef {
                class: OUTPUT.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            buffer,
            buffer,
        )?
        .expect("ByteArrayOutputStream constructor");
    code.extend([
        W::StructNewDefault(future(linker)),
        W::StructNewDefault(buffer),
        W::LocalTee(storage),
        W::Call(constructor),
        W::LocalGet(storage),
    ]);
    code.extend(charset);
    code.extend([
        W::RefNull(NULL_REF),
        W::StructNew(instance(CollectingSubscriber, linker)),
    ]);
    Ok(())
}

fn apply_buffered<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    for mode in [
        HTTP_DISCARD,
        HTTP_BYTES,
        HTTP_TEXT,
        HTTP_PUBLISH,
        HTTP_STREAM,
    ] {
        code.extend(get(class, 0, 0));
        code.extend([W::I32Const(mode), W::I32Eq, W::If(BlockType::Empty)]);
        match mode {
            HTTP_DISCARD => code.extend([
                W::StructNewDefault(future(linker)),
                W::RefNull(NULL_REF),
                W::I32Const(0),
                W::StructNew(instance(ReplacementSubscriber, linker)),
            ]),
            HTTP_BYTES => collector(2, [W::RefNull(NULL_REF)], linker, code)?,
            HTTP_PUBLISH => super::publishing::create(linker, code),
            HTTP_STREAM => super::streaming::create(linker, code),
            HTTP_TEXT => {
                response_charset(1, 2, linker, code)?;
                code.push(W::LocalSet(2));
                collector(3, [W::LocalGet(2)], linker, code)?;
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
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::HttpResponseCharsetForRelease)),
        W::StructNew(string),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(Builtin::Document(documents::Class::Charset))),
    ]);
    Ok(())
}

pub(super) fn write_batch<R: Read + Seek>(
    class: u32,
    output_field: u32,
    output_class: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const OUT: u32 = 2;
    const ITERATOR: u32 = 3;
    const ITEM: u32 = 4;
    let iterator = virtual_call(
        linker,
        collections::Class::List.name(),
        "iterator",
        "()Ljava/util/Iterator;",
        true,
    )?;
    let has_next = virtual_call(
        linker,
        collections::Class::Iterator.name(),
        "hasNext",
        "()Z",
        true,
    )?;
    let next = virtual_call(
        linker,
        collections::Class::Iterator.name(),
        "next",
        "()Ljava/lang/Object;",
        true,
    )?;
    let write = virtual_call(linker, output_class, "write", "([BII)V", false)?;
    let layout = nio::Layout::load(linker)?;
    nonnull(1, linker, code);
    code.extend(get(class, 0, output_field));
    code.extend([
        W::LocalTee(OUT),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(iterator),
        W::LocalSet(ITERATOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITERATOR),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITERATOR),
        W::Call(next),
        W::LocalSet(ITEM),
    ]);
    nonnull(ITEM, linker, code);
    let byte_buffer = linker
        .classes
        .load_builtin(Builtin::Nio(nio::Class::ByteBuffer));
    code.extend([
        W::LocalGet(ITEM),
        W::RefTestNonNull(HeapType::Concrete(byte_buffer)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ClassCastException),
    ));
    code.extend([W::End, W::LocalGet(OUT)]);
    layout.positioned_contents(ITEM, code);
    layout.remaining(ITEM, code);
    code.push(W::Call(write));
    layout.set(ITEM, nio::POSITION, code, |code| {
        layout.get(ITEM, nio::LIMIT, code)
    });
    code.extend([W::Br(0), W::End, W::End]);
    Ok(())
}

fn complete_body<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let result = 1;
    let bytes = virtual_call(linker, OUTPUT.name(), "toByteArray", "()[B", false)?;
    let text = virtual_call(linker, OUTPUT.name(), "toString", CHARSET_STRING, false)?;
    code.extend(get(class, 0, BUFFER));
    code.extend([W::RefIsNull, W::If(BlockType::Empty), W::Return, W::End]);
    exceptions::open_catch(code);
    code.extend(get(class, 0, CHARSET));
    code.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
    code.extend(get(class, 0, BUFFER));
    code.extend([W::Call(bytes), W::Else]);
    code.extend(get(class, 0, BUFFER));
    code.extend(get(class, 0, CHARSET));
    code.extend([W::Call(text), W::End, W::LocalSet(result)]);
    release(class, code);
    finish(class, W::LocalGet(result), false, linker, code)?;
    code.push(W::Return);
    exceptions::close_catch(code);
    code.push(W::LocalSet(result));
    release(class, code);
    finish(class, W::LocalGet(result), true, linker, code)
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
