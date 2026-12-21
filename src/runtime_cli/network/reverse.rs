//! Resolves an IP address to a name without a numeric-address fallback.

use std::net::IpAddr;

pub(in crate::runtime_cli) fn confirmed(address: IpAddr, policy: i32) -> Option<String> {
    resolve(address).filter(|host| {
        super::lookup::resolve(Some(host.clone()), policy)
            .iter()
            .any(|forward| forward.ip() == address)
    })
}

pub(super) fn name(length: i32, low: u64, high: u64) -> Option<String> {
    let low = low.to_le_bytes();
    let address = match length {
        4 => IpAddr::from(<[u8; 4]>::try_from(&low[..4]).unwrap()),
        16 => {
            let mut bytes = [0; 16];
            bytes[..8].copy_from_slice(&low);
            bytes[8..].copy_from_slice(&high.to_le_bytes());
            IpAddr::from(bytes)
        }
        _ => return None,
    };
    resolve(address)
}

#[cfg(unix)]
pub(in crate::runtime_cli) fn resolve(address: IpAddr) -> Option<String> {
    if !crate::runtime_cli::network::unrestricted() {
        return None;
    }
    use std::{mem, ptr};

    fn get_name<T>(socket: &T, name: &mut [u8]) -> libc::c_int {
        // The caller supplies the initialized sockaddr variant and its
        // capacity. The output buffer is writable and no service is requested.
        unsafe {
            libc::getnameinfo(
                ptr::from_ref(socket).cast(),
                mem::size_of::<T>() as _,
                name.as_mut_ptr().cast(),
                name.len() as _,
                ptr::null_mut(),
                0,
                libc::NI_NAMEREQD,
            )
        }
    }

    let mut name = [0u8; 1025];
    let status = match address {
        IpAddr::V4(address) => {
            // Socket address fields are integers, C address structs and padding.
            let mut socket: libc::sockaddr_in = unsafe { mem::zeroed() };
            socket.sin_family = libc::AF_INET as _;
            socket.sin_addr.s_addr = u32::from_ne_bytes(address.octets());
            get_name(&socket, &mut name)
        }
        IpAddr::V6(address) => {
            let mut socket: libc::sockaddr_in6 = unsafe { mem::zeroed() };
            socket.sin6_family = libc::AF_INET6 as _;
            socket.sin6_addr.s6_addr = address.octets();
            get_name(&socket, &mut name)
        }
    };
    if status != 0 {
        return None;
    }
    let length = name.iter().position(|&byte| byte == 0)?;
    String::from_utf8(name[..length].to_vec()).ok()
}

#[cfg(windows)]
pub(in crate::runtime_cli) fn resolve(address: IpAddr) -> Option<String> {
    if !crate::runtime_cli::network::unrestricted() {
        return None;
    }
    use std::{mem, ptr};
    use windows_sys::Win32::Networking::WinSock::{
        AF_INET, AF_INET6, GetNameInfoW, NI_NAMEREQD, SOCKADDR_IN, SOCKADDR_IN6,
    };

    fn get_name<T>(socket: &T, name: &mut [u16]) -> i32 {
        // The caller supplies the initialized sockaddr variant. The output
        // buffer capacity is measured in UTF-16 code units.
        unsafe {
            GetNameInfoW(
                ptr::from_ref(socket).cast(),
                mem::size_of::<T>() as _,
                name.as_mut_ptr(),
                name.len() as u32,
                ptr::null_mut(),
                0,
                NI_NAMEREQD as i32,
            )
        }
    }

    let _winsock = super::Winsock::start()?;
    let mut name = [0u16; 1025];
    let status = match address {
        IpAddr::V4(address) => {
            let mut socket = SOCKADDR_IN {
                sin_family: AF_INET,
                ..SOCKADDR_IN::default()
            };
            socket.sin_addr.S_un.S_addr = u32::from_ne_bytes(address.octets());
            get_name(&socket, &mut name)
        }
        IpAddr::V6(address) => {
            let mut socket = SOCKADDR_IN6 {
                sin6_family: AF_INET6,
                ..SOCKADDR_IN6::default()
            };
            socket.sin6_addr.u.Byte = address.octets();
            get_name(&socket, &mut name)
        }
    };
    if status != 0 {
        return None;
    }
    let length = name.iter().position(|&unit| unit == 0)?;
    String::from_utf16(&name[..length]).ok()
}

#[cfg(not(any(unix, windows)))]
pub(in crate::runtime_cli) fn resolve(_: IpAddr) -> Option<String> {
    None
}
