//! Java DatagramSocket bridges the guest packet window to the NIO UDP provider.
use super::*;
use crate::runtime_cli::{archive::http::GuestArray, http_io::bytes_array};
use javawc::wasm::archive_runtime::{Import, MODULE};
use std::net::IpAddr;
use wasmtime::Linker;
use wasmtime_wasi::runtime::in_tokio;

fn interface_v4(index: i32) -> Option<i32> {
    if index == 0 {
        return Some(0);
    }
    let interfaces = crate::runtime_cli::network::interfaces::records(true).ok()?;
    let interface = interfaces.iter().find(|i| i.index == index as u32)?;
    interface
        .addresses
        .iter()
        .find_map(|a| match a.address.ip() {
            IpAddr::V4(ip) => Some(u32::from(ip) as i32),
            _ => None,
        })
}

fn address<T>(
    c: &mut Caller<'_, T>,
    bytes: Option<GuestArray>,
    port: i32,
) -> Result<Option<SocketAddr>> {
    let Ok(port) = u16::try_from(port) else {
        return Ok(None);
    };
    let Some(bytes) = bytes else {
        return Ok(Some((Ipv4Addr::UNSPECIFIED, port).into()));
    };
    let ip = match bytes.len(&*c)? {
        4 => {
            let mut addr = [0; 4];
            bytes.copy_i8_range_to_slice(c, 0, &mut addr)?;
            IpAddr::from(addr)
        }
        16 => {
            let mut addr = [0; 16];
            bytes.copy_i8_range_to_slice(c, 0, &mut addr)?;
            IpAddr::from(addr)
        }
        _ => return Ok(None),
    };
    Ok(Some((ip, port).into()))
}

pub(in crate::runtime_cli) fn link<T: 'static>(
    l: &mut Linker<T>,
    sockets: impl Fn(&mut T) -> &mut Datagrams + Copy + Send + Sync + 'static,
) -> Result<()> {
    l.func_wrap(
        MODULE,
        Import::DatagramOpen.name(),
        move |mut c: Caller<'_, T>, reuse: i32| -> Result<i32> {
            let d = sockets(c.data_mut());
            let fd = in_tokio(d.open_ip_socket(cfg!(target_os = "linux"), false, reuse != 0))?;
            if fd >= 0 {
                d.socket_option(fd, 1, 6, true, Some(1))?;
            }
            Ok(fd)
        },
    )?;
    l.func_wrap(
        MODULE,
        Import::DatagramControl.name(),
        move |mut c: Caller<'_, T>, fd: i32, level: i32, key: i32, value: i32| -> Result<i32> {
            let d = sockets(c.data_mut());
            match level {
                -1 => in_tokio(d.close(fd)),
                -2 => in_tokio(d.disconnect(fd)),
                -3 => {
                    let v6 = d.multicast_interface(fd, true, Some(value));
                    let v4 = interface_v4(value).is_some_and(|address| {
                        d.multicast_interface(fd, false, Some(address)) != abi::OPTION_FAILED
                    });
                    Ok(if v6 != abi::OPTION_FAILED || v4 {
                        0
                    } else {
                        -1
                    })
                }
                -4 => {
                    // Selection must not consume the next packet, including an empty one.
                    let interest = key & (selector::READ | selector::WRITE);
                    if interest == 0 {
                        return Ok(0);
                    }
                    let ready = in_tokio(d.socket_poll(fd, interest, 0))?;
                    Ok(if ready < 0 || ready & selector::INVALID != 0 {
                        0
                    } else if ready & (selector::ERROR | selector::HANGUP) != 0 {
                        interest
                    } else {
                        ready & interest
                    })
                }
                _ => Ok(i32::try_from(d.socket_option(
                    fd,
                    level,
                    key,
                    true,
                    (value >= 0).then_some(value),
                )?)
                .unwrap_or(-1)),
            }
        },
    )?;
    l.func_wrap(
        MODULE,
        Import::DatagramEndpoint.name(),
        move |mut c: Caller<'_, T>,
              fd: i32,
              op: i32,
              bytes: Option<GuestArray>,
              port: i32|
              -> Result<i32> {
            let Some(addr) = address(&mut c, bytes, if op >= 2 { 0 } else { port })? else {
                return Ok(-1);
            };
            let d = sockets(c.data_mut());
            if op < 2 {
                return in_tokio(d.endpoint(fd, addr, op == 1));
            }
            let join = op == 2;
            Ok(match addr.ip() {
                IpAddr::V4(ip) => {
                    let Some(interface) = interface_v4(port) else {
                        return Ok(-1);
                    };
                    d.multicast4(fd, interface, u32::from(ip) as i32, 0, false, join)
                }
                IpAddr::V6(ip) => {
                    let b = ip.octets();
                    d.multicast6(
                        fd,
                        port,
                        (
                            u64::from_le_bytes(b[..8].try_into().unwrap()),
                            u64::from_le_bytes(b[8..].try_into().unwrap()),
                        ),
                        (0, 0),
                        false,
                        false,
                        join,
                    )
                }
            })
        },
    )?;
    l.func_wrap(
        MODULE,
        Import::DatagramLocal.name(),
        move |mut c: Caller<'_, T>, fd: i32, template: GuestArray| -> Result<_> {
            let d = sockets(c.data_mut());
            let mut raw = d.address_part(fd, false, 2)?.to_le_bytes().to_vec();
            if d.address_part(fd, false, 0)? == 6 {
                raw.extend(d.address_part(fd, false, 3)?.to_le_bytes());
            } else {
                raw.truncate(4);
            }
            let port = d.address_part(fd, false, 1)? as i32;
            Ok((bytes_array(&mut c, &template, &raw)?, port))
        },
    )?;
    l.func_wrap(
        MODULE,
        Import::DatagramTransfer.name(),
        move |mut c: Caller<'_, T>,
              fd: i32,
              bytes: GuestArray,
              offset: u32,
              len: u32,
              peer: Option<GuestArray>,
              port: i32,
              timeout: i32|
              -> Result<(i32, Option<GuestArray>, i32)> {
            let len = len.min(u16::MAX as u32);
            let mut memory = Memory::default();
            let ptr = memory.allocate(i64::from(len) + abi::IPV6_SIZE as i64);
            if ptr == 0 {
                return Ok((-1, None, 0));
            }
            let buf = ptr + abi::IPV6_SIZE as i64;
            if timeout < 0 {
                let Some(addr) = address(&mut c, peer, port)? else {
                    return Ok((-1, None, 0));
                };
                let mut data = vec![0; len as usize];
                bytes.copy_i8_range_to_slice(&mut c, offset, &mut data)?;
                memory.write_bytes(buf, &data)?;
                let raw = encode_address(addr);
                memory.write_bytes(ptr, &raw)?;
                let size = if addr.is_ipv4() {
                    abi::IPV4_SIZE
                } else {
                    abi::IPV6_SIZE
                };
                let d = sockets(c.data_mut());
                let n = in_tokio(d.send(
                    &mut memory,
                    fd,
                    buf,
                    len as i32,
                    ptr,
                    size as i32,
                    false,
                    true,
                ))?;
                return Ok((n, None, 0));
            }
            let d = sockets(c.data_mut());
            let n = in_tokio(async {
                let read = d.receive(
                    &mut memory,
                    fd,
                    buf,
                    len as i32,
                    ptr,
                    peer.is_some(),
                    false,
                    true,
                );
                if timeout == 0 {
                    return read.await;
                }
                tokio::time::timeout(std::time::Duration::from_millis(timeout as u64), read)
                    .await
                    .unwrap_or(Ok(abi::UNAVAILABLE))
            })?;
            if n < 0 {
                return Ok((n, None, 0));
            }
            let size = memory.with_bytes(ptr, 2, |b| {
                Ok(if b == abi::IPV4.to_le_bytes() {
                    abi::IPV4_SIZE
                } else {
                    abi::IPV6_SIZE
                })
            })?;
            let Some(addr) = read_address(&memory, ptr, size as i32)? else {
                return Ok((-1, None, 0));
            };
            memory.with_bytes(buf, n.into(), |data| {
                bytes.copy_i8_range_from_slice(&mut c, offset, data)
            })?;
            let addr = canonical(addr);
            let ip = match addr.ip() {
                IpAddr::V4(v) => v.octets().to_vec(),
                IpAddr::V6(v) => v.octets().to_vec(),
            };
            Ok((
                n,
                Some(bytes_array(&mut c, &bytes, &ip)?),
                i32::from(addr.port()),
            ))
        },
    )?;
    Ok(())
}
