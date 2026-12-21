//! TCP socket channels backed by the archive runtime's WASI socket descriptors.

mod adaptor;
pub(in crate::wasm::bytecode::filesystem::path) mod asynchronous;
mod datagram;
pub(in crate::wasm::bytecode) mod family;
pub(in crate::wasm::bytecode) mod inherited;
pub(in crate::wasm::bytecode) mod option;
mod pipe;
pub(in crate::wasm::bytecode) mod provider;
mod selector;
mod spi;
use spi::init_abstract_selectable;
mod server;

use super::*;
use crate::wasm::{
    archive_runtime::nio_socket as socket,
    bytecode::{
        arrays::ARRAY_HEAP, crypto, exceptions, http, link::NULL_REF, threads::scheduler::Operation,
    },
};

const BLOCKING: u32 = 1;
const REGISTRATIONS: u32 = 2;
const FD: u32 = 5;
const STATE: u32 = 6;
const FLAGS: u32 = 7;
const LOCAL_ADDRESS: u32 = 8;
const REMOTE_ADDRESS: u32 = 9;
const PENDING: i32 = 1;
const CONNECTED: i32 = 2;
const BOUND: i32 = 1;
const INPUT_SHUT: i32 = 2;
const OUTPUT_SHUT: i32 = 4;

const ADDRESS: &str = "()Ljava/net/SocketAddress;";
const CHANNEL: &str = "()Ljava/nio/channels/SocketChannel;";
const SOCKET_ARG: &str = "(Ljava/net/SocketAddress;)Ljava/nio/channels/SocketChannel;";
const NETWORK_ARG: &str = "(Ljava/net/SocketAddress;)Ljava/nio/channels/NetworkChannel;";
const SELECT_ARG: &str = "(Z)Ljava/nio/channels/SelectableChannel;";
const CONNECT: &str = "(Ljava/net/SocketAddress;)Z";
const INET: &str = "()Ljava/net/InetAddress;";
const INET_RAW: &str = "([B)Ljava/net/InetAddress;";
const INET_INIT: &str = "(Ljava/net/InetAddress;I)V";

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Kind {
    Network,
    Selectable,
    AbstractSelectable,
    Socket,
    Native,
    Server,
    NativeServer,
    Family,
    StandardFamily,
    Selector,
    AbstractSelector,
    NativeSelector,
    SelectionKey,
    AbstractKey,
    NativeKey,
    SelectedKeys,
    ClosedSelector,
    IllegalSelector,
    IllegalBlocking,
    ClientAdaptor,
    ListenerAdaptor,
    AdaptorInput,
    AdaptorOutput,
    AlreadyBound,
    AlreadyConnected,
    ConnectionPending,
    NoPending,
    NotConnected,
    NotBound,
    Unresolved,
    UnsupportedAddress,
    CancelledKey,
    AsyncSocket,
    NativeAsyncSocket,
    AsyncSocketOperation,
    AsyncSocketTask,
    ReadPending,
    WritePending,
    InterruptedTimeout,
    AsyncServer,
    NativeAsyncServer,
    AcceptPending,
    AsyncGroup,
    NativeAsyncGroup,
    ShutdownAsyncGroup,
    SocketOption,
    StandardOptions,
    StandardOption,
    ExtendedOptions,
    ExtendedOption,
    SelectorProvider,
    AsyncProvider,
    Multicast,
    Datagram,
    MembershipKey,
    Pipe,
    PipeSink,
    PipeSource,
    IllegalChannelGroup,
    SelectorProviderHolder,
    AsyncProviderHolder,
    NativeSelectorProvider,
    NativeAsyncProvider,
    NativePipe,
    NativePipeSink,
    NativePipeSource,
    PipeBuffer,
    NativeMembershipKey,
    NativeDatagram,
    DatagramAdaptor,
}

use self::Kind::{
    AbstractKey, AbstractSelector, ClosedSelector, IllegalBlocking, IllegalSelector, NativeKey,
    NativeSelector, SelectedKeys, SelectionKey, Selector,
};
use self::Kind::{
    AbstractSelectable, AlreadyBound, AlreadyConnected, CancelledKey, ConnectionPending, Family,
    Native, NativeServer, Network, NoPending, NotBound, NotConnected, Selectable, Server, Socket,
    StandardFamily, Unresolved, UnsupportedAddress,
};
use super::Kind as ChannelKind;

const fn builtin(kind: Kind) -> Builtin {
    super::builtin(ChannelKind::Socket(kind))
}

impl Kind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Network => "java/nio/channels/NetworkChannel",
            Selectable => "java/nio/channels/SelectableChannel",
            AbstractSelectable => "java/nio/channels/spi/AbstractSelectableChannel",
            Socket => "java/nio/channels/SocketChannel",
            Native => "sun/nio/ch/SocketChannelImpl",
            Server => "java/nio/channels/ServerSocketChannel",
            NativeServer => "sun/nio/ch/ServerSocketChannelImpl",
            Family => "java/net/ProtocolFamily",
            StandardFamily => "java/net/StandardProtocolFamily",
            Selector => "java/nio/channels/Selector",
            AbstractSelector => "java/nio/channels/spi/AbstractSelector",
            NativeSelector => "javawc/internal/WasiSelector",
            SelectionKey => "java/nio/channels/SelectionKey",
            AbstractKey => "java/nio/channels/spi/AbstractSelectionKey",
            NativeKey => "sun/nio/ch/SelectionKeyImpl",
            SelectedKeys => "javawc/internal/SelectedKeys",
            ClosedSelector => "java/nio/channels/ClosedSelectorException",
            IllegalSelector => "java/nio/channels/IllegalSelectorException",
            IllegalBlocking => "java/nio/channels/IllegalBlockingModeException",
            Self::ClientAdaptor => "sun/nio/ch/SocketAdaptor",
            Self::ListenerAdaptor => "sun/nio/ch/ServerSocketAdaptor",
            Self::AdaptorInput => "sun/nio/ch/SocketInputStream",
            Self::AdaptorOutput => "sun/nio/ch/SocketOutputStream",
            AlreadyBound => "java/nio/channels/AlreadyBoundException",
            AlreadyConnected => "java/nio/channels/AlreadyConnectedException",
            ConnectionPending => "java/nio/channels/ConnectionPendingException",
            NoPending => "java/nio/channels/NoConnectionPendingException",
            NotConnected => "java/nio/channels/NotYetConnectedException",
            NotBound => "java/nio/channels/NotYetBoundException",
            Unresolved => "java/nio/channels/UnresolvedAddressException",
            UnsupportedAddress => "java/nio/channels/UnsupportedAddressTypeException",
            CancelledKey => "java/nio/channels/CancelledKeyException",
            Self::AsyncSocket => "java/nio/channels/AsynchronousSocketChannel",
            Self::NativeAsyncSocket => "javawc/internal/WasiAsynchronousSocketChannel",
            Self::AsyncSocketOperation => "javawc/internal/AsynchronousSocketOperation",
            Self::AsyncSocketTask => "javawc/internal/AsynchronousSocketTask",
            Self::ReadPending => "java/nio/channels/ReadPendingException",
            Self::WritePending => "java/nio/channels/WritePendingException",
            Self::InterruptedTimeout => "java/nio/channels/InterruptedByTimeoutException",
            Self::AsyncServer => "java/nio/channels/AsynchronousServerSocketChannel",
            Self::NativeAsyncServer => "javawc/internal/WasiAsynchronousServerSocketChannel",
            Self::AcceptPending => "java/nio/channels/AcceptPendingException",
            Self::AsyncGroup => "java/nio/channels/AsynchronousChannelGroup",
            Self::NativeAsyncGroup => "javawc/internal/WasiAsynchronousChannelGroup",
            Self::ShutdownAsyncGroup => "java/nio/channels/ShutdownChannelGroupException",
            Self::SocketOption => "java/net/SocketOption",
            Self::StandardOptions => "java/net/StandardSocketOptions",
            Self::StandardOption => "java/net/StandardSocketOptions$StdSocketOption",
            Self::ExtendedOptions => "jdk/net/ExtendedSocketOptions",
            Self::SelectorProvider => "java/nio/channels/spi/SelectorProvider",
            Self::AsyncProvider => "java/nio/channels/spi/AsynchronousChannelProvider",
            Self::Multicast => "java/nio/channels/MulticastChannel",
            Self::Datagram => "java/nio/channels/DatagramChannel",
            Self::MembershipKey => "java/nio/channels/MembershipKey",
            Self::Pipe => "java/nio/channels/Pipe",
            Self::PipeSink => "java/nio/channels/Pipe$SinkChannel",
            Self::PipeSource => "java/nio/channels/Pipe$SourceChannel",
            Self::IllegalChannelGroup => "java/nio/channels/IllegalChannelGroupException",
            Self::SelectorProviderHolder => "java/nio/channels/spi/SelectorProvider$Holder",
            Self::AsyncProviderHolder => "java/nio/channels/spi/AsynchronousChannelProvider$ProviderHolder",
            Self::NativeSelectorProvider => "javawc/internal/NativeSelectorProvider",
            Self::NativeAsyncProvider => "javawc/internal/NativeAsyncProvider",
            Self::NativePipe => "javawc/internal/NativePipe",
            Self::NativePipeSink => "javawc/internal/NativePipeSink",
            Self::NativePipeSource => "javawc/internal/NativePipeSource",
            Self::PipeBuffer => "javawc/internal/PipeBuffer",
            Self::NativeMembershipKey => "javawc/internal/NativeMembershipKey",
            Self::NativeDatagram => "javawc/internal/NativeDatagram",
            Self::DatagramAdaptor => "javawc/internal/DatagramAdaptor",
            Self::ExtendedOption => "jdk/net/ExtendedSocketOptions$ExtSocketOption",
        }
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::SelectorProviderHolder
            | Self::AsyncProviderHolder
            | Self::NativeSelectorProvider
            | Self::NativeAsyncProvider
            | Self::NativePipe
            | Self::NativePipeSink
            | Self::NativePipeSource
            | Self::PipeBuffer
            | Self::NativeMembershipKey
            | Self::NativeDatagram
            | Self::DatagramAdaptor => FINAL,
            Self::SelectorProvider
            | Self::AsyncProvider
            | Self::Pipe
            | Self::PipeSink
            | Self::PipeSource
            | Self::MembershipKey
            | Self::Datagram => PUBLIC | ABSTRACT,
            Self::Multicast | Family | Network | Self::SocketOption => {
                PUBLIC | INTERFACE | ABSTRACT
            }
            Selectable
            | AbstractSelectable
            | Socket
            | Server
            | Selector
            | AbstractSelector
            | SelectionKey
            | AbstractKey
            | Self::AsyncSocket
            | Self::AsyncServer
            | Self::AsyncGroup => PUBLIC | ABSTRACT,
            Native | NativeServer | NativeSelector | NativeKey | SelectedKeys => FINAL,
            Self::StandardOptions | Self::ExtendedOptions => PUBLIC | FINAL,
            Self::StandardOption => FINAL,
            Self::ExtendedOption => 0,
            Self::NativeAsyncSocket
            | Self::NativeAsyncServer
            | Self::NativeAsyncGroup
            | Self::AsyncSocketOperation
            | Self::AsyncSocketTask => FINAL,
            Self::ClientAdaptor
            | Self::ListenerAdaptor
            | Self::AdaptorInput
            | Self::AdaptorOutput => 0,
            StandardFamily => PUBLIC | FINAL | crate::java::classfile::ENUM,
            _ => PUBLIC,
        }
    }

    pub(super) fn parent(self) -> Builtin {
        match self {
            Self::Multicast
            | Self::SelectorProviderHolder
            | Self::AsyncProviderHolder
            | Self::SelectorProvider
            | Self::AsyncProvider
            | Self::Pipe
            | Self::MembershipKey
            | Self::PipeBuffer
            | Family
            | Network => Builtin::Object,
            Self::Datagram | Self::PipeSink | Self::PipeSource => builtin(AbstractSelectable),
            Self::DatagramAdaptor => Builtin::Http(http::Class::DatagramSocket),
            Self::IllegalChannelGroup => Builtin::IllegalArgumentException,
            Self::NativeSelectorProvider => builtin(Self::SelectorProvider),
            Self::NativeAsyncProvider => builtin(Self::AsyncProvider),
            Self::NativePipe => builtin(Self::Pipe),
            Self::NativePipeSink => builtin(Self::PipeSink),
            Self::NativePipeSource => builtin(Self::PipeSource),
            Self::NativeMembershipKey => builtin(Self::MembershipKey),
            Self::NativeDatagram => builtin(Self::Datagram),

            Self::SocketOption
            | Self::StandardOptions
            | Self::StandardOption
            | Self::ExtendedOptions
            | Self::ExtendedOption => Builtin::Object,
            Selectable => super::builtin(AbstractInterruptible),
            AbstractSelectable => builtin(Selectable),
            Socket | Server => builtin(AbstractSelectable),
            Native => builtin(Socket),
            NativeServer => builtin(Server),
            StandardFamily => Builtin::Enum,
            Selector | SelectionKey => Builtin::Object,
            AbstractSelector => builtin(Selector),
            NativeSelector => builtin(AbstractSelector),
            AbstractKey => builtin(SelectionKey),
            NativeKey => builtin(AbstractKey),
            SelectedKeys => Builtin::Collections(collections::Class::AbstractSet),
            Self::ClientAdaptor => Builtin::Crypto(crypto::Class::Socket),
            Self::ListenerAdaptor => Builtin::Crypto(crypto::Class::ServerSocket),
            Self::AdaptorInput => Builtin::InputStream,
            Self::AdaptorOutput => Builtin::OutputStream,
            Self::AsyncSocket
            | Self::AsyncServer
            | Self::AsyncGroup
            | Self::AsyncSocketOperation
            | Self::AsyncSocketTask => Builtin::Object,
            Self::NativeAsyncSocket => builtin(Self::AsyncSocket),
            Self::NativeAsyncServer => builtin(Self::AsyncServer),
            Self::NativeAsyncGroup => builtin(Self::AsyncGroup),
            Self::InterruptedTimeout => Builtin::IOException,
            Unresolved | UnsupportedAddress | IllegalSelector => Builtin::IllegalArgumentException,
            _ => Builtin::IllegalStateException,
        }
    }

    pub(super) fn interfaces(self) -> &'static [Builtin] {
        const MULTICAST: Builtin = builtin(Kind::Multicast);
        const READABLE: Builtin = super::builtin(Readable);
        const WRITABLE: Builtin = super::builtin(Writable);
        const CHANNEL: Builtin = super::builtin(super::Channel);
        const BYTE: Builtin = super::builtin(Byte);
        const SCATTER: Builtin = super::builtin(Scattering);
        const GATHER: Builtin = super::builtin(Gathering);
        const ASYNC_BYTE: Builtin = super::builtin(ChannelKind::AsyncByte);
        const ASYNC: Builtin = super::builtin(ChannelKind::AsyncChannel);
        const SOCKET_OPTION: Builtin = builtin(Kind::SocketOption);
        const NETWORK: Builtin = Builtin::NioPath(Class::Channel(ChannelKind::Socket(Network)));
        const FAMILY: Builtin = Builtin::NioPath(Class::Channel(ChannelKind::Socket(Family)));
        match self {
            Network => &[CHANNEL],
            Self::Multicast => &[NETWORK],
            Self::Datagram => &[BYTE, SCATTER, GATHER, MULTICAST],
            Self::PipeSource => &[READABLE, SCATTER],
            Self::PipeSink => &[WRITABLE, GATHER],
            Socket => &[BYTE, SCATTER, GATHER, NETWORK],
            Server => &[NETWORK],
            Self::AsyncSocket => &[ASYNC_BYTE, NETWORK],
            Self::AsyncServer => &[ASYNC, NETWORK],
            Self::StandardOption | Self::ExtendedOption => &[SOCKET_OPTION],
            Self::AsyncSocketOperation => &[Builtin::Sam(crate::wasm::bytecode::sam::CALLABLE)],
            Self::AsyncSocketTask => &[Builtin::Sam(crate::wasm::bytecode::sam::RUNNABLE)],
            StandardFamily => &[FAMILY],
            Selector => &[Builtin::Closeable],
            _ => &[],
        }
    }

    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            AbstractSelectable => &[ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD],
            AbstractSelector => &[ValType::I32, PAYLOAD, PAYLOAD],
            Native => &[
                ValType::I32,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
            ],
            NativeServer => server::FIELDS,
            Self::AsyncSocket | Self::AsyncServer | Self::AsyncGroup => &[PAYLOAD],
            Self::NativePipe => pipe::PIPE_FIELDS,
            Self::NativePipeSource | Self::NativePipeSink => pipe::ENDPOINT_FIELDS,
            Self::PipeBuffer => pipe::BUFFER_FIELDS,
            Self::NativeDatagram => datagram::CHANNEL_FIELDS,
            Self::DatagramAdaptor => datagram::ADAPTOR_FIELDS,
            Self::NativeMembershipKey => datagram::KEY_FIELDS,
            NativeSelector => selector::FIELDS,
            SelectionKey | SelectedKeys => &[PAYLOAD],
            AbstractKey => &[ValType::I32],
            NativeKey => selector::key::FIELDS,
            Self::ClientAdaptor | Self::ListenerAdaptor => adaptor::FIELDS,
            Self::AdaptorInput | Self::AdaptorOutput => &[PAYLOAD],
            Self::NativeAsyncSocket => asynchronous::CHANNEL_FIELDS,
            Self::NativeAsyncServer => asynchronous::SERVER_FIELDS,
            Self::NativeAsyncGroup => asynchronous::group::FIELDS,
            Self::StandardOption | Self::ExtendedOption => option::FIELDS,
            Self::AsyncSocketOperation => asynchronous::OPERATION_FIELDS,
            Self::AsyncSocketTask => asynchronous::WORK_FIELDS,
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    AbstractHook,
    Open(bool),
    OpenFamily(bool),
    EnumFamily(bool),
    ValidOps,
    Configure,
    NativeConfigure,
    IsBlocking,
    CloseSelectable,
    Close,
    State(i32),
    Connect(bool),
    Bind,
    BridgeBind,
    Endpoint(bool),
    HalfClose(bool),
    Transfer(bool, bool),
    FullVector(bool),
    Vector(bool, bool),
    Provider(provider::Method),
    Pipe(pipe::Method),
    Datagram(datagram::Method),
    Server(server::Method),
    Selector(selector::Method),
    Spi(spi::Method),
    Adaptor(adaptor::Method),
    Asynchronous(asynchronous::Method),
    SocketOption(option::Method),
    BlockingConnect,
    AdapterIo(bool),
    AdapterAvailable,
}

impl Method {
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| provider::Method::operation(class, name, descriptor).map(Self::Provider))
            .or_else(|| pipe::Method::operation(class, name, descriptor).map(Self::Pipe))
            .or_else(|| datagram::Method::operation(class, name, descriptor).map(Self::Datagram))
            .or_else(|| server::Method::operation(class, name, descriptor).map(Self::Server))
            .or_else(|| spi::Method::operation(class, name, descriptor).map(Self::Spi))
            .or_else(|| selector::Method::find(class, name, descriptor).map(Self::Selector))
            .or_else(|| adaptor::Method::find(class, name, descriptor).map(Self::Adaptor))
            .or_else(|| asynchronous::Method::find(class, name, descriptor).map(Self::Asynchronous))
            .or_else(|| option::Method::operation(class, name, descriptor).map(Self::SocketOption))
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(provider::Method::operation_signatures(class))
            .chain(pipe::Method::operation_signatures(class))
            .chain(datagram::Method::operation_signatures(class))
            .chain(server::Method::operation_signatures(class))
            .chain(spi::Method::operation_signatures(class))
            .chain(selector::Method::signatures(class))
            .chain(adaptor::Method::signatures(class))
            .chain(asynchronous::Method::signatures(class))
            .chain(option::Method::operation_signatures(class))
    }

    runtime_methods! {
        class, name, descriptor => Self;
        (Class::Channel(ChannelKind::Socket(Family)), "name", "()Ljava/lang/String;") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(StandardFamily)), "values", "()[Ljava/net/StandardProtocolFamily;") => Self::EnumFamily(false),
        (Class::Channel(ChannelKind::Socket(StandardFamily)), "valueOf", "(Ljava/lang/String;)Ljava/net/StandardProtocolFamily;") => Self::EnumFamily(true),
        (Class::Channel(ChannelKind::Socket(Socket)), "open", "(Ljava/net/ProtocolFamily;)Ljava/nio/channels/SocketChannel;") => Self::OpenFamily(false),
        (Class::Channel(ChannelKind::Socket(Server)), "open", "(Ljava/net/ProtocolFamily;)Ljava/nio/channels/ServerSocketChannel;") => Self::OpenFamily(true),
        (Class::Channel(ChannelKind::Socket(Network)), "bind", NETWORK_ARG) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Network)), "getLocalAddress", ADDRESS) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Selectable)), "configureBlocking", SELECT_ARG) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Selectable)), "isBlocking", "()Z") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Selectable)), "validOps", "()I") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(AbstractSelectable)), "configureBlocking", SELECT_ARG) => Self::Configure,
        (Class::Channel(ChannelKind::Socket(AbstractSelectable)), "isBlocking", "()Z") => Self::IsBlocking,
        (Class::Channel(ChannelKind::Socket(AbstractSelectable)), "implConfigureBlocking", "(Z)V") => Self::AbstractHook,
        (Class::Channel(ChannelKind::Socket(AbstractSelectable)), "implCloseSelectableChannel", "()V") => Self::AbstractHook,
        (Class::Channel(ChannelKind::Socket(AbstractSelectable)), "implCloseChannel", "()V") => Self::CloseSelectable,
        (Class::Channel(ChannelKind::Socket(Native)), "implConfigureBlocking", "(Z)V") => Self::NativeConfigure,
        (Class::Channel(ChannelKind::Socket(Socket)), "open", CHANNEL) => Self::Open(false),
        (Class::Channel(ChannelKind::Socket(Socket)), "open", SOCKET_ARG) => Self::Open(true),
        (Class::Channel(ChannelKind::Socket(Socket)), "validOps", "()I") => Self::ValidOps,
        (Class::Channel(ChannelKind::Socket(Socket)), "bind", NETWORK_ARG) => Self::BridgeBind,
        (Class::Channel(ChannelKind::Socket(Socket)), "bind", SOCKET_ARG) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Socket)), "connect", CONNECT) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Socket)), "finishConnect" | "isConnected" | "isConnectionPending", "()Z") => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Socket)), "getLocalAddress" | "getRemoteAddress", ADDRESS) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Socket)), "shutdownInput" | "shutdownOutput", CHANNEL) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Socket)), "read" | "write", BYTES) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Socket)), "read" | "write", VECTOR) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Socket)), "read" | "write", FULL_VECTOR) => Self::FullVector(name == "read"),
        (Class::Channel(ChannelKind::Socket(Native)), "implCloseSelectableChannel", "()V") => Self::Close,
        (Class::Channel(ChannelKind::Socket(Native)), "bind", SOCKET_ARG) => Self::Bind,
        (Class::Channel(ChannelKind::Socket(Native)), "connect", CONNECT) => Self::Connect(false),
        (Class::Channel(ChannelKind::Socket(Native)), "finishConnect", "()Z") => Self::Connect(true),
        (Class::Channel(ChannelKind::Socket(Native)), "isConnected" | "isConnectionPending", "()Z") => Self::State(if name == "isConnected" { CONNECTED } else { PENDING }),
        (Class::Channel(ChannelKind::Socket(Native)), "getLocalAddress" | "getRemoteAddress", ADDRESS) => Self::Endpoint(name == "getRemoteAddress"),
        (Class::Channel(ChannelKind::Socket(Native)), "shutdownInput" | "shutdownOutput", CHANNEL) => Self::HalfClose(name == "shutdownInput"),
        (Class::Channel(ChannelKind::Socket(Native)), "read" | "write", BYTES) => Self::Transfer(name == "read", false),
        (Class::Channel(ChannelKind::Socket(Native)), "readWithDeadline" | "writeWithDeadline", "(Ljava/nio/ByteBuffer;J)I") => Self::Transfer(name == "readWithDeadline", true),
        (Class::Channel(ChannelKind::Socket(Native)), "read" | "write", VECTOR) => Self::Vector(name == "read", false),
        (Class::Channel(ChannelKind::Socket(Native)), "readWithDeadline" | "writeWithDeadline", "([Ljava/nio/ByteBuffer;IIJ)J") => Self::Vector(name == "readWithDeadline", true),
        (Class::Channel(ChannelKind::Socket(Native)), "blockingConnect", "(Ljava/net/SocketAddress;J)V") => Self::BlockingConnect,
        (Class::Channel(ChannelKind::Socket(Native)), "blockingRead", "([BIIJ)I") => Self::AdapterIo(true),
        (Class::Channel(ChannelKind::Socket(Native)), "blockingWriteFully", "([BII)V") => Self::AdapterIo(false),
        (Class::Channel(ChannelKind::Socket(Native)), "available", "()I") => Self::AdapterAvailable,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Provider(method) => method.access(),
            Self::Pipe(method) => method.access(),
            Self::Datagram(method) => method.access(),
            Self::Server(method) => method.access(),
            Self::Selector(method) => method.access(),
            Self::Spi(method) => method.access(),
            Self::Adaptor(method) => method.access(),
            Self::Asynchronous(method) => method.access(),
            Self::SocketOption(method) => method.access(),
            Self::BlockingConnect
            | Self::AdapterIo(_)
            | Self::AdapterAvailable
            | Self::Transfer(_, true)
            | Self::Vector(_, true) => 0,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::AbstractHook => PROTECTED | ABSTRACT,
            Self::Open(_) | Self::OpenFamily(_) | Self::EnumFamily(_) => PUBLIC | STATIC,
            Self::ValidOps | Self::Configure | Self::IsBlocking | Self::FullVector(_) => {
                PUBLIC | FINAL
            }
            Self::BridgeBind => PUBLIC | BRIDGE | SYNTHETIC,
            Self::NativeConfigure | Self::Close => PROTECTED,
            Self::CloseSelectable => PROTECTED | FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Provider(method) => method.since(),
            Self::OpenFamily(_) => 15,
            Self::Selector(selector::Method::Key(method)) => method.since(),
            Self::Selector(selector::Method::Action(..)) => 11,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        if let Self::Provider(method) = self {
            return method.emit(linker, code);
        }
        if let Self::Pipe(method) = self {
            return method.emit(linker, code);
        }
        if let Self::Datagram(method) = self {
            return method.emit(linker, code);
        }
        if let Self::Server(method) = self {
            return method.emit(linker, code);
        }
        if let Self::Selector(method) = self {
            return method.emit(linker, code);
        }
        if let Self::Adaptor(method) = self {
            return method.emit(linker, code);
        }
        if let Self::Asynchronous(method) = self {
            return method.emit(linker, code);
        }
        if let Self::SocketOption(method) = self {
            return method.emit(linker, code);
        }
        if let Self::OpenFamily(server) = self {
            return family::open(server, linker, code);
        }
        if let Self::EnumFamily(by_name) = self {
            return family::enum_method(by_name, linker, code);
        }
        let class = linker.classes.load_builtin(builtin(Native));
        let mut locals = Vec::new();
        match self {
            Self::Provider(_) => unreachable!("provider methods are emitted separately"),
            Self::Pipe(_) => unreachable!("pipe methods are emitted separately"),
            Self::Datagram(_) => unreachable!("datagram methods are emitted separately"),
            Self::Server(_) => unreachable!("server methods are emitted separately"),
            Self::Spi(method) => return method.emit(linker, code),
            Self::Selector(_) => unreachable!("selector methods are emitted separately"),
            Self::Adaptor(_) => unreachable!("adaptor methods are emitted separately"),
            Self::Asynchronous(_) => {
                unreachable!("asynchronous socket methods are emitted separately")
            }
            Self::SocketOption(_) => unreachable!("socket option methods are emitted separately"),
            Self::OpenFamily(_) | Self::EnumFamily(_) => {
                unreachable!("protocol families are emitted separately")
            }
            Self::Abstract | Self::AbstractHook => code.push(W::Unreachable),
            Self::Open(connected) => locals = open(connected, linker, &mut code)?,
            Self::ValidOps => code.push(W::I32Const(13)),
            Self::Configure => {
                check_open(linker, &mut code);
                let selectable = linker.classes.load_builtin(builtin(AbstractSelectable));
                field(selectable, BLOCKING, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Return,
                    W::End,
                ]);
                selector::require_unregistered(selectable, linker, &mut code)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(selectable_hook(
                        selectable,
                        "implConfigureBlocking",
                        "(Z)V",
                        linker,
                    )?),
                ]);
                store(selectable, BLOCKING, W::LocalGet(1), &mut code);
                code.push(W::LocalGet(0));
                locals.extend([PAYLOAD, PAYLOAD]);
            }
            Self::NativeConfigure => {
                control(class, socket::BLOCKING, W::LocalGet(1), linker, &mut code);
                code.push(W::Drop);
            }
            Self::IsBlocking => {
                let selectable = linker.classes.load_builtin(builtin(AbstractSelectable));
                field(selectable, BLOCKING, 0, &mut code);
            }
            Self::CloseSelectable => {
                let selectable = linker.classes.load_builtin(builtin(AbstractSelectable));
                code.extend([
                    W::LocalGet(0),
                    W::Call(selectable_hook(
                        selectable,
                        "implCloseSelectableChannel",
                        "()V",
                        linker,
                    )?),
                ]);
                selector::cancel_channel(selectable, linker, &mut code)?;
                locals.extend([PAYLOAD, PAYLOAD]);
            }
            Self::Close => {
                locals = adaptor::cache_on_close(class, false, linker, &mut code)?;
                control(class, socket::CLOSE, W::I32Const(0), linker, &mut code);
                code.push(W::Drop);
                store(class, STATE, W::I32Const(0), &mut code);
            }
            Self::State(state) => {
                field(class, STATE, 0, &mut code);
                code.extend([W::I32Const(state), W::I32Eq]);
            }
            Self::Connect(finish) => locals = connect(class, finish, false, linker, &mut code)?,
            Self::BlockingConnect => locals = connect(class, false, true, linker, &mut code)?,
            Self::AdapterIo(read) => {
                locals = adaptor::stream::blocking_io(class, read, linker, &mut code)?
            }
            Self::AdapterAvailable => {
                field(class, CLOSED, 0, &mut code);
                adaptor::socket_error("Socket is closed", linker, &mut code);
                control(class, socket::AVAILABLE, W::I32Const(0), linker, &mut code);
                code.extend([W::LocalTee(1), W::I32Const(0), W::I32LtS]);
                adaptor::socket_error("Socket input is not available", linker, &mut code);
                code.push(W::LocalGet(1));
                locals.push(ValType::I32);
            }
            Self::Bind => locals = bind(class, linker, &mut code)?,
            Self::BridgeBind => code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(builtin(Socket), "bind", SOCKET_ARG, linker)?),
            ]),
            Self::Endpoint(remote) => locals = endpoint(class, remote, linker, &mut code)?,
            Self::HalfClose(read) => half_close(class, read, linker, &mut code),
            Self::Transfer(read, timed) => {
                locals = transfer(class, read, timed, linker, &mut code)?
            }
            Self::Vector(read, timed) => locals = vector(class, read, timed, linker, &mut code)?,
            Self::FullVector(read) => {
                nonnull(1, linker, &mut code);
                let array = linker.classes.load("[Ljava/nio/ByteBuffer;")?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(array),
                    W::ArrayLen,
                    W::Call(virtual_call(
                        builtin(Socket),
                        io_name(read),
                        VECTOR,
                        linker,
                    )?),
                ]);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn selectable_hook<R: Read + Seek>(
    owner: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let method = MethodRef {
        class: AbstractSelectable.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(owner, &method, false)?.0)
}

fn store(class: u32, index: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: index,
        },
    ]);
}

fn fail_if<R: Read + Seek>(kind: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    throw(kind, linker, code);
    code.push(W::End);
}

fn open<R: Read + Seek>(
    connected: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let connection = 1;
    let error = 2;
    if connected {
        nonnull(0, linker, code);
    }
    provider::open_tcp(false, false, linker, code)?;
    if !connected {
        return Ok(vec![]);
    }
    code.push(W::LocalSet(connection));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(connection),
        W::LocalGet(0),
        W::Call(virtual_call(builtin(Socket), "connect", CONNECT, linker)?),
        W::Drop,
        W::LocalGet(connection),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(error),
        W::LocalGet(connection),
        W::Call(virtual_call(
            super::builtin(AbstractInterruptible),
            "close",
            "()V",
            linker,
        )?),
        W::LocalGet(error),
        W::Throw(exceptions::TAG),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn open_for_options<R: Read + Seek>(
    listener: bool,
    fd: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker
        .classes
        .load_builtin(builtin(if listener { NativeServer } else { Native }));
    linker.reflect_allocate(class)?;
    code.extend([
        W::I32Const(i32::from(listener)),
        W::Call(linker.import(Import::NioSocketOpenForOptions)),
        W::LocalTee(fd),
        W::I32Const(0),
        W::I32LtS,
    ]);
    fail_if(Builtin::IOException, linker, code);
    if listener {
        server::make_server(class, fd, code);
    } else {
        make_socket(class, fd, 0, W::RefNull(NULL_REF), code);
    }
    Ok(())
}

fn make_socket(class: u32, fd: u32, state: i32, remote: W<'static>, code: &mut Vec<W<'static>>) {
    make_socket_with_provider(class, W::RefNull(NULL_REF), fd, state, remote, code);
}

fn make_socket_with_provider(
    class: u32,
    provider: W<'static>,
    fd: u32,
    state: i32,
    remote: W<'static>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::I32Const(0),
        W::I32Const(1),
        W::RefNull(NULL_REF),
        provider,
        W::RefNull(NULL_REF),
        W::LocalGet(fd),
        W::I32Const(state),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        remote,
        W::RefNull(NULL_REF),
        W::StructNew(class),
    ]);
}

fn address<R: Read + Seek>(
    class: u32,
    binding: bool,
    inet_local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let endpoint = Builtin::Crypto(crypto::Class::InetSocketAddress);
    let inet = Builtin::Http(http::Class::InetAddress);
    let address_class = linker.classes.load_builtin(endpoint);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(cast_heap(address_class)),
        W::I32Eqz,
    ]);
    fail_if(builtin(UnsupportedAddress), linker, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(endpoint, "getAddress", INET, linker)?),
        W::LocalTee(inet_local),
        W::RefIsNull,
    ]);
    fail_if(builtin(Unresolved), linker, code);
    let bytes = linker.classes.load("[B")?;
    field(class, FD, 0, code);
    code.extend([
        W::I32Const(if binding {
            socket::BIND
        } else {
            socket::CONNECT
        }),
        W::LocalGet(inet_local),
        W::Call(virtual_call(inet, "getAddress", "()[B", linker)?),
        cast(bytes),
        W::LocalGet(1),
        W::Call(virtual_call(endpoint, "getPort", "()I", linker)?),
        W::Call(linker.import(Import::NioSocketAddress)),
    ]);
    Ok(())
}

fn cast_heap(class: u32) -> wasm_encoder::HeapType {
    wasm_encoder::HeapType::Concrete(class)
}

fn control<R: Read + Seek>(
    class: u32,
    operation: i32,
    value: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, FD, 0, code);
    code.extend([
        W::I32Const(operation),
        value,
        W::Call(linker.import(Import::NioSocketControl)),
    ]);
}

fn check_connected<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    check_open(linker, code);
    field(class, STATE, 0, code);
    code.extend([W::I32Const(CONNECTED), W::I32Ne]);
    fail_if(builtin(NotConnected), linker, code);
}

fn poll<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    // Yield the guest thread to callbacks and other runnable I/O users.
    code.push(W::Call(linker.thread_op(Operation::Tick)));
    code.extend([
        W::I64Const(100_000),
        W::Call(linker.import(Import::ThreadPark)),
    ]);
    field(class, CLOSED, 0, code);
    fail_if(super::builtin(AsyncClose), linker, code);
    check_interrupted(linker, code)
}

fn connect<R: Read + Seek>(
    class: u32,
    finish: bool,
    adaptor_call: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let result = if finish {
        1
    } else {
        3 + u32::from(adaptor_call)
    };
    let deadline = result + 1;
    check_open(linker, code);
    if adaptor_call {
        adaptor::require_blocking(class, linker, code);
        adaptor::deadline(2, deadline, linker, code);
    }
    field(class, STATE, 0, code);
    code.extend([W::I32Const(CONNECTED), W::I32Eq]);
    if finish {
        code.extend([W::If(BlockType::Empty), W::I32Const(1), W::Return, W::End]);
    } else {
        fail_if(builtin(AlreadyConnected), linker, code);
    }
    field(class, STATE, 0, code);
    code.extend([
        W::I32Const(PENDING),
        if finish { W::I32Ne } else { W::I32Eq },
    ]);
    fail_if(
        builtin(if finish { NoPending } else { ConnectionPending }),
        linker,
        code,
    );
    if !finish {
        nonnull(1, linker, code);
    }
    field(class, BLOCKING, 0, code);
    code.push(W::If(BlockType::Empty));
    check_interrupted(linker, code)?;
    code.push(W::End);
    if finish {
        control(class, socket::FINISH, W::I32Const(0), linker, code);
    } else {
        address(class, false, result - 1, linker, code)?;
        store(class, REMOTE_ADDRESS, W::LocalGet(1), code);
    }
    code.push(W::LocalSet(result));
    code.push(W::Loop(BlockType::Empty));
    code.extend([
        W::LocalGet(result),
        W::I32Const(socket::WOULD_BLOCK),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    store(class, STATE, W::I32Const(PENDING), code);
    if adaptor_call {
        adaptor::expired(deadline, linker, code);
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(adaptor::close_method(linker)?),
        ]);
        adaptor::timeout_error("Connect timed out", linker, code);
        code.push(W::End);
    } else {
        field(class, BLOCKING, 0, code);
        code.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }
    poll(class, linker, code)?;
    control(class, socket::FINISH, W::I32Const(0), linker, code);
    code.extend([W::LocalSet(result), W::Br(1), W::End, W::End]);
    code.extend([
        W::LocalGet(result),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            super::builtin(AbstractInterruptible),
            "close",
            "()V",
            linker,
        )?),
    ]);
    code.extend([
        W::LocalGet(result),
        W::I32Const(socket::REFUSED),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    output::throw_message(
        Builtin::Crypto(crypto::Class::ConnectException),
        "Connection refused",
        linker,
        code,
    );
    code.push(W::End);
    throw(Builtin::IOException, linker, code);
    code.push(W::End);
    store(class, STATE, W::I32Const(CONNECTED), code);
    store(class, LOCAL_ADDRESS, W::RefNull(NULL_REF), code);
    if !adaptor_call {
        code.push(W::I32Const(1));
    }
    Ok(if finish {
        vec![ValType::I32]
    } else if adaptor_call {
        vec![PAYLOAD, ValType::I32, ValType::I64]
    } else {
        vec![PAYLOAD, ValType::I32]
    })
}

fn bind<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check_open(linker, code);
    field(class, STATE, 0, code);
    code.extend([W::I32Const(PENDING), W::I32Eq]);
    fail_if(builtin(ConnectionPending), linker, code);
    field(class, STATE, 0, code);
    field(class, FLAGS, 0, code);
    code.extend([W::I32Const(BOUND), W::I32And, W::I32Or]);
    fail_if(builtin(AlreadyBound), linker, code);
    bind_address(class, 2, linker, code)?;
    code.extend([W::I32Const(0), W::I32LtS]);
    fail_if(Builtin::Crypto(crypto::Class::BindException), linker, code);
    store(class, FLAGS, W::I32Const(BOUND), code);
    code.push(W::LocalGet(0));
    Ok(vec![PAYLOAD])
}

fn bind_address<R: Read + Seek>(
    class: u32,
    inet_local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    field(class, FD, 0, code);
    code.extend([
        W::I32Const(socket::BIND),
        W::RefNull(ARRAY_HEAP),
        W::I32Const(0),
        W::Call(linker.import(Import::NioSocketAddress)),
        W::Else,
    ]);
    address(class, true, inet_local, linker, code)?;
    code.push(W::End);
    Ok(())
}

fn endpoint<R: Read + Seek>(
    class: u32,
    remote: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check_open(linker, code);
    if remote {
        field(class, REMOTE_ADDRESS, 0, code);
        return Ok(vec![]);
    }
    field(class, LOCAL_ADDRESS, 0, code);
    code.extend([
        W::LocalTee(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::Return,
        W::End,
    ]);
    field(class, STATE, 0, code);
    code.extend([W::I32Const(CONNECTED), W::I32Ne]);
    field(class, FLAGS, 0, code);
    code.extend([
        W::I32Const(BOUND),
        W::I32And,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    field(class, FD, 0, code);
    code.push(W::LocalSet(4));
    endpoint_from_host(
        class,
        W::LocalGet(4),
        Import::NioSocketEndpoint,
        [1, 2, 3],
        linker,
        code,
    )?;
    store(class, LOCAL_ADDRESS, W::LocalGet(3), code);
    code.push(W::LocalGet(3));
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, ValType::I32])
}

fn endpoint_from_host<R: Read + Seek>(
    class: u32,
    fd: W<'static>,
    import: Import,
    [port, address_bytes, instance]: [u32; 3],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[B")?;
    code.extend([
        fd,
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::Call(linker.import(import)),
        W::LocalSet(address_bytes),
        W::LocalTee(port),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::LocalSet(instance),
        W::Else,
    ]);
    let address = Builtin::Crypto(crypto::Class::InetSocketAddress);
    let address_class = linker.classes.load_builtin(address);
    linker.reflect_allocate(address_class)?;
    let raw = MethodRef {
        class: "java/net/InetAddress".into(),
        name: "getByAddress".into(),
        descriptor: INET_RAW.into(),
    };
    let init = MethodRef {
        class: "java/net/InetSocketAddress".into(),
        name: "<init>".into(),
        descriptor: INET_INIT.into(),
    };
    code.extend([
        W::StructNewDefault(address_class),
        W::LocalTee(instance),
        W::LocalGet(address_bytes),
        W::Call(linker.call(class, &raw, false)?),
        W::LocalGet(port),
        W::Call(
            linker
                .construct(class, &init, address_class, address_class)?
                .expect("InetSocketAddress constructor"),
        ),
        W::End,
    ]);
    Ok(())
}

fn half_close<R: Read + Seek>(
    class: u32,
    read: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let flag = if read { INPUT_SHUT } else { OUTPUT_SHUT };
    check_connected(class, linker, code);
    field(class, FLAGS, 0, code);
    code.extend([
        W::I32Const(flag),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    control(
        class,
        socket::SHUTDOWN,
        W::I32Const(i32::from(!read)),
        linker,
        code,
    );
    code.push(W::I32Const(0));
    code.push(W::I32LtS);
    fail_if(Builtin::IOException, linker, code);
    code.extend([W::LocalGet(0), cast(class)]);
    field(class, FLAGS, 0, code);
    code.extend([
        W::I32Const(flag),
        W::I32Or,
        W::StructSet {
            struct_type_index: class,
            field_index: FLAGS,
        },
        W::End,
        W::LocalGet(0),
    ]);
}

fn transfer<R: Read + Seek>(
    class: u32,
    read: bool,
    timed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let layout = nio::Layout::load(linker)?;
    code.push(W::LocalGet(1));
    code.push(W::RefIsNull);
    fail_if(Builtin::NullPointerException, linker, code);
    if read {
        check_destination(layout, 1, linker, code);
    }
    check_connected(class, linker, code);
    let length = 2 + u32::from(timed);
    let result = length + 1;
    layout.remaining(1, code);
    code.push(W::LocalSet(length));
    transfer_buffer(
        class,
        read,
        1,
        length,
        result,
        None,
        timed.then_some((2, true)),
        layout,
        linker,
        code,
    )?;
    code.push(W::LocalGet(result));
    Ok(vec![ValType::I32, ValType::I32])
}

#[allow(clippy::too_many_arguments)]
fn transfer_buffer<R: Read + Seek>(
    class: u32,
    read: bool,
    buffer: u32,
    length: u32,
    result: u32,
    total: Option<u32>,
    deadline: Option<(u32, bool)>,
    layout: nio::Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Block(BlockType::Empty));
    code.push(W::Loop(BlockType::Empty));
    field(class, FLAGS, 0, code);
    code.extend([
        W::I32Const(if read { INPUT_SHUT } else { OUTPUT_SHUT }),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    if read {
        code.extend([W::I32Const(socket::EOF), W::LocalSet(result), W::Br(2)]);
    } else {
        throw(output_closed(linker), linker, code);
    }
    code.push(W::End);
    field(class, BLOCKING, 0, code);
    code.push(W::If(BlockType::Empty));
    check_interrupted(linker, code)?;
    code.push(W::End);
    field(class, FD, 0, code);
    layout.positioned_backing(buffer, code);
    code.extend([
        W::LocalGet(length),
        W::I32Const(i32::from(read)),
        W::Call(linker.import(Import::NioSocketTransfer)),
        W::LocalTee(result),
        W::I32Const(socket::WOULD_BLOCK),
        W::I32Ne,
        W::BrIf(1),
        W::I32Const(0),
        W::LocalSet(result),
    ]);
    field(class, BLOCKING, 0, code);
    code.extend([W::I32Eqz, W::BrIf(1)]);
    if let Some(total) = total {
        code.extend([W::LocalGet(total), W::I64Eqz, W::I32Eqz, W::BrIf(1)]);
    }
    if let Some((deadline, asynchronous)) = deadline {
        adaptor::expired(deadline, linker, code);
        code.push(W::If(BlockType::Empty));
        if asynchronous {
            throw(builtin(Kind::InterruptedTimeout), linker, code);
        } else {
            adaptor::timeout_error("Read timed out", linker, code);
        }
        code.push(W::End);
    }
    poll(class, linker, code)?;
    code.extend([W::Br(0), W::End, W::End]);
    code.extend([W::LocalGet(result), W::I32Const(socket::EOF), W::I32LtS]);
    fail_if(Builtin::IOException, linker, code);
    code.extend([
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
    Ok(())
}

fn output_closed<R: Read + Seek>(linker: &Linker<R>) -> Builtin {
    if linker.classes.target_release() == 8 {
        Builtin::IoException(io::Class::ClosedChannel)
    } else {
        super::builtin(AsyncClose)
    }
}

fn vector<R: Read + Seek>(
    class: u32,
    read: bool,
    timed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let end = 4 + u32::from(timed);
    let buffer = end + 1;
    let length = end + 2;
    let result = end + 3;
    let total = end + 4;
    let layout = nio::Layout::load(linker)?;
    let array = linker.classes.load("[Ljava/nio/ByteBuffer;")?;
    vector_bounds(array, linker, code);
    check_connected(class, linker, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(3),
        W::I32Add,
        W::LocalSet(end),
        W::LocalGet(2),
        W::LocalSet(result),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(result),
        W::LocalGet(end),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(result),
        W::ArrayGet(array),
        W::LocalSet(buffer),
    ]);
    nonnull(buffer, linker, code);
    if read {
        check_destination(layout, buffer, linker, code);
    }
    code.extend([
        W::LocalGet(result),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(result),
        W::Br(0),
        W::End,
        W::End,
    ]);
    field(class, FLAGS, 0, code);
    code.extend([
        W::I32Const(if read { INPUT_SHUT } else { OUTPUT_SHUT }),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    if read {
        code.extend([W::I64Const(-1), W::Return]);
    } else {
        throw(output_closed(linker), linker, code);
    }
    code.push(W::End);
    field(class, BLOCKING, 0, code);
    code.push(W::If(BlockType::Empty));
    check_interrupted(linker, code)?;
    code.push(W::End);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(end),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(2),
        W::ArrayGet(array),
        W::LocalSet(buffer),
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(2),
    ]);
    layout.remaining(buffer, code);
    code.extend([W::LocalTee(length), W::I32Eqz, W::BrIf(0)]);
    transfer_buffer(
        class,
        read,
        buffer,
        length,
        result,
        Some(total),
        timed.then_some((4, true)),
        layout,
        linker,
        code,
    )?;
    code.extend([
        W::LocalGet(result),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(total),
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::I64Const(-1),
        W::LocalSet(total),
        W::End,
        W::Br(2),
        W::End,
        W::LocalGet(total),
        W::LocalGet(result),
        W::I64ExtendI32S,
        W::I64Add,
        W::LocalSet(total),
        W::LocalGet(result),
        W::LocalGet(length),
        W::I32LtS,
        W::BrIf(1),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(total),
    ]);
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I64,
    ])
}

fn vector_bounds<R: Read + Seek>(array: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::I32GtU,
        W::LocalGet(3),
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::LocalGet(2),
        W::I32Sub,
        W::I32GtU,
        W::I32Or,
    ]);
    fail_if(Builtin::IndexOutOfBoundsException, linker, code);
}

pub(in crate::wasm::bytecode::filesystem::path) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    provider::checked_exceptions(owner, name, descriptor)
        .or_else(|| datagram::checked_exceptions(owner, name, descriptor))
        .or_else(|| pipe::checked_exceptions(owner, name, descriptor))
}
