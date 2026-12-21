//! Socket group lifecycle and ownership of Java completion executors.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, MethodRef, PUBLIC, STATIC},
    wasm::bytecode::{
        Body, collections,
        concat::word,
        concurrent,
        documents::cast,
        exceptions::{self, Builtin, PAYLOAD, TAG},
        instant::static_call,
        link::{Linker, NULL_REF},
        sam,
    },
};

use super::{ChannelKind, Class, Import, Kind, builtin, fail_if, field, virtual_call};

const GROUP: Builtin = builtin(Kind::AsyncGroup);
const NATIVE: Builtin = builtin(Kind::NativeAsyncGroup);
const EXECUTOR_SERVICE: Builtin = Builtin::Concurrent(concurrent::Class::ExecutorService);
const EXECUTORS: Builtin = Builtin::Concurrent(concurrent::Class::Executors);
const LATCH_TYPE: Builtin = Builtin::Concurrent(concurrent::Class::CountDownLatch);
const ARRAY_LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);
const CHANNEL: Builtin = super::super::super::builtin(ChannelKind::Channel);
const MEMBERS: u32 = 1;
const EXECUTOR: u32 = 2;
const LATCH: u32 = 3;
const SHUTDOWN: u32 = 4;
const IN_FLIGHT: u32 = 5;
const FINISHING: u32 = 6;
const WITH_POOL: &str =
    "(Ljava/util/concurrent/ExecutorService;)Ljava/nio/channels/AsynchronousChannelGroup;";
const WITH_CACHED: &str =
    "(Ljava/util/concurrent/ExecutorService;I)Ljava/nio/channels/AsynchronousChannelGroup;";
const WITH_FIXED: &str =
    "(ILjava/util/concurrent/ThreadFactory;)Ljava/nio/channels/AsynchronousChannelGroup;";
const NEW_FIXED: &str =
    "(ILjava/util/concurrent/ThreadFactory;)Ljava/util/concurrent/ExecutorService;";
const AWAIT: &str = "(JLjava/util/concurrent/TimeUnit;)Z";
const DETACH: &str = "(Ljava/nio/channels/Channel;)V";

pub(in crate::wasm::bytecode::filesystem::path::channel::socket) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Open { fixed: bool, arity: u32 },
    IsShutdown,
    IsTerminated,
    Shutdown(bool),
    Await,
    Detach,
    Finish,
    TryTerminate,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(ChannelKind::Socket(Kind::AsyncGroup)), "withThreadPool", WITH_POOL) => Self::Open { fixed: false, arity: 1 },
        (Class::Channel(ChannelKind::Socket(Kind::AsyncGroup)), "withCachedThreadPool", WITH_CACHED) => Self::Open { fixed: false, arity: 2 },
        (Class::Channel(ChannelKind::Socket(Kind::AsyncGroup)), "withFixedThreadPool", WITH_FIXED) => Self::Open { fixed: true, arity: 2 },
        (Class::Channel(ChannelKind::Socket(Kind::AsyncGroup)), "shutdown" | "shutdownNow", "()V") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncGroup)), "isShutdown" | "isTerminated", "()Z") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncGroup)), "awaitTermination", AWAIT) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncGroup)), "shutdown" | "shutdownNow", "()V") => Self::Shutdown(name == "shutdownNow"),
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncGroup)), "isShutdown", "()Z") => Self::IsShutdown,
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncGroup)), "isTerminated", "()Z") => Self::IsTerminated,
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncGroup)), "awaitTermination", AWAIT) => Self::Await,
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncGroup)), "detach", DETACH) => Self::Detach,
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncGroup)), "completionSubmitted", "()V") => Self::Finish,
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncGroup)), "tryTerminate", "()V") => Self::TryTerminate,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Open { .. } => PUBLIC | STATIC,
            Self::Detach | Self::Finish | Self::TryTerminate => 0,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let class = linker.classes.load_builtin(NATIVE);
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Open { fixed, arity } => {
                super::async_provider(linker, &mut code)?;
                code.extend([
                    W::LocalGet(0),
                    if arity == 1 {
                        W::I32Const(0)
                    } else {
                        W::LocalGet(1)
                    },
                    W::Call(virtual_call(
                        builtin(Kind::AsyncProvider),
                        "openAsynchronousChannelGroup",
                        if fixed { WITH_FIXED } else { WITH_CACHED },
                        linker,
                    )?),
                ]);
                vec![]
            }
            Self::IsShutdown => {
                field(class, SHUTDOWN, 0, &mut code);
                Vec::new()
            }
            Self::IsTerminated => {
                field(class, FINISHING, 0, &mut code);
                code.push(W::If(BlockType::Result(ValType::I32)));
                field(class, EXECUTOR, 0, &mut code);
                code.extend([
                    W::Call(virtual_call(
                        EXECUTOR_SERVICE,
                        "isTerminated",
                        "()Z",
                        linker,
                    )?),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
                Vec::new()
            }
            Self::Shutdown(force) => shutdown(class, force, linker, &mut code)?,
            Self::Await => await_termination(class, linker, &mut code)?,
            Self::Detach => {
                field(class, MEMBERS, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        ARRAY_LIST,
                        "remove",
                        "(Ljava/lang/Object;)Z",
                        linker,
                    )?),
                    W::Drop,
                ]);
                try_terminate_call(linker, &mut code)?;
                Vec::new()
            }
            Self::Finish => {
                add_pending(class, 0, -1, &mut code);
                try_terminate_call(linker, &mut code)?;
                Vec::new()
            }
            Self::TryTerminate => {
                try_terminate(class, linker, &mut code)?;
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn allocate<R: Read + Seek>(
    builtin: Builtin,
    descriptor: &str,
    arguments: impl IntoIterator<Item = W<'static>>,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(builtin);
    let init = linker
        .construct(
            class,
            &MethodRef {
                class: builtin.name().into(),
                name: "<init>".into(),
                descriptor: descriptor.into(),
            },
            class,
            class,
        )?
        .with_context(|| format!("group member constructor for {}", builtin.name()))?;
    code.extend([
        W::Call(linker.initialize(class)),
        W::StructNewDefault(class),
        W::LocalTee(local),
    ]);
    code.extend(arguments);
    code.extend([W::Call(init), W::LocalGet(local)]);
    Ok(())
}

pub(in crate::wasm::bytecode::filesystem::path::channel::socket) fn open_for_provider<
    R: Read + Seek,
>(
    fixed: bool,
    provider: u32,
    first: u32,
    second: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.classes.load_builtin(NATIVE);
    let scratch = second + 1;
    code.push(W::LocalGet(provider));
    if fixed {
        code.extend([W::LocalGet(first), W::I32Const(0), W::I32LeS]);
        reject(
            Builtin::IllegalArgumentException,
            "'nThreads' must be > 0",
            linker,
            code,
        );
        code.extend([W::LocalGet(second), W::RefIsNull]);
        if linker.classes.target_release() >= 25 {
            reject(Builtin::NullPointerException, "threadFactory", linker, code);
        } else {
            fail_if(Builtin::NullPointerException, linker, code);
        }
        let pool = static_call(class, EXECUTORS, "newFixedThreadPool", NEW_FIXED, linker)?;
        code.extend([W::LocalGet(first), W::LocalGet(second), W::Call(pool)]);
    } else {
        code.extend([W::LocalGet(first), W::RefIsNull]);
        reject(
            Builtin::NullPointerException,
            "'executor' is null",
            linker,
            code,
        );
        code.push(W::LocalGet(first));
    }
    let native = linker.builtin_instance(NATIVE);
    allocate(ARRAY_LIST, "()V", [], scratch, linker, code)?;
    code.extend([
        W::LocalSet(scratch + 1),
        W::LocalSet(scratch),
        W::LocalGet(scratch + 1),
        W::LocalGet(scratch),
    ]);
    allocate(LATCH_TYPE, "(I)V", [W::I32Const(1)], scratch, linker, code)?;
    code.extend([
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(0),
        W::StructNew(native),
    ]);
    Ok(vec![PAYLOAD; 2])
}

fn store(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}

fn try_terminate_call<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(0),
        W::Call(native_call("tryTerminate", "()V", linker)?),
    ]);
    Ok(())
}

fn native_call<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let caller = linker.classes.load_builtin(NATIVE);
    Ok(linker
        .virtual_call(
            caller,
            &MethodRef {
                class: NATIVE.name().into(),
                name: name.into(),
                descriptor: descriptor.into(),
            },
            false,
        )?
        .0)
}

fn try_terminate<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, SHUTDOWN, 0, code);
    code.push(W::I32Eqz);
    field(class, FINISHING, 0, code);
    code.push(W::I32Or);
    field(class, IN_FLIGHT, 0, code);
    code.extend([W::I32Or, W::If(BlockType::Empty), W::Return, W::End]);
    field(class, MEMBERS, 0, code);
    code.extend([
        W::Call(virtual_call(ARRAY_LIST, "isEmpty", "()Z", linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(0),
        cast(class),
        W::I32Const(1),
        store(class, FINISHING),
    ]);
    field(class, EXECUTOR, 0, code);
    code.push(W::Call(virtual_call(
        EXECUTOR_SERVICE,
        "shutdown",
        "()V",
        linker,
    )?));
    field(class, LATCH, 0, code);
    code.push(W::Call(virtual_call(
        LATCH_TYPE,
        "countDown",
        "()V",
        linker,
    )?));
    Ok(())
}

fn shutdown<R: Read + Seek>(
    class: u32,
    force: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::I32Const(1),
        store(class, SHUTDOWN),
    ]);
    if !force {
        try_terminate_call(linker, code)?;
        return Ok(Vec::new());
    }
    const MEMBER: u32 = 1;
    const FAILURE: u32 = 2;
    const THROWN: u32 = 3;
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    field(class, MEMBERS, 0, code);
    code.extend([
        W::Call(virtual_call(ARRAY_LIST, "isEmpty", "()Z", linker)?),
        W::BrIf(1),
    ]);
    field(class, MEMBERS, 0, code);
    code.extend([
        W::I32Const(0),
        W::Call(virtual_call(
            ARRAY_LIST,
            "get",
            "(I)Ljava/lang/Object;",
            linker,
        )?),
        W::LocalSet(MEMBER),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(MEMBER),
        W::Call(virtual_call(CHANNEL, "close", "()V", linker)?),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(THROWN),
        W::LocalGet(FAILURE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(THROWN),
        W::LocalSet(FAILURE),
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    try_terminate_call(linker, code)?;
    code.extend([
        W::LocalGet(FAILURE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn await_termination<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TIMEOUT: u32 = 3;
    const START: u32 = 4;
    const UNIT: u32 = 5;
    code.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
    let npe = linker.exception(Builtin::NullPointerException);
    let message = match linker.classes.target_release() {
        17 => Some(
            "Cannot invoke \"java.util.concurrent.TimeUnit.toNanos(long)\" because \"<parameter2>\" is null",
        ),
        21.. => Some(
            "Cannot invoke \"java.util.concurrent.TimeUnit.toNanos(long)\" because \"unit\" is null",
        ),
        _ => None,
    };
    if let Some(message) = message {
        exceptions::throw_new_with_message(npe, W::Call(word(message, linker)), code);
    } else {
        code.extend(exceptions::throw_new(npe));
    }
    code.push(W::End);
    let nanos = linker.object_constant(super::TIME_UNIT, "NANOSECONDS");
    let clock = linker.import(Import::SystemTime);
    let terminated = virtual_call(GROUP, "isTerminated", "()Z", linker)?;
    code.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(virtual_call(super::TIME_UNIT, "toNanos", "(J)J", linker)?),
        W::LocalTee(TIMEOUT),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(terminated),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(terminated),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::I32Const(1),
        W::Call(clock),
        W::LocalSet(START),
        W::Call(linker.initialize(nanos.owner)),
        W::GlobalGet(nanos.index),
        W::LocalSet(UNIT),
    ]);
    field(class, LATCH, 0, code);
    code.extend([
        W::LocalGet(TIMEOUT),
        W::LocalGet(UNIT),
        W::Call(virtual_call(LATCH_TYPE, "await", AWAIT, linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    field(class, EXECUTOR, 0, code);
    code.extend([
        W::LocalGet(TIMEOUT),
        W::I32Const(1),
        W::Call(clock),
        W::LocalGet(START),
        W::I64Sub,
        W::I64Sub,
        W::LocalGet(UNIT),
        W::Call(virtual_call(
            EXECUTOR_SERVICE,
            "awaitTermination",
            AWAIT,
            linker,
        )?),
    ]);
    Ok(vec![ValType::I64, ValType::I64, PAYLOAD])
}

pub(super) fn check_open<R: Read + Seek>(
    group: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(group),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(group),
        W::RefTestNonNull(super::cast_heap(linker.classes.load_builtin(NATIVE))),
        W::I32Eqz,
    ]);
    fail_if(builtin(Kind::IllegalChannelGroup), linker, code);
    code.extend([
        W::LocalGet(group),
        W::Call(virtual_call(GROUP, "isShutdown", "()Z", linker)?),
    ]);
    fail_if(builtin(Kind::ShutdownAsyncGroup), linker, code);
    code.push(W::End);
    Ok(())
}

pub(super) fn check_accepted<R: Read + Seek>(
    group: u32,
    socket: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(group),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(group),
        W::Call(virtual_call(GROUP, "isShutdown", "()Z", linker)?),
        W::If(BlockType::Empty),
        W::LocalGet(socket),
        W::Call(virtual_call(
            super::super::super::builtin(ChannelKind::AbstractInterruptible),
            "close",
            "()V",
            linker,
        )?),
    ]);
    let cause = linker.exception(builtin(Kind::ShutdownAsyncGroup));
    let detail = word("java.nio.channels.ShutdownChannelGroupException", linker);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IOException),
        W::StructNewDefault(cause),
        W::Call(detail),
        true,
    ));
    code.extend([W::Throw(TAG), W::End, W::End]);
    Ok(())
}

pub(super) fn attach<R: Read + Seek>(
    group: u32,
    channel: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(group),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(linker.classes.load_builtin(NATIVE), MEMBERS, group, code);
    code.extend([
        W::LocalGet(channel),
        W::Call(virtual_call(
            ARRAY_LIST,
            "add",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::Drop,
        W::End,
    ]);
    Ok(())
}

pub(super) fn detach<R: Read + Seek>(
    channel_class: u32,
    group_slot: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(channel_class, group_slot, 0, code);
    code.extend([
        W::LocalTee(local),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(0),
        cast(channel_class),
        W::RefNull(NULL_REF),
        store(channel_class, group_slot),
        W::LocalGet(local),
        W::LocalGet(0),
        W::Call(native_call("detach", DETACH, linker)?),
        W::End,
    ]);
    Ok(())
}

fn add_pending(class: u32, local: u32, change: i32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(local), cast(class)]);
    field(class, IN_FLIGHT, local, code);
    code.extend([W::I32Const(change), W::I32Add, store(class, IN_FLIGHT)]);
}

pub(super) fn begin<R: Read + Seek>(
    group: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(group),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    add_pending(linker.classes.load_builtin(NATIVE), group, 1, code);
    code.push(W::End);
}

pub(super) fn complete<R: Read + Seek>(
    group: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(group),
        W::Call(native_call("completionSubmitted", "()V", linker)?),
    ]);
    Ok(())
}

fn reject<R: Read + Seek>(
    exception: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        linker.exception(exception),
        W::Call(word(message, linker)),
        code,
    );
    code.push(W::End);
}

pub(super) fn executor<R: Read + Seek>(
    group: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<u32> {
    field(linker.classes.load_builtin(NATIVE), EXECUTOR, group, code);
    virtual_call(
        Builtin::Sam(sam::EXECUTOR),
        "execute",
        "(Ljava/lang/Runnable;)V",
        linker,
    )
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    if owner != GROUP.name() {
        return None;
    }
    match (name, descriptor) {
        ("withThreadPool", WITH_POOL)
        | ("withCachedThreadPool", WITH_CACHED)
        | ("withFixedThreadPool", WITH_FIXED)
        | ("shutdownNow", "()V") => Some(&["java/io/IOException"]),
        ("awaitTermination", AWAIT) => Some(&["java/lang/InterruptedException"]),
        _ => None,
    }
}
