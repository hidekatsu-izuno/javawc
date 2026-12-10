//! Asynchronous file channels with positioned operations and Future results.

mod future;

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, FINAL, MethodRef, PROTECTED, PUBLIC, STATIC, VARARGS},
    wasm::{
        archive_runtime::{
            Import,
            filesystem::{asynchronous as abi, channel as state, output as options},
        },
        bytecode::{
            Body,
            documents::{field, nonnull, throw, virtual_call},
            exceptions::{self, Builtin, PAYLOAD, TAG, io},
            link::{Linker, NULL_REF},
            nio, sam,
        },
    },
};

use super::{
    CLOSED, Class, FLAGS, HANDLE, Kind, builtin, cast, directory, locking, nonnegative, output,
    provider_for, status,
};

const OPEN_SET: &str = "(Ljava/nio/file/Path;Ljava/util/Set;Ljava/util/concurrent/ExecutorService;[Ljava/nio/file/attribute/FileAttribute;)Ljava/nio/channels/AsynchronousFileChannel;";
const OPEN_ARRAY: &str =
    "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/nio/channels/AsynchronousFileChannel;";
const ATTRIBUTES: &str = "[Ljava/nio/file/attribute/FileAttribute;";
const TRANSFER: &str = "(Ljava/nio/ByteBuffer;J)Ljava/util/concurrent/Future;";
const BYTE_TRANSFER: &str = "(Ljava/nio/ByteBuffer;)Ljava/util/concurrent/Future;";
const BYTE_HANDLER: &str =
    "(Ljava/nio/ByteBuffer;Ljava/lang/Object;Ljava/nio/channels/CompletionHandler;)V";
const TRANSFER_HANDLER: &str =
    "(Ljava/nio/ByteBuffer;JLjava/lang/Object;Ljava/nio/channels/CompletionHandler;)V";
const LOCK_FUTURE: &str = "(JJZ)Ljava/util/concurrent/Future;";
const LOCK_HANDLER: &str = "(JJZLjava/lang/Object;Ljava/nio/channels/CompletionHandler;)V";
const TRUNCATE: &str = "(J)Ljava/nio/channels/AsynchronousFileChannel;";
const WHOLE_LOCK: &str = "()Ljava/nio/channels/FileLock;";
const LOCK: &str = "(JJZ)Ljava/nio/channels/FileLock;";
const BACKING: u32 = 0;
const EXECUTOR: u32 = 1;
const TASK_FILE: u32 = 0;
const TASK_FUTURE: u32 = 1;
const TASK_ARGUMENT: u32 = 2;
const TASK_WORK: u32 = 3;
const TASK_STARTED: u32 = 4;
const TASK_ATTACHMENT: u32 = 5;
const TASK_HANDLER: u32 = 6;
const WAIT: i32 = 0;
const READ: i32 = 1;
const WRITE: i32 = 2;
const ACQUIRE_LOCK: i32 = 3;

pub(super) const FUTURE_FIELDS: &[ValType] = future::FIELDS;
pub(super) const CHANNEL_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD];
pub(super) const TASK_FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    ValType::I64,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Init,
    Open(bool),
    Provider(bool),
    Close,
    IsOpen,
    Control(i32),
    Transfer { read: bool, handler: bool },
    Lock { whole: bool, handler: bool },
    TryLock(bool),
    RunTask,
    Future(future::Method),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(Kind::AsyncChannel), "close", "()V") => Self::Abstract,
        (Class::Channel(Kind::AsyncByte), "read" | "write", BYTE_TRANSFER | BYTE_HANDLER) => Self::Abstract,
        (Class::Channel(Kind::AsyncFile), "<init>", "()V") => Self::Init,
        (Class::Channel(Kind::AsyncFile), "open", OPEN_ARRAY) => Self::Open(false),
        (Class::Channel(Kind::AsyncFile), "open", OPEN_SET) => Self::Open(true),
        (Class::Provider, "newAsynchronousFileChannel", OPEN_SET) => Self::Provider(false),
        (Class::WasiProvider, "newAsynchronousFileChannel", OPEN_SET) => Self::Provider(true),
        (Class::Channel(Kind::AsyncFile), "size", "()J") => Self::Abstract,
        (Class::Channel(Kind::AsyncFile), "truncate", TRUNCATE) => Self::Abstract,
        (Class::Channel(Kind::AsyncFile), "force", "(Z)V") => Self::Abstract,
        (Class::Channel(Kind::AsyncFile), "read" | "write", TRANSFER | TRANSFER_HANDLER) => Self::Abstract,
        (Class::Channel(Kind::AsyncFile), "lock", LOCK_FUTURE | LOCK_HANDLER) => Self::Abstract,
        (Class::Channel(Kind::AsyncFile), "lock", "()Ljava/util/concurrent/Future;") => Self::Lock { whole: true, handler: false },
        (Class::Channel(Kind::AsyncFile), "lock", "(Ljava/lang/Object;Ljava/nio/channels/CompletionHandler;)V") => Self::Lock { whole: true, handler: true },
        (Class::Channel(Kind::CompletionHandler), "completed", "(Ljava/lang/Object;Ljava/lang/Object;)V") => Self::Abstract,
        (Class::Channel(Kind::CompletionHandler), "failed", "(Ljava/lang/Throwable;Ljava/lang/Object;)V") => Self::Abstract,
        (Class::Channel(Kind::AsyncFile), "tryLock", LOCK) => Self::Abstract,
        (Class::Channel(Kind::AsyncFile), "tryLock", WHOLE_LOCK) => Self::TryLock(true),
        (Class::Channel(Kind::WasiAsyncFile), "close", "()V") => Self::Close,
        (Class::Channel(Kind::WasiAsyncFile), "isOpen", "()Z") => Self::IsOpen,
        (Class::Channel(Kind::WasiAsyncFile), "size", "()J") => Self::Control(state::SIZE),
        (Class::Channel(Kind::WasiAsyncFile), "truncate", TRUNCATE) => Self::Control(state::TRUNCATE),
        (Class::Channel(Kind::WasiAsyncFile), "force", "(Z)V") => Self::Control(state::FORCE),
        (Class::Channel(Kind::WasiAsyncFile), "read" | "write", TRANSFER | TRANSFER_HANDLER) => Self::Transfer { read: name == "read", handler: descriptor == TRANSFER_HANDLER },
        (Class::Channel(Kind::WasiAsyncFile), "lock", LOCK_FUTURE | LOCK_HANDLER) => Self::Lock { whole: false, handler: descriptor == LOCK_HANDLER },
        (Class::Channel(Kind::WasiAsyncFile), "tryLock", LOCK) => Self::TryLock(false),
        (Class::Channel(Kind::AsyncFileTask), "run", "()V") => Self::RunTask,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| future::Method::operation(class, name, descriptor).map(Self::Future))
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class).chain(future::Method::operation_signatures(class))
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Init => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Open(_) => PUBLIC | STATIC | VARARGS,
            Self::Provider(_) => PUBLIC | VARARGS,
            Self::TryLock(true) | Self::Lock { whole: true, .. } => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let channel = linker.classes.load_builtin(builtin(Kind::WasiAsyncFile));
        let file = linker.classes.load_builtin(builtin(Kind::WasiFile));
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Init => Vec::new(),
            Self::Open(true) => {
                provider_for(0, linker, &mut code)?;
                let open = virtual_call(
                    Builtin::NioPath(Class::Provider),
                    "newAsynchronousFileChannel",
                    OPEN_SET,
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(open),
                ]);
                Vec::new()
            }
            Self::Open(false) => {
                super::option_set(2, false, linker, &mut code)?;
                let attrs = linker.classes.load(ATTRIBUTES)?;
                let open = linker.call(
                    0,
                    &MethodRef {
                        class: Kind::AsyncFile.name().into(),
                        name: "open".into(),
                        descriptor: OPEN_SET.into(),
                    },
                    false,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(2),
                    W::RefNull(NULL_REF),
                    W::I32Const(0),
                    W::ArrayNewDefault(attrs),
                    W::Call(open),
                ]);
                vec![PAYLOAD]
            }
            Self::Provider(true) => {
                directory::check_attributes(4, 5, linker, &mut code)?;
                let mut locals = vec![PAYLOAD];
                locals.extend(output::open_async_file(1, 2, 6, linker, &mut code)?);
                let channel = linker.builtin_instance(builtin(Kind::WasiAsyncFile));
                code.extend([W::LocalGet(3), W::StructNew(channel)]);
                locals
            }
            Self::Provider(false) => {
                throw(Builtin::UnsupportedOperationException, linker, &mut code);
                Vec::new()
            }
            Self::Close | Self::IsOpen => {
                let close = matches!(self, Self::Close);
                field(channel, BACKING, 0, &mut code);
                code.push(W::Call(virtual_call(
                    builtin(Kind::AbstractInterruptible),
                    if close { "close" } else { "isOpen" },
                    if close { "()V" } else { "()Z" },
                    linker,
                )?));
                Vec::new()
            }
            Self::Control(operation) => control(channel, file, operation, linker, &mut code),
            Self::Transfer { read, handler } => {
                transfer(channel, file, read, handler, linker, &mut code)?
            }
            Self::Lock {
                whole: false,
                handler,
            } => lock(channel, file, handler, linker, &mut code)?,
            Self::Lock {
                whole: true,
                handler,
            } => {
                code.extend([
                    W::LocalGet(0),
                    W::I64Const(0),
                    W::I64Const(i64::MAX),
                    W::I32Const(0),
                ]);
                if handler {
                    code.extend([W::LocalGet(1), W::LocalGet(2)]);
                }
                code.push(W::Call(virtual_call(
                    builtin(Kind::AsyncFile),
                    "lock",
                    if handler { LOCK_HANDLER } else { LOCK_FUTURE },
                    linker,
                )?));
                Vec::new()
            }
            Self::TryLock(true) => {
                code.extend([
                    W::LocalGet(0),
                    W::I64Const(0),
                    W::I64Const(i64::MAX),
                    W::I32Const(0),
                    W::Call(virtual_call(
                        builtin(Kind::AsyncFile),
                        "tryLock",
                        LOCK,
                        linker,
                    )?),
                ]);
                Vec::new()
            }
            Self::TryLock(false) => {
                field(channel, BACKING, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(virtual_call(builtin(Kind::File), "tryLock", LOCK, linker)?),
                    W::LocalTee(4),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                ]);
                let native = linker.classes.load_builtin(builtin(Kind::NativeLock));
                code.extend([W::LocalGet(4), cast(native), W::LocalGet(0)]);
                code.push(W::StructSet {
                    struct_type_index: native,
                    field_index: locking::OWNER,
                });
                code.push(W::LocalGet(4));
                vec![PAYLOAD]
            }
            Self::RunTask => run_task(file, linker, &mut code)?,
            Self::Future(method) => return method.emit(linker, code),
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(in crate::wasm::bytecode::filesystem::path) fn class_signature(
    owner: &str,
) -> Option<&'static str> {
    (owner == "java/nio/channels/CompletionHandler")
        .then_some("<V:Ljava/lang/Object;A:Ljava/lang/Object;>Ljava/lang/Object;")
}

pub(in crate::wasm::bytecode::filesystem::path) fn signature(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static str> {
    match (owner, name, descriptor) {
        ("java/nio/channels/AsynchronousByteChannel", "read" | "write", BYTE_TRANSFER) => {
            Some("(Ljava/nio/ByteBuffer;)Ljava/util/concurrent/Future<Ljava/lang/Integer;>;")
        }
        ("java/nio/channels/AsynchronousByteChannel", "read" | "write", BYTE_HANDLER) => Some(
            "<A:Ljava/lang/Object;>(Ljava/nio/ByteBuffer;TA;Ljava/nio/channels/CompletionHandler<Ljava/lang/Integer;-TA;>;)V",
        ),
        (
            "java/nio/channels/CompletionHandler",
            "completed",
            "(Ljava/lang/Object;Ljava/lang/Object;)V",
        ) => Some("(TV;TA;)V"),
        (
            "java/nio/channels/CompletionHandler",
            "failed",
            "(Ljava/lang/Throwable;Ljava/lang/Object;)V",
        ) => Some("(Ljava/lang/Throwable;TA;)V"),
        _ => None,
    }
}

fn control<R: Read + Seek>(
    channel: u32,
    file: u32,
    operation: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let backing = if operation == state::SIZE { 1 } else { 2 };
    field(channel, BACKING, 0, code);
    code.push(W::LocalSet(backing));
    let base = linker
        .classes
        .load_builtin(builtin(Kind::AbstractInterruptible));
    field(base, CLOSED, backing, code);
    code.push(W::If(BlockType::Empty));
    throw(Builtin::IoException(io::Class::ClosedChannel), linker, code);
    code.push(W::End);
    if operation == state::TRUNCATE {
        nonnegative(1, Some("Negative size"), linker, code);
    }
    field(file, HANDLE, backing, code);
    code.extend([W::RefAsNonNull, W::I32Const(operation)]);
    match operation {
        state::TRUNCATE => code.push(W::LocalGet(1)),
        state::FORCE => code.extend([W::LocalGet(1), W::I64ExtendI32U]),
        _ => code.push(W::I64Const(0)),
    }
    code.extend([
        W::Call(linker.import(Import::NioChannelState)),
        W::LocalTee(backing + 1),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
        W::LocalGet(backing + 1),
        W::I32WrapI64,
        W::LocalSet(backing + 2),
    ]);
    status(backing + 2, linker, code);
    code.push(W::End);
    match operation {
        state::SIZE => code.push(W::LocalGet(backing + 1)),
        state::TRUNCATE => code.push(W::LocalGet(0)),
        _ => {}
    }
    vec![PAYLOAD, ValType::I64, ValType::I32]
}

#[derive(Clone, Copy)]
struct Submission {
    backing: u32,
    future: u32,
    executor: u32,
    work: u32,
    task: u32,
}

impl Submission {
    fn new(base: u32) -> Self {
        Self {
            backing: base,
            future: base + 1,
            executor: base + 2,
            work: base + 3,
            task: base + 4,
        }
    }

    const LOCALS: [ValType; 5] = [PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD];

    fn capture<R: Read + Seek>(
        self,
        channel: u32,
        handler: Option<u32>,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        if let Some(handler) = handler {
            code.extend([W::LocalGet(handler), W::RefIsNull, W::If(BlockType::Empty)]);
            output::throw_message(
                Builtin::NullPointerException,
                "'handler' is null",
                linker,
                code,
            );
            code.push(W::End);
        }
        field(channel, BACKING, 0, code);
        code.push(W::LocalSet(self.backing));
        field(channel, EXECUTOR, 0, code);
        code.push(W::LocalSet(self.executor));
    }

    fn enqueue<R: Read + Seek>(
        self,
        argument: u32,
        callback: Option<(u32, u32)>,
        lock_file: Option<u32>,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let work = linker.builtin_instance(builtin(Kind::AsyncFileTask));
        if callback.is_none() {
            code.extend([W::LocalGet(self.work), W::If(BlockType::Empty)]);
        }
        code.extend([
            W::LocalGet(self.backing),
            W::LocalGet(self.future),
            W::LocalGet(argument),
            W::LocalGet(self.work),
            W::I32Const(0),
        ]);
        if let Some((attachment, handler)) = callback {
            code.extend([W::LocalGet(attachment), W::LocalGet(handler)]);
        } else {
            code.extend([W::RefNull(NULL_REF), W::RefNull(NULL_REF)]);
        }
        code.extend([W::StructNew(work), W::LocalSet(self.task)]);
        if callback.is_some() {
            code.extend([
                W::LocalGet(self.executor),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            start_worker(self.task, self.future, linker, code)?;
            code.push(W::Else);
        }
        let execute = virtual_call(
            Builtin::Sam(sam::EXECUTOR),
            "execute",
            "(Ljava/lang/Runnable;)V",
            linker,
        )?;
        if lock_file.is_some() {
            code.push(W::Block(BlockType::Empty));
            exceptions::open_catch(code);
        }
        code.extend([
            W::LocalGet(self.executor),
            W::LocalGet(self.task),
            W::Call(execute),
        ]);
        if let Some(file) = lock_file {
            code.push(W::Br(2));
            exceptions::close_catch(code);
            code.extend([
                W::LocalSet(self.task),
                W::LocalGet(argument),
                W::I64Const(0),
                W::I64GtS,
                W::If(BlockType::Empty),
            ]);
            file_handle(file, self.backing, code);
            code.extend([
                W::LocalGet(argument),
                W::I32Const(state::LOCK_RELEASE),
                W::Call(linker.import(Import::NioChannelLockState)),
                W::Drop,
                W::End,
                W::LocalGet(self.task),
                W::Throw(TAG),
                W::End,
            ]);
        }
        code.push(W::End);
        if callback.is_none() {
            code.push(W::LocalGet(self.future));
        }
        Ok(())
    }
}

fn transfer<R: Read + Seek>(
    channel: u32,
    file: u32,
    read: bool,
    handler: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let submission = Submission::new(if handler { 5 } else { 3 });
    submission.capture(channel, handler.then_some(4), linker, code);
    nonnegative(2, Some("Negative position"), linker, code);
    check_mode(file, submission.backing, read, linker, code);
    nonnull(1, linker, code);
    let layout = nio::Layout::load(linker)?;
    if read {
        super::check_destination(layout, 1, linker, code);
    }
    let future = linker.builtin_instance(builtin(Kind::AsyncFileFuture));
    code.extend([
        W::RefNull(wasm_encoder::RefType::EXTERNREF.heap_type),
        W::LocalGet(1),
    ]);
    layout.get(1, nio::POSITION, code);
    code.extend([
        W::I32Const(abi::PENDING),
        W::RefNull(NULL_REF),
        W::LocalGet(0),
        W::RefNull(NULL_REF),
        W::StructNew(future),
        W::LocalSet(submission.future),
        W::LocalGet(submission.executor),
        W::RefIsNull,
    ]);
    let base = linker
        .classes
        .load_builtin(builtin(Kind::AbstractInterruptible));
    field(base, CLOSED, submission.backing, code);
    code.push(W::I32Or);
    layout.remaining(1, code);
    code.extend([
        W::I32Eqz,
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(submission.future),
        cast(future),
    ]);
    submit(
        file,
        layout,
        submission.backing,
        1,
        |code| code.push(W::LocalGet(2)),
        |code| code.push(W::I32Const(i32::from(read))),
        false,
        linker,
        code,
    );
    code.extend([
        W::StructSet {
            struct_type_index: future,
            field_index: future::JOB,
        },
        W::Else,
        W::I32Const(if read { READ } else { WRITE }),
        W::LocalSet(submission.work),
        W::End,
    ]);
    submission.enqueue(2, handler.then_some((3, 4)), None, linker, code)?;
    Ok(Submission::LOCALS.to_vec())
}

fn lock<R: Read + Seek>(
    channel: u32,
    file: u32,
    handler: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let base = if handler { 6 } else { 4 };
    let submission = Submission::new(base);
    let token = base + 5;
    let error = base + 6;
    submission.capture(channel, handler.then_some(5), linker, code);
    code.extend([W::LocalGet(3), W::If(BlockType::Empty)]);
    check_mode(file, submission.backing, true, linker, code);
    code.push(W::Else);
    check_mode(file, submission.backing, false, linker, code);
    code.push(W::End);
    let interruptible = linker
        .classes
        .load_builtin(builtin(Kind::AbstractInterruptible));
    field(interruptible, CLOSED, submission.backing, code);
    code.extend([
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(i64::from(state::CLOSED)),
        W::Else,
    ]);
    locking::check_region(1, 2, linker, code);
    locking::normalize_size(1, 2, linker, code);
    file_handle(file, submission.backing, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(linker.import(Import::NioChannelLock)),
        W::End,
        W::LocalTee(token),
        W::I32WrapI64,
        W::LocalSet(error),
        W::LocalGet(token),
        W::I64Const(0),
        W::I64LtS,
        W::LocalGet(error),
        W::I32Const(state::CLOSED),
        W::I32Ne,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        W::I32Const(state::LOCK_OVERLAP),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw(builtin(Kind::OverlappingLock), linker, code);
    code.push(W::End);
    status(error, linker, code);
    code.push(W::End);
    let future = linker.builtin_instance(builtin(Kind::AsyncFileFuture));
    code.extend([
        W::RefNull(wasm_encoder::RefType::EXTERNREF.heap_type),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::I32Const(abi::PENDING),
        W::RefNull(NULL_REF),
        W::LocalGet(0),
        W::LocalGet(token),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    locking::new_lock(0, submission.backing, token, linker, code);
    code.extend([
        W::End,
        W::StructNew(future),
        W::LocalSet(submission.future),
        W::LocalGet(submission.executor),
        W::RefIsNull,
        W::LocalGet(token),
        W::I64Const(0),
        W::I64LtS,
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(submission.future),
        cast(future),
    ]);
    submit_lock(
        file,
        submission.backing,
        |code| code.push(W::LocalGet(token)),
        linker,
        code,
    );
    code.extend([
        W::StructSet {
            struct_type_index: future,
            field_index: future::JOB,
        },
        W::Else,
        W::I32Const(ACQUIRE_LOCK),
        W::LocalSet(submission.work),
        W::End,
    ]);
    submission.enqueue(token, handler.then_some((4, 5)), Some(file), linker, code)?;
    let mut locals = Submission::LOCALS.to_vec();
    locals.extend([ValType::I64, ValType::I32]);
    Ok(locals)
}

fn check_mode<R: Read + Seek>(
    file: u32,
    backing: u32,
    read: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(file, FLAGS, backing, code);
    code.extend([
        W::I32Const(if read { options::READ } else { options::WRITE }),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let exception = if read {
        io::Class::NonReadableChannel
    } else {
        io::Class::NonWritableChannel
    };
    throw(Builtin::IoException(exception), linker, code);
    code.push(W::End);
}

fn file_handle(file: u32, backing: u32, code: &mut Vec<W<'static>>) {
    field(file, HANDLE, backing, code);
    code.push(W::RefAsNonNull);
}

fn submit_lock<R: Read + Seek>(
    file: u32,
    backing: u32,
    token: impl FnOnce(&mut Vec<W<'static>>),
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    file_handle(file, backing, code);
    token(code);
    code.push(W::Call(linker.import(Import::NioAsyncLockSubmit)));
}

fn run_task<R: Read + Seek>(
    file: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FUTURE: u32 = 1;
    const FILE: u32 = 2;
    const BUFFER: u32 = 3;
    const WORK: u32 = 4;
    const HANDLER: u32 = 5;
    const ATTACHMENT: u32 = 6;
    let task = linker.classes.load_builtin(builtin(Kind::AsyncFileTask));
    let future = linker.classes.load_builtin(builtin(Kind::AsyncFileFuture));
    field(task, TASK_STARTED, 0, code);
    code.extend([
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(0),
        cast(task),
        W::I32Const(1),
    ]);
    code.push(W::StructSet {
        struct_type_index: task,
        field_index: TASK_STARTED,
    });
    field(task, TASK_FUTURE, 0, code);
    code.push(W::LocalSet(FUTURE));
    field(task, TASK_WORK, 0, code);
    code.extend([
        W::LocalTee(WORK),
        W::I32Const(WAIT),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    field(task, TASK_FILE, 0, code);
    code.extend([W::LocalSet(FILE), W::LocalGet(FUTURE), cast(future)]);
    code.extend([
        W::LocalGet(WORK),
        W::I32Const(ACQUIRE_LOCK),
        W::I32Eq,
        W::If(BlockType::Result(super::EXTERN)),
    ]);
    submit_lock(
        file,
        FILE,
        |code| field(task, TASK_ARGUMENT, 0, code),
        linker,
        code,
    );
    code.push(W::Else);
    let layout = nio::Layout::load(linker)?;
    field(future, future::BUFFER, FUTURE, code);
    code.push(W::LocalSet(BUFFER));
    submit(
        file,
        layout,
        FILE,
        BUFFER,
        |code| field(task, TASK_ARGUMENT, 0, code),
        |code| code.extend([W::LocalGet(WORK), W::I32Const(READ), W::I32Eq]),
        true,
        linker,
        code,
    );
    code.extend([
        W::End,
        W::StructSet {
            struct_type_index: future,
            field_index: future::JOB,
        },
        W::End,
    ]);
    let mut locals = vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD];
    locals.extend(future::finish_task(future, FUTURE, 7, linker, code)?);
    field(task, TASK_HANDLER, 0, code);
    code.push(W::LocalSet(HANDLER));
    field(task, TASK_ATTACHMENT, 0, code);
    code.push(W::LocalSet(ATTACHMENT));
    future::invoke_handler(future, FUTURE, HANDLER, ATTACHMENT, linker, code)?;
    Ok(locals)
}

pub(super) fn start_worker<R: Read + Seek>(
    task: u32,
    receiver: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let thread = linker.builtin_instance(Builtin::Thread);
    let init = linker
        .construct(
            thread,
            &MethodRef {
                class: Builtin::Thread.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/lang/Runnable;)V".into(),
            },
            thread,
            thread,
        )?
        .context("Thread(Runnable) constructor for asynchronous file completion")?;
    let daemon = virtual_call(Builtin::Thread, "setDaemon", "(Z)V", linker)?;
    let start = virtual_call(Builtin::Thread, "start", "()V", linker)?;
    code.extend([
        W::Call(linker.initialize(thread)),
        W::StructNewDefault(thread),
        W::LocalTee(receiver),
        W::LocalGet(task),
        W::Call(init),
        W::LocalGet(receiver),
        W::I32Const(1),
        W::Call(daemon),
        W::LocalGet(receiver),
        W::Call(start),
    ]);
    Ok(())
}

fn submit<R: Read + Seek>(
    file: u32,
    layout: nio::Layout,
    backing: u32,
    buffer: u32,
    position: impl FnOnce(&mut Vec<W<'static>>),
    read: impl FnOnce(&mut Vec<W<'static>>),
    inline: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(file, HANDLE, backing, code);
    code.push(W::RefAsNonNull);
    layout.positioned_backing(buffer, code);
    layout.remaining(buffer, code);
    position(code);
    read(code);
    code.extend([
        W::I32Const(i32::from(inline)),
        W::Call(linker.import(Import::NioAsyncFileSubmitBuffer)),
    ]);
}
