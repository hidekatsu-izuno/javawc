//! HTTP body handlers and subscribers that stream into a WASI file.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::filesystem::output as options,
        bytecode::{
            Value, collections, concat, filesystem::path::Class as PathClass, nio, standard,
            streams,
        },
    },
};

use super::*;

const PATH: u32 = 1;
const OPTIONS: u32 = 2;
const SUBSCRIPTION: u32 = 3;
const OUTPUT: u32 = 4;
const SUBSCRIBED: u32 = 5;
const CHANNEL: &str = "java/nio/channels/FileChannel";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory { handler: bool, explicit: bool },
    Download,
    Apply,
    ApplyDownload,
    Subscribe,
    Next,
    Error,
    Complete,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Handlers, "ofFile", "(Ljava/nio/file/Path;)Ljava/net/http/HttpResponse$BodyHandler;") => Self::Factory { handler: true, explicit: false },
        (Handlers, "ofFile", "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/net/http/HttpResponse$BodyHandler;") => Self::Factory { handler: true, explicit: true },
        (BodySubscribers, "ofFile", "(Ljava/nio/file/Path;)Ljava/net/http/HttpResponse$BodySubscriber;") => Self::Factory { handler: false, explicit: false },
        (BodySubscribers, "ofFile", "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/net/http/HttpResponse$BodySubscriber;") => Self::Factory { handler: false, explicit: true },
        (Handlers, "ofFileDownload", "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/net/http/HttpResponse$BodyHandler;") => Self::Download,
        (ResponseFileHandler, "apply", APPLY) => Self::Apply,
        (DownloadFileHandler, "apply", APPLY) => Self::ApplyDownload,
        (ResponseFileSubscriber, "onSubscribe", SUBSCRIBE) => Self::Subscribe,
        (ResponseFileSubscriber, "onNext", NEXT) => Self::Next,
        (ResponseFileSubscriber, "onError", ERROR) => Self::Error,
        (ResponseFileSubscriber, "onComplete", COMPLETE) => Self::Complete,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Factory { handler, explicit } => factory(handler, explicit, linker, &mut code)?,
            Self::Download => download_factory(linker, &mut code)?,
            Self::Apply => {
                code.push(W::StructNewDefault(future(linker)));
                code.extend(get(class, 0, 0));
                code.extend(get(class, 0, 1));
                new_subscriber(linker, &mut code);
                Vec::new()
            }
            Self::ApplyDownload => apply_download(class, linker, &mut code)?,
            Self::Subscribe => subscribe(class, linker, &mut code)?,
            Self::Next => next(class, linker, &mut code)?,
            Self::Error => {
                nonnull(1, linker, &mut code);
                finish(class, W::LocalGet(1), true, linker, &mut code)?;
                close(class, 2, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::Complete => {
                close(class, 1, linker, &mut code)?;
                code.extend(get(class, 0, FUTURE));
                code.extend(get(class, 0, PATH));
                code.extend([W::Call(complete(false, linker)?), W::Drop]);
                vec![PAYLOAD]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn factory<R: Read + Seek>(
    handler: bool,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(0, linker, code);
    let array = linker.classes.load("[Ljava/nio/file/OpenOption;")?;
    let standard = Builtin::NioPath(PathClass::StandardOpenOption);
    let standard_class = linker.builtin_instance(standard);
    let locals = if explicit {
        copy_options(
            array,
            standard_class,
            options::READ | options::DELETE_ON_CLOSE,
            linker,
            code,
        )?
    } else {
        Vec::new()
    };
    if !handler {
        code.push(W::StructNewDefault(future(linker)));
    }
    code.push(W::LocalGet(0));
    if explicit {
        code.push(W::LocalGet(4));
    } else {
        code.extend([
            W::Call(linker.initialize(standard_class)),
            W::GlobalGet(linker.object_constant(standard, "CREATE").index),
            W::GlobalGet(linker.object_constant(standard, "WRITE").index),
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 2,
            },
        ]);
    }
    if handler {
        code.push(W::StructNew(instance(ResponseFileHandler, linker)));
    } else {
        new_subscriber(linker, code);
    }
    Ok(locals)
}

fn copy_options<R: Read + Seek>(
    array: u32,
    standard: u32,
    forbidden: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const COUNT: u32 = 2;
    const INDEX: u32 = 3;
    const COPY: u32 = 4;
    const OPTION: u32 = 5;
    const DISALLOWED: u32 = 6;
    let enumeration = linker.builtin_instance(Builtin::Enum);
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::LocalTee(COUNT),
        W::ArrayNewDefault(array),
        W::LocalSet(COPY),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(OPTION),
    ]);
    nonnull(OPTION, linker, code);
    code.extend([
        W::LocalGet(OPTION),
        W::RefTestNonNull(HeapType::Concrete(standard)),
        W::If(BlockType::Empty),
        W::LocalGet(DISALLOWED),
        W::I32Const(1),
    ]);
    code.extend(get(enumeration, OPTION, 1));
    code.extend([
        W::I32Shl,
        W::I32Const(forbidden),
        W::I32And,
        W::I32Or,
        W::LocalSet(DISALLOWED),
        W::End,
        W::LocalGet(COPY),
        cast(array),
        W::LocalGet(INDEX),
        W::LocalGet(OPTION),
        W::ArraySet(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(DISALLOWED),
        W::If(BlockType::Empty),
    ]);
    let illegal = linker.exception(Builtin::IllegalArgumentException);
    if forbidden == options::DELETE_ON_CLOSE {
        exceptions::throw_new_with_message(
            illegal,
            W::Call(concat::word("invalid option: DELETE_ON_CLOSE", linker)),
            code,
        );
    } else {
        let arrays = linker.call(
            0,
            &MethodRef {
                class: streams::Class::Arrays.name().into(),
                name: "toString".into(),
                descriptor: "([Ljava/lang/Object;)Ljava/lang/String;".into(),
            },
            false,
        )?;
        code.extend([
            W::Call(concat::word("invalid openOptions: ", linker)),
            W::LocalGet(COPY),
            W::Call(arrays),
            W::Call(linker.concatenate_strings(2)),
            W::LocalSet(OPTION),
        ]);
        exceptions::throw_new_with_message(illegal, W::LocalGet(OPTION), code);
    }
    code.push(W::End);
    Ok(vec![
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

fn download_factory<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ERROR_TEXT: u32 = 7;
    const CAUSE: u32 = 8;
    nonnull(0, linker, code);
    let array = linker.classes.load("[Ljava/nio/file/OpenOption;")?;
    let option = linker.builtin_instance(Builtin::NioPath(PathClass::StandardOpenOption));
    let mut locals = copy_options(array, option, options::DELETE_ON_CLOSE, linker, code)?;
    locals.extend([PAYLOAD; 2]);

    let path = linker.builtin_instance(Builtin::NioPath(PathClass::UnixPath));
    let illegal = linker.exception(Builtin::IllegalArgumentException);
    let unsupported = linker.exception(Builtin::UnsupportedOperationException);
    let text = virtual_call(
        linker,
        "java/lang/Object",
        "toString",
        "()Ljava/lang/String;",
        false,
    )?;
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(path)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(concat::word("invalid path: ", linker)),
        W::LocalGet(0),
        W::Call(text),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(ERROR_TEXT),
    ]);
    code.extend(exceptions::new_throwable(
        unsupported,
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        false,
    ));
    code.push(W::LocalSet(CAUSE));
    code.extend(exceptions::new_throwable(
        illegal,
        W::LocalGet(CAUSE),
        W::LocalGet(ERROR_TEXT),
        true,
    ));
    code.extend([W::Throw(TAG), W::End]);

    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend(get(path, 0, 0));
    code.extend(standard::backing(string, chars));
    code.extend([
        W::Call(linker.import(Import::CheckHttpDownloadDirectory)),
        W::LocalTee(ERROR_TEXT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ERROR_TEXT),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(ERROR_TEXT),
    ]);
    exceptions::throw_new_with_message(illegal, W::LocalGet(ERROR_TEXT), code);
    code.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(4),
        W::StructNew(instance(DownloadFileHandler, linker)),
    ]);
    Ok(locals)
}

fn apply_download<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const NAME: u32 = 2;
    const ERROR_TEXT: u32 = 3;
    const DIRECTORY: u32 = 4;
    nonnull(1, linker, code);
    let headers = virtual_call(
        linker,
        ResponseInfo.name(),
        "headers",
        "()Ljava/net/http/HttpHeaders;",
        true,
    )?;
    let status = virtual_call(linker, ResponseInfo.name(), "statusCode", "()I", true)?;
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend([W::LocalGet(1), W::Call(headers), W::LocalSet(NAME)]);
    nonnull(NAME, linker, code);
    code.extend(get(instance(Headers, linker), NAME, 0));
    code.push(cast(linker.classes.load("[[C")?));
    code.extend(get(class, 0, 0));
    code.push(W::LocalSet(DIRECTORY));
    let unix_path = linker.builtin_instance(Builtin::NioPath(PathClass::UnixPath));
    code.extend(get(unix_path, DIRECTORY, 0));
    code.extend(standard::backing(string, chars));
    code.extend([
        W::LocalGet(1),
        W::Call(status),
        W::I32Const(linker.classes.target_release() as i32),
        W::Call(linker.import(Import::HttpDownloadFilename)),
        W::LocalSet(ERROR_TEXT),
        W::LocalSet(NAME),
        W::LocalGet(ERROR_TEXT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ERROR_TEXT),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(ERROR_TEXT),
    ]);
    throw_download_error(ERROR_TEXT, linker, code)?;
    code.push(W::End);

    let path = PathClass::Path.name();
    let resolve = virtual_call(
        linker,
        path,
        "resolve",
        "(Ljava/lang/String;)Ljava/nio/file/Path;",
        true,
    )?;
    code.extend([
        W::StructNewDefault(future(linker)),
        W::LocalGet(DIRECTORY),
        W::LocalGet(NAME),
        cast(chars),
        W::StructNew(string),
        W::Call(resolve),
    ]);
    code.extend(get(class, 0, 1));
    new_subscriber(linker, code);
    Ok(vec![PAYLOAD; 3])
}

fn throw_download_error<R: Read + Seek>(
    detail: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IOException),
        W::RefNull(NULL_REF),
        W::LocalGet(detail),
        false,
    ));
    code.push(W::LocalSet(detail));
    exceptions::wrap_cause(
        linker.exception(Builtin::UncheckedIOException),
        detail,
        linker,
        code,
    )?;
    code.push(W::Throw(TAG));
    Ok(())
}

fn new_subscriber<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::StructNew(instance(ResponseFileSubscriber, linker)),
    ]);
}

fn subscribe<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    code.extend(get(class, 0, SUBSCRIBED));
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(cancel(linker)?),
        W::Return,
        W::End,
    ]);
    set(class, SUBSCRIBED, W::I32Const(1), code);
    set(class, SUBSCRIPTION, W::LocalGet(1), code);
    let open = linker.call(
        0,
        &MethodRef {
            class: CHANNEL.into(),
            name: "open".into(),
            descriptor:
                "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/nio/channels/FileChannel;"
                    .into(),
        },
        false,
    )?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(get(class, 0, PATH));
    code.extend(get(class, 0, OPTIONS));
    code.extend([
        W::Call(open),
        W::StructSet {
            struct_type_index: class,
            field_index: OUTPUT,
        },
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(2));
    throw_unless_io(2, linker, code);
    finish(class, W::LocalGet(2), true, linker, code)?;
    throw_transport_failure(class, 2, linker, code);
    if linker.classes.target_release() > 11 {
        cancel_subscription(class, linker, code)?;
    }
    code.extend([W::Return, W::End]);
    request(class, linker, code)?;
    Ok(vec![PAYLOAD])
}

fn next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const STREAM: u32 = 2;
    const BUFFERS: u32 = 3;
    const ERROR: u32 = 4;
    const ITEM: u32 = 5;
    const INDEX: u32 = 6;
    let list = Builtin::Collections(collections::Class::List);
    let to_array = virtual_call(
        linker,
        list.name(),
        "toArray",
        "([Ljava/lang/Object;)[Ljava/lang/Object;",
        true,
    )?;
    let write = virtual_call(linker, CHANNEL, "write", "([Ljava/nio/ByteBuffer;)J", false)?;
    let buffers = linker.classes.load("[Ljava/nio/ByteBuffer;")?;
    let empty = linker.global(Value::Ref(buffers));
    let layout = nio::Layout::load(linker)?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    nonnull(1, linker, code);
    let list = linker.classes.load_builtin(list);
    code.push(W::LocalGet(1));
    linker.checked_cast(list, BUFFERS, code);
    code.extend([
        W::GlobalGet(empty),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::ArrayNewDefault(buffers),
        W::GlobalSet(empty),
        W::End,
        W::GlobalGet(empty),
        W::Call(to_array),
    ]);
    linker.checked_cast(buffers, BUFFERS, code);
    code.push(W::LocalSet(BUFFERS));
    code.extend(get(class, 0, OUTPUT));
    code.push(W::LocalSet(STREAM));
    nonnull(STREAM, linker, code);

    // Gathering writes may make partial progress. Retry until all limits are reached.
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(STREAM),
        W::LocalGet(BUFFERS),
        W::Call(write),
        W::Drop,
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(BUFFERS),
        cast(buffers),
        W::ArrayLen,
        W::I32Eq,
        W::BrIf(2),
        W::LocalGet(BUFFERS),
        cast(buffers),
        W::LocalGet(INDEX),
        W::ArrayGet(buffers),
        W::LocalSet(ITEM),
    ]);
    layout.remaining(ITEM, code);
    code.extend([
        W::BrIf(1),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(ERROR));
    throw_unless_io(ERROR, linker, code);
    close(class, STREAM, linker, code)?;
    // The runtime pump preserves the original exception when the callback throws.
    code.extend(get(class, 0, SUBSCRIPTION));
    code.extend([
        W::RefTestNonNull(HeapType::Concrete(instance(ResponseSubscription, linker))),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    cancel_subscription(class, linker, code)?;
    code.push(W::End);
    finish(class, W::LocalGet(ERROR), true, linker, code)?;
    throw_transport_failure(class, ERROR, linker, code);
    code.push(W::End);
    request(class, linker, code)?;
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}

fn request<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let request = virtual_call(linker, FlowSubscription.name(), "request", "(J)V", true)?;
    code.extend(get(class, 0, SUBSCRIPTION));
    code.extend([W::I64Const(1), W::Call(request)]);
    Ok(())
}

fn throw_unless_io<R: Read + Seek>(error: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let io = linker.exception(Builtin::IOException);
    code.extend([
        W::LocalGet(error),
        W::RefTestNonNull(HeapType::Concrete(io)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        W::Throw(TAG),
        W::End,
    ]);
}

fn throw_transport_failure<R: Read + Seek>(
    class: u32,
    error: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(get(class, 0, SUBSCRIPTION));
    code.extend([
        W::RefTestNonNull(HeapType::Concrete(instance(ResponseSubscription, linker))),
        W::If(BlockType::Empty),
        W::LocalGet(error),
        W::Throw(TAG),
        W::End,
    ]);
}

fn cancel<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(linker, FlowSubscription.name(), "cancel", "()V", true)
}

fn cancel_subscription<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(class, 0, SUBSCRIPTION));
    code.push(W::Call(cancel(linker)?));
    Ok(())
}

fn close<R: Read + Seek>(
    class: u32,
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let close = virtual_call(linker, CHANNEL, "close", "()V", false)?;
    code.extend(get(class, 0, OUTPUT));
    code.extend([
        W::LocalTee(stream),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([W::LocalGet(stream), W::Call(close), W::Br(2)]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(stream));
    throw_unless_io(stream, linker, code);
    code.push(W::End);
    Ok(())
}

fn set(class: u32, field: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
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
