//! Classic Java socket options applied to the actual TCP descriptor.

use std::{io, net::SocketAddr, sync::OnceLock, time::Duration};

use javawc::wasm::archive_runtime::{nio_socket as standard, socket as op};
use socket2::{Domain, Protocol, SockRef, Socket, Type};
use tokio::net::TcpSocket;

#[derive(Default)]
pub(super) struct Options {
    values: [Option<i32>; op::OPTION_COUNT],
}

pub(super) fn classic_key(key: i32) -> Option<usize> {
    Some(match key {
        standard::RECEIVE_BUFFER => op::RECEIVE_BUFFER,
        standard::SEND_BUFFER => op::SEND_BUFFER,
        standard::KEEP_ALIVE => op::KEEP_ALIVE,
        standard::REUSE_ADDRESS => op::REUSE_ADDRESS,
        standard::LINGER => op::LINGER,
        standard::NO_DELAY => op::NO_DELAY,
        standard::TRAFFIC_CLASS => op::TRAFFIC_CLASS,
        standard::REUSE_PORT => op::REUSE_PORT,
        standard::QUICK_ACK => op::QUICK_ACK,
        _ => return None,
    })
}

pub(super) fn supported() -> i32 {
    static SUPPORTED: OnceLock<i32> = OnceLock::new();
    *SUPPORTED.get_or_init(|| {
        let Ok(socket) = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP)) else {
            return 0;
        };
        let socket = SockRef::from(&socket);
        (0..=standard::QUICK_ACK)
            .filter(|&key| classic_key(key).is_some_and(|op| get(&socket, op).is_ok()))
            .fold(0, |mask, key| mask | (1 << key))
    })
}

impl Options {
    pub(super) fn open(&self, address: SocketAddr, listener: bool) -> io::Result<TcpSocket> {
        if !crate::runtime_cli::network::allowed() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let socket = if address.is_ipv4() {
            TcpSocket::new_v4()?
        } else {
            TcpSocket::new_v6()?
        };
        if listener {
            socket.set_reuseaddr(true)?;
        }
        let endpoint = SockRef::from(&socket);
        for (key, value) in self.values.iter().enumerate() {
            if let Some(value) = value {
                update(&endpoint, key, *value)?;
            }
        }
        Ok(socket)
    }

    pub(super) fn control(
        &mut self,
        endpoint: Option<SockRef<'_>>,
        listener: bool,
        operation: i32,
        value: i32,
    ) -> io::Result<i32> {
        let (key, set) = op::tcp_option(operation);
        let fallback;
        let endpoint = if let Some(endpoint) = endpoint {
            endpoint
        } else {
            fallback = self.open(SocketAddr::from(([0, 0, 0, 0], 0)), listener)?;
            SockRef::from(&fallback)
        };
        if set {
            update(&endpoint, key, value)?;
            self.values[key] = Some(value);
            Ok(0)
        } else {
            get(&endpoint, key)
        }
    }
}

fn update(socket: &SockRef<'_>, key: usize, value: i32) -> io::Result<()> {
    match key {
        op::RECEIVE_BUFFER if value >= 0 => socket.set_recv_buffer_size(value as usize),
        op::SEND_BUFFER if value >= 0 => socket.set_send_buffer_size(value as usize),
        op::KEEP_ALIVE => socket.set_keepalive(value != 0),
        op::REUSE_ADDRESS => socket.set_reuse_address(value != 0),
        op::NO_DELAY => socket.set_tcp_nodelay(value != 0),
        #[cfg(not(target_os = "redox"))]
        op::OOB_INLINE => socket.set_out_of_band_inline(value != 0),
        op::LINGER => socket.set_linger(u64::try_from(value).ok().map(Duration::from_secs)),
        op::TRAFFIC_CLASS if (0..=255).contains(&value) => socket.set_tos_v4(value as u32),
        #[cfg(any(
            target_os = "android",
            target_os = "freebsd",
            target_os = "linux",
            target_os = "netbsd",
            target_os = "openbsd",
            target_os = "macos",
            target_os = "ios"
        ))]
        op::REUSE_PORT => socket.set_reuse_port(value != 0),
        #[cfg(any(
            target_os = "android",
            target_os = "fuchsia",
            target_os = "linux",
            target_os = "cygwin"
        ))]
        op::QUICK_ACK => socket.set_tcp_quickack(value != 0),
        _ => Err(io::ErrorKind::InvalidInput.into()),
    }
}

fn get(socket: &SockRef<'_>, key: usize) -> io::Result<i32> {
    match key {
        op::RECEIVE_BUFFER => socket.recv_buffer_size().map(buffer_size),
        op::SEND_BUFFER => socket.send_buffer_size().map(buffer_size),
        op::KEEP_ALIVE => socket.keepalive().map(i32::from),
        op::REUSE_ADDRESS => socket.reuse_address().map(i32::from),
        op::NO_DELAY => socket.tcp_nodelay().map(i32::from),
        #[cfg(not(target_os = "redox"))]
        op::OOB_INLINE => socket.out_of_band_inline().map(i32::from),
        op::LINGER => socket
            .linger()
            .map(|linger| linger.map_or(-1, |linger| linger.as_secs().min(i32::MAX as u64) as i32)),
        op::TRAFFIC_CLASS => socket.tos_v4().map(|value| value as i32),
        #[cfg(any(
            target_os = "android",
            target_os = "freebsd",
            target_os = "linux",
            target_os = "netbsd",
            target_os = "openbsd",
            target_os = "macos",
            target_os = "ios"
        ))]
        op::REUSE_PORT => socket.reuse_port().map(i32::from),
        #[cfg(any(
            target_os = "android",
            target_os = "fuchsia",
            target_os = "linux",
            target_os = "cygwin"
        ))]
        op::QUICK_ACK => socket.tcp_quickack().map(i32::from),
        _ => Err(io::ErrorKind::InvalidInput.into()),
    }
}

fn buffer_size(size: usize) -> i32 {
    let size = if cfg!(target_os = "linux") {
        size / 2
    } else {
        size
    };
    size.min(i32::MAX as usize) as i32
}
