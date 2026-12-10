//! OpenJDK's Linux socket-option keys over store-owned sockets.

use std::collections::BTreeMap;

use wasmtime_wasi::p2::{
    TcpSocket, UdpSocket,
    bindings::sockets::{network::ErrorCode, tcp::HostTcpSocket, udp::HostUdpSocket},
};

use super::{
    Caller, Datagrams, HostState, LinkerInstance, Resource, Result, SocketResult,
    WasiSocketsCtxView, abi, borrow,
};

pub(in crate::runtime_cli) const INTERFACE: &str = "javawc:runtime/network@0.16.0";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Name {
    ReuseAddress,
    Broadcast,
    SendBuffer,
    ReceiveBuffer,
    KeepAlive,
    InlineUrgentData,
    Linger,
    NoDelay,
    KeepIdle,
    KeepInterval,
    KeepCount,
    #[cfg(target_os = "linux")]
    ReusePort,
    #[cfg(target_os = "linux")]
    TrafficClass4,
    #[cfg(target_os = "linux")]
    TrafficClass6,
    #[cfg(target_os = "linux")]
    MulticastInterface4,
    #[cfg(target_os = "linux")]
    MulticastInterface6,
    #[cfg(target_os = "linux")]
    MulticastHops4,
    #[cfg(target_os = "linux")]
    MulticastHops6,
    #[cfg(target_os = "linux")]
    MulticastLoop4,
    #[cfg(target_os = "linux")]
    MulticastLoop6,
}

pub(super) type Settings = BTreeMap<Name, i32>;

const NANOS_PER_SECOND: u64 = 1_000_000_000;

impl Name {
    fn from_guest(level: i32, option: i32) -> Option<Self> {
        // SocketOptionRegistry in the Linux OpenJDK source archive defines
        // these guest values. No unrecognized key reaches a host syscall.
        Some(match (level, option) {
            (1, 2) => Self::ReuseAddress,
            (1, 6) => Self::Broadcast,
            (1, 7) => Self::SendBuffer,
            (1, 8) => Self::ReceiveBuffer,
            (1, 9) => Self::KeepAlive,
            (1, 10) => Self::InlineUrgentData,
            (1, 13) => Self::Linger,
            (6, 1) => Self::NoDelay,
            (6, 4) => Self::KeepIdle,
            (6, 5) => Self::KeepInterval,
            (6, 6) => Self::KeepCount,
            #[cfg(target_os = "linux")]
            (1, 15) => Self::ReusePort,
            #[cfg(target_os = "linux")]
            (0, 1) => Self::TrafficClass4,
            #[cfg(target_os = "linux")]
            (41, 67) => Self::TrafficClass6,
            #[cfg(target_os = "linux")]
            (0, 32) => Self::MulticastInterface4,
            #[cfg(target_os = "linux")]
            (41, 17) => Self::MulticastInterface6,
            #[cfg(target_os = "linux")]
            (0, 33) => Self::MulticastHops4,
            #[cfg(target_os = "linux")]
            (41, 18) => Self::MulticastHops6,
            #[cfg(target_os = "linux")]
            (0, 34) => Self::MulticastLoop4,
            #[cfg(target_os = "linux")]
            (41, 19) => Self::MulticastLoop6,
            _ => return None,
        })
    }

    fn is_buffer_size(self) -> bool {
        matches!(self, Self::SendBuffer | Self::ReceiveBuffer)
    }

    fn tcp_get(
        self,
        wasi: &mut WasiSocketsCtxView<'_>,
        socket: Resource<TcpSocket>,
    ) -> SocketResult<u64> {
        match self {
            Self::SendBuffer => HostTcpSocket::send_buffer_size(wasi, socket),
            Self::ReceiveBuffer => HostTcpSocket::receive_buffer_size(wasi, socket),
            Self::KeepAlive => wasi.keep_alive_enabled(socket).map(u64::from),
            Self::KeepIdle => wasi
                .keep_alive_idle_time(socket)
                .map(|n| n / NANOS_PER_SECOND),
            Self::KeepInterval => wasi
                .keep_alive_interval(socket)
                .map(|n| n / NANOS_PER_SECOND),
            Self::KeepCount => wasi.keep_alive_count(socket).map(u64::from),
            _ => Err(ErrorCode::NotSupported.into()),
        }
    }

    pub(super) fn tcp_set(
        self,
        wasi: &mut WasiSocketsCtxView<'_>,
        socket: Resource<TcpSocket>,
        value: i32,
    ) -> SocketResult<()> {
        let value = u32::try_from(value).map_err(|_| ErrorCode::InvalidArgument)?;
        match self {
            Self::SendBuffer => {
                HostTcpSocket::set_send_buffer_size(wasi, socket, u64::from(value.max(1)))
            }
            Self::ReceiveBuffer => {
                HostTcpSocket::set_receive_buffer_size(wasi, socket, u64::from(value.max(1)))
            }
            Self::KeepAlive => wasi.set_keep_alive_enabled(socket, value != 0),
            Self::KeepIdle => {
                wasi.set_keep_alive_idle_time(socket, u64::from(value) * NANOS_PER_SECOND)
            }
            Self::KeepInterval => {
                wasi.set_keep_alive_interval(socket, u64::from(value) * NANOS_PER_SECOND)
            }
            Self::KeepCount => wasi.set_keep_alive_count(socket, value),
            _ => Err(ErrorCode::NotSupported.into()),
        }
    }

    fn udp_get(
        self,
        wasi: &mut WasiSocketsCtxView<'_>,
        socket: Resource<UdpSocket>,
    ) -> SocketResult<u64> {
        match self {
            Self::SendBuffer => HostUdpSocket::send_buffer_size(wasi, socket),
            Self::ReceiveBuffer => HostUdpSocket::receive_buffer_size(wasi, socket),
            _ => Err(ErrorCode::NotSupported.into()),
        }
    }

    pub(super) fn udp_set(
        self,
        wasi: &mut WasiSocketsCtxView<'_>,
        socket: Resource<UdpSocket>,
        value: i32,
    ) -> SocketResult<()> {
        let size = u32::try_from(value).map_err(|_| ErrorCode::InvalidArgument)?;
        match self {
            Self::SendBuffer => {
                HostUdpSocket::set_send_buffer_size(wasi, socket, u64::from(size.max(1)))
            }
            Self::ReceiveBuffer => {
                HostUdpSocket::set_receive_buffer_size(wasi, socket, u64::from(size.max(1)))
            }
            _ => Err(ErrorCode::NotSupported.into()),
        }
    }
}

impl super::tcp::Socket {
    fn option(
        &mut self,
        wasi: &mut WasiSocketsCtxView<'_>,
        name: Name,
        value: Option<i32>,
    ) -> SocketResult<u64> {
        let handle = self.option_handle(wasi)?;
        if let Some(value) = value {
            name.tcp_set(wasi, handle, value)?;
            self.options.insert(name, value);
            Ok(0)
        } else {
            name.tcp_get(wasi, handle)
        }
    }
}

impl super::Socket {
    fn option(
        &mut self,
        wasi: &mut WasiSocketsCtxView<'_>,
        name: Name,
        value: Option<i32>,
    ) -> SocketResult<u64> {
        if let Some(value) = value {
            name.udp_set(wasi, borrow(&self.handle), value)?;
            self.options.insert(name, value);
            Ok(0)
        } else {
            name.udp_get(wasi, borrow(&self.handle))
        }
    }
}

impl Datagrams {
    pub(super) fn socket_option(
        &mut self,
        fd: i32,
        level: i32,
        option: i32,
        convert: bool,
        value: Option<i32>,
    ) -> Result<i64> {
        let Some(name) = Name::from_guest(level, option) else {
            return Ok(abi::OPTION_FAILED);
        };
        #[cfg(unix)]
        if let Some(socket) = self.native.socket(fd) {
            return Ok(socket
                .option(name, value, convert)
                .map_or(abi::OPTION_FAILED, i64::from));
        }
        let result = if let Some((socket, mut wasi)) = self.tcp_socket(fd) {
            socket.option(&mut wasi, name, value)
        } else if let Some((socket, mut wasi)) = self.socket(fd) {
            socket.option(&mut wasi, name, value)
        } else {
            return Ok(abi::OPTION_FAILED);
        };
        match result {
            Ok(mut number) => {
                // The WASI provider reports normalized buffer sizes on Linux.
                if cfg!(target_os = "linux") && !convert && name.is_buffer_size() {
                    number = number.saturating_mul(2);
                }
                Ok(number.min(i32::MAX as u64) as i64)
            }
            Err(error) => {
                error.downcast()?;
                Ok(abi::OPTION_FAILED)
            }
        }
    }
}

pub(in crate::runtime_cli) fn link_core<T: 'static>(
    linker: &mut wasmtime::Linker<T>,
    state: fn(&mut T) -> &mut Datagrams,
) -> Result<()> {
    use crate::runtime_cli::network::CORE_MODULE;
    linker.func_wrap(
        CORE_MODULE,
        "socket-option",
        move |mut caller: Caller<'_, T>,
              fd: i32,
              level: i32,
              option: i32,
              convert: i32,
              set: i32,
              value: i32| {
            state(caller.data_mut()).socket_option(
                fd,
                level,
                option,
                convert != 0,
                (set != 0).then_some(value),
            )
        },
    )?;
    linker.func_wrap(
        CORE_MODULE,
        "socket-poll",
        move |mut caller: Caller<'_, T>, fd: i32, events: i32, timeout: i64| {
            wasmtime_wasi::runtime::in_tokio(
                state(caller.data_mut()).socket_poll(fd, events, timeout),
            )
        },
    )?;
    linker.func_wrap(
        CORE_MODULE,
        "socket-available",
        move |mut caller: Caller<'_, T>, fd: i32| state(caller.data_mut()).socket_available(fd),
    )?;
    Ok(())
}

pub(in crate::runtime_cli) fn link_component(
    interface: &mut LinkerInstance<'_, HostState>,
) -> Result<()> {
    interface.func_wrap(
        "socket-option",
        |mut store, (fd, level, option, convert, set, value): (i32, i32, i32, bool, bool, i32)| {
            Ok((store.data_mut().datagrams.socket_option(
                fd,
                level,
                option,
                convert,
                set.then_some(value),
            )?,))
        },
    )?;
    interface.func_wrap_async(
        "socket-poll",
        |mut store, (fd, events, timeout): (i32, i32, i64)| {
            Box::new(async move {
                Ok((store
                    .data_mut()
                    .datagrams
                    .socket_poll(fd, events, timeout)
                    .await?,))
            })
        },
    )?;
    interface.func_wrap("socket-available", |mut store, (fd,): (i32,)| {
        Ok((store.data_mut().datagrams.socket_available(fd)?,))
    })?;
    Ok(())
}
