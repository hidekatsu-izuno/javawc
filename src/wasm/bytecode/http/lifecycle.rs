//! Java 21 HttpClient shutdown and interruptible waits.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{self as abi, Import, http_layout},
        bytecode::{
            concat,
            exceptions::{self, Builtin, PAYLOAD, TAG},
            instant::static_call,
            link::{Linker, NULL_REF},
            threads::scheduler,
        },
    },
};

use super::{
    Class,
    emit::{assign, cast, deadline, get, instance, nonnull},
    upload::virtual_call,
};

const SLICE_NS: i64 = 5_000_000;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum DefaultMethod {
    Shutdown,
    ShutdownNow,
    Terminated,
    AwaitTermination,
    Close,
}

impl DefaultMethod {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Shutdown => {}
            Self::ShutdownNow => code.extend([
                W::LocalGet(0),
                W::Call(client_call(linker, "shutdown", "()V")?),
            ]),
            Self::Terminated => code.push(W::I32Const(0)),
            Self::AwaitTermination => {
                nonnull(1, linker, code);
                code.push(W::I32Const(1));
            }
            Self::Close => return default_close(class, linker, code),
        }
        Ok(vec![])
    }
}

fn default_close<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INTERRUPTED: u32 = 1;
    const TERMINATED: u32 = 2;
    const FAILURE: u32 = 3;
    let is_terminated = client_call(linker, "isTerminated", "()Z")?;
    let shutdown = client_call(linker, "shutdown", "()V")?;
    let shutdown_now = client_call(linker, "shutdownNow", "()V")?;
    let await_termination = client_call(linker, "awaitTermination", "(Ljava/time/Duration;)Z")?;
    let of_seconds = static_call(
        class,
        Builtin::Http(Class::Duration),
        "ofSeconds",
        "(J)Ljava/time/Duration;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(is_terminated),
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(shutdown),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::I64Const(86400),
        W::Call(of_seconds),
        W::Call(await_termination),
        W::LocalSet(TERMINATED),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    let interrupted = linker.exception(Builtin::InterruptedException);
    code.extend([
        W::LocalTee(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(interrupted)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(TAG),
        W::End,
        W::LocalGet(INTERRUPTED),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(INTERRUPTED),
        W::LocalGet(0),
        W::Call(shutdown_now),
        W::LocalGet(0),
        W::Call(is_terminated),
        W::LocalSet(TERMINATED),
        W::End,
        W::End,
        W::LocalGet(TERMINATED),
        W::BrIf(1),
        W::Br(0),
        W::End,
        W::End,
    ]);
    let interrupt = virtual_call(linker, Builtin::Thread.name(), "interrupt", "()V", false)?;
    code.extend([
        W::LocalGet(INTERRUPTED),
        W::If(BlockType::Empty),
        W::Call(linker.current_thread()),
        W::Call(interrupt),
        W::End,
    ]);
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD])
}

fn client_call<R: Read + Seek>(
    linker: &mut Linker<R>,
    name: &str,
    descriptor: &str,
) -> Result<u32> {
    virtual_call(linker, Class::Client.name(), name, descriptor, false)
}

pub(super) fn shutdown<R: Read + Seek>(
    class: u32,
    operation: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    assign(class, http_layout::CLIENT_SHUTDOWN, W::I32Const(1), code);
    tasks(class, operation, W::I64Const(0), linker, code);
    code.push(W::Drop);
}

pub(super) fn terminated<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    tasks(class, abi::HTTP_TASKS_WAIT, W::I64Const(0), linker, code);
}

pub(super) fn await_termination<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LIMIT: u32 = 2;
    const START: u32 = 3;
    const REMAINING: u32 = 4;
    nonnull(1, linker, code);
    let duration = instance(Class::Duration, linker);
    code.extend(get(duration, 0, 1));
    code.extend([
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Result(ValType::I64)),
    ]);
    code.extend([W::I64Const(0), W::Else, W::LocalGet(1)]);
    deadline(1, linker, code);
    code.extend([W::End, W::LocalSet(LIMIT)]);

    terminated(class, linker, code);
    return_if_true(code);
    code.extend([
        W::LocalGet(LIMIT),
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);

    let time = linker.import(Import::SystemTime);
    let interrupted = interrupted(class, linker)?;
    let exception = linker.exception(Builtin::InterruptedException);
    let tick = linker.thread_op(scheduler::Operation::Tick);
    code.extend([
        W::I32Const(1),
        W::Call(time),
        W::LocalSet(START),
        W::Loop(BlockType::Empty),
    ]);
    code.extend([W::Call(interrupted), W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(exception));
    code.push(W::End);
    code.extend([
        W::LocalGet(LIMIT),
        W::I32Const(1),
        W::Call(time),
        W::LocalGet(START),
        W::I64Sub,
        W::I64Sub,
        W::LocalTee(REMAINING),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::I64Const(SLICE_NS),
        W::LocalGet(REMAINING),
        W::LocalGet(REMAINING),
        W::I64Const(SLICE_NS),
        W::I64GtS,
        W::Select,
        W::LocalSet(REMAINING),
    ]);
    tasks(
        class,
        abi::HTTP_TASKS_AWAIT_TERMINATION,
        W::LocalGet(REMAINING),
        linker,
        code,
    );
    return_if_true(code);
    code.extend([W::Call(tick), W::Br(0), W::End, W::Unreachable]);
    Ok(vec![ValType::I64; 3])
}

pub(super) fn close<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INTERRUPTED: u32 = 1;
    terminated(class, linker, code);
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    shutdown(class, abi::HTTP_TASKS_SHUTDOWN, linker, code);
    let interrupted = interrupted(class, linker)?;
    let tick = linker.thread_op(scheduler::Operation::Tick);
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    terminated(class, linker, code);
    code.push(W::BrIf(1));
    code.extend([W::Call(interrupted), W::If(BlockType::Empty)]);
    code.extend([W::LocalGet(INTERRUPTED), W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend([W::I32Const(1), W::LocalSet(INTERRUPTED)]);
    shutdown(class, abi::HTTP_TASKS_CANCEL, linker, code);
    code.extend([W::End, W::End]);
    tasks(
        class,
        abi::HTTP_TASKS_AWAIT_TERMINATION,
        W::I64Const(SLICE_NS),
        linker,
        code,
    );
    code.extend([W::BrIf(1), W::Call(tick), W::Br(0), W::End, W::End]);
    let restore = virtual_call(linker, Builtin::Thread.name(), "interrupt", "()V", false)?;
    code.extend([
        W::LocalGet(INTERRUPTED),
        W::If(BlockType::Empty),
        W::Call(linker.current_thread()),
        W::Call(restore),
        W::End,
    ]);
    Ok(vec![ValType::I32])
}

pub(in crate::wasm::bytecode) fn failure<R: Read + Seek>(
    message: &str,
    linker: &mut Linker<R>,
) -> [W<'static>; 6] {
    let class = linker.exception(Builtin::IOException);
    exceptions::new_throwable(
        class,
        W::RefNull(NULL_REF),
        W::Call(concat::word(message, linker)),
        false,
    )
}

pub(super) fn interrupted<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    linker.call(
        class,
        &MethodRef {
            class: Builtin::Thread.name().into(),
            name: "interrupted".into(),
            descriptor: "()Z".into(),
        },
        false,
    )
}

fn return_if_true(code: &mut Vec<W<'static>>) {
    code.extend([W::If(BlockType::Empty), W::I32Const(1), W::Return, W::End]);
}

fn tasks<R: Read + Seek>(
    class: u32,
    operation: i32,
    timeout: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::I32Const(operation),
        timeout,
        W::Call(linker.import(Import::HttpClientTasks)),
    ]);
}
