//! Push-based HTTP response decoding for a downstream Flow.Subscriber<String>.

mod decode;

use wasm_encoder::{RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{collections, concat, documents},
};

use super::*;

const HANDLER: &str =
    "(Ljava/util/concurrent/Flow$Subscriber;)Ljava/net/http/HttpResponse$BodyHandler;";
const HANDLER_FINISHER: &str = "(Ljava/util/concurrent/Flow$Subscriber;Ljava/util/function/Function;Ljava/lang/String;)Ljava/net/http/HttpResponse$BodyHandler;";
const SUBSCRIBER: &str =
    "(Ljava/util/concurrent/Flow$Subscriber;)Ljava/net/http/HttpResponse$BodySubscriber;";
const SUBSCRIBER_FINISHER: &str = "(Ljava/util/concurrent/Flow$Subscriber;Ljava/util/function/Function;Ljava/nio/charset/Charset;Ljava/lang/String;)Ljava/net/http/HttpResponse$BodySubscriber;";
const DRAIN: &str = "(Ljdk/internal/net/http/LineSubscriberAdapter;)V";
const SCAN: &str = "(Ljdk/internal/net/http/LineSubscriberAdapter;)Ljava/lang/String;";
const PATTERN: &str = "([C)[I";
const REQUEST: &str = "(J)V";

const STAGE: u32 = 0;
const SUBSCRIBER_REF: u32 = 1;
const FINISHER_REF: u32 = 2;
const SEPARATOR: u32 = 3;
const PREFIX: u32 = 4;
const DECODER: u32 = 5;
const INPUT: u32 = 6;
const CHUNK: u32 = 7;
const UPSTREAM: u32 = 8;
const PARTIAL: u32 = 9;
const LINE: u32 = 10;
const FAILURE: u32 = 11;
const DEMAND: u32 = 12;
const REQUESTED: u32 = 13;
const MATCHED: u32 = 14;
const CARRY: u32 = 15;
const FLAGS: u32 = 16;

const SUBSCRIBED: i32 = 1;
const DRAINING: i32 = 2;
const INPUT_ENDED: i32 = 4;
const TERMINATED: i32 = 8;
const PENDING_CR: i32 = 16;
const CHUNK_SIZE: i32 = 8192;

pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::Ref(RefType::EXTERNREF),
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I64,
    ValType::I64,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory { handler: bool, explicit: bool },
    Apply,
    Body,
    Subscribe,
    Next,
    End(bool),
    Request,
    Cancel,
    Drain,
    Scan,
    Pattern,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Handlers, "fromLineSubscriber", HANDLER) => Self::Factory { handler: true, explicit: false },
        (Handlers, "fromLineSubscriber", HANDLER_FINISHER) => Self::Factory { handler: true, explicit: true },
        (BodySubscribers, "fromLineSubscriber", SUBSCRIBER) => Self::Factory { handler: false, explicit: false },
        (BodySubscribers, "fromLineSubscriber", SUBSCRIBER_FINISHER) => Self::Factory { handler: false, explicit: true },
        (LineAdapterHandler, "apply", APPLY) => Self::Apply,
        (LineAdapter, "getBody", BODY) => Self::Body,
        (LineAdapter, "onSubscribe", SUBSCRIBE) => Self::Subscribe,
        (LineAdapter, "onNext", NEXT) => Self::Next,
        (LineAdapter, "onError", ERROR) => Self::End(true),
        (LineAdapter, "onComplete", COMPLETE) => Self::End(false),
        (LineAdapterSubscription, "request", REQUEST) => Self::Request,
        (LineAdapterSubscription, "cancel", COMPLETE) => Self::Cancel,
        (LineAdapter, "drain", DRAIN) => Self::Drain,
        (LineAdapter, "nextLine", SCAN) => Self::Scan,
        (LineAdapter, "separatorPrefixes", PATTERN) => Self::Pattern,
    }

    pub(super) fn is_static(self) -> bool {
        matches!(self, Self::Factory { .. }) || self.is_internal()
    }

    pub(super) fn is_internal(self) -> bool {
        matches!(self, Self::Drain | Self::Scan | Self::Pattern)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Factory { handler, explicit } => factory(handler, explicit, linker, &mut code)?,
            Self::Apply => {
                super::body::response_charset(1, 2, linker, &mut code)?;
                code.push(W::LocalSet(2));
                create(
                    get(class, 0, 0),
                    get(class, 0, 1),
                    get(class, 0, 2),
                    Some(2),
                    3,
                    linker,
                    &mut code,
                )?;
                vec![PAYLOAD; 3]
            }
            Self::Body => {
                code.extend(get(class, 0, STAGE));
                Vec::new()
            }
            Self::Subscribe => {
                nonnull(1, linker, &mut code);
                flags(class, 0, SUBSCRIBED, &mut code);
                code.extend([
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(upstream(linker, "cancel", COMPLETE)?),
                    W::Return,
                    W::End,
                ]);
                set(class, 0, UPSTREAM, W::LocalGet(1), &mut code);
                mark(class, 0, SUBSCRIBED, 0, &mut code);
                code.extend(get(class, 0, SUBSCRIBER_REF));
                code.extend([
                    W::LocalGet(0),
                    W::StructNew(instance(LineAdapterSubscription, linker)),
                    W::Call(downstream(linker, "onSubscribe", SUBSCRIBE)?),
                ]);
                Vec::new()
            }
            Self::Next => {
                nonnull(1, linker, &mut code);
                flags(class, 0, TERMINATED, &mut code);
                early_return(&mut code);
                code.extend(get(class, 0, INPUT));
                code.extend([
                    W::LocalGet(1),
                    W::Call(queue(linker, "addAll", "(Ljava/util/Collection;)Z")?),
                    W::Drop,
                ]);
                code.extend(get(class, 0, REQUESTED));
                code.extend([W::I64Eqz, W::I32Eqz, W::If(BlockType::Empty)]);
                decrement(class, REQUESTED, &mut code);
                code.push(W::End);
                call_drain(0, linker, &mut code)?;
                Vec::new()
            }
            Self::End(failed) => end(class, failed, linker, &mut code)?,
            Self::Request => request(class, linker, &mut code)?,
            Self::Cancel => {
                let adapter = instance(LineAdapter, linker);
                code.extend(get(class, 0, 0));
                code.push(W::LocalSet(1));
                flags(adapter, 1, TERMINATED, &mut code);
                early_return(&mut code);
                stop(adapter, 1, &mut code);
                cancel(adapter, 1, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::Drain => drain(class, linker, &mut code)?,
            Self::Scan => decode::scan(class, linker, &mut code)?,
            Self::Pattern => decode::prefix_table(linker, &mut code)?,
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
    let separator = if handler { 2 } else { 3 };
    if explicit && !handler {
        validate_separator(separator, linker, code)?;
    }
    nonnull(0, linker, code);
    if explicit {
        nonnull(1, linker, code);
        if handler {
            validate_separator(separator, linker, code)?;
        } else {
            nonnull(2, linker, code);
        }
    }
    let option = |local| {
        if explicit {
            W::LocalGet(local)
        } else {
            W::RefNull(NULL_REF)
        }
    };
    if handler {
        code.extend([
            W::LocalGet(0),
            option(1),
            option(separator),
            W::StructNew(instance(LineAdapterHandler, linker)),
        ]);
        return Ok(Vec::new());
    }
    create(
        [W::LocalGet(0)],
        [option(1)],
        [option(separator)],
        explicit.then_some(2),
        if explicit { 4 } else { 1 },
        linker,
        code,
    )?;
    Ok(vec![PAYLOAD; 2])
}

fn validate_separator<R: Read + Seek>(
    separator: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let empty = virtual_call(linker, Builtin::String.name(), "isEmpty", "()Z", false)?;
    code.extend([
        W::LocalGet(separator),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(separator),
        W::Call(empty),
        W::If(BlockType::Empty),
    ]);
    let illegal = linker.exception(Builtin::IllegalArgumentException);
    let message = concat::word("empty line separator", linker);
    exceptions::throw_new_with_message(illegal, W::Call(message), code);
    code.extend([W::End, W::End]);
    Ok(())
}

fn create<R: Read + Seek>(
    subscriber: impl IntoIterator<Item = W<'static>>,
    finisher: impl IntoIterator<Item = W<'static>>,
    separator: impl IntoIterator<Item = W<'static>>,
    charset: Option<u32>,
    pattern: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let bytes = linker.classes.load("[B")?;
    let charset_class = linker.builtin_instance(Builtin::Document(documents::Class::Charset));
    let prefixes = internal("separatorPrefixes", PATTERN, linker)?;
    code.push(W::StructNewDefault(future(linker)));
    code.extend(subscriber);
    code.extend(finisher);
    code.extend(separator);
    code.extend([
        W::LocalTee(pattern),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    code.extend(get(string, pattern, 0));
    code.extend([
        W::End,
        W::LocalTee(pattern),
        W::LocalGet(pattern),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(pattern),
        W::Call(prefixes),
        W::End,
    ]);
    if let Some(charset) = charset {
        code.extend(get(charset_class, charset, 0));
        code.extend([
            cast(string),
            W::StructGet {
                struct_type_index: string,
                field_index: 0,
            },
            cast(chars),
        ]);
    } else {
        code.push(W::RefNull(HeapType::Concrete(chars)));
    }
    code.push(W::Call(linker.import(Import::TextDecoderNew)));
    construct(
        Builtin::Collections(collections::Class::ArrayDeque),
        pattern + 1,
        linker,
        code,
    )?;
    code.extend([
        W::I32Const(CHUNK_SIZE),
        W::ArrayNewDefault(bytes),
        W::RefNull(NULL_REF),
    ]);
    construct(Builtin::StringBuilder, pattern + 1, linker, code)?;
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I64Const(0),
        W::I64Const(0),
        W::I32Const(0),
        W::I32Const(-1),
        W::I32Const(0),
        W::StructNew(instance(LineAdapter, linker)),
    ]);
    Ok(())
}

fn end<R: Read + Seek>(
    class: u32,
    failed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if failed {
        nonnull(1, linker, code);
        flags(class, 0, TERMINATED, code);
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        set(class, 0, FAILURE, W::LocalGet(1), code);
        call_drain(0, linker, code)?;
        code.push(W::End);
        finish(class, W::LocalGet(1), true, linker, code)?;
        return Ok(Vec::new());
    }

    flags(class, 0, INPUT_ENDED, code);
    early_return(code);
    mark(class, 0, INPUT_ENDED, 0, code);
    call_drain(0, linker, code)?;
    // OpenJDK runs the finisher after signaling upstream completion, including
    // when the consumer must request another line to drain its final batch.
    let apply = virtual_call(
        linker,
        "java/util/function/Function",
        "apply",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        true,
    )?;
    code.extend(get(class, 0, STAGE));
    code.extend(get(class, 0, FINISHER_REF));
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(1),
    ]);
    code.extend(get(class, 0, SUBSCRIBER_REF));
    code.extend([
        W::Call(apply),
        W::End,
        W::Call(complete(false, linker)?),
        W::Drop,
    ]);
    Ok(vec![PAYLOAD])
}

fn request<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OWNER: u32 = 2;
    const TOTAL: u32 = 3;
    const MESSAGE: u32 = 4;
    let adapter = instance(LineAdapter, linker);
    code.extend(get(class, 0, 0));
    code.push(W::LocalSet(OWNER));
    flags(adapter, OWNER, TERMINATED, code);
    early_return(code);
    code.extend([
        W::LocalGet(1),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
    ]);
    super::decorators::number_message(
        "non-positive subscription request: ",
        [W::LocalGet(1)],
        linker,
        code,
    )?;
    code.push(W::LocalSet(MESSAGE));
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalArgumentException),
        W::RefNull(NULL_REF),
        W::LocalGet(MESSAGE),
        false,
    ));
    code.extend([W::Throw(TAG), W::End]);
    code.extend([W::LocalGet(OWNER), cast(adapter)]);
    code.extend(get(adapter, OWNER, DEMAND));
    code.extend([
        W::LocalGet(1),
        W::I64Add,
        W::LocalSet(TOTAL),
        W::I64Const(i64::MAX),
        W::LocalGet(TOTAL),
        W::LocalGet(TOTAL),
        W::I64Const(0),
        W::I64LtS,
        W::Select,
        put(adapter, DEMAND),
    ]);
    call_drain(OWNER, linker, code)?;
    Ok(vec![PAYLOAD, ValType::I64, PAYLOAD])
}

fn drain<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITEM: u32 = 1;
    const AMOUNT: u32 = 2;
    let scan = internal("nextLine", SCAN, linker)?;
    let on_next = downstream(linker, "onNext", NEXT)?;
    let on_complete = downstream(linker, "onComplete", COMPLETE)?;
    flags(class, 0, DRAINING | TERMINATED, code);
    early_return(code);
    mark(class, 0, DRAINING, 0, code);
    exceptions::open_catch(code);
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    flags(class, 0, TERMINATED, code);
    code.push(W::BrIf(1));
    code.extend(get(class, 0, FAILURE));
    code.extend([
        W::LocalTee(ITEM),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    stop(class, 0, code);
    report_error(class, ITEM, linker, code)?;
    code.extend([W::Br(2), W::End]);

    code.extend(get(class, 0, LINE));
    code.extend([
        W::LocalTee(ITEM),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(scan),
        W::LocalSet(ITEM),
    ]);
    set(class, 0, LINE, W::LocalGet(ITEM), code);
    code.extend([
        W::End,
        W::LocalGet(ITEM),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    flags(class, 0, INPUT_ENDED, code);
    code.push(W::If(BlockType::Empty));
    stop(class, 0, code);
    code.extend(get(class, 0, SUBSCRIBER_REF));
    code.extend([W::Call(on_complete), W::Br(3), W::End]);
    code.extend(get(class, 0, DEMAND));
    code.extend([W::LocalTee(AMOUNT), W::I64Eqz]);
    code.extend(get(class, 0, REQUESTED));
    code.extend([W::I64Eqz, W::I32Eqz, W::I32Or, W::BrIf(2)]);
    set(class, 0, REQUESTED, W::LocalGet(AMOUNT), code);
    code.extend(get(class, 0, UPSTREAM));
    code.extend([
        W::LocalGet(AMOUNT),
        W::Call(upstream(linker, "request", REQUEST)?),
        W::Br(1),
        W::End,
    ]);

    code.extend(get(class, 0, DEMAND));
    code.extend([W::I64Eqz, W::BrIf(1)]);
    decrement(class, DEMAND, code);
    set(class, 0, LINE, W::RefNull(NULL_REF), code);
    code.extend(get(class, 0, SUBSCRIBER_REF));
    code.extend([
        W::LocalGet(ITEM),
        W::Call(on_next),
        W::Br(0),
        W::End,
        W::End,
    ]);
    mark(class, 0, 0, DRAINING, code);
    code.push(W::Return);
    exceptions::close_catch(code);
    code.push(W::LocalSet(ITEM));
    flags(class, 0, TERMINATED, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(ITEM),
        W::Throw(TAG),
        W::End,
    ]);
    stop(class, 0, code);
    report_error(class, ITEM, linker, code)?;
    cancel(class, 0, linker, code)?;
    Ok(vec![PAYLOAD, ValType::I64])
}

fn report_error<R: Read + Seek>(
    class: u32,
    failure: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend(get(class, 0, SUBSCRIBER_REF));
    code.extend([
        W::LocalGet(failure),
        W::Call(downstream(linker, "onError", ERROR)?),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    finish(class, W::LocalGet(failure), true, linker, code)?;
    code.extend([W::Throw(TAG), W::End]);
    finish(class, W::LocalGet(failure), true, linker, code)?;
    Ok(())
}

fn stop(class: u32, owner: u32, code: &mut Vec<W<'static>>) {
    mark(class, owner, TERMINATED, DRAINING, code);
    for field in [INPUT, LINE, PARTIAL] {
        set(class, owner, field, W::RefNull(NULL_REF), code);
    }
}

fn cancel<R: Read + Seek>(
    class: u32,
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(class, owner, UPSTREAM));
    code.push(W::Call(upstream(linker, "cancel", COMPLETE)?));
    Ok(())
}

fn call_drain<R: Read + Seek>(
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(owner),
        W::Call(internal("drain", DRAIN, linker)?),
    ]);
    Ok(())
}

fn internal<R: Read + Seek>(name: &str, descriptor: &str, linker: &mut Linker<R>) -> Result<u32> {
    let class = instance(LineAdapter, linker);
    linker.call(
        class,
        &MethodRef {
            class: LineAdapter.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}

fn construct<R: Read + Seek>(
    builtin: Builtin,
    temporary: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(builtin);
    let constructor = linker
        .construct(
            class,
            &MethodRef {
                class: builtin.name().into(),
                name: "<init>".into(),
                descriptor: COMPLETE.into(),
            },
            class,
            class,
        )?
        .expect("builtin constructor");
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(temporary),
        W::Call(constructor),
        W::LocalGet(temporary),
    ]);
    Ok(())
}

fn finish<R: Read + Seek>(
    class: u32,
    value: W<'static>,
    failed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(class, 0, STAGE));
    code.extend([value, W::Call(complete(failed, linker)?), W::Drop]);
    Ok(())
}

fn queue<R: Read + Seek>(linker: &mut Linker<R>, name: &str, descriptor: &str) -> Result<u32> {
    virtual_call(
        linker,
        collections::Class::ArrayDeque.name(),
        name,
        descriptor,
        false,
    )
}

fn upstream<R: Read + Seek>(linker: &mut Linker<R>, name: &str, descriptor: &str) -> Result<u32> {
    virtual_call(linker, FlowSubscription.name(), name, descriptor, true)
}

fn early_return(code: &mut Vec<W<'static>>) {
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
}

fn flags(class: u32, owner: u32, mask: i32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, owner, FLAGS));
    code.extend([W::I32Const(mask), W::I32And, W::I32Eqz, W::I32Eqz]);
}

fn mark(class: u32, owner: u32, set: i32, clear: i32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(owner), cast(class)]);
    code.extend(get(class, owner, FLAGS));
    code.extend([
        W::I32Const(!clear),
        W::I32And,
        W::I32Const(set),
        W::I32Or,
        put(class, FLAGS),
    ]);
}

fn decrement(class: u32, field: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(get(class, 0, field));
    code.extend([W::I64Const(1), W::I64Sub, put(class, field)]);
}

fn set(class: u32, owner: u32, field: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(owner), cast(class), value, put(class, field)]);
}

fn put(class: u32, field: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: field,
    }
}
