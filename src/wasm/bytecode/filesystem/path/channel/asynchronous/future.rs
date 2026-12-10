//! Future state for a submitted positioned file operation.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{
            Import,
            filesystem::{asynchronous as abi, channel as errors},
        },
        bytecode::{
            Body,
            boxing::Primitive,
            concurrent,
            documents::{field, nonnull, throw, virtual_call},
            exceptions::{self, Builtin, PAYLOAD, TAG, io},
            link::{Linker, NULL_REF},
            nio,
            threads::scheduler,
        },
    },
};

use super::super::{Class, EXTERN, Kind, builtin, cast};

pub(super) const JOB: u32 = 0;
pub(super) const BUFFER: u32 = 1;
pub(super) const START: u32 = 2;
pub(super) const STATE: u32 = 3;
const RESULT: u32 = 4;
pub(super) const OWNER: u32 = 5;
pub(super) const LOCK: u32 = 6;
pub(super) const FIELDS: &[ValType] = &[
    EXTERN,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
];
const FAILURE: i32 = 3;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Get(bool),
    Cancel,
    Done,
    Cancelled,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(Kind::AsyncFileFuture), "get", "()Ljava/lang/Object;") => Self::Get(false),
        (Class::Channel(Kind::AsyncFileFuture), "get", "(JLjava/util/concurrent/TimeUnit;)Ljava/lang/Object;") => Self::Get(true),
        (Class::Channel(Kind::AsyncFileFuture), "cancel", "(Z)Z") => Self::Cancel,
        (Class::Channel(Kind::AsyncFileFuture), "isDone", "()Z") => Self::Done,
        (Class::Channel(Kind::AsyncFileFuture), "isCancelled", "()Z") => Self::Cancelled,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let future = linker.classes.load_builtin(builtin(Kind::AsyncFileFuture));
        let locals = match self {
            Self::Get(timed) => wait(future, timed, linker, &mut code)?,
            Self::Done | Self::Cancelled => {
                let locals = refresh(future, 1, linker, &mut code)?;
                field(future, STATE, 0, &mut code);
                if matches!(self, Self::Cancelled) {
                    code.extend([W::I32Const(abi::CANCELLED), W::I32Eq]);
                } else {
                    code.extend([W::I32Eqz, W::I32Eqz]);
                }
                locals
            }
            Self::Cancel => {
                field(future, STATE, 0, &mut code);
                code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
                field(future, JOB, 0, &mut code);
                code.extend([W::LocalTee(2), W::RefIsNull, W::If(BlockType::Empty)]);
                code.push(W::Else);
                code.extend([
                    W::LocalGet(2),
                    W::RefAsNonNull,
                    W::Call(linker.import(Import::NioAsyncFileCancel)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::End,
                ]);
                put(future, STATE, W::I32Const(abi::CANCELLED), &mut code);
                code.extend([W::LocalGet(1), W::If(BlockType::Empty)]);
                field(future, OWNER, 0, &mut code);
                code.extend([
                    W::Call(virtual_call(
                        builtin(Kind::AsyncFile),
                        "close",
                        "()V",
                        linker,
                    )?),
                    W::End,
                    W::I32Const(1),
                ]);
                vec![EXTERN]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn wait<R: Read + Seek>(
    future: u32,
    timed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let base = if timed { 5 } else { 1 };
    let mut locals = Vec::new();
    if timed {
        nonnull(2, linker, code);
        let convert = virtual_call(
            Builtin::Concurrent(concurrent::Class::TimeUnit),
            "toNanos",
            "(J)J",
            linker,
        )?;
        code.extend([
            W::LocalGet(2),
            W::LocalGet(1),
            W::Call(convert),
            W::LocalSet(3),
            W::I32Const(1),
            W::Call(linker.import(Import::SystemTime)),
            W::LocalSet(4),
        ]);
        locals.extend([ValType::I64, ValType::I64]);
    }

    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    locals.extend(refresh(future, base, linker, code)?);
    field(future, STATE, 0, code);
    code.push(W::BrIf(1));
    let interrupted = linker.call(
        0,
        &MethodRef {
            class: "java/lang/Thread".into(),
            name: "interrupted".into(),
            descriptor: "()Z".into(),
        },
        false,
    )?;
    code.extend([W::Call(interrupted), W::If(BlockType::Empty)]);
    throw(Builtin::InterruptedException, linker, code);
    code.push(W::End);
    if timed {
        code.extend([
            W::I32Const(1),
            W::Call(linker.import(Import::SystemTime)),
            W::LocalGet(4),
            W::I64Sub,
            W::LocalGet(3),
            W::I64GeS,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::TimeoutException, linker, code);
        code.push(W::End);
    }
    pause(linker, code);
    code.extend([W::Br(0), W::End, W::End]);

    field(future, STATE, 0, code);
    code.extend([
        W::I32Const(abi::CANCELLED),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::CancellationException, linker, code);
    code.push(W::End);
    field(future, STATE, 0, code);
    code.extend([W::I32Const(FAILURE), W::I32Eq, W::If(BlockType::Empty)]);
    field(future, RESULT, 0, code);
    code.push(W::LocalSet(base));
    let wrapper = linker.exception(Builtin::ExecutionException);
    exceptions::wrap_cause(wrapper, base, linker, code)?;
    code.extend([W::Throw(TAG), W::End]);
    field(future, RESULT, 0, code);
    Ok(locals)
}

fn pause<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::GlobalGet(linker.thread_globals().current),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I64Const(1_000_000),
        W::Call(linker.import(Import::ThreadPark)),
        W::Else,
        W::I64Const(1),
        W::I32Const(0),
        W::Call(linker.thread_op(scheduler::Operation::Deadline)),
        W::I32Const(1),
        W::Call(linker.thread_op(scheduler::Operation::ParkLock)),
        W::End,
    ]);
}

fn refresh<R: Read + Seek>(
    future: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(future, STATE, 0, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    let locals = poll(future, 0, scratch, linker, code)?;
    code.push(W::End);
    Ok(locals)
}

pub(super) fn finish_task<R: Read + Seek>(
    future: u32,
    receiver: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.push(W::Loop(BlockType::Empty));
    let locals = poll(future, receiver, scratch, linker, code)?;
    field(future, JOB, receiver, code);
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    pause(linker, code);
    code.extend([W::Br(1), W::End, W::End]);
    Ok(locals)
}

pub(super) fn invoke_handler<R: Read + Seek>(
    future: u32,
    receiver: u32,
    handler: u32,
    attachment: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let handler_class = builtin(Kind::CompletionHandler);
    let completed = virtual_call(
        handler_class,
        "completed",
        "(Ljava/lang/Object;Ljava/lang/Object;)V",
        linker,
    )?;
    let failed = virtual_call(
        handler_class,
        "failed",
        "(Ljava/lang/Throwable;Ljava/lang/Object;)V",
        linker,
    )?;
    code.extend([
        W::LocalGet(handler),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(future, STATE, receiver, code);
    code.extend([
        W::I32Const(abi::SUCCESS),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(handler),
    ]);
    field(future, RESULT, receiver, code);
    code.extend([
        W::LocalGet(attachment),
        W::Call(completed),
        W::Else,
        W::LocalGet(handler),
    ]);
    field(future, RESULT, receiver, code);
    code.extend([W::LocalGet(attachment), W::Call(failed), W::End, W::End]);
    Ok(())
}

fn poll<R: Read + Seek>(
    future: u32,
    receiver: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let buffer = scratch;
    let job = scratch + 1;
    let status = scratch + 2;
    let count = scratch + 3;
    let layout = nio::Layout::load(linker)?;
    field(future, JOB, receiver, code);
    code.extend([
        W::LocalTee(job),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(future, BUFFER, receiver, code);
    code.push(W::LocalSet(buffer));
    code.extend([W::LocalGet(job), W::RefAsNonNull]);
    code.extend([
        W::LocalGet(buffer),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    layout.backing(buffer, code);
    code.extend([
        W::End,
        W::LocalGet(buffer),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
    ]);
    field(future, START, receiver, code);
    layout.get(buffer, nio::OFFSET, code);
    code.extend([
        W::I32Add,
        W::End,
        W::Call(linker.import(Import::NioAsyncFilePollBuffer)),
        W::LocalSet(count),
        W::LocalTee(status),
        W::If(BlockType::Empty),
        W::LocalGet(status),
        W::I32Const(abi::SUCCESS),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(count),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
    ]);
    layout.set(buffer, nio::POSITION, code, |code| {
        field(future, START, receiver, code);
        code.extend([W::LocalGet(count), W::I32Add]);
    });
    code.push(W::End);
    let wrap = linker.wrapper_factory(Primitive::Int);
    field(future, STATE, receiver, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend([
        W::LocalGet(receiver),
        cast(future),
        W::LocalGet(buffer),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(future, LOCK, receiver, code);
    code.extend([
        W::Else,
        W::LocalGet(count),
        W::Call(wrap),
        W::End,
        W::StructSet {
            struct_type_index: future,
            field_index: RESULT,
        },
    ]);
    store_at(future, receiver, STATE, [W::I32Const(abi::SUCCESS)], code);
    code.push(W::End);
    code.push(W::Else);
    field(future, STATE, receiver, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    store_at(future, receiver, STATE, [W::I32Const(FAILURE)], code);
    code.extend([W::LocalGet(receiver), cast(future)]);
    let failures = [
        (
            errors::CLOSED,
            Builtin::IoException(io::Class::ClosedChannel),
        ),
        (abi::ASYNC_CLOSED, builtin(Kind::AsyncClose)),
    ];
    for (value, exception) in failures {
        code.extend([
            W::LocalGet(status),
            W::I32Const(value),
            W::I32Eq,
            W::If(BlockType::Result(PAYLOAD)),
            W::StructNewDefault(linker.exception(exception)),
            W::Else,
        ]);
    }
    code.push(W::StructNewDefault(linker.exception(Builtin::IOException)));
    code.extend(failures.iter().map(|_| W::End));
    code.extend([
        W::StructSet {
            struct_type_index: future,
            field_index: RESULT,
        },
        W::End,
    ]);
    code.push(W::End);
    store_at(
        future,
        receiver,
        JOB,
        [W::RefNull(RefType::EXTERNREF.heap_type)],
        code,
    );
    code.extend([W::End, W::End]);
    Ok(vec![PAYLOAD, EXTERN, ValType::I32, ValType::I32])
}

pub(super) fn put(class: u32, field: u32, instruction: W<'static>, code: &mut Vec<W<'static>>) {
    store_at(class, 0, field, [instruction], code);
}

fn store_at(
    class: u32,
    receiver: u32,
    field: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(receiver), cast(class)]);
    code.extend(value);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: field,
    });
}
