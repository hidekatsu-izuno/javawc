//! SOCKS5 negotiation and SOCKS4 fallback for an explicit URL proxy. The proxy handles only
//! the TCP stream. HTTP framing and TLS still target the origin.
use std::{io, net::IpAddr, sync::Mutex};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time,
};
use wasmtime_wasi_http::Error;

use super::Endpoint;
use javawc::wasm::archive_runtime::url_connection as op;

#[derive(Debug)]
pub(in crate::runtime_cli::archive::http) struct Failure(
    pub(in crate::runtime_cli::archive::http) i32,
);

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SOCKS negotiation failed ({})", self.0)
    }
}

impl std::error::Error for Failure {}

fn failure(status: i32) -> io::Error {
    io::Error::other(Failure(status))
}

fn reply_error(error: io::Error) -> io::Error {
    if error.kind() == io::ErrorKind::UnexpectedEof {
        failure(op::SOCKS_BAD_REPLY)
    } else {
        error
    }
}

struct Pending {
    stream: TcpStream,
    deadline: Option<time::Instant>,
}

#[derive(Default)]
struct State {
    pending: Option<Pending>,
    password: Option<Vec<u8>>,
    user: Vec<u8>,
}

impl State {
    // A failed handshake or disconnect invalidates socket credentials,
    // but does not change the guest identity for future connections.
    fn cancel(&mut self) {
        self.pending = None;
        self.password = None;
    }
}

// Each explicit URL connection owns one route. Credentials are consumed
// by one socket, including when a redirect opens the next socket.
#[derive(Default)]
pub(in crate::runtime_cli) struct Route(Mutex<State>);

pub(in crate::runtime_cli) enum Outcome {
    Ready(TcpStream),
    Password(Option<IpAddr>),
}

impl Route {
    pub(in crate::runtime_cli) fn set_user(&self, user: &str) {
        self.0.lock().expect("SOCKS state").user = user
            .chars()
            .map(|ch| u8::try_from(ch).unwrap_or(b'?'))
            .collect();
    }

    pub(in crate::runtime_cli) fn supply_default(&self) -> bool {
        let mut state = self.0.lock().expect("SOCKS state");
        let Ok(size) = u8::try_from(state.user.len()) else {
            state.pending = None;
            return false;
        };
        let mut packet = vec![1, size];
        packet.extend_from_slice(&state.user);
        packet.push(0);
        state.password = Some(packet);
        true
    }

    pub(in crate::runtime_cli) fn pending(&self) -> bool {
        self.0.lock().expect("SOCKS state").pending.is_some()
    }

    pub(in crate::runtime_cli) fn peer(&self) -> Option<IpAddr> {
        self.0
            .lock()
            .expect("SOCKS state")
            .pending
            .as_ref()?
            .stream
            .peer_addr()
            .ok()
            .map(|addr| addr.ip())
    }

    pub(in crate::runtime_cli) fn reset(&self) {
        self.0.lock().expect("SOCKS state").cancel();
    }

    pub(in crate::runtime_cli) fn supply(&self, password: Option<Vec<u8>>) -> bool {
        let mut state = self.0.lock().expect("SOCKS state");
        if state.pending.is_none() || password.is_none() {
            state.cancel();
            return false;
        }
        state.password = password;
        true
    }

    pub(in crate::runtime_cli) async fn connect(
        &self,
        endpoint: &Endpoint,
        host: &str,
        port: u16,
        timeout: Option<time::Duration>,
    ) -> Result<Outcome, Error> {
        self.negotiate(endpoint.connect(None), host, port, timeout)
            .await
    }

    // Socket(Proxy) has already connected its configured (possibly bound) socket.
    pub(in crate::runtime_cli) async fn on_stream(
        stream: TcpStream,
        host: &str,
        port: u16,
        user: &str,
    ) -> Result<TcpStream, Error> {
        let route = Self::default();
        route.set_user(user);
        route.supply_default();
        match route
            .negotiate(std::future::ready(Ok(stream)), host, port, None)
            .await?
        {
            Outcome::Ready(stream) => Ok(stream),
            Outcome::Password(_) => Err(Error::Connect(failure(op::SOCKS_AUTH_FAILED))),
        }
    }

    async fn negotiate(
        &self,
        connect: impl std::future::Future<Output = Result<TcpStream, Error>>,
        host: &str,
        port: u16,
        timeout: Option<time::Duration>,
    ) -> Result<Outcome, Error> {
        let (saved, password) = {
            let mut state = self.0.lock().expect("SOCKS state");
            (state.pending.take(), state.password.take())
        };
        let deadline = saved
            .as_ref()
            .map(|p| p.deadline)
            .unwrap_or_else(|| timeout.map(|delay| time::Instant::now() + delay));
        let negotiate = async {
            let (mut stream, auth) = if let Some(pending) = saved {
                (pending.stream, true)
            } else {
                let mut stream = connect.await?;
                stream
                    .write_all(&[5, 2, 0, 2])
                    .await
                    .map_err(Error::Connect)?;
                let mut method = [0; 2];
                stream
                    .read_exact(&mut method)
                    .await
                    .map_err(reply_error)
                    .map_err(Error::Connect)?;
                match method {
                    [5, 0] => (stream, false),
                    [5, 2] => (stream, true),
                    [5, 255] => return Err(Error::Connect(failure(op::SOCKS_NO_METHOD))),
                    [5, _] => return Err(Error::Connect(failure(op::SOCKS_AUTH_FAILED))),
                    _ => {
                        let user = self.0.lock().expect("SOCKS state").user.clone();
                        request_v4(&mut stream, host, port, &user)
                            .await
                            .map_err(Error::Connect)?;
                        return Ok(Outcome::Ready(stream));
                    }
                }
            };
            if auth {
                let Some(packet) = password else {
                    let peer = stream.peer_addr().ok().map(|addr| addr.ip());
                    self.0.lock().expect("SOCKS state").pending =
                        Some(Pending { stream, deadline });
                    return Ok(Outcome::Password(peer));
                };
                stream.write_all(&packet).await.map_err(Error::Connect)?;
                let mut reply = [0; 2];
                stream
                    .read_exact(&mut reply)
                    .await
                    .map_err(reply_error)
                    .map_err(Error::Connect)?;
                if reply != [1, 0] {
                    self.reset();
                    return Err(Error::Connect(failure(op::SOCKS_AUTH_FAILED)));
                }
            }
            request(&mut stream, host, port)
                .await
                .map_err(Error::Connect)?;
            Ok(Outcome::Ready(stream))
        };
        match deadline {
            Some(end) => time::timeout_at(end, negotiate)
                .await
                .map_err(|_| Error::ConnectionTimeout)?,
            None => negotiate.await,
        }
    }
}

async fn request(stream: &mut TcpStream, host: &str, port: u16) -> io::Result<()> {
    let mut packet = vec![5, 1, 0];
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            packet.push(1);
            packet.extend(ip.octets());
        }
        Ok(IpAddr::V6(ip)) => {
            packet.push(4);
            packet.extend(ip.octets());
        }
        Err(_) => {
            let len = u8::try_from(host.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
            packet.extend([3, len]);
            packet.extend_from_slice(host.as_bytes());
        }
    }
    packet.extend(port.to_be_bytes());
    stream.write_all(&packet).await?;
    let mut head = [0; 4];
    stream.read_exact(&mut head).await.map_err(reply_error)?;
    if head[0] != 5 || head[2] != 0 || head[1] > 8 {
        return Err(failure(op::SOCKS_BAD_REPLY));
    }
    if head[1] != 0 {
        return Err(failure(op::SOCKS_FAILURE - i32::from(head[1])));
    }
    let size = match head[3] {
        1 => 4,
        3 => usize::from(stream.read_u8().await.map_err(reply_error)?),
        4 => 16,
        _ => return Err(failure(op::SOCKS_BAD_ADDRESS)),
    };
    // Consume exactly the bound address and port, preserving any payload.
    let mut bound = [0; 257];
    stream
        .read_exact(&mut bound[..size + 2])
        .await
        .map_err(reply_error)?;
    Ok(())
}

// OpenJDK retries on the original socket if the method reply is not V5.
// V4 has no domain-name field. Resolve locally only for this fallback.
async fn request_v4(stream: &mut TcpStream, host: &str, port: u16, user: &[u8]) -> io::Result<()> {
    let mut addresses = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| failure(op::SOCKS4_UNRESOLVED))?;
    let ip = addresses
        .find_map(|address| match address.ip() {
            IpAddr::V4(ip) => Some(ip),
            IpAddr::V6(_) => None,
        })
        .ok_or_else(|| failure(op::SOCKS4_IPV4))?;
    if user.contains(&0) {
        return Err(failure(op::SOCKS4_AUTH_FAILED));
    }
    let mut packet = vec![4, 1];
    packet.extend(port.to_be_bytes());
    packet.extend(ip.octets());
    packet.extend_from_slice(user);
    packet.push(0);
    stream.write_all(&packet).await?;
    let mut reply = [0; 8];
    stream.read_exact(&mut reply).await.map_err(reply_error)?;
    if !matches!(reply[0], 0 | 4) {
        return Err(failure(op::SOCKS4_VERSION));
    }
    match reply[1] {
        90 => Ok(()),
        91 => Err(failure(op::SOCKS4_REJECTED)),
        92 => Err(failure(op::SOCKS4_UNREACHABLE)),
        93 => Err(failure(op::SOCKS4_AUTH_FAILED)),
        _ => Err(failure(op::SOCKS4_STATUS)),
    }
}
