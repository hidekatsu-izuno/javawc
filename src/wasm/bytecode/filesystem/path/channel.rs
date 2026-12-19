//! FileChannel contracts and the default provider's WASI-backed implementation.

mod adapters;
mod asynchronous;
mod locking;
mod mapping;
pub(in crate::wasm::bytecode) mod socket;
mod transfer;

pub(super) use asynchronous::{
    class_signature as async_class_signature, signature as async_signature,
};
pub(in crate::wasm::bytecode) use mapping::MODES as MAP_MODES;
use transfer::{FROM as TRANSFER_FROM, TO as TRANSFER_TO};

use super::input::CHANNEL_SET;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{
        ABSTRACT, BRIDGE, FINAL, INTERFACE, MethodRef, PROTECTED, PUBLIC, STATIC, SYNTHETIC,
        VARARGS,
    },
    wasm::{
        archive_runtime::{
            Import,
            filesystem::{channel as abi, output as options},
        },
        bytecode::{
            Body, collections, concurrent,
            documents::{field, nonnull, throw, virtual_call},
            exceptions::{self, Builtin, PAYLOAD, TAG, io},
            link::{Linker, NULL_REF},
            nio, sam, streams, threads,
        },
    },
};

use super::{Class, cast, directory, output, system::EXTERN};

const PATH_SYSTEM: &str = "()Ljava/nio/file/FileSystem;";
const SYSTEM_PROVIDER: &str = "()Ljava/nio/file/spi/FileSystemProvider;";
const OPEN_SET: &str = "(Ljava/nio/file/Path;Ljava/util/Set;[Ljava/nio/file/attribute/FileAttribute;)Ljava/nio/channels/FileChannel;";
const OPEN_ARRAY: &str =
    "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/nio/channels/FileChannel;";
const ATTRIBUTES: &str = "[Ljava/nio/file/attribute/FileAttribute;";
const BYTES: &str = "(Ljava/nio/ByteBuffer;)I";
const POSITIONED: &str = "(Ljava/nio/ByteBuffer;J)I";
const VECTOR: &str = "([Ljava/nio/ByteBuffer;II)J";
const FULL_VECTOR: &str = "([Ljava/nio/ByteBuffer;)J";
const FILE: &str = "(J)Ljava/nio/channels/FileChannel;";
const SEEKABLE: &str = "(J)Ljava/nio/channels/SeekableByteChannel;";
const CLOSED: u32 = 0;
const FLAGS: u32 = 1;
// Private to the Wasm channel. Set after opening, never passed as an open option.
const UNINTERRUPTIBLE: i32 = 1 << 30;
pub(super) const HANDLE: u32 = 2;
const OWNER: u32 = 3;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Kind {
    Channel,
    Readable,
    Writable,
    Byte,
    Seekable,
    Scattering,
    Gathering,
    Interruptible,
    AbstractInterruptible,
    File,
    WasiFile,
    Adapters,
    InputAdapter,
    OutputAdapter,
    AsyncInputAdapter,
    AsyncOutputAdapter,
    StreamReader,
    StreamWriter,
    FileLock,
    NativeLock,
    OverlappingLock,
    LockInterrupted,
    AsyncClose,
    ClosedByInterrupt,
    MapMode,
    AsyncChannel,
    AsyncByte,
    AsyncFile,
    WasiAsyncFile,
    AsyncFileFuture,
    AsyncFileTask,
    CompletionHandler,
    Socket(socket::Kind),
}

use Kind::*;

const fn builtin(class: Kind) -> Builtin {
    Builtin::NioPath(Class::Channel(class))
}

impl Kind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Channel => "java/nio/channels/Channel",
            Readable => "java/nio/channels/ReadableByteChannel",
            Writable => "java/nio/channels/WritableByteChannel",
            Byte => "java/nio/channels/ByteChannel",
            Seekable => "java/nio/channels/SeekableByteChannel",
            Scattering => "java/nio/channels/ScatteringByteChannel",
            Gathering => "java/nio/channels/GatheringByteChannel",
            Interruptible => "java/nio/channels/InterruptibleChannel",
            AbstractInterruptible => "java/nio/channels/spi/AbstractInterruptibleChannel",
            File => "java/nio/channels/FileChannel",
            WasiFile => "javawc/internal/WasiFileChannel",
            Adapters => "java/nio/channels/Channels",
            InputAdapter => "javawc/internal/ChannelInputStream",
            OutputAdapter => "javawc/internal/ChannelOutputStream",
            AsyncInputAdapter => "java/nio/channels/Channels$1",
            AsyncOutputAdapter => "java/nio/channels/Channels$2",
            StreamReader => "java/nio/channels/Channels$ReadableByteChannelImpl",
            StreamWriter => "java/nio/channels/Channels$WritableByteChannelImpl",
            FileLock => "java/nio/channels/FileLock",
            NativeLock => "sun/nio/ch/FileLockImpl",
            OverlappingLock => "java/nio/channels/OverlappingFileLockException",
            LockInterrupted => "java/nio/channels/FileLockInterruptionException",
            AsyncClose => "java/nio/channels/AsynchronousCloseException",
            ClosedByInterrupt => "java/nio/channels/ClosedByInterruptException",
            MapMode => "java/nio/channels/FileChannel$MapMode",
            AsyncChannel => "java/nio/channels/AsynchronousChannel",
            AsyncByte => "java/nio/channels/AsynchronousByteChannel",
            AsyncFile => "java/nio/channels/AsynchronousFileChannel",
            WasiAsyncFile => "javawc/internal/WasiAsynchronousFileChannel",
            AsyncFileFuture => "javawc/internal/AsynchronousFileFuture",
            AsyncFileTask => "javawc/internal/AsynchronousFileTask",
            CompletionHandler => "java/nio/channels/CompletionHandler",
            Socket(kind) => kind.name(),
        }
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Socket(kind) => kind.access(),
            AbstractInterruptible | File | FileLock | AsyncFile => PUBLIC | ABSTRACT,
            Adapters => PUBLIC | FINAL,
            StreamReader | StreamWriter | AsyncInputAdapter | AsyncOutputAdapter => 0,
            WasiFile | InputAdapter | OutputAdapter | NativeLock | WasiAsyncFile
            | AsyncFileFuture | AsyncFileTask => FINAL,
            OverlappingLock | LockInterrupted | AsyncClose | ClosedByInterrupt | MapMode => PUBLIC,
            _ => PUBLIC | INTERFACE | ABSTRACT,
        }
    }

    pub(super) fn parent(self) -> Builtin {
        match self {
            Socket(kind) => kind.parent(),
            File | StreamReader | StreamWriter => builtin(AbstractInterruptible),
            WasiFile => builtin(File),
            InputAdapter | AsyncInputAdapter => Builtin::InputStream,
            OutputAdapter | AsyncOutputAdapter => Builtin::OutputStream,
            NativeLock => builtin(FileLock),
            OverlappingLock => Builtin::IllegalStateException,
            LockInterrupted => Builtin::IOException,
            AsyncClose => Builtin::IoException(io::Class::ClosedChannel),
            ClosedByInterrupt => builtin(AsyncClose),
            WasiAsyncFile => builtin(AsyncFile),
            _ => Builtin::Object,
        }
    }

    pub(super) fn interfaces(self) -> &'static [Builtin] {
        match self {
            Socket(kind) => kind.interfaces(),
            Channel => &[Builtin::Closeable],
            Readable | Writable | Interruptible | AsyncChannel => {
                &[Builtin::NioPath(Class::Channel(Channel))]
            }
            Byte => &[
                Builtin::NioPath(Class::Channel(Readable)),
                Builtin::NioPath(Class::Channel(Writable)),
            ],
            Seekable => &[Builtin::NioPath(Class::Channel(Byte))],
            StreamReader => &[Builtin::NioPath(Class::Channel(Readable))],
            StreamWriter => &[Builtin::NioPath(Class::Channel(Writable))],
            Scattering => &[Builtin::NioPath(Class::Channel(Readable))],
            Gathering => &[Builtin::NioPath(Class::Channel(Writable))],
            AbstractInterruptible => &[
                Builtin::NioPath(Class::Channel(Channel)),
                Builtin::NioPath(Class::Channel(Interruptible)),
            ],
            File => &[
                Builtin::NioPath(Class::Channel(Seekable)),
                Builtin::NioPath(Class::Channel(Gathering)),
                Builtin::NioPath(Class::Channel(Scattering)),
            ],
            FileLock => &[Builtin::AutoCloseable],
            AsyncByte | AsyncFile => &[Builtin::NioPath(Class::Channel(AsyncChannel))],
            AsyncFileFuture => &[Builtin::Concurrent(concurrent::Class::Future)],
            AsyncFileTask => &[Builtin::Sam(sam::RUNNABLE)],
            _ => &[],
        }
    }

    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            Socket(kind) => kind.fields(),
            AbstractInterruptible => &[ValType::I32],
            WasiFile => &[ValType::I32, EXTERN, PAYLOAD],
            InputAdapter | OutputAdapter | AsyncInputAdapter | AsyncOutputAdapter => &[PAYLOAD],
            StreamReader | StreamWriter => &[PAYLOAD, PAYLOAD],
            FileLock => locking::FIELDS,
            NativeLock => locking::NATIVE_FIELDS,
            MapMode => mapping::FIELDS,
            WasiAsyncFile => asynchronous::CHANNEL_FIELDS,
            AsyncFileFuture => asynchronous::FUTURE_FIELDS,
            AsyncFileTask => asynchronous::TASK_FIELDS,
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    AbstractClose,
    Init,
    Close,
    IsOpen,
    Begin,
    End,
    Open(bool),
    ProviderOpen(bool),
    Transfer { read: bool, positioned: bool },
    Vector(bool),
    FullVector(bool),
    State(i32),
    Bridge(bool),
    Adapter(adapters::Method),
    Lock(locking::Method),
    Map(mapping::Method),
    Async(asynchronous::Method),
    TransferRange(bool),
    Socket(socket::Method),
}

impl Method {
    pub(super) fn since(self) -> u16 {
        match self {
            Self::Adapter(adapters::Method::Text(_, adapters::Encoding::Charset)) => 10,
            Self::Map(mapping::Method::SegmentFallback | mapping::Method::MapSegment) => 22,
            Self::Socket(method) => method.since(),
            _ => 8,
        }
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| adapters::Method::operation(class, name, descriptor).map(Self::Adapter))
            .or_else(|| locking::Method::operation(class, name, descriptor).map(Self::Lock))
            .or_else(|| mapping::Method::operation(class, name, descriptor).map(Self::Map))
            .or_else(|| asynchronous::Method::find(class, name, descriptor).map(Self::Async))
            .or_else(|| socket::Method::find(class, name, descriptor).map(Self::Socket))
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(adapters::Method::operation_signatures(class))
            .chain(locking::Method::operation_signatures(class))
            .chain(mapping::Method::operation_signatures(class))
            .chain(asynchronous::Method::signatures(class))
            .chain(socket::Method::signatures(class))
    }

    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(Channel), "isOpen", "()Z") => Self::Abstract,
        (Class::Channel(Channel | Interruptible), "close", "()V") => Self::Abstract,
        (Class::Channel(Readable | Seekable | File), "read", BYTES) => Self::Abstract,
        (Class::Channel(Writable | Seekable | File), "write", BYTES) => Self::Abstract,
        (Class::Channel(Seekable | File), "position" | "size", "()J") => Self::Abstract,
        (Class::Channel(Seekable), "position" | "truncate", SEEKABLE) => Self::Abstract,
        (Class::Channel(Scattering | File), "read", VECTOR) => Self::Abstract,
        (Class::Channel(Gathering | File), "write", VECTOR) => Self::Abstract,
        (Class::Channel(Scattering), "read", FULL_VECTOR) => Self::Abstract,
        (Class::Channel(Gathering), "write", FULL_VECTOR) => Self::Abstract,
        (Class::Channel(AbstractInterruptible | File), "<init>", "()V") => Self::Init,
        (Class::Channel(AbstractInterruptible), "close", "()V") => Self::Close,
        (Class::Channel(AbstractInterruptible), "isOpen", "()Z") => Self::IsOpen,
        (Class::Channel(AbstractInterruptible), "begin", "()V") => Self::Begin,
        (Class::Channel(AbstractInterruptible), "end", "(Z)V") => Self::End,
        (Class::Channel(AbstractInterruptible), "implCloseChannel", "()V") => Self::AbstractClose,
        (Class::Channel(File), "open", OPEN_ARRAY) => Self::Open(false),
        (Class::Channel(File), "open", OPEN_SET) => Self::Open(true),
        (Class::Channel(File), "read" | "write", POSITIONED) => Self::Abstract,
        (Class::Channel(File), "position" | "truncate", FILE) => Self::Abstract,
        (Class::Channel(File), "position" | "truncate", SEEKABLE) => Self::Bridge(name == "position"),
        (Class::Channel(File), "force", "(Z)V") => Self::Abstract,
        (Class::Channel(File), "read" | "write", FULL_VECTOR) => Self::FullVector(name == "read"),
        (Class::Channel(File), "transferTo", TRANSFER_TO) => Self::Abstract,
        (Class::Channel(File), "transferFrom", TRANSFER_FROM) => Self::Abstract,
        (Class::Channel(WasiFile), "transferTo", TRANSFER_TO) => Self::TransferRange(false),
        (Class::Channel(WasiFile), "transferFrom", TRANSFER_FROM) => Self::TransferRange(true),
        (Class::Channel(WasiFile), "read" | "write", BYTES) => Self::Transfer { read: name == "read", positioned: false },
        (Class::Channel(WasiFile), "read" | "write", POSITIONED) => Self::Transfer { read: name == "read", positioned: true },
        (Class::Channel(WasiFile), "read" | "write", VECTOR) => Self::Vector(name == "read"),
        (Class::Channel(WasiFile), "position", "()J") => Self::State(abi::POSITION),
        (Class::Channel(WasiFile), "position", FILE) => Self::State(abi::SEEK),
        (Class::Channel(WasiFile), "size", "()J") => Self::State(abi::SIZE),
        (Class::Channel(WasiFile), "truncate", FILE) => Self::State(abi::TRUNCATE),
        (Class::Channel(WasiFile), "force", "(Z)V") => Self::State(abi::FORCE),
        (Class::Channel(WasiFile), "implCloseChannel", "()V") => Self::State(abi::CLOSE),
        (Class::Provider, "newFileChannel", OPEN_SET) => Self::ProviderOpen(false),
        (Class::WasiProvider, "newFileChannel", OPEN_SET) => Self::ProviderOpen(true),
        (Class::WasiProvider, "newByteChannel", CHANNEL_SET) => Self::ProviderOpen(true),
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Adapter(method) => method.access(),
            Self::Lock(method) => method.access(),
            Self::Map(mapping::Method::Abstract) => PUBLIC | ABSTRACT,
            Self::Map(_) => PUBLIC,
            Self::Async(method) => method.access(),
            Self::Socket(method) => method.access(),
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::AbstractClose => PROTECTED | ABSTRACT,
            Self::Init | Self::State(abi::CLOSE) => PROTECTED,
            Self::Begin | Self::End => PROTECTED | FINAL,
            Self::Close | Self::IsOpen | Self::FullVector(_) => PUBLIC | FINAL,
            Self::Open(_) => PUBLIC | STATIC | VARARGS,
            Self::ProviderOpen(_) => PUBLIC | VARARGS,
            Self::Bridge(_) => PUBLIC | BRIDGE | SYNTHETIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        if let Self::Adapter(method) = self {
            return method.emit(linker, code);
        }
        if let Self::Lock(method) = self {
            return method.emit(linker, code);
        }
        if let Self::Map(method) = self {
            return method.emit(linker, code);
        }
        if let Self::Async(method) = self {
            return method.emit(linker, code);
        }
        if let Self::Socket(method) = self {
            return method.emit(linker, code);
        }
        if let Self::TransferRange(from) = self {
            return transfer::emit(from, linker, code);
        }
        let mut locals = Vec::new();
        match self {
            Self::Adapter(_) => unreachable!("adapter method emitted separately"),
            Self::Lock(_) => unreachable!("lock method emitted separately"),
            Self::Map(_) => unreachable!("mapping method emitted separately"),
            Self::Async(_) => unreachable!("async file method emitted separately"),
            Self::Socket(_) => unreachable!("socket method emitted separately"),
            Self::TransferRange(_) => unreachable!("file transfer emitted separately"),
            Self::Abstract | Self::AbstractClose => code.push(W::Unreachable),
            Self::Init => {}
            Self::Close | Self::IsOpen => {
                let channel = linker.classes.load_builtin(builtin(AbstractInterruptible));
                field(channel, CLOSED, 0, &mut code);
                code.push(W::I32Eqz);
                if matches!(self, Self::Close) {
                    let target = MethodRef {
                        class: AbstractInterruptible.name().into(),
                        name: "implCloseChannel".into(),
                        descriptor: "()V".into(),
                    };
                    let (close, _) = linker.virtual_call(channel, &target, false)?;
                    code.extend([
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        cast(channel),
                        W::I32Const(1),
                        W::StructSet {
                            struct_type_index: channel,
                            field_index: CLOSED,
                        },
                        W::LocalGet(0),
                        W::Call(close),
                        W::End,
                    ]);
                }
            }
            Self::Begin => {
                const CURRENT: u32 = 1;
                const FAILURE: u32 = 2;
                let channel = linker.classes.load_builtin(builtin(AbstractInterruptible));
                let thread = linker.classes.load_builtin(Builtin::Thread);
                let target = MethodRef {
                    class: AbstractInterruptible.name().into(),
                    name: "implCloseChannel".into(),
                    descriptor: "()V".into(),
                };
                let (close, _) = linker.virtual_call(channel, &target, false)?;
                let io_error = linker.classes.load_builtin(Builtin::IOException);
                code.extend([W::Call(linker.current_thread()), W::LocalSet(CURRENT)]);
                field(thread, threads::INTERRUPTED, CURRENT, &mut code);
                field(channel, CLOSED, 0, &mut code);
                code.extend([
                    W::I32Eqz,
                    W::I32And,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(channel),
                    W::I32Const(3),
                    W::StructSet {
                        struct_type_index: channel,
                        field_index: CLOSED,
                    },
                    W::Block(BlockType::Empty),
                ]);
                exceptions::open_catch(&mut code);
                code.extend([W::LocalGet(0), W::Call(close), W::Br(2)]);
                exceptions::close_catch(&mut code);
                code.push(W::LocalTee(FAILURE));
                linker.type_test(io_error, &mut code);
                code.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(FAILURE),
                    W::Throw(TAG),
                    W::End,
                    W::End,
                    W::Else,
                ]);
                threads::store(thread, CURRENT, threads::IO_CHANNEL, W::LocalGet(0), &mut code);
                code.push(W::End);
                locals.extend([PAYLOAD, PAYLOAD]);
            }
            Self::End => {
                const CURRENT: u32 = 2;
                const REGISTERED: u32 = 3;
                let channel = linker.classes.load_builtin(builtin(AbstractInterruptible));
                let thread = linker.classes.load_builtin(Builtin::Thread);
                code.extend([W::Call(linker.current_thread()), W::LocalSet(CURRENT)]);
                field(thread, threads::IO_CHANNEL, CURRENT, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::RefEq,
                    W::LocalTee(REGISTERED),
                    W::If(BlockType::Empty),
                ]);
                threads::store(
                    thread,
                    CURRENT,
                    threads::IO_CHANNEL,
                    W::RefNull(NULL_REF),
                    &mut code,
                );
                code.push(W::End);
                field(channel, CLOSED, 0, &mut code);
                code.extend([
                    W::I32Const(2),
                    W::I32And,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(channel),
                    W::I32Const(1),
                    W::StructSet {
                        struct_type_index: channel,
                        field_index: CLOSED,
                    },
                ]);
                throw(builtin(ClosedByInterrupt), linker, &mut code);
                code.push(W::End);
                code.extend([W::LocalGet(REGISTERED), W::I32Eqz]);
                field(thread, threads::INTERRUPTED, CURRENT, &mut code);
                code.push(W::I32And);
                field(channel, CLOSED, 0, &mut code);
                code.extend([W::I32Const(1), W::I32And, W::I32And, W::If(BlockType::Empty)]);
                throw(builtin(ClosedByInterrupt), linker, &mut code);
                code.extend([W::End, W::LocalGet(1), W::I32Eqz]);
                field(channel, CLOSED, 0, &mut code);
                code.extend([W::I32Const(1), W::I32And, W::I32And, W::If(BlockType::Empty)]);
                throw(builtin(AsyncClose), linker, &mut code);
                code.push(W::End);
                locals.extend([PAYLOAD, ValType::I32]);
            }
            Self::Open(true) => provider_open("newFileChannel", OPEN_SET, linker, &mut code)?,
            Self::Open(false) => {
                open_varargs(false, linker, &mut code)?;
                locals.push(PAYLOAD);
            }
            Self::ProviderOpen(true) => locals = open_wasi(linker, &mut code)?,
            Self::ProviderOpen(false) => {
                throw(Builtin::UnsupportedOperationException, linker, &mut code)
            }
            Self::Bridge(position) => code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(
                    builtin(File),
                    if position { "position" } else { "truncate" },
                    FILE,
                    linker,
                )?),
            ]),
            Self::Transfer { read, positioned } => {
                if positioned {
                    nonnull(1, linker, &mut code);
                    nonnegative(2, Some("Negative position"), linker, &mut code);
                }
                check_open(linker, &mut code);
                check_mode(read, linker, &mut code);
                check_file_interrupted(linker, &mut code)?;
                nonnull(1, linker, &mut code);
                let length = if positioned { 3 } else { 2 };
                let count = length + 1;
                let layout = nio::Layout::load(linker)?;
                if read {
                    check_destination(layout, 1, linker, &mut code);
                }
                layout.remaining(1, &mut code);
                code.push(W::LocalSet(length));
                if positioned {
                    transfer(
                        read,
                        1,
                        length,
                        W::LocalGet(2),
                        count,
                        layout,
                        linker,
                        &mut code,
                    );
                } else {
                    transfer(
                        read,
                        1,
                        length,
                        W::I64Const(-1),
                        count,
                        layout,
                        linker,
                        &mut code,
                    );
                }
                code.push(W::LocalGet(count));
                locals.extend([ValType::I32, ValType::I32]);
            }
            Self::State(operation) => {
                if operation == abi::CLOSE {
                    const OWNER_LOCAL: u32 = 3;
                    let file = linker.classes.load_builtin(builtin(WasiFile));
                    field(file, OWNER, 0, &mut code);
                    code.extend([
                        W::LocalTee(OWNER_LOCAL),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    super::descriptor::close_owner(OWNER_LOCAL, linker, &mut code)?;
                    code.extend([W::Return, W::End]);
                }
                if operation != abi::CLOSE {
                    check_open(linker, &mut code);
                }
                if operation == abi::SEEK || operation == abi::TRUNCATE {
                    nonnegative(
                        1,
                        (operation == abi::TRUNCATE).then_some("Negative size"),
                        linker,
                        &mut code,
                    );
                }
                if operation == abi::TRUNCATE {
                    check_mode(false, linker, &mut code);
                }
                if operation != abi::CLOSE {
                    check_file_interrupted(linker, &mut code)?;
                }
                handle(linker, &mut code);
                code.push(W::I32Const(operation));
                code.extend(match operation {
                    abi::SEEK | abi::TRUNCATE => vec![W::LocalGet(1)],
                    abi::FORCE => vec![W::LocalGet(1), W::I64ExtendI32U],
                    _ => vec![W::I64Const(0)],
                });
                code.push(W::Call(linker.import(Import::NioChannelState)));
                let result = if matches!(operation, abi::SEEK | abi::TRUNCATE | abi::FORCE) {
                    2
                } else {
                    1
                };
                code.extend([
                    W::LocalTee(result),
                    W::I64Const(i64::from(abi::CLOSED)),
                    W::I64Eq,
                    W::If(BlockType::Empty),
                ]);
                output::throw_message(
                    Builtin::IOException,
                    "Bad file descriptor",
                    linker,
                    &mut code,
                );
                code.extend([
                    W::End,
                    W::LocalGet(result),
                    W::I64Const(0),
                    W::I64LtS,
                    W::If(BlockType::Empty),
                ]);
                code.extend([W::LocalGet(result), W::I32WrapI64, W::LocalSet(result + 1)]);
                status(result + 1, linker, &mut code);
                code.push(W::End);
                match operation {
                    abi::SIZE | abi::POSITION => code.push(W::LocalGet(result)),
                    abi::SEEK | abi::TRUNCATE => code.push(W::LocalGet(0)),
                    _ => {}
                }
                locals.extend([ValType::I64, ValType::I32]);
                if operation == abi::CLOSE {
                    locals.push(PAYLOAD);
                }
            }
            Self::FullVector(read) => {
                let array = linker.classes.load("[Ljava/nio/ByteBuffer;")?;
                nonnull(1, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(array),
                    W::ArrayLen,
                    W::Call(virtual_call(builtin(File), io_name(read), VECTOR, linker)?),
                ]);
            }
            Self::Vector(read) => locals = vector(read, linker, &mut code)?,
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn provider_open<R: Read + Seek>(
    method: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    provider_for(0, linker, code)?;
    let open = virtual_call(
        Builtin::NioPath(Class::Provider),
        method,
        descriptor,
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(open),
    ]);
    Ok(())
}

pub(super) fn provider_for<R: Read + Seek>(
    path: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(path, linker, code);
    let system = virtual_call(
        Builtin::NioPath(Class::Path),
        "getFileSystem",
        PATH_SYSTEM,
        linker,
    )?;
    let provider = virtual_call(
        Builtin::NioPath(Class::FileSystem),
        "provider",
        SYSTEM_PROVIDER,
        linker,
    )?;
    code.extend([W::LocalGet(path), W::Call(system), W::Call(provider)]);
    Ok(())
}

pub(super) fn open_varargs<R: Read + Seek>(
    bytes: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const SET: u32 = 2;
    option_set(SET, bytes, linker, code)?;
    let attributes = linker.classes.load(ATTRIBUTES)?;
    let (owner, name, descriptor) = if bytes {
        (Class::Files.name(), "newByteChannel", CHANNEL_SET)
    } else {
        (File.name(), "open", OPEN_SET)
    };
    let open = linker.call(
        0,
        &MethodRef {
            class: owner.into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(SET),
        W::I32Const(0),
        W::ArrayNewDefault(attributes),
        W::Call(open),
    ]);
    Ok(())
}

fn option_set<R: Read + Seek>(
    set: u32,
    bytes: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let arrays = Builtin::Streams(streams::Class::Arrays);
    let list = linker.call(
        0,
        &MethodRef {
            class: arrays.name().into(),
            name: "asList".into(),
            descriptor: "([Ljava/lang/Object;)Ljava/util/List;".into(),
        },
        false,
    )?;
    let hash_set = Builtin::Collections(collections::Class::HashSet);
    let class = linker.builtin_instance(hash_set);
    let init = linker
        .construct(
            class,
            &MethodRef {
                class: hash_set.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/util/Collection;)V".into(),
            },
            class,
            class,
        )?
        .expect("HashSet constructor");
    nonnull(1, linker, code);
    if bytes {
        let collection = collections::Class::Collections;
        let empty = linker.call(
            0,
            &MethodRef {
                class: collection.name().into(),
                name: "emptySet".into(),
                descriptor: "()Ljava/util/Set;".into(),
            },
            false,
        )?;
        let options = linker.classes.load("[Ljava/nio/file/OpenOption;")?;
        code.extend([
            W::LocalGet(1),
            cast(options),
            W::ArrayLen,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::Call(empty),
            W::LocalSet(set),
            W::Else,
        ]);
    }
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(set),
        W::LocalGet(1),
        W::Call(list),
        W::Call(init),
    ]);
    if bytes {
        code.push(W::End);
    }
    Ok(())
}

fn open_wasi<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ATTRIBUTE: u32 = 4;
    directory::check_attributes(3, ATTRIBUTE, linker, code)?;
    let mut locals = vec![PAYLOAD];
    locals.extend(output::open_native_channel(
        1,
        2,
        ATTRIBUTE + 1,
        linker,
        code,
    )?);
    Ok(locals)
}

fn check_open<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let channel = linker.classes.load_builtin(builtin(AbstractInterruptible));
    field(channel, CLOSED, 0, code);
    code.push(W::If(BlockType::Empty));
    throw(Builtin::IoException(io::Class::ClosedChannel), linker, code);
    code.push(W::End);
}

/// JDK file helpers disable interruptible channel I/O on their own file channels.
/// Explicit Channels adapters and channels supplied by other providers are unchanged.
pub(super) fn mark_stream_channel<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if linker.classes.target_release() < 11 {
        return;
    }
    let file = linker.classes.load_builtin(builtin(WasiFile));
    code.extend([
        W::LocalGet(local),
        W::RefTestNonNull(HeapType::Concrete(file)),
        W::If(BlockType::Empty),
        W::LocalGet(local),
        cast(file),
    ]);
    field(file, FLAGS, local, code);
    code.extend([
        W::I32Const(UNINTERRUPTIBLE),
        W::I32Or,
        W::StructSet {
            struct_type_index: file,
            field_index: FLAGS,
        },
        W::End,
    ]);
}

fn check_file_interrupted<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if linker.classes.target_release() < 11 {
        return check_interrupted(linker, code);
    }
    let file = linker.classes.load_builtin(builtin(WasiFile));
    field(file, FLAGS, 0, code);
    code.extend([
        W::I32Const(UNINTERRUPTIBLE),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    check_interrupted(linker, code)?;
    code.push(W::End);
    Ok(())
}

fn check_interrupted<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let thread = linker.classes.load_builtin(Builtin::Thread);
    code.extend([
        W::Call(linker.current_thread()),
        cast(thread),
        W::StructGet {
            struct_type_index: thread,
            field_index: threads::INTERRUPTED,
        },
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(
            builtin(AbstractInterruptible),
            "close",
            "()V",
            linker,
        )?),
    ]);
    throw(builtin(ClosedByInterrupt), linker, code);
    code.push(W::End);
    Ok(())
}

fn check_mode<R: Read + Seek>(read: bool, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let channel = linker.classes.load_builtin(builtin(WasiFile));
    field(channel, FLAGS, 0, code);
    let mask = if read {
        options::READ
    } else {
        options::WRITE | options::APPEND
    };
    code.extend([W::I32Const(mask), W::I32And, W::I32Eqz]);
    code.push(W::If(BlockType::Empty));
    let kind = if read {
        io::Class::NonReadableChannel
    } else {
        io::Class::NonWritableChannel
    };
    throw(Builtin::IoException(kind), linker, code);
    code.push(W::End);
}

fn nonnegative<R: Read + Seek>(
    value: u32,
    message: Option<&str>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(value),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
    ]);
    if let Some(message) = message {
        output::throw_message(Builtin::IllegalArgumentException, message, linker, code);
    } else {
        throw(Builtin::IllegalArgumentException, linker, code);
    }
    code.push(W::End);
}

fn check_destination<R: Read + Seek>(
    layout: nio::Layout,
    destination: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    layout.read_only(destination, code);
    code.push(W::If(BlockType::Empty));
    output::throw_message(
        Builtin::IllegalArgumentException,
        "Read-only buffer",
        linker,
        code,
    );
    code.push(W::End);
}

fn handle<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let channel = linker.classes.load_builtin(builtin(WasiFile));
    field(channel, HANDLE, 0, code);
    code.push(W::RefAsNonNull);
}

fn status<R: Read + Seek>(result: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    for (status, exception) in [
        (abi::CLOSED, io::Class::ClosedChannel),
        (abi::NOT_READABLE, io::Class::NonReadableChannel),
        (abi::NOT_WRITABLE, io::Class::NonWritableChannel),
    ] {
        code.extend([
            W::LocalGet(result),
            W::I32Const(status),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IoException(exception), linker, code);
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(result),
        W::I32Const(abi::IS_DIRECTORY),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    output::throw_message(Builtin::IOException, "Is a directory", linker, code);
    code.push(W::End);
    throw(Builtin::IOException, linker, code);
}

fn transfer<R: Read + Seek>(
    read: bool,
    buffer: u32,
    length: u32,
    offset: W<'static>,
    result: u32,
    layout: nio::Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    handle(linker, code);
    layout.positioned_backing(buffer, code);
    code.extend([
        W::LocalGet(length),
        offset,
        W::I32Const(i32::from(read)),
        W::Call(linker.import(Import::NioChannelTransferBuffer)),
        W::LocalTee(result),
        W::I32Const(abi::EOF),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(result),
        W::I32Const(abi::CLOSED),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    output::throw_message(Builtin::IOException, "Bad file descriptor", linker, code);
    code.push(W::End);
    status(result, linker, code);
    code.extend([
        W::End,
        W::LocalGet(result),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
    ]);
    layout.set(buffer, nio::POSITION, code, |code| {
        layout.get(buffer, nio::POSITION, code);
        code.extend([W::LocalGet(result), W::I32Add]);
    });
    code.push(W::End);
}

fn io_name(read: bool) -> &'static str {
    if read { "read" } else { "write" }
}

fn vector<R: Read + Seek>(
    read: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const END: u32 = 4;
    const INDEX: u32 = 5;
    const BUFFER: u32 = 6;
    const LENGTH: u32 = 7;
    const COUNT: u32 = 8;
    const TOTAL: u32 = 9;
    let array = linker.classes.load("[Ljava/nio/ByteBuffer;")?;
    let layout = nio::Layout::load(linker)?;
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(3),
        W::I32Or,
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(2),
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::LocalGet(3),
        W::I32Sub,
        W::I32GtS,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IndexOutOfBoundsException, linker, code);
    code.push(W::End);
    check_open(linker, code);
    check_mode(read, linker, code);
    check_file_interrupted(linker, code)?;
    code.extend([W::LocalGet(2), W::LocalGet(3), W::I32Add, W::LocalSet(END)]);
    // Validate all selected buffers before transferring the first byte.
    for validate in [true, false] {
        code.extend([
            W::LocalGet(2),
            W::LocalSet(INDEX),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
            W::LocalGet(END),
            W::I32Eq,
            W::BrIf(1),
            W::LocalGet(1),
            cast(array),
            W::LocalGet(INDEX),
            W::ArrayGet(array),
            W::LocalSet(BUFFER),
        ]);
        if validate {
            nonnull(BUFFER, linker, code);
            if read {
                check_destination(layout, BUFFER, linker, code);
            }
        } else {
            layout.remaining(BUFFER, code);
            code.extend([W::LocalTee(LENGTH), W::If(BlockType::Empty)]);
            transfer(
                read,
                BUFFER,
                LENGTH,
                W::I64Const(-1),
                COUNT,
                layout,
                linker,
                code,
            );
            code.extend([
                W::LocalGet(COUNT),
                W::I32Const(abi::EOF),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(TOTAL),
                W::I64Eqz,
                W::If(BlockType::Empty),
                W::I64Const(-1),
                W::Return,
                W::End,
                W::Br(3),
                W::End,
                W::LocalGet(TOTAL),
                W::LocalGet(COUNT),
                W::I64ExtendI32U,
                W::I64Add,
                W::LocalSet(TOTAL),
                W::LocalGet(COUNT),
                W::LocalGet(LENGTH),
                W::I32LtU,
                W::BrIf(2),
                W::End,
            ]);
        }
        code.extend([
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    code.push(W::LocalGet(TOTAL));
    Ok(vec![
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I64,
    ])
}
