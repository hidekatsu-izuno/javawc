//! Connections made with a Java InetAddress and an optional local binding.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use crate::runtime_cli::MutexExt;
use super::*;
use crate::runtime_cli::archive::{http::inet_address::from_octets, object::Payload};
use unjw::wasm::archive_runtime::http_layout;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::SocketOpenDatagram.name(),
        |mut caller: Caller<'_, T>, address: Rooted<StructRef>, port: i32| {
            if !crate::runtime_cli::network::allowed() {
                return Ok((op::CONNECT, None));
            }
            let Ok(port) = u16::try_from(port) else {
                return Ok((op::ARGUMENT, None));
            };
            let mut peer = socket_address(&mut caller, &address)?;
            peer.set_port(port);
            if !crate::runtime_cli::network::permits(peer) {
                return Ok((op::CONNECT, None));
            }
            let object = address.to_owned_rooted(&mut caller)?;
            let result = in_tokio(async {
                let local = if peer.is_ipv4() {
                    SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0))
                } else {
                    SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0))
                };
                let udp = tokio::net::UdpSocket::bind(local)
                    .await
                    .map_err(|_| op::BIND)?;
                udp.connect(peer).await.map_err(|_| op::CONNECT)?;
                let local = udp.local_addr().map_err(io_status)?;
                let socket = Socket::new(Configuration {
                    tls: None,
                    client: true,
                });
                *socket.endpoints.lock_unpoisoned() = Some(Endpoints {
                    host: peer.ip().to_string(),
                    peer_name: None,
                    peer_object: Some(Arc::new(object)),
                    peer,
                    local,
                    tcp: Some(Arc::new(Transport::datagram(udp))),
                });
                *socket.phase.lock().await = Phase::Connected(Vec::new());
                Ok::<_, i32>(Endpoint::Socket(Arc::new(socket)))
            });
            match result {
                Ok(endpoint) => Ok((0, Some(ExternRef::new(&mut caller, endpoint)?))),
                Err(status) => Ok((status, None)),
            }
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SocketBindAddress.name(),
        |mut caller: Caller<'_, T>, handle: Handle, local: Option<Rooted<StructRef>>, port: i32| {
            let Ok(port) = u16::try_from(port) else {
                return Ok(op::ARGUMENT);
            };
            let mut address = match local {
                Some(addr) => socket_address(&mut caller, &addr)?,
                None => SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)),
            };
            address.set_port(port);
            if !crate::runtime_cli::network::permits(address) {
                return Ok(op::BIND);
            }
            let socket = endpoint(&caller, &handle)?.socket()?;
            let result = in_tokio(async {
                let mut phase = socket.phase.lock().await;
                if socket.common.is_closed() {
                    return Err(op::CLOSED);
                }
                if !matches!(*phase, Phase::Fresh) {
                    return Err(op::BIND);
                }
                let tcp = socket
                    .common
                    .tcp_options
                    .lock_unpoisoned()
                    .open(address, false)
                    .map_err(io_status)?;
                tcp.bind(address).map_err(|_| op::BIND)?;
                let assigned = tcp.local_addr().map_err(io_status)?;
                socket.bound.set(assigned).map_err(|_| op::BIND)?;
                *phase = Phase::Bound(tcp);
                Ok(())
            });
            Ok(result.err().unwrap_or_default())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SocketConnectAddress.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         address: Rooted<StructRef>,
         port: i32,
         local: Option<Rooted<StructRef>>,
         local_port: i32,
         timeout: i32| {
            let Ok(port) = u16::try_from(port) else {
                return Ok(op::ARGUMENT);
            };
            if timeout < 0 {
                return Ok(op::ARGUMENT);
            }
            let mut peer = socket_address(&mut caller, &address)?;
            peer.set_port(port);
            let binding = if local_port == -1 {
                None
            } else {
                let Ok(local_port) = u16::try_from(local_port) else {
                    return Ok(op::ARGUMENT);
                };
                let mut binding = match local {
                    Some(local) => socket_address(&mut caller, &local)?,
                    None if peer.is_ipv4() => SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)),
                    None => SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0)),
                };
                binding.set_port(local_port);
                Some(binding)
            };
            let name = address
                .payload_field(&mut caller, http_layout::INET_ADDRESS_NAME as usize)?
                .anyref()
                .flatten()
                .map(|value| -> Result<String> {
                    let text = value.rooted_struct(&mut caller)?.context("invalid address name")?;
                    let units = text
                        .payload_field(&mut caller, 0)?
                        .anyref()
                        .flatten()
                        .context("missing address name characters")?
                        .rooted_array(&mut caller)?
                        .context("invalid address name characters")?;
                    string(&mut caller, &units)
                })
                .transpose()?
                .unwrap_or_else(|| peer.ip().to_string());
            let object = address.to_owned_rooted(&mut caller)?;
            let socket = endpoint(&caller, &handle)?.socket()?;
            let result = in_tokio(socket.common.waiting(timeout, async {
                let mut phase = socket.phase.lock().await;
                if !matches!(*phase, Phase::Fresh | Phase::Bound(_)) {
                    return Err(op::CONNECT);
                }
                if let Some(proxy) = socket.proxy.get() {
                    return proxy
                        .connect(socket, &mut phase, &name, port, Some((peer, object)))
                        .await;
                }
                socket
                    .connect_candidates(
                        &mut phase,
                        std::iter::once(peer),
                        binding,
                        &name,
                        Some(object),
                    )
                    .await
            }));
            Ok(result.err().unwrap_or_default())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SocketPeerAddress.name(),
        |mut caller: Caller<'_, T>, handle: Handle| {
            let peer = match endpoint(&caller, &handle)? {
                Endpoint::Listener(_) => None,
                Endpoint::Socket(socket) => socket
                    .endpoints
                    .lock_unpoisoned()
                    .as_ref()
                    .and_then(|endpoint| endpoint.peer_object.clone()),
            };
            Ok(peer.map(|peer| peer.to_rooted(&mut caller)))
        },
    )?;
    Ok(())
}

pub(super) fn socket_address<T>(
    caller: &mut Caller<'_, T>,
    address: &Rooted<StructRef>,
) -> Result<SocketAddr> {
    let scope = address
        .payload_field(&mut *caller, http_layout::INET_ADDRESS_SCOPE as usize)?
        .i32()
        .context("invalid address scope")? as u32;
    let bytes = address
        .payload_field(&mut *caller, http_layout::INET_ADDRESS_BYTES as usize)?
        .anyref()
        .flatten()
        .context("missing address bytes")?
        .rooted_array(&mut *caller)?
        .context("invalid address bytes")?;
    let length = bytes.len(&*caller)? as i32;
    let range = GuestBytes::new(&*caller, &bytes, 0, length)?;
    let mut octets = [0u8; 16];
    let output = octets
        .get_mut(..range.len())
        .context("invalid address length")?;
    range.copy_to(&mut *caller, 0, output)?;
    from_octets(output, scope).context("invalid address bytes")
}
