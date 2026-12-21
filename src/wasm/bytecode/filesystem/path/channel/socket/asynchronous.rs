//! Asynchronous TCP channel submission and completion over guest-owned sockets.

pub(super) mod group;
mod listener;
mod operation;

use super::super::{Class, Import, Kind as ChannelKind, check_destination, nonnull, output};
use super::provider::{ASYNC_PROVIDER, async_provider};
use super::{
    ADDRESS, Kind, NETWORK_ARG, SOCKET_ARG, builtin, cast_heap, fail_if, field, virtual_call,
};
use anyhow::{Context, Result};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, BRIDGE, FINAL, MethodRef, PROTECTED, PUBLIC, STATIC, SYNTHETIC},
    wasm::bytecode::{
        Body, concurrent,
        documents::cast,
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::{Linker, NULL_REF},
        nio,
    },
};

const SOCKET: &str = "()Ljava/nio/channels/SocketChannel;";
const ASYNC: &str = "()Ljava/nio/channels/AsynchronousSocketChannel;";
const OPEN_GROUP: &str =
    "(Ljava/nio/channels/AsynchronousChannelGroup;)Ljava/nio/channels/AsynchronousSocketChannel;";
const ASYNC_BIND: &str = "(Ljava/net/SocketAddress;)Ljava/nio/channels/AsynchronousSocketChannel;";
const CONNECT: &str = "(Ljava/net/SocketAddress;)Ljava/util/concurrent/Future;";
const CONNECT_HANDLER: &str =
    "(Ljava/net/SocketAddress;Ljava/lang/Object;Ljava/nio/channels/CompletionHandler;)V";
const BUFFER: &str = "(Ljava/nio/ByteBuffer;)Ljava/util/concurrent/Future;";
const BUFFER_HANDLER: &str =
    "(Ljava/nio/ByteBuffer;Ljava/lang/Object;Ljava/nio/channels/CompletionHandler;)V";
const BUFFER_TIMED: &str = "(Ljava/nio/ByteBuffer;JLjava/util/concurrent/TimeUnit;Ljava/lang/Object;Ljava/nio/channels/CompletionHandler;)V";
const BUFFER_VECTOR: &str = "([Ljava/nio/ByteBuffer;IIJLjava/util/concurrent/TimeUnit;Ljava/lang/Object;Ljava/nio/channels/CompletionHandler;)V";
const GET: &str = "()Ljava/lang/Object;";
const TASK: Builtin = Builtin::Concurrent(concurrent::Class::FutureTask);
const TIME_UNIT: Builtin = Builtin::Concurrent(concurrent::Class::TimeUnit);
const PROVIDER_INIT: &str = "(Ljava/nio/channels/spi/AsynchronousChannelProvider;)V";
const PROVIDER: u32 = 0;
pub(super) const BACKING: u32 = 1;
const PENDING: u32 = 2;
const GROUP: u32 = 3;
const TIMED_OUT: u32 = 4;

pub(super) const CHANNEL_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32];
pub(super) const OPERATION_FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I64,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
];
pub(super) const WORK_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Work {
    Connect = 0,
    Read = 1,
    Write = 2,
    Accept = 3,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    ProviderInit(Kind),
    Provider(Kind),
    Open(bool),
    Submit(Work, Submission),
    SimpleHandler(bool),
    Bind,
    BridgeBind,
    HalfClose(bool),
    Endpoint(bool),
    IsOpen,
    Close,
    Call,
    Run,
    Group(group::Method),
    Server(listener::Method),
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Submission {
    Future,
    Handler,
    Timed,
    Vector,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(ChannelKind::Socket(Kind::AsyncSocket)), "<init>", PROVIDER_INIT) => Self::ProviderInit(Kind::AsyncSocket),
        (Class::Channel(ChannelKind::Socket(Kind::AsyncSocket)), "provider", ASYNC_PROVIDER) => Self::Provider(Kind::AsyncSocket),
        (Class::Channel(ChannelKind::Socket(Kind::AsyncServer)), "<init>", PROVIDER_INIT) => Self::ProviderInit(Kind::AsyncServer),
        (Class::Channel(ChannelKind::Socket(Kind::AsyncServer)), "provider", ASYNC_PROVIDER) => Self::Provider(Kind::AsyncServer),
        (Class::Channel(ChannelKind::Socket(Kind::AsyncGroup)), "<init>", PROVIDER_INIT) => Self::ProviderInit(Kind::AsyncGroup),
        (Class::Channel(ChannelKind::Socket(Kind::AsyncGroup)), "provider", ASYNC_PROVIDER) => Self::Provider(Kind::AsyncGroup),
        (Class::Channel(ChannelKind::Socket(Kind::AsyncSocket)), "open", ASYNC | OPEN_GROUP) => Self::Open(descriptor == OPEN_GROUP),
        (Class::Channel(ChannelKind::Socket(Kind::AsyncSocket)), "connect", CONNECT | CONNECT_HANDLER) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncSocket)), "read" | "write", BUFFER | BUFFER_TIMED | BUFFER_VECTOR) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncSocket)), "read" | "write", BUFFER_HANDLER) => Self::SimpleHandler(name == "read"),
        (Class::Channel(ChannelKind::Socket(Kind::AsyncSocket)), "bind", ASYNC_BIND) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncSocket)), "bind", NETWORK_ARG) => Self::BridgeBind,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncSocket)), "shutdownInput" | "shutdownOutput", ASYNC) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncSocket)), "getLocalAddress" | "getRemoteAddress", ADDRESS) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncSocket)), "connect", CONNECT | CONNECT_HANDLER) => Self::Submit(Work::Connect, if descriptor == CONNECT { Submission::Future } else { Submission::Handler }),
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncSocket)), "read" | "write", BUFFER | BUFFER_TIMED | BUFFER_VECTOR) => Self::Submit(if name == "read" { Work::Read } else { Work::Write }, match descriptor { BUFFER => Submission::Future, BUFFER_TIMED => Submission::Timed, _ => Submission::Vector }),
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncSocket)), "bind", ASYNC_BIND) => Self::Bind,
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncSocket)), "shutdownInput" | "shutdownOutput", ASYNC) => Self::HalfClose(name == "shutdownInput"),
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncSocket)), "getLocalAddress" | "getRemoteAddress", ADDRESS) => Self::Endpoint(name == "getRemoteAddress"),
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncSocket)), "isOpen", "()Z") => Self::IsOpen,
        (Class::Channel(ChannelKind::Socket(Kind::NativeAsyncSocket)), "close", "()V") => Self::Close,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncSocketOperation)), "call", GET) => Self::Call,
        (Class::Channel(ChannelKind::Socket(Kind::AsyncSocketTask)), "run", "()V") => Self::Run,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| listener::Method::operation(class, name, descriptor).map(Self::Server))
            .or_else(|| group::Method::operation(class, name, descriptor).map(Self::Group))
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(listener::Method::operation_signatures(class))
            .chain(group::Method::operation_signatures(class))
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::ProviderInit(_) => PROTECTED,
            Self::Provider(_) => PUBLIC | FINAL,
            Self::Server(method) => method.access(),
            Self::Group(method) => method.access(),
            Self::Open(_) => PUBLIC | STATIC,
            Self::SimpleHandler(_) => PUBLIC | FINAL,
            Self::BridgeBind => PUBLIC | BRIDGE | SYNTHETIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let native = linker
            .classes
            .load_builtin(builtin(Kind::NativeAsyncSocket));
        let locals = match self {
            Self::Server(method) => return method.emit(linker, code),
            Self::Group(method) => return method.emit(linker, code),
            Self::Abstract => {
                code.push(W::Unreachable);
                vec![]
            }
            Self::ProviderInit(kind) => {
                let class = linker.classes.load_builtin(builtin(kind));
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: PROVIDER,
                    },
                ]);
                vec![]
            }
            Self::Provider(kind) => {
                field(
                    linker.classes.load_builtin(builtin(kind)),
                    PROVIDER,
                    0,
                    &mut code,
                );
                vec![]
            }
            Self::Open(grouped) => {
                open(false, grouped, linker, &mut code)?;
                vec![]
            }
            Self::Submit(kind, mode) => submit(native, kind, mode, linker, &mut code)?,
            Self::SimpleHandler(read) => {
                let nanos = linker.object_constant(TIME_UNIT, "NANOSECONDS");
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I64Const(0),
                    W::Call(linker.initialize(nanos.owner)),
                    W::GlobalGet(nanos.index),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(virtual_call(
                        builtin(Kind::AsyncSocket),
                        if read { "read" } else { "write" },
                        BUFFER_TIMED,
                        linker,
                    )?),
                ]);
                vec![]
            }
            Self::Bind | Self::HalfClose(_) => {
                field(native, BACKING, 0, &mut code);
                let (name, descriptor) = match self {
                    Self::Bind => {
                        code.push(W::LocalGet(1));
                        ("bind", SOCKET_ARG)
                    }
                    Self::HalfClose(true) => ("shutdownInput", SOCKET),
                    Self::HalfClose(false) => ("shutdownOutput", SOCKET),
                    _ => unreachable!(),
                };
                code.extend([
                    W::Call(socket_call(name, descriptor, linker)?),
                    W::Drop,
                    W::LocalGet(0),
                ]);
                vec![]
            }
            Self::BridgeBind => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        builtin(Kind::AsyncSocket),
                        "bind",
                        ASYNC_BIND,
                        linker,
                    )?),
                ]);
                vec![]
            }
            Self::Endpoint(remote) => {
                field(native, BACKING, 0, &mut code);
                code.push(W::Call(socket_call(
                    if remote {
                        "getRemoteAddress"
                    } else {
                        "getLocalAddress"
                    },
                    ADDRESS,
                    linker,
                )?));
                vec![]
            }
            Self::IsOpen => {
                field(native, BACKING, 0, &mut code);
                let channel = super::super::builtin(ChannelKind::AbstractInterruptible);
                code.push(W::Call(virtual_call(channel, "isOpen", "()Z", linker)?));
                vec![]
            }
            Self::Close => close_member(native, linker, &mut code)?,
            Self::Call => operation::call(native, linker, &mut code)?,
            Self::Run => operation::run(linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn pending_array<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    linker.classes.load("[Ljava/lang/Object;")
}

pub(super) const SERVER_FIELDS: &[ValType] = listener::FIELDS;

// Static open(group) must honor the provider installed by a custom
// group's protected constructor. A null group selects the default SPI.
fn open<R: Read + Seek>(
    server: bool,
    grouped: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if grouped {
        code.extend([
            W::LocalGet(0),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        async_provider(linker, code)?;
        code.push(W::Else);
        field(
            linker.classes.load_builtin(builtin(Kind::AsyncGroup)),
            PROVIDER,
            0,
            code,
        );
        code.extend([W::End, W::LocalGet(0)]);
    } else {
        async_provider(linker, code)?;
        code.push(W::RefNull(NULL_REF));
    }
    let (name, desc) = if server {
        ("openAsynchronousServerSocketChannel", listener::OPEN_GROUP)
    } else {
        ("openAsynchronousSocketChannel", OPEN_GROUP)
    };
    code.push(W::Call(virtual_call(
        builtin(Kind::AsyncProvider),
        name,
        desc,
        linker,
    )?));
    Ok(())
}

pub(super) fn open_for_provider<R: Read + Seek>(
    server: bool,
    provider: u32,
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let fd = owner + 1;
    group::check_open(owner, linker, code)?;
    code.push(W::LocalGet(provider));
    super::open_for_options(server, fd, linker, code)?;
    wrap_socket(server, owner, fd + 1, linker, code)?;
    Ok(vec![ValType::I32, PAYLOAD])
}

// Stack on entry: provider, underlying socket channel. Accepted sockets
// retain their listener's provider and group.
fn wrap_socket<R: Read + Seek>(
    server: bool,
    owner: u32,
    channel: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let kind = if server {
        Kind::NativeAsyncServer
    } else {
        Kind::NativeAsyncSocket
    };
    let native = linker.builtin_instance(builtin(kind));
    let array = pending_array(linker)?;
    code.extend([
        W::I32Const(if server { Work::Accept as i32 + 1 } else { 3 }),
        W::ArrayNewDefault(array),
        W::LocalGet(owner),
    ]);
    if !server {
        code.push(W::I32Const(0));
    }
    code.extend([W::StructNew(native), W::LocalSet(channel)]);
    group::attach(owner, channel, linker, code)?;
    code.push(W::LocalGet(channel));
    Ok(())
}

fn close_member<R: Read + Seek>(
    native: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FAILURE: u32 = 1;
    const OWNER: u32 = 2;
    let channel = super::super::builtin(ChannelKind::AbstractInterruptible);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    field(native, BACKING, 0, code);
    code.extend([
        W::Call(virtual_call(channel, "close", "()V", linker)?),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([W::LocalSet(FAILURE), W::End]);
    group::detach(native, GROUP, OWNER, linker, code)?;
    code.extend([
        W::LocalGet(FAILURE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(vec![PAYLOAD; 2])
}

fn socket_call<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    virtual_call(builtin(Kind::Socket), name, descriptor, linker)
}

fn submit<R: Read + Seek>(
    native: u32,
    kind: Work,
    mode: Submission,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let handler = match mode {
        Submission::Future => None,
        Submission::Handler => Some([2, 3]),
        Submission::Timed => Some([4, 5]),
        Submission::Vector => Some([6, 7]),
    };
    let operation = handler.map_or(2, |[_, handler]| handler + 1);
    let task = operation + 2;
    let deadline = operation + 4;
    nonnull(1, linker, code);
    if let Some([_, handler]) = handler {
        nonnull(handler, linker, code);
    }
    let timing = match mode {
        Submission::Timed => Some([2, 3]),
        Submission::Vector => Some([4, 5]),
        _ => None,
    };
    let vector = matches!(mode, Submission::Vector);
    if matches!(kind, Work::Connect) {
        validate_address(linker, code)?;
        field(native, BACKING, 0, code);
        code.push(W::Call(socket_call("isConnected", "()Z", linker)?));
        fail_if(builtin(Kind::AlreadyConnected), linker, code);
    } else {
        if vector {
            snapshot_vector(task, matches!(kind, Work::Read), linker, code)?;
        } else if matches!(kind, Work::Read) {
            check_destination(nio::Layout::load(linker)?, 1, linker, code);
        }
        field(native, BACKING, 0, code);
        code.extend([
            W::Call(socket_call("isOpen", "()Z", linker)?),
            W::If(BlockType::Empty),
        ]);
        field(native, BACKING, 0, code);
        code.extend([
            W::Call(socket_call("isConnected", "()Z", linker)?),
            W::I32Eqz,
        ]);
        fail_if(builtin(Kind::NotConnected), linker, code);
        field(native, TIMED_OUT, 0, code);
        code.extend([
            W::I32Const(1 << kind as i32),
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        let message = if matches!(kind, Work::Read) {
            "Reading not allowed due to timeout or cancellation"
        } else {
            "Writing not allowed due to timeout or cancellation"
        };
        output::throw_message(Builtin::IllegalStateException, message, linker, code);
        code.extend([W::End, W::End]);
    }

    if let Some(arguments) = timing {
        absolute_deadline(deadline, arguments, linker, code)?;
    }
    let mut locals = submit_operation(
        native,
        Request {
            kind,
            argument: W::LocalGet(1),
            handler,
            operation,
            deadline: timing.map(|_| deadline),
            count: vector.then_some(3),
            open: W::I32Const(1),
        },
        linker,
        code,
    )?;
    if timing.is_some() {
        locals.push(ValType::I64);
    }
    Ok(locals)
}

struct Request {
    kind: Work,
    argument: W<'static>,
    handler: Option<[u32; 2]>,
    operation: u32,
    deadline: Option<u32>,
    count: Option<u32>,
    open: W<'static>,
}

fn submit_operation<R: Read + Seek>(
    native: u32,
    request: Request,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Request {
        kind,
        argument,
        handler,
        operation,
        deadline,
        count,
        open,
    } = request;
    let future = operation + 1;
    let task = operation + 2;
    let worker = operation + 3;
    let array = pending_array(linker)?;
    field(native, PENDING, 0, code);
    code.extend([
        cast(array),
        W::I32Const(kind as i32),
        W::ArrayGet(array),
        W::RefIsNull,
        W::I32Eqz,
    ]);
    fail_if(
        builtin(match kind {
            Work::Connect => Kind::ConnectionPending,
            Work::Read => Kind::ReadPending,
            Work::Write => Kind::WritePending,
            Work::Accept => Kind::AcceptPending,
        }),
        linker,
        code,
    );
    let op = linker.builtin_instance(builtin(Kind::AsyncSocketOperation));
    let work = linker.builtin_instance(builtin(Kind::AsyncSocketTask));
    let future_type = linker.builtin_instance(TASK);
    let init = linker
        .construct(
            native,
            &MethodRef {
                class: TASK.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/util/concurrent/Callable;)V".into(),
            },
            future_type,
            future_type,
        )?
        .context("FutureTask(Callable) for asynchronous TCP")?;
    code.extend([
        W::LocalGet(0),
        argument,
        W::I32Const(kind as i32),
        deadline.map_or(W::I64Const(0), W::LocalGet),
        count.map_or(W::I32Const(-1), W::LocalGet),
    ]);
    field(native, BACKING, 0, code);
    field(native, PENDING, 0, code);
    code.push(open);
    field(native, GROUP, 0, code);
    code.extend([
        W::LocalTee(worker),
        W::StructNew(op),
        W::LocalSet(operation),
    ]);
    code.extend([
        W::StructNewDefault(future_type),
        W::LocalTee(future),
        W::LocalGet(operation),
        W::Call(init),
        W::LocalGet(operation),
        W::LocalGet(future),
        handler.map_or(W::RefNull(NULL_REF), |[attachment, _]| {
            W::LocalGet(attachment)
        }),
        handler.map_or(W::RefNull(NULL_REF), |[_, handler]| W::LocalGet(handler)),
        W::I32Const(0),
        W::StructNew(work),
        W::LocalSet(task),
    ]);
    field(native, PENDING, 0, code);
    code.extend([
        cast(array),
        W::I32Const(kind as i32),
        W::LocalGet(operation),
        W::ArraySet(array),
    ]);
    group::begin(worker, linker, code);
    super::super::asynchronous::start_worker(task, worker, linker, code)?;
    if handler.is_none() {
        code.push(W::LocalGet(future));
    }
    Ok(vec![PAYLOAD; 4])
}

fn absolute_deadline<R: Read + Seek>(
    deadline: u32,
    [timeout, unit]: [u32; 2],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(timeout),
        W::I64Const(0),
        W::I64GtS,
        W::If(BlockType::Empty),
    ]);
    nonnull(unit, linker, code);
    code.extend([
        W::LocalGet(unit),
        W::LocalGet(timeout),
        W::Call(virtual_call(TIME_UNIT, "toNanos", "(J)J", linker)?),
        W::I32Const(1),
        W::Call(linker.import(Import::SystemTime)),
        W::I64Add,
        W::LocalTee(deadline),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
        W::I64Const(i64::MAX),
        W::LocalSet(deadline),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn snapshot_vector<R: Read + Seek>(
    temporary: u32,
    read: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[Ljava/nio/ByteBuffer;")?;
    super::vector_bounds(array, linker, code);
    code.extend([
        W::LocalGet(3),
        W::ArrayNewDefault(array),
        W::LocalTee(temporary),
        cast(array),
        W::I32Const(0),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(2),
        W::LocalGet(3),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(temporary),
        W::LocalSet(1),
        W::I32Const(0),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(3),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(2),
        W::ArrayGet(array),
        W::LocalSet(temporary),
    ]);
    nonnull(temporary, linker, code);
    if read {
        check_destination(nio::Layout::load(linker)?, temporary, linker, code);
    }
    code.extend([
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(2),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn validate_address<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let address = Builtin::Crypto(crate::wasm::bytecode::crypto::Class::InetSocketAddress);
    let class = linker.classes.load_builtin(address);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(cast_heap(class)),
        W::I32Eqz,
    ]);
    fail_if(builtin(Kind::UnsupportedAddress), linker, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(address, "isUnresolved", "()Z", linker)?),
    ]);
    fail_if(builtin(Kind::Unresolved), linker, code);
    Ok(())
}

pub(in crate::wasm::bytecode::filesystem::path) fn signature(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static str> {
    if owner == Kind::AsyncServer.name() {
        return listener::signature(name, descriptor);
    }
    if owner != Kind::AsyncSocket.name() {
        return None;
    }
    match (name, descriptor) {
        ("connect", CONNECT) => {
            Some("(Ljava/net/SocketAddress;)Ljava/util/concurrent/Future<Ljava/lang/Void;>;")
        }
        ("connect", CONNECT_HANDLER) => Some(
            "<A:Ljava/lang/Object;>(Ljava/net/SocketAddress;TA;Ljava/nio/channels/CompletionHandler<Ljava/lang/Void;-TA;>;)V",
        ),
        ("read" | "write", BUFFER) => {
            Some("(Ljava/nio/ByteBuffer;)Ljava/util/concurrent/Future<Ljava/lang/Integer;>;")
        }
        ("read" | "write", BUFFER_HANDLER) => Some(
            "<A:Ljava/lang/Object;>(Ljava/nio/ByteBuffer;TA;Ljava/nio/channels/CompletionHandler<Ljava/lang/Integer;-TA;>;)V",
        ),
        ("read" | "write", BUFFER_TIMED) => Some(
            "<A:Ljava/lang/Object;>(Ljava/nio/ByteBuffer;JLjava/util/concurrent/TimeUnit;TA;Ljava/nio/channels/CompletionHandler<Ljava/lang/Integer;-TA;>;)V",
        ),
        ("read" | "write", BUFFER_VECTOR) => Some(
            "<A:Ljava/lang/Object;>([Ljava/nio/ByteBuffer;IIJLjava/util/concurrent/TimeUnit;TA;Ljava/nio/channels/CompletionHandler<Ljava/lang/Long;-TA;>;)V",
        ),
        _ => None,
    }
}

pub(in crate::wasm::bytecode::filesystem::path) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    if let Some(group_exceptions) = group::checked_exceptions(owner, name, descriptor) {
        return Some(group_exceptions);
    }
    if owner == Kind::AsyncServer.name() {
        return listener::checked_exceptions(name, descriptor);
    }
    (owner == Kind::AsyncSocket.name()
        && matches!(
            (name, descriptor),
            ("open" | "shutdownInput" | "shutdownOutput", ASYNC)
                | ("open", OPEN_GROUP)
                | ("bind", ASYNC_BIND | NETWORK_ARG)
                | ("getLocalAddress" | "getRemoteAddress", ADDRESS)
        ))
    .then_some(&["java/io/IOException"])
}
