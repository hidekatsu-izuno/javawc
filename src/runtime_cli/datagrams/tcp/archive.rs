#![forbid(unsafe_code)]

//! WasmGC channel buffers and endpoints for the shared WASI TCP backend.

use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
};

use javawc::wasm::archive_runtime::{Import, MODULE, nio_socket as channel};
use wasmtime::{Caller, Linker};

use super::super::selector::{READ, WRITE};
use super::{Datagrams, ErrorCode, HostTcpSocket, Result, abi};
use crate::runtime_cli::{
    archive::{
        filesystem::{BufferBacking, BufferEndpoint, buffer_offset},
        http::GuestArray,
    },
    http_io::{GuestBytes, bytes_array},
};
use wasmtime_wasi::runtime::in_tokio;

const CHUNK: usize = 64 * 1024;

pub(in crate::runtime_cli) fn link<T: 'static>(
    linker: &mut Linker<T>,
    sockets: impl Fn(&mut T) -> &mut Datagrams + Copy + Send + Sync + 'static,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::NioSocketInherited.name(),
        move |mut caller: Caller<'_, T>| sockets(caller.data_mut()).archive_inherited_socket(),
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioSocketOpen.name(),
        move |mut caller: Caller<'_, T>| {
            in_tokio(sockets(caller.data_mut()).open_socket(true, true))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioSocketOpenForOptions.name(),
        move |mut caller: Caller<'_, T>, server: i32| {
            in_tokio(sockets(caller.data_mut()).open_configured_socket(true, true, server != 0))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioSocketOption.name(),
        move |mut caller: Caller<'_, T>, fd: i32, key: i32, set: i32, value: i32| {
            if key == -1 {
                // Family-specific sockets stay on the portable WASI backend.
                // The async channel API requests the common mask with fd=-1.
                let supported = if !cfg!(target_os = "linux")
                    || sockets(caller.data_mut()).tcp.contains_key(&fd)
                {
                    channel::PORTABLE_OPTIONS
                } else if fd < 0 {
                    channel::LINUX_OPTIONS
                } else {
                    channel::LINUX_OPTIONS | (1 << channel::LINGER)
                };
                return Ok(i64::from(supported));
            }
            let (level, option) = match key {
                channel::RECEIVE_BUFFER => (1, 8),
                channel::SEND_BUFFER => (1, 7),
                channel::KEEP_ALIVE => (1, 9),
                channel::REUSE_ADDRESS => (1, 2),
                channel::NO_DELAY => (6, 1),
                channel::LINGER => (1, 13),
                channel::REUSE_PORT => (1, 15),
                _ => return Ok(abi::OPTION_FAILED),
            };
            let value = if key == channel::LINGER {
                value.clamp(-1, 65535)
            } else {
                value
            };
            sockets(caller.data_mut()).socket_option(
                fd,
                level,
                option,
                true,
                (set != 0).then_some(value),
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioSocketOpenFamily.name(),
        move |mut caller: Caller<'_, T>, family: i32| {
            let ipv6 = match family {
                0 => false,
                1 => true,
                _ => return Ok(channel::NO_FAMILY),
            };
            let sockets = sockets(caller.data_mut());
            in_tokio(async {
                let fd = sockets.open_socket(ipv6, true).await?;
                let Some((socket, mut wasi)) = sockets.tcp_socket(fd) else {
                    return Ok(channel::IO);
                };
                socket.archive_ipv6_wildcard = ipv6;
                if let Err(error) = socket.option_handle(&mut wasi) {
                    let error = error.downcast()?;
                    sockets.close(fd).await?;
                    return Ok(if error == ErrorCode::NotSupported {
                        channel::NO_FAMILY
                    } else {
                        channel::IO
                    });
                }
                Ok(fd)
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioSocketAddress.name(),
        move |mut caller: Caller<'_, T>,
              fd: i32,
              operation: i32,
              bytes: Option<GuestArray>,
              port: i32| {
            let port = u16::try_from(port)?;
            let ip = match bytes {
                Some(array) => {
                    let length = i32::try_from(array.len(&caller)?)?;
                    let source = GuestBytes::new(&caller, &array, 0, length)?;
                    match length {
                        4 => {
                            let mut bytes = [0; 4];
                            source.copy_to(&mut caller, 0, &mut bytes)?;
                            IpAddr::V4(Ipv4Addr::from(bytes))
                        }
                        16 => {
                            let mut bytes = [0; 16];
                            source.copy_to(&mut caller, 0, &mut bytes)?;
                            IpAddr::V6(Ipv6Addr::from(bytes))
                        }
                        _ => return Ok(channel::IO),
                    }
                }
                None => {
                    let ipv6 = sockets(caller.data_mut())
                        .tcp_socket(fd)
                        .is_some_and(|(socket, _)| socket.archive_ipv6_wildcard);
                    if ipv6 {
                        IpAddr::V6(Ipv6Addr::UNSPECIFIED)
                    } else {
                        IpAddr::V4(Ipv4Addr::UNSPECIFIED)
                    }
                }
            };
            let result = in_tokio(sockets(caller.data_mut()).socket_endpoint(
                fd,
                SocketAddr::new(ip, port),
                operation == channel::CONNECT,
                false,
            ))?;
            Ok(match result {
                0 if operation == channel::CONNECT => channel::WOULD_BLOCK,
                result if result >= 0 => result,
                result => failure(result),
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioSocketControl.name(),
        move |mut caller: Caller<'_, T>, fd: i32, operation: i32, value: i32| {
            let sockets = sockets(caller.data_mut());
            match operation {
                channel::CLOSE => return in_tokio(sockets.close(fd)),
                channel::LISTEN => {
                    let result = in_tokio(sockets.tcp_listen(fd, value))?;
                    return Ok(if result == 0 { 0 } else { failure(result) });
                }
                channel::ACCEPT => {
                    let result = in_tokio(sockets.tcp_accept(fd, false))?;
                    return Ok(if result >= 0 { result } else { failure(result) });
                }
                _ => {}
            }
            #[cfg(target_os = "linux")]
            if let Some(socket) = sockets.native.socket(fd) {
                return match operation {
                    channel::BLOCKING => {
                        socket.set_blocking(value != 0);
                        Ok(0)
                    }
                    channel::FINISH => {
                        let result = in_tokio(sockets.tcp_connect_ready(fd, 0))?;
                        Ok(if result > 0 { result } else { failure(result) })
                    }
                    channel::SHUTDOWN => {
                        let result = socket.shutdown(value);
                        Ok(if result == 0 { 0 } else { failure(result) })
                    }
                    channel::AVAILABLE => Ok(socket.available()),
                    _ => Ok(channel::IO),
                };
            }
            let Some((socket, mut wasi)) = sockets.tcp_socket(fd) else {
                return Ok(channel::IO);
            };
            match operation {
                channel::BLOCKING => {
                    socket.blocking = value != 0;
                    Ok(0)
                }
                channel::FINISH => {
                    let result = socket.finish_connect(&mut wasi)?;
                    Ok(if result > 0 { result } else { failure(result) })
                }
                channel::SHUTDOWN => super::status(socket.shutdown(&mut wasi, value))
                    .map(|result| if result == 0 { 0 } else { failure(result) }),
                channel::AVAILABLE => in_tokio(async { socket.available(&mut wasi) }),
                _ => Ok(channel::IO),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::NioSocketTransfer.name(),
        move |mut caller: Caller<'_, T>,
              fd: i32,
              backing: BufferBacking,
              start: i32,
              length: i32,
              input: i32| {
            let length = usize::try_from(length)?.min(CHUNK);
            if length == 0 {
                return Ok(0);
            }
            let position = buffer_offset(start);
            let buffer = BufferEndpoint::new(&mut caller, backing)?;
            if input != 0 {
                #[cfg(target_os = "linux")]
                if let Some(socket) = sockets(caller.data_mut()).native.socket(fd) {
                    let mut data = Vec::with_capacity(length);
                    let result = rustix::net::recv(
                        &socket.socket,
                        rustix::buffer::spare_capacity(&mut data),
                        rustix::net::RecvFlags::DONTWAIT,
                    );
                    let size = match result {
                        Ok((0, _)) => return Ok(channel::EOF),
                        Ok((size, _)) => size,
                        Err(error) => {
                            return Ok(failure(super::super::inherited::status(error.into())));
                        }
                    };
                    return Ok(if buffer.write(&mut caller, position, &data)? {
                        size as i32
                    } else {
                        channel::IO
                    });
                }
                let mut data = Vec::new();
                let result = {
                    let Some((socket, mut wasi)) = sockets(caller.data_mut()).tcp_socket(fd) else {
                        return Ok(channel::IO);
                    };
                    in_tokio(socket.receive_into(&mut wasi, length, false, |bytes| {
                        data.extend_from_slice(bytes);
                        Ok(())
                    }))?
                };
                if result == 0 {
                    return Ok(channel::EOF);
                }
                if result < 0 {
                    return Ok(failure(result));
                }
                if !buffer.write(&mut caller, position, &data)? {
                    return Ok(channel::IO);
                }
                Ok(result)
            } else {
                let mut data = vec![0; length];
                if !buffer.read(&mut caller, position, &mut data)? {
                    return Ok(channel::IO);
                }
                #[cfg(target_os = "linux")]
                if let Some(socket) = sockets(caller.data_mut()).native.socket(fd) {
                    return Ok(
                        match socket
                            .socket
                            .send_with_flags(&data, libc::MSG_DONTWAIT | libc::MSG_NOSIGNAL)
                        {
                            Ok(size) => size as i32,
                            Err(error) => failure(super::super::inherited::status(error)),
                        },
                    );
                }
                let Some((socket, mut wasi)) = sockets(caller.data_mut()).tcp_socket(fd) else {
                    return Ok(channel::IO);
                };
                let result = in_tokio(socket.send_from(
                    &mut wasi,
                    length,
                    false,
                    data,
                    |mut data, count| {
                        data.truncate(count);
                        Ok(data)
                    },
                ))?;
                Ok(if result < 0 { failure(result) } else { result })
            }
        },
    )?;
    for (import, remote) in [
        (Import::NioSocketEndpoint, false),
        (Import::NioSocketPeer, true),
    ] {
        linker.func_wrap(
            MODULE,
            import.name(),
            move |mut caller: Caller<'_, T>, fd: i32, template: GuestArray| {
                let sockets = sockets(caller.data_mut());
                let address = socket_address(sockets, fd, remote);
                let Some(address) = address else {
                    return Ok((-1, None));
                };
                let bytes = match address.ip() {
                    IpAddr::V4(ip) => ip.octets().to_vec(),
                    IpAddr::V6(ip) => ip.octets().to_vec(),
                };
                Ok((
                    i32::from(address.port()),
                    Some(bytes_array(&mut caller, &template, &bytes)?),
                ))
            },
        )?;
    }
    linker.func_wrap(
        MODULE,
        Import::NioSelectorReady.name(),
        move |mut caller: Caller<'_, T>, fd: i32, interests: i32| {
            const ACCEPT: i32 = 16;
            const CONNECT: i32 = 8;
            let sockets = sockets(caller.data_mut());
            #[cfg(target_os = "linux")]
            let inherited = sockets.native.socket(fd).and_then(|socket| {
                socket.is_stream().then(|| {
                    if socket.socket.peer_addr().is_ok() {
                        READ | WRITE
                    } else {
                        ACCEPT
                    }
                })
            });
            #[cfg(not(target_os = "linux"))]
            let inherited = None;
            let supported = if let Some(native_interests) = inherited {
                native_interests
            } else if let Some((socket, _)) = sockets.tcp_socket(fd) {
                if socket.listening {
                    ACCEPT
                } else if socket.connecting {
                    CONNECT
                } else if socket.streams.is_some() {
                    READ | WRITE
                } else {
                    0
                }
            } else {
                0
            };
            let interests = interests & supported;
            if interests == 0 {
                return Ok(0);
            }
            let read = interests & (ACCEPT | READ);
            let write = interests & (CONNECT | WRITE);
            let mask = if read != 0 { READ } else { 0 } | if write != 0 { WRITE } else { 0 };
            let readiness = in_tokio(sockets.poll_sources(HashMap::from([(fd, mask)]), 0))?;
            let events = readiness.get(&fd).copied().unwrap_or_default();
            Ok(if events & READ != 0 { read } else { 0 }
                | if events & WRITE != 0 { write } else { 0 })
        },
    )?;
    Ok(())
}

fn socket_address(sockets: &mut Datagrams, fd: i32, remote: bool) -> Option<SocketAddr> {
    #[cfg(target_os = "linux")]
    if let Some(socket) = sockets.native.socket(fd) {
        let address = if remote {
            socket.socket.peer_addr()
        } else {
            socket.socket.local_addr()
        };
        return address.ok()?.as_socket().map(super::super::canonical);
    }
    let (socket, mut wasi) = sockets.tcp_socket(fd)?;
    let handle = socket.handle().ok()?;
    if remote {
        wasi.remote_address(handle)
    } else {
        wasi.local_address(handle)
    }
    .ok()
    .map(SocketAddr::from)
}

fn failure(result: i32) -> i32 {
    match result {
        abi::UNAVAILABLE => channel::WOULD_BLOCK,
        abi::REFUSED => channel::REFUSED,
        abi::UNREACHABLE => channel::UNREACHABLE,
        _ => channel::IO,
    }
}
