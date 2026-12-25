//! Explicit proxy routes for java.net.Socket.
use crate::runtime_cli::archive::object::RootedGcExt as _;
use super::*;
use crate::runtime_cli::{
    archive::{Runtime, http::proxy::socks, object::Payload},
    http_tls,
};
use hyper_util::rt::TokioIo;

pub(super) struct Proxy {
    pub(super) socks: bool,
    host: String,
    port: u16,
    user: String,
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::SocketSetProxy.name(),
        move |mut caller: Caller<'_, T>,
              handle: Handle,
              socks: i32,
              address: Rooted<StructRef>|
              -> Result<()> {
            let port = address.payload_field(&mut caller, 1)?.unwrap_i32() as u16;
            let host = if let Some(inet) = address.payload_field(&mut caller, 2)?.anyref().flatten()
            {
                let record = inet.rooted_struct(&mut caller)?.context("invalid proxy address")?;
                typed::socket_address(&mut caller, &record)?
                    .ip()
                    .to_string()
            } else {
                let name = address
                    .payload_field(&mut caller, 0)?
                    .anyref()
                    .flatten()
                    .context("missing proxy host")?
                    .rooted_struct(&mut caller)?
                    .context("invalid proxy host")?;
                let units = name
                    .payload_field(&mut caller, 0)?
                    .anyref()
                    .flatten()
                    .context("missing proxy name")?
                    .rooted_array(&mut caller)?
                    .context("invalid proxy name")?;
                string(&mut caller, &units)?
            };
            let user = runtime(caller.data_mut())
                .properties
                .get("user.name")
                .cloned()
                .unwrap_or_default();
            endpoint(&caller, &handle)?
                .socket()?
                .proxy
                .set(Proxy {
                    socks: socks != 0,
                    host,
                    port,
                    user,
                })
                .map_err(|_| wasmtime::Error::msg("proxy already configured"))
        },
    )?;
    Ok(())
}

impl Proxy {
    pub(super) async fn connect(
        &self,
        socket: &Socket,
        phase: &mut Phase,
        host: &str,
        port: u16,
        target: Option<(SocketAddr, OwnedRooted<StructRef>)>,
    ) -> SocketResult<()> {
        if !crate::runtime_cli::network::permits_host(host, port) {
            return Err(op::CONNECT);
        }
        let addresses = crate::runtime_cli::network::endpoints((tls::host_name(&self.host), self.port))
            .await
            .map_err(|_| op::BAD_HOST)?;
        let stream = socket.dial(phase, addresses, None).await?;
        if self.socks {
            let (peer, object, destination) = match target {
                Some((addr, object)) => (addr, Some(object), addr.ip().to_string()),
                None => (
                    SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)),
                    None,
                    host.to_owned(),
                ),
            };
            let stream = socks::Route::on_stream(stream, &destination, port, &self.user)
                .await
                .map_err(|_| op::CONNECT)?;
            return socket.install_peer(phase, stream, host.to_owned(), object, peer, Vec::new());
        }
        let relay = stream.peer_addr().map_err(io_status)?;
        let authority = if host.contains(':') && !host.starts_with('[') {
            format!("[{host}]")
        } else {
            host.to_owned()
        };
        let tunnel = http_tls::connect_tunnel(stream, &authority, port, Default::default(), true)
            .await
            .map_err(|_| op::CONNECT)?;
        let http_tls::Tunnel::Established(upgraded) = tunnel else {
            return Err(op::CONNECT);
        };
        // Keep bytes that arrived in the same read as the CONNECT response.
        let parts = upgraded
            .into_inner()
            .downcast::<TokioIo<TcpStream>>()
            .map_err(|_| op::IO)?;
        socket.install_peer(
            phase,
            parts.io.into_inner(),
            relay.ip().to_string(),
            None,
            relay,
            parts.read_buf.to_vec(),
        )
    }
}
