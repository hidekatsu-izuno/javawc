//! Java futures and time units used by the archive runtime.

pub(super) mod stages;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{ABSTRACT, ENUM, FINAL, INTERFACE, PUBLIC, STATIC},
    wasm::archive_runtime::{self as abi, Import, future::*},
};

use super::{
    Body, Signature, Value, crypto, enums,
    exceptions::{self, Builtin, CAUSE_FIELD, PAYLOAD, TAG},
    http,
    link::{Linker, NULL_REF},
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Future,
    Stage,
    Completable,
    HttpFuture,
    HandledHttpFuture,
    Listener,
    TimeUnit,
}

use Class::*;

impl Class {
    pub const ALL: &'static [Self] = &[
        Future,
        Stage,
        Completable,
        HttpFuture,
        HandledHttpFuture,
        Listener,
        TimeUnit,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Future => "java/util/concurrent/Future",
            Stage => "java/util/concurrent/CompletionStage",
            Completable => "java/util/concurrent/CompletableFuture",
            HttpFuture => "javawc/internal/ArchiveHttpFuture",
            HandledHttpFuture => "javawc/internal/HandledHttpFuture",
            Listener => "javawc/internal/FutureListener",
            TimeUnit => "java/util/concurrent/TimeUnit",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            HttpFuture | HandledHttpFuture => Builtin::Concurrent(Completable),
            TimeUnit => Builtin::Enum,
            _ => Builtin::Object,
        }
    }

    pub fn interfaces(self) -> &'static [Builtin] {
        match self {
            Completable => &[Builtin::Concurrent(Future), Builtin::Concurrent(Stage)],
            _ => &[],
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Future | Stage => PUBLIC | ABSTRACT | INTERFACE,
            Completable => PUBLIC,
            HttpFuture | HandledHttpFuture | Listener => FINAL,
            TimeUnit => PUBLIC | FINAL | ENUM,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Completable => &[ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD],
            HttpFuture => &[ValType::Ref(RefType::EXTERNREF), PAYLOAD, PAYLOAD, PAYLOAD],
            HandledHttpFuture => &[PAYLOAD],
            Listener => &[PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32],
            _ => &[],
        }
    }
}

const TASK: u32 = 5;
const REQUEST: u32 = 6;
const RESPONSE: u32 = 7;
const BYTE_ARRAY: u32 = 8;
const EXTERN_HEAP: HeapType = HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::Extern,
};

const COMPLETABLE: &str = "()Ljava/util/concurrent/CompletableFuture;";
const OBJECT: &str = "()Ljava/lang/Object;";
const STAGE_FUNCTION: &str =
    "(Ljava/util/function/Function;)Ljava/util/concurrent/CompletionStage;";
const FUTURE_FUNCTION: &str =
    "(Ljava/util/function/Function;)Ljava/util/concurrent/CompletableFuture;";
const STAGE_CONSUMER: &str =
    "(Ljava/util/function/Consumer;)Ljava/util/concurrent/CompletionStage;";
const FUTURE_CONSUMER: &str =
    "(Ljava/util/function/Consumer;)Ljava/util/concurrent/CompletableFuture;";
const STAGE_RUNNABLE: &str = "(Ljava/lang/Runnable;)Ljava/util/concurrent/CompletionStage;";
const FUTURE_RUNNABLE: &str = "(Ljava/lang/Runnable;)Ljava/util/concurrent/CompletableFuture;";
const STAGE_BI_FUNCTION: &str =
    "(Ljava/util/function/BiFunction;)Ljava/util/concurrent/CompletionStage;";
const FUTURE_BI_FUNCTION: &str =
    "(Ljava/util/function/BiFunction;)Ljava/util/concurrent/CompletableFuture;";
const STAGE_BI_CONSUMER: &str =
    "(Ljava/util/function/BiConsumer;)Ljava/util/concurrent/CompletionStage;";
const FUTURE_BI_CONSUMER: &str =
    "(Ljava/util/function/BiConsumer;)Ljava/util/concurrent/CompletableFuture;";
pub(super) const TIME_UNITS: [&str; 7] = [
    "NANOSECONDS",
    "MICROSECONDS",
    "MILLISECONDS",
    "SECONDS",
    "MINUTES",
    "HOURS",
    "DAYS",
];
const NANOS: [i64; TIME_UNITS.len()] = [
    1,
    1_000,
    1_000_000,
    1_000_000_000,
    60_000_000_000,
    3_600_000_000_000,
    86_400_000_000_000,
];

#[derive(Clone, Copy)]
enum Operation {
    Constructor,
    Completed(bool),
    Complete(bool),
    Cancel,
    Done,
    Exceptional,
    Cancelled,
    Get,
    GetTimed,
    Join,
    GetNow,
    Identity,
    Stage(i32),
    ToNanos,
    UnitValues,
    UnitValueOf,
}

use Operation as Op;

pub(super) struct Method {
    pub flags: u16,
    operation: Operation,
}

impl Method {
    runtime_methods! {
        class, _name, _descriptor => Op;
            (Completable, "<init>", "()V") => Op::Constructor,
            (Completable, "completedFuture", "(Ljava/lang/Object;)Ljava/util/concurrent/CompletableFuture;") => Op::Completed(false),
            (Completable, "failedFuture", "(Ljava/lang/Throwable;)Ljava/util/concurrent/CompletableFuture;") => Op::Completed(true),
            (Completable, "complete", "(Ljava/lang/Object;)Z") => Op::Complete(false),
            (Completable, "completeExceptionally", "(Ljava/lang/Throwable;)Z") => Op::Complete(true),
            (Future | Completable, "cancel", "(Z)Z") => Op::Cancel,
            (Future | Completable, "isDone", "()Z") => Op::Done,
            (Future | Completable, "isCancelled", "()Z") => Op::Cancelled,
            (Completable, "isCompletedExceptionally", "()Z") => Op::Exceptional,
            (Future | Completable, "get", OBJECT) => Op::Get,
            (Future | Completable, "get", "(JLjava/util/concurrent/TimeUnit;)Ljava/lang/Object;") => Op::GetTimed,
            (Completable, "join", OBJECT) => Op::Join,
            (Completable, "getNow", "(Ljava/lang/Object;)Ljava/lang/Object;") => Op::GetNow,
            (Stage | Completable, "toCompletableFuture", COMPLETABLE) => Op::Identity,
            (Stage | Completable, "thenApply", STAGE_FUNCTION) => Op::Stage(APPLY),
            (Completable, "thenApply", FUTURE_FUNCTION) => Op::Stage(APPLY),
            (Stage | Completable, "thenAccept", STAGE_CONSUMER) => Op::Stage(ACCEPT),
            (Completable, "thenAccept", FUTURE_CONSUMER) => Op::Stage(ACCEPT),
            (Stage | Completable, "thenRun", STAGE_RUNNABLE) => Op::Stage(RUN),
            (Completable, "thenRun", FUTURE_RUNNABLE) => Op::Stage(RUN),
            (Stage | Completable, "thenCompose", STAGE_FUNCTION) => Op::Stage(COMPOSE),
            (Completable, "thenCompose", FUTURE_FUNCTION) => Op::Stage(COMPOSE),
            (Stage | Completable, "exceptionally", STAGE_FUNCTION) => Op::Stage(RECOVER),
            (Completable, "exceptionally", FUTURE_FUNCTION) => Op::Stage(RECOVER),
            (Stage | Completable, "exceptionallyCompose", STAGE_FUNCTION) => Op::Stage(RECOVER_COMPOSE),
            (Completable, "exceptionallyCompose", FUTURE_FUNCTION) => Op::Stage(RECOVER_COMPOSE),
            (Stage | Completable, "handle", STAGE_BI_FUNCTION) => Op::Stage(HANDLE),
            (Completable, "handle", FUTURE_BI_FUNCTION) => Op::Stage(HANDLE),
            (Stage | Completable, "whenComplete", STAGE_BI_CONSUMER) => Op::Stage(OBSERVE),
            (Completable, "whenComplete", FUTURE_BI_CONSUMER) => Op::Stage(OBSERVE),
            (TimeUnit, "toNanos", "(J)J") => Op::ToNanos,
            (TimeUnit, "values", "()[Ljava/util/concurrent/TimeUnit;") => Op::UnitValues,
            (TimeUnit, "valueOf", "(Ljava/lang/String;)Ljava/util/concurrent/TimeUnit;") => Op::UnitValueOf,
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        let operation = Self::operation(class, name, descriptor)?;
        let flags = if matches!(class, Future | Stage) {
            PUBLIC | ABSTRACT
        } else if matches!(
            operation,
            Op::Completed(_) | Op::UnitValues | Op::UnitValueOf
        ) {
            PUBLIC | STATIC
        } else {
            PUBLIC
        };
        Some(Self { flags, operation })
    }

    pub fn since(&self) -> u16 {
        match self.operation {
            Op::Completed(true) => 9,
            Op::Stage(RECOVER_COMPOSE) => 12,
            _ => 8,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        if self.flags & ABSTRACT != 0 {
            code.extend([W::Unreachable, W::End]);
            return Ok(Body::new([], code));
        }
        match self.operation {
            Op::Constructor => {}
            Op::Identity => code.push(W::LocalGet(0)),
            Op::UnitValues => enums::values(Builtin::Concurrent(TimeUnit), linker, &mut code)?,
            Op::UnitValueOf => enums::value_of(Builtin::Concurrent(TimeUnit), linker, &mut code),
            Op::ToNanos => {
                nanos(class, 0, 1, 2, &mut code);
                locals.extend([ValType::I32, ValType::I64]);
            }
            Op::Completed(failure) => {
                initial_state(failure, 0, linker, &mut code);
                code.push(W::LocalGet(0));
                empty_links(&mut code);
                code.push(W::StructNew(
                    linker.builtin_instance(Builtin::Concurrent(Completable)),
                ));
            }
            Op::Stage(kind) => {
                nonnull(1, linker, &mut code);
                stages::attach(kind, linker, &mut code);
                locals.push(PAYLOAD);
            }
            Op::Complete(_) | Op::Cancel => self.complete(class, linker, &mut code),
            Op::Done | Op::Cancelled | Op::Exceptional => {
                poll(W::I64Const(0), linker, &mut code);
                code.extend(get(class, STATE, 0));
                match self.operation {
                    Op::Done => code.extend([W::I32Const(PENDING), W::I32Ne]),
                    Op::Cancelled => code.extend([W::I32Const(CANCELLED), W::I32Eq]),
                    _ => code.extend([W::I32Const(FAILURE), W::I32GeU]),
                }
            }
            Op::Get | Op::GetTimed | Op::Join | Op::GetNow => {
                let scratch = match self.operation {
                    Op::GetTimed => {
                        nonnull(2, linker, &mut code);
                        let unit = linker.classes.load_builtin(Builtin::Concurrent(TimeUnit));
                        code.extend([W::LocalGet(0), cast(class)]);
                        nanos(unit, 2, 1, 3, &mut code);
                        // Negative Java timeouts are immediate. -1 on the ABI means wait forever.
                        code.extend([
                            W::LocalTee(4),
                            W::I64Const(0),
                            W::LocalGet(4),
                            W::I64Const(0),
                            W::I64GtS,
                            W::Select,
                            W::Call(drive(linker)),
                        ]);
                        locals.extend([ValType::I32, ValType::I64]);
                        5
                    }
                    Op::GetNow => {
                        poll(W::I64Const(0), linker, &mut code);
                        2
                    }
                    _ => {
                        poll(W::I64Const(-1), linker, &mut code);
                        1
                    }
                };
                self.report(class, scratch, linker, &mut code)?;
                locals.push(PAYLOAD);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }

    fn complete<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        let failure = matches!(self.operation, Op::Complete(true));
        let cancel = matches!(self.operation, Op::Cancel);
        if failure {
            nonnull(1, linker, code);
        }
        poll(W::I64Const(0), linker, code);
        code.extend(get(class, STATE, 0));
        code.extend([W::I32Const(PENDING), W::I32Ne, W::If(BlockType::Empty)]);
        if cancel {
            code.extend(get(class, STATE, 0));
            code.extend([W::I32Const(CANCELLED), W::I32Eq]);
        } else {
            code.push(W::I32Const(0));
        }
        code.extend([W::Return, W::End]);

        let http = linker.classes.load_builtin(Builtin::Concurrent(HttpFuture));
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(http)),
            W::If(BlockType::Empty),
        ]);
        unwatch_http(class, http, linker, code);
        code.extend(get(http, TASK, 0));
        code.push(if cancel {
            W::LocalGet(1)
        } else {
            W::I32Const(0)
        });
        code.push(W::Call(linker.import(Import::ReleaseHttp)));
        clear_http(http, code);
        code.push(W::End);
        code.extend([W::LocalGet(0), cast(class)]);
        if cancel {
            code.push(W::I32Const(CANCELLED));
        } else {
            completion_state(failure, 1, linker, code);
        }
        code.extend([set(class, STATE), W::LocalGet(0), cast(class)]);
        if cancel {
            code.push(W::StructNewDefault(
                linker.exception(Builtin::CancellationException),
            ));
        } else {
            code.push(W::LocalGet(1));
        }
        code.push(set(class, OUTCOME));
        let handled = linker
            .classes
            .load_builtin(Builtin::Concurrent(HandledHttpFuture));
        let publisher = linker
            .classes
            .load_builtin(Builtin::Http(http::Class::ResponsePublisher));
        let slot = abi::http_layout::HANDLED_PUBLISHER;
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(handled)),
            W::If(BlockType::Empty),
        ]);
        if cancel {
            code.extend(get(handled, slot, 0));
            code.extend([
                W::RefIsNull,
                W::I32Eqz,
                W::LocalGet(1),
                W::I32And,
                W::If(BlockType::Empty),
            ]);
            code.extend(get(handled, slot, 0));
            code.extend([
                cast(publisher),
                W::StructGet {
                    struct_type_index: publisher,
                    field_index: 0,
                },
                W::Call(linker.import(Import::AbortHttpResponse)),
                W::End,
            ]);
        }
        code.extend([
            W::LocalGet(0),
            cast(handled),
            W::RefNull(NULL_REF),
            set(handled, slot),
            W::End,
        ]);
        if cancel {
            code.extend([
                W::LocalGet(1),
                W::If(BlockType::Empty),
                W::LocalGet(0),
                cast(class),
                W::Call(linker.import(Import::FutureCancelSource)),
                W::End,
            ]);
        }
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::Call(linker.import(Import::FutureNotify)),
            W::I32Const(1),
        ]);
    }

    fn report<R: Read + Seek>(
        self,
        class: u32,
        scratch: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        code.extend(get(class, STATE, 0));
        code.extend([W::I32Const(PENDING), W::I32Eq, W::If(BlockType::Empty)]);
        if matches!(self.operation, Op::GetNow) {
            code.extend([W::LocalGet(1), W::Return]);
        } else {
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::TimeoutException),
            ));
        }
        code.push(W::End);
        code.extend(get(class, OUTCOME, 0));
        code.push(W::LocalSet(scratch));
        code.extend(get(class, STATE, 0));
        code.extend([
            W::I32Const(SUCCESS),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(scratch),
            W::Return,
            W::End,
        ]);
        code.extend(get(class, STATE, 0));
        code.extend([
            W::I32Const(CANCELLED),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(scratch),
            W::Throw(TAG),
            W::End,
        ]);

        let join = matches!(self.operation, Op::Join | Op::GetNow);
        let completion = linker.exception(Builtin::CompletionException);
        code.extend([
            W::LocalGet(scratch),
            W::RefTestNonNull(HeapType::Concrete(completion)),
            W::If(BlockType::Empty),
        ]);
        if join {
            code.extend([W::LocalGet(scratch), W::Throw(TAG)]);
        } else {
            let throwable = linker.classes.load_builtin(Builtin::Throwable);
            code.extend(get(throwable, CAUSE_FIELD, scratch));
            code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
            code.extend(get(throwable, CAUSE_FIELD, scratch));
            code.extend([W::LocalSet(scratch), W::End]);
        }
        let wrapper = if join {
            completion
        } else {
            linker.exception(Builtin::ExecutionException)
        };
        code.push(W::End);
        exceptions::wrap_cause(wrapper, scratch, linker, code)?;
        code.push(W::Throw(TAG));
        Ok(())
    }
}

pub(super) fn refresh<R: Read + Seek>(linker: &mut Linker<R>) -> Result<(Signature, Body)> {
    const RESULT: u32 = 2;
    const STATUS: u32 = 3;
    let future = linker
        .classes
        .load_builtin(Builtin::Concurrent(Completable));
    let http = linker.classes.load_builtin(Builtin::Concurrent(HttpFuture));
    let request = linker
        .classes
        .load_builtin(Builtin::Http(http::Class::RequestImpl));
    let response = linker
        .classes
        .load_builtin(Builtin::Http(http::Class::ResponseImpl));
    let bytes = linker.classes.load("[B")?;
    let mut code = Vec::new();
    code.extend(get(future, STATE, 0));
    code.extend([
        W::I32Const(PENDING),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(http)),
        W::If(BlockType::Empty),
    ]);
    code.extend(get(http, TASK, 0));
    for (slot, kind) in [
        (REQUEST, request),
        (RESPONSE, response),
        (BYTE_ARRAY, bytes),
    ] {
        code.extend(get(http, slot, 0));
        code.push(cast(kind));
    }
    let wait = linker.import(Import::PollHttp);
    code.extend([
        W::LocalGet(1),
        W::Call(wait),
        W::LocalSet(RESULT),
        W::LocalTee(STATUS),
        W::I32Const(abi::HTTP_PENDING),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    unwatch_http(future, http, linker, &mut code);
    clear_http(http, &mut code);
    code.extend([
        W::LocalGet(0),
        cast(future),
        W::LocalGet(STATUS),
        W::I32Eqz,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(SUCCESS),
        W::Else,
        W::I32Const(FAILURE),
        W::End,
        set(future, STATE),
        W::LocalGet(0),
        cast(future),
    ]);
    code.extend([
        W::LocalGet(STATUS),
        W::I32Eqz,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(RESULT),
        W::Else,
    ]);
    for (status, exception) in [
        (
            abi::HTTP_TLS_FAILURE,
            Builtin::Crypto(crypto::Class::HandshakeException),
        ),
        (abi::HTTP_TIMEOUT, Builtin::Http(http::Class::Timeout)),
        (
            abi::HTTP_CONNECT_TIMEOUT,
            Builtin::Http(http::Class::ConnectTimeout),
        ),
    ] {
        code.extend([
            W::LocalGet(STATUS),
            W::I32Const(status),
            W::I32Eq,
            W::If(BlockType::Result(PAYLOAD)),
            W::StructNewDefault(linker.exception(exception)),
            W::Else,
        ]);
    }
    code.extend([
        W::LocalGet(STATUS),
        W::I32Const(abi::HTTP_UPLOAD_FAILURE),
        W::I32Eq,
        W::LocalGet(STATUS),
        W::I32Const(abi::HTTP_TLS_CALLBACK_FAILURE),
        W::I32Eq,
        W::I32Or,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    code.extend([W::LocalGet(RESULT), W::Else]);
    code.extend([
        W::StructNewDefault(linker.exception(Builtin::IOException)),
        W::End,
        W::End,
        W::End,
        W::End,
        W::End,
        set(future, OUTCOME),
        W::LocalGet(0),
        cast(future),
        W::Call(linker.import(Import::FutureNotify)),
        W::Else,
    ]);
    code.extend([
        W::RefNull(EXTERN_HEAP),
        W::RefNull(HeapType::Concrete(request)),
        W::RefNull(HeapType::Concrete(response)),
        W::RefNull(HeapType::Concrete(bytes)),
        W::LocalGet(1),
        W::Call(wait),
        W::Drop,
        W::Drop,
        W::End,
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(future), Value::Long],
            result: None,
        },
        Body::new([PAYLOAD, ValType::I32], code),
    ))
}

fn poll<R: Read + Seek>(wait: W<'static>, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let future = linker
        .classes
        .load_builtin(Builtin::Concurrent(Completable));
    code.extend([W::LocalGet(0), cast(future), wait, W::Call(drive(linker))]);
}

pub(super) fn drive<R: Read + Seek>(linker: &mut Linker<R>) -> u32 {
    linker.future_refresh();
    linker.future_support(stages::Support::Watch);
    linker.import(Import::FutureDrive)
}

pub(super) fn empty_links(code: &mut Vec<W<'static>>) {
    code.extend((0..3).map(|_| W::RefNull(NULL_REF)));
}

fn initial_state<R: Read + Seek>(
    failure: bool,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if failure {
        nonnull(local, linker, code);
    }
    completion_state(failure, local, linker, code);
}

fn completion_state<R: Read + Seek>(
    failure: bool,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if failure {
        let cancelled = linker.classes.load_builtin(Builtin::CancellationException);
        code.extend([
            W::I32Const(CANCELLED),
            W::I32Const(FAILURE),
            W::LocalGet(local),
            W::RefTestNonNull(HeapType::Concrete(cancelled)),
            W::Select,
        ]);
    } else {
        code.push(W::I32Const(SUCCESS));
    }
}

fn nanos(class: u32, receiver: u32, value: u32, ordinal: u32, code: &mut Vec<W<'static>>) {
    let factor = ordinal + 1;
    code.extend(get(class, 1, receiver));
    code.push(W::LocalSet(ordinal));
    for (index, nanos) in NANOS.iter().enumerate().take(NANOS.len() - 1) {
        code.extend([
            W::LocalGet(ordinal),
            W::I32Const(index as i32),
            W::I32Eq,
            W::If(BlockType::Result(ValType::I64)),
            W::I64Const(*nanos),
            W::Else,
        ]);
    }
    code.push(W::I64Const(NANOS[NANOS.len() - 1]));
    code.extend((1..NANOS.len()).map(|_| W::End));
    code.push(W::LocalSet(factor));
    for (bound, beyond) in [(i64::MAX, W::I64GtS), (i64::MIN, W::I64LtS)] {
        code.extend([
            W::LocalGet(value),
            W::I64Const(bound),
            W::LocalGet(factor),
            W::I64DivS,
            beyond,
            W::If(BlockType::Result(ValType::I64)),
            W::I64Const(bound),
            W::Else,
        ]);
    }
    code.extend([
        W::LocalGet(value),
        W::LocalGet(factor),
        W::I64Mul,
        W::End,
        W::End,
    ]);
}

fn clear_http(class: u32, code: &mut Vec<W<'static>>) {
    for (field, heap) in [
        (TASK, EXTERN_HEAP),
        (REQUEST, NULL_REF),
        (RESPONSE, NULL_REF),
        (BYTE_ARRAY, NULL_REF),
    ] {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::RefNull(heap),
            set(class, field),
        ]);
    }
}

fn unwatch_http<R: Read + Seek>(
    future: u32,
    http: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(0), cast(future)]);
    code.extend(get(http, TASK, 0));
    code.extend([W::I32Const(0), W::Call(linker.import(Import::FutureWatch))]);
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn get(class: u32, field_index: u32, local: u32) -> [W<'static>; 3] {
    [
        W::LocalGet(local),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]
}

fn set(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}

fn nonnull<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(local));
    exceptions::check_nonnull(code, local, linker.exception(Builtin::NullPointerException));
    code.push(W::Drop);
}
