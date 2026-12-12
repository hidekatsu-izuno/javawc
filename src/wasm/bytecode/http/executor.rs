//! User executor entry points for Java HTTP exchanges.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::{
    archive_runtime::{Import, future},
    bytecode::{
        concurrent,
        documents::field,
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::Linker,
        sam,
        threads::scheduler,
    },
};

use super::{
    Class,
    emit::{cast, get, instance},
    upload::virtual_call,
};

const AWAIT: &str = "(Ljava/util/concurrent/CompletableFuture;J)V";
const POLL_NANOS: i64 = 1_000_000;

pub(super) fn start<R: Read + Seek>(
    executor: u32,
    task: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([W::Block(BlockType::Empty)]);
    exceptions::open_catch(code);
    let context = linker
        .classes
        .load_builtin(Builtin::Http(Class::ExecutorContext));
    code.extend(get(context, 0, executor));
    code.extend([
        W::LocalGet(task),
        W::StructNew(instance(Class::ExecutorStart, linker)),
        W::Call(execute(linker)?),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalGet(task),
        W::I32Const(1),
        W::Call(linker.import(Import::ReleaseHttp)),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn deliver<R: Read + Seek>(
    executor: u32,
    outcome: u32,
    status: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    exceptions::open_catch(code);
    let context = linker
        .classes
        .load_builtin(Builtin::Http(Class::ExecutorContext));
    code.extend(get(context, 0, executor));
    code.extend([
        W::LocalGet(0),
        W::LocalGet(outcome),
        W::LocalGet(status),
        W::StructNew(instance(Class::ExecutorCompletion, linker)),
        W::Call(execute(linker)?),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(outcome),
        W::LocalGet(0),
        W::LocalGet(outcome),
        W::Call(super::handled::complete(true, linker)?),
        W::Drop,
        W::Return,
    ]);
    Ok(())
}

fn execute<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(
        linker,
        sam::EXECUTOR.name,
        sam::EXECUTOR.method,
        sam::EXECUTOR.descriptor,
        true,
    )
}

pub(super) fn run<R: Read + Seek>(
    class: u32,
    admission: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if admission {
        code.extend(get(class, 0, 0));
        code.extend([
            W::RefAsNonNull,
            W::Call(linker.import(Import::ActivateHttp)),
        ]);
        return Ok(());
    }
    code.extend(get(class, 2, 0));
    code.extend([W::If(BlockType::Result(ValType::I32))]);
    code.extend(get(class, 0, 0));
    code.extend(get(class, 1, 0));
    code.extend([W::Call(super::handled::complete(true, linker)?), W::Else]);
    code.extend(get(class, 0, 0));
    code.extend(get(class, 1, 0));
    code.extend([
        W::Call(super::handled::complete(false, linker)?),
        W::End,
        W::Drop,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn wait_on_future<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if linker.classes.target_release() >= 25 {
        // Body subscriber finishers run on guest threads. A native wait alone
        // would prevent those continuations from completing the response stage.
        poll_cooperatively(0, 1, 2, linker, code);
        return Ok(vec![ValType::I64; 2]);
    }
    let future = linker
        .classes
        .load_builtin(Builtin::Concurrent(concurrent::Class::Completable));
    let awaiter = virtual_call(linker, Class::ExecutorAwaiter.name(), "await", AWAIT, true)?;
    code.extend([
        W::LocalGet(1),
        W::I64Eqz,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(future),
        W::Call(linker.import(Import::FutureHttpExecutor)),
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(awaiter),
        W::Return,
        W::End,
        W::End,
    ]);
    // Plain CompletableFuture tasks can also depend on guest executor threads.
    poll_cooperatively(0, 1, 3, linker, code);
    Ok(vec![PAYLOAD, ValType::I64, ValType::I64])
}

pub(super) fn await_cooperatively<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    poll_cooperatively(1, 2, 3, linker, code);
    Ok(vec![ValType::I64; 2])
}

fn poll_cooperatively<R: Read + Seek>(
    target: u32,
    wait: u32,
    start: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let remaining = start + 1;
    let future = linker
        .classes
        .load_builtin(Builtin::Concurrent(concurrent::Class::Completable));
    let now = linker.import(Import::SystemTime);
    let drive = linker.import(Import::FutureDrive);
    let yield_thread = linker.thread_op(scheduler::Operation::Tick);
    code.extend([
        W::LocalGet(wait),
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(target),
        cast(future),
        W::I64Const(0),
        W::Call(drive),
        W::Return,
        W::End,
        W::I32Const(1),
        W::Call(now),
        W::LocalSet(start),
        W::Loop(BlockType::Empty),
        W::LocalGet(target),
        cast(future),
        W::I64Const(0),
        W::Call(drive),
    ]);
    field(future, future::STATE, target, code);
    code.extend([
        W::I32Const(future::PENDING),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::I64Const(POLL_NANOS),
        W::LocalSet(remaining),
        W::LocalGet(wait),
        W::I64Const(0),
        W::I64GeS,
        W::If(BlockType::Empty),
        W::LocalGet(wait),
        W::I32Const(1),
        W::Call(now),
        W::LocalGet(start),
        W::I64Sub,
        W::I64Sub,
        W::LocalTee(remaining),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(remaining),
        W::I64Const(POLL_NANOS),
        W::LocalGet(remaining),
        W::I64Const(POLL_NANOS),
        W::I64LtS,
        W::Select,
        W::LocalSet(remaining),
        W::End,
        W::Call(yield_thread),
        W::LocalGet(target),
        cast(future),
        W::LocalGet(remaining),
        W::Call(drive),
        W::Br(0),
        W::End,
    ]);
}
