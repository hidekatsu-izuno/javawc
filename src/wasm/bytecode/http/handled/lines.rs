//! Lazy HTTP response lines over the incremental charset decoder.

use wasm_encoder::ValType;

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::text_decoder::NEED_BYTES,
        bytecode::{collections, documents, resource::decoded_input, streams},
    },
};

use super::{decorators::Callback, *};

const CHARSET: u32 = 1;
const INPUT: u32 = 0;
const DECODER: u32 = 1;
const PENDING: u32 = 2;
const EXHAUSTED: u32 = 3;

const HANDLER: &str = "()Ljava/net/http/HttpResponse$BodyHandler;";
const SUBSCRIBER: &str = "(Ljava/nio/charset/Charset;)Ljava/net/http/HttpResponse$BodySubscriber;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Handler,
    Subscriber,
    Apply,
    Body,
    Forward(Callback),
    HasNext,
    Next,
    Close,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Handlers, "ofLines", HANDLER) => Self::Handler,
        (BodySubscribers, "ofLines", SUBSCRIBER) => Self::Subscriber,
        (LineHandler, "apply", APPLY) => Self::Apply,
        (LineSubscriber, "getBody", BODY) => Self::Body,
        (LineSubscriber, "onSubscribe", SUBSCRIBE) => Self::Forward(Callback::Subscribe),
        (LineSubscriber, "onNext", NEXT) => Self::Forward(Callback::Next),
        (LineSubscriber, "onError", ERROR) => Self::Forward(Callback::Error),
        (LineSubscriber, "onComplete", COMPLETE) => Self::Forward(Callback::Complete),
        (LineIterator, "hasNext", "()Z") => Self::HasNext,
        (LineIterator, "next", "()Ljava/lang/Object;") => Self::Next,
        (LineIterator, "run", COMPLETE) => Self::Close,
    }

    pub(super) fn is_static(self) -> bool {
        matches!(self, Self::Handler | Self::Subscriber)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Handler => {
                code.push(W::StructNewDefault(instance(LineHandler, linker)));
                Vec::new()
            }
            Self::Subscriber => {
                nonnull(0, linker, &mut code);
                super::streaming::create(linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::StructNew(instance(LineSubscriber, linker)),
                ]);
                Vec::new()
            }
            Self::Apply => {
                super::streaming::create(linker, &mut code);
                super::body::response_charset(1, 2, linker, &mut code)?;
                code.push(W::StructNew(instance(LineSubscriber, linker)));
                vec![PAYLOAD]
            }
            Self::Body => make_body(class, linker, &mut code)?,
            Self::Forward(callback) => {
                callback.forward(class, linker, &mut code)?;
                Vec::new()
            }
            Self::HasNext => has_next(class, linker, &mut code)?,
            Self::Next => {
                let has = virtual_call(
                    linker,
                    collections::Class::Iterator.name(),
                    "hasNext",
                    "()Z",
                    true,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(has),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NoSuchElementException),
                ));
                code.push(W::End);
                code.extend(get(class, 0, PENDING));
                set(class, PENDING, W::RefNull(NULL_REF), &mut code);
                Vec::new()
            }
            Self::Close => close(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn make_body<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let charset = linker.builtin_instance(Builtin::Document(documents::Class::Charset));
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let iterator = instance(LineIterator, linker);
    let on_close = virtual_call(
        linker,
        streams::Class::Base.name(),
        "onClose",
        "(Ljava/lang/Runnable;)Ljava/util/stream/BaseStream;",
        true,
    )?;
    let completed = linker.call(
        class,
        &MethodRef {
            class: concurrent::Class::Completable.name().into(),
            name: "completedFuture".into(),
            descriptor: "(Ljava/lang/Object;)Ljava/util/concurrent/CompletableFuture;".into(),
        },
        false,
    )?;
    code.extend(get(class, 0, INPUT));
    code.push(W::LocalSet(1));
    code.extend(get(class, 0, CHARSET));
    code.push(W::LocalSet(2));
    if documents::streams::custom_charset(
        documents::streams::CharsetArg::Object,
        2,
        3,
        linker,
        code,
    )?
    .is_some()
    {
        // A guest Charset may use an arbitrary decoder, even for a familiar name.
        let reader = Builtin::Document(documents::Class::InputStreamReader);
        let buffered = Builtin::Document(documents::Class::BufferedReader);
        let (reader, init) = collections::constructor(
            class,
            reader,
            "(Ljava/io/InputStream;Ljava/nio/charset/Charset;)V",
            linker,
        )?;
        let (buffer, wrap) =
            collections::constructor(class, buffered, "(Ljava/io/Reader;)V", linker)?;
        let lines = virtual_call(
            linker,
            buffered.name(),
            "lines",
            "()Ljava/util/stream/Stream;",
            false,
        )?;
        let failed = crate::wasm::bytecode::instant::static_call(
            class,
            Builtin::Concurrent(concurrent::Class::Completable),
            "failedFuture",
            "(Ljava/lang/Throwable;)Ljava/util/concurrent/CompletableFuture;",
            linker,
        )?;
        // The JDK maps the stream in a CompletionStage. Decoder construction
        // failures therefore complete the stage exceptionally.
        exceptions::open_catch(code);
        code.extend([
            W::StructNewDefault(reader),
            W::LocalTee(3),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(init),
            W::StructNewDefault(buffer),
            W::LocalTee(2),
            W::LocalGet(3),
            W::Call(wrap),
            W::LocalGet(2),
            W::Call(lines),
            W::StructNewDefault(iterator),
            W::LocalTee(3),
            cast(iterator),
            W::LocalGet(1),
            put(iterator, INPUT),
            W::LocalGet(3),
            W::Call(on_close),
            W::Call(completed),
            W::Return,
        ]);
        exceptions::close_catch(code);
        code.extend([W::Call(failed), W::Return, W::End]);
    }
    code.push(W::LocalGet(1));
    let label = get(class, 0, CHARSET).into_iter().chain([
        cast(charset),
        W::StructGet {
            struct_type_index: charset,
            field_index: 0,
        },
        cast(string),
        W::StructGet {
            struct_type_index: string,
            field_index: 0,
        },
        cast(chars),
        W::Call(linker.import(Import::TextDecoderNew)),
    ]);
    decoded_input::new(1, label, linker, code)?;
    code.extend([
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::StructNew(iterator),
        W::LocalSet(1),
    ]);
    streams::iterator_stream(1, linker, code);
    code.extend([W::LocalGet(1), W::Call(on_close), W::Call(completed)]);
    Ok(vec![PAYLOAD; 3])
}

fn has_next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const READER: u32 = 1;
    const LINE: u32 = 2;
    const COUNT: u32 = 3;
    let reader = linker.builtin_instance(Builtin::DecodedInput);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend(get(class, 0, PENDING));
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    code.extend(get(class, 0, EXHAUSTED));
    code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
    code.extend(get(class, 0, DECODER));
    code.push(W::LocalSet(READER));
    exceptions::open_catch(code);
    code.push(W::Loop(BlockType::Empty));
    decoded_input::state(reader, READER, code);
    code.extend([
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::Call(linker.import(Import::TextDecoderLine)),
        W::LocalSet(LINE),
        W::I32Const(NEED_BYTES),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    decoded_input::refill(reader, READER, COUNT, linker, code)?;
    code.extend([
        W::Br(1),
        W::End,
        W::LocalGet(LINE),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    set(class, EXHAUSTED, W::I32Const(1), code);
    code.extend([
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        cast(class),
    ]);
    code.extend([
        W::LocalGet(LINE),
        W::StructNew(string),
        put(class, PENDING),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(LINE));
    decoded_input::state(reader, READER, code);
    code.push(W::Call(linker.import(Import::TextDecoderDiscardLine)));
    code.extend([
        W::LocalGet(LINE),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::IOException))),
        W::If(BlockType::Empty),
    ]);
    let unchecked = linker.exception(Builtin::UncheckedIOException);
    exceptions::wrap_cause(unchecked, LINE, linker, code)?;
    code.extend([W::Throw(TAG), W::End, W::LocalGet(LINE), W::Throw(TAG)]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

fn close<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let close = virtual_call(
        linker,
        Builtin::InputStream.name(),
        "close",
        COMPLETE,
        false,
    )?;
    exceptions::open_catch(code);
    code.extend(get(class, 0, INPUT));
    code.extend([W::Call(close), W::Return]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(1),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::IOException))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

fn set(class: u32, field: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(class), value, put(class, field)]);
}

fn put(class: u32, field: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: field,
    }
}
