use std::{
    io,
    net::{Ipv6Addr, SocketAddr, SocketAddrV6},
    os::windows::io::AsRawSocket,
    ptr,
    time::Instant,
};

use socket2::Socket;
use windows_sys::Win32::{
    Foundation::{
        ERROR_ACCESS_DENIED, ERROR_HOST_UNREACHABLE, ERROR_NETWORK_UNREACHABLE, GetLastError,
        HANDLE, INVALID_HANDLE_VALUE,
    },
    NetworkManagement::IpHelper::{
        ICMP_ECHO_REPLY, ICMPV6_ECHO_REPLY_LH, IP_DEST_HOST_UNREACHABLE, IP_DEST_NET_UNREACHABLE,
        IP_DEST_PORT_UNREACHABLE, IP_DEST_PROT_UNREACHABLE, IP_OPTION_INFORMATION,
        IP_REQ_TIMED_OUT, IP_SUCCESS, Icmp6CreateFile, Icmp6SendEcho2, IcmpCloseHandle,
        IcmpCreateFile, IcmpSendEcho, IcmpSendEcho2Ex,
    },
    Networking::WinSock::{
        AF_INET6, POLLWRNORM, SOCKADDR_IN6, WSAGetLastError, WSAPOLLFD, WSAPoll,
    },
};

use super::{Request, ResultCode, no_route, wait_until};

struct IcmpHandle(HANDLE);

impl Drop for IcmpHandle {
    fn drop(&mut self) {
        // SAFETY: The handle was acquired by an ICMP create call.
        unsafe { IcmpCloseHandle(self.0) };
    }
}

pub(super) fn echo(request: Request) -> Option<ResultCode> {
    // SAFETY: Both APIs return INVALID_HANDLE_VALUE on failure.
    let handle = unsafe {
        if request.destination.is_ipv4() {
            IcmpCreateFile()
        } else {
            Icmp6CreateFile()
        }
    };
    if handle == INVALID_HANDLE_VALUE {
        // SAFETY: Read the current thread error immediately after create failed.
        let code = unsafe { GetLastError() };
        if code == ERROR_ACCESS_DENIED {
            return None;
        }
        return Some(failed(code));
    }
    Some(send(&IcmpHandle(handle), request))
}

fn send(handle: &IcmpHandle, request: Request) -> ResultCode {
    let Ok(ttl) = u8::try_from(request.ttl) else {
        return ResultCode::Socket;
    };
    let options = IP_OPTION_INFORMATION {
        Ttl: ttl,
        ..IP_OPTION_INFORMATION::default()
    };
    let options = if ttl == 0 {
        ptr::null()
    } else {
        &raw const options
    };
    let data = [0_u8; 16];
    // An aligned buffer with room for either header, the echoed data,
    // error data and the IO_STATUS_BLOCK used by the IPv6 API.
    let mut reply = [0_u64; 32];
    let timeout = request.timeout.as_millis() as u32;
    let buffer = reply.as_mut_ptr().cast();
    let capacity = size_of_val(&reply) as u32;
    let size = data.len() as u16;

    // These are synchronous ICMP API calls. The request data, options and
    // writable reply buffer stay valid until each call returns.
    match request.destination {
        SocketAddr::V4(destination) => {
            let dest = u32::from_ne_bytes(destination.ip().octets());
            let count = match request.source {
                // SAFETY: The synchronous call borrows live data and a bounded reply buffer.
                Some(SocketAddr::V4(source)) => unsafe {
                    IcmpSendEcho2Ex(
                        handle.0,
                        ptr::null_mut(),
                        None,
                        ptr::null(),
                        u32::from_ne_bytes(source.ip().octets()),
                        dest,
                        data.as_ptr().cast(),
                        size,
                        options,
                        buffer,
                        capacity,
                        timeout.max(1000),
                    )
                },
                // SAFETY: The request and response buffers live until this synchronous call returns.
                _ => unsafe {
                    IcmpSendEcho(
                        handle.0,
                        dest,
                        data.as_ptr().cast(),
                        size,
                        options,
                        buffer,
                        capacity,
                        timeout.max(1000),
                    )
                },
            };
            if count == 0 {
                // SAFETY: Read the current thread error after a failed send.
                return failed(unsafe { GetLastError() });
            }
            // SAFETY: A nonzero count guarantees a reply header in the aligned buffer.
            let reply = unsafe { &*reply.as_ptr().cast::<ICMP_ECHO_REPLY>() };
            acknowledge(reply.Status, reply.RoundTripTime, timeout)
        }
        SocketAddr::V6(destination) => {
            let source = match request.source {
                Some(SocketAddr::V6(source)) => source,
                _ => SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, 0, 0, 0),
            };
            // SAFETY: The IPv6 addresses and both buffers live until synchronous completion.
            let count = unsafe {
                Icmp6SendEcho2(
                    handle.0,
                    ptr::null_mut(),
                    None,
                    ptr::null(),
                    &sockaddr(source),
                    &sockaddr(destination),
                    data.as_ptr().cast(),
                    size,
                    options,
                    buffer,
                    capacity,
                    timeout,
                )
            };
            if count == 0 {
                // SAFETY: Read the current thread error after a failed send.
                return failed(unsafe { GetLastError() });
            }
            // SAFETY: A nonzero count guarantees a reply header in the aligned buffer.
            let reply = unsafe { &*reply.as_ptr().cast::<ICMPV6_ECHO_REPLY_LH>() };
            acknowledge(reply.Status, reply.RoundTripTime, timeout)
        }
    }
}

fn sockaddr(address: SocketAddrV6) -> SOCKADDR_IN6 {
    let mut socket = SOCKADDR_IN6 {
        sin6_family: AF_INET6,
        ..SOCKADDR_IN6::default()
    };
    socket.sin6_addr.u.Byte = address.ip().octets();
    socket.Anonymous.sin6_scope_id = address.scope_id();
    socket
}

fn acknowledge(status: u32, round_trip: u32, timeout: u32) -> ResultCode {
    if status == IP_SUCCESS && round_trip <= timeout {
        ResultCode::Reachable
    } else {
        ResultCode::Unreachable
    }
}

fn failed(code: u32) -> ResultCode {
    if matches!(
        code,
        IP_REQ_TIMED_OUT
            | IP_DEST_HOST_UNREACHABLE
            | IP_DEST_NET_UNREACHABLE
            | IP_DEST_PORT_UNREACHABLE
            | IP_DEST_PROT_UNREACHABLE
            | ERROR_NETWORK_UNREACHABLE
            | ERROR_HOST_UNREACHABLE
    ) || no_route(&io::Error::from_raw_os_error(code as i32))
    {
        ResultCode::Unreachable
    } else {
        ResultCode::Socket
    }
}

pub(super) fn writable(socket: &Socket, deadline: Instant) -> io::Result<bool> {
    let mut fd = WSAPOLLFD {
        fd: socket.as_raw_socket() as _,
        events: POLLWRNORM,
        revents: 0,
    };
    wait_until(deadline, |millis| {
        // SAFETY: WSAPoll borrows one descriptor until it returns.
        let result = unsafe { WSAPoll(&mut fd, 1, millis) };
        if result < 0 {
            // SAFETY: Read the thread-local Winsock error immediately after WSAPoll.
            Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }))
        } else {
            Ok(result != 0)
        }
    })
}
