//! Source addresses selected by HttpClient.Builder.localAddress.

use std::{
    fmt, io,
    net::{IpAddr, SocketAddr},
};

use hyper::Request;
use javawc::wasm::archive_runtime::http_layout;
use tokio::net::{TcpSocket, TcpStream, lookup_host};
use wasmtime::{Caller, Result, Rooted, StructRef, error::Context};
use wasmtime_wasi_http::Error;

use crate::runtime_cli::archive::object::{Payload as _, PayloadType as _};

use super::{array_field, inet_address, payload, reference_field};

#[derive(Clone, Copy)]
pub(in crate::runtime_cli) struct LocalAddress(SocketAddr);

impl LocalAddress {
    pub(super) fn read<T>(
        caller: &mut Caller<'_, T>,
        client: Option<&Rooted<StructRef>>,
    ) -> Result<Option<Self>> {
        let Some(client) = client else {
            return Ok(None);
        };
        if client
            .ty(&*caller)?
            .payload_field(http_layout::CLIENT_LOCAL_ADDRESS as usize)
            .is_none()
        {
            return Ok(None);
        }
        let Some(address) =
            reference_field(&mut *caller, client, http_layout::CLIENT_LOCAL_ADDRESS)?
        else {
            return Ok(None);
        };
        let object = address
            .as_struct(&*caller)?
            .context("invalid HTTP local address")?;
        let octets = array_field(&mut *caller, &object, http_layout::INET_ADDRESS_BYTES)?;
        let size = octets.len(&*caller)? as i32;
        let octets = payload(&mut *caller, &octets, 0, size)?;
        let scope = object
            .payload_field(&mut *caller, http_layout::INET_ADDRESS_SCOPE as usize)?
            .unwrap_i32();
        let address = inet_address::from_octets(&octets, scope as u32)
            .context("invalid HTTP local address bytes")?;
        Ok(Some(Self(address)))
    }

    pub(in crate::runtime_cli) fn for_request<B>(request: &Request<B>) -> Option<Self> {
        request.extensions().get::<Self>().copied()
    }
}

pub(in crate::runtime_cli) async fn connect(
    host: &str,
    port: u16,
    local: Option<LocalAddress>,
) -> std::result::Result<TcpStream, Error> {
    let Some(LocalAddress(local)) = local else {
        return TcpStream::connect((host, port))
            .await
            .map_err(Error::Connect);
    };
    let mut failure = None;
    for mut remote in lookup_host((host, port)).await.map_err(Error::Connect)? {
        let socket = match (local, remote.ip()) {
            (SocketAddr::V4(_), IpAddr::V4(_)) => TcpSocket::new_v4(),
            (SocketAddr::V4(_), IpAddr::V6(ip)) => {
                let Some(ip) = ip.to_ipv4_mapped() else {
                    continue;
                };
                remote = SocketAddr::new(ip.into(), port);
                TcpSocket::new_v4()
            }
            (SocketAddr::V6(_), IpAddr::V4(ip)) => {
                remote = SocketAddr::new(ip.to_ipv6_mapped().into(), port);
                TcpSocket::new_v6()
            }
            (SocketAddr::V6(_), IpAddr::V6(_)) => TcpSocket::new_v6(),
        }
        .map_err(Error::Connect)?;
        socket
            .bind(local)
            .map_err(|error| Error::Connect(io::Error::new(error.kind(), BindError(error))))?;
        match socket.connect(remote).await {
            Ok(stream) => return Ok(stream),
            Err(error) => failure = Some(error),
        }
    }
    Err(Error::Connect(failure.unwrap_or_else(|| {
        io::Error::new(
            io::ErrorKind::AddrNotAvailable,
            "No remote address for the configured local address family",
        )
    })))
}

#[derive(Debug)]
struct BindError(io::Error);

impl fmt::Display for BindError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl std::error::Error for BindError {}

pub(super) fn bind_message(error: &Error) -> Option<String> {
    let Error::Connect(error) = error else {
        return None;
    };
    let error = &error.get_ref()?.downcast_ref::<BindError>()?.0;
    let mut message = error.to_string();
    if let Some(marker) = message.rfind(" (os error ") {
        message.truncate(marker);
    }
    Some(message)
}
