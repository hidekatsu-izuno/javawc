//! The CLI runs one deployment per process. Resolve trusted grants once,
//! before workers start. Guest DNS cannot change the granted addresses.
use std::{
    net::{IpAddr, SocketAddr, ToSocketAddrs},
    sync::OnceLock,
};

#[derive(Default)]
pub(in crate::runtime_cli) struct Access {
    restricted: bool,
    grants: Vec<Grant>,
}

struct Grant {
    address: IpAddr,
    prefix: u8,
    port: Option<u16>,
    name: Option<String>,
}

impl Grant {
    fn matches(&self, address: IpAddr) -> bool {
        let difference = match (self.address, address.to_canonical()) {
            (IpAddr::V4(a), IpAddr::V4(b)) => (a.to_bits() ^ b.to_bits()).leading_zeros(),
            (IpAddr::V6(a), IpAddr::V6(b)) => (a.to_bits() ^ b.to_bits()).leading_zeros(),
            _ => return false,
        };
        difference >= u32::from(self.prefix)
    }
}

impl Access {
    pub(in crate::runtime_cli) fn add(&mut self, spec: &str) -> Result<(), String> {
        self.restricted = true;
        if spec.is_empty() {
            self.grants.clear();
            return Ok(());
        }
        let invalid = || format!("invalid --allow-net value {spec:?}, expected HOST[:PORT] or CIDR");
        if let Some((ip, prefix)) = spec.split_once('/') {
            let address = ip.parse::<IpAddr>().map_err(|_| invalid())?;
            let prefix = prefix.parse::<u8>().map_err(|_| invalid())?;
            if address != address.to_canonical()
                || prefix > if address.is_ipv4() { 32 } else { 128 }
            {
                return Err(invalid());
            }
            self.grants.push(Grant {
                address,
                prefix,
                port: None,
                name: None,
            });
            return Ok(());
        }
        let (host, port) = if spec.parse::<IpAddr>().is_ok() {
            (spec, None)
        } else if let Some((host, port)) = spec.rsplit_once(':') {
            let host = host
                .strip_prefix('[')
                .and_then(|h| h.strip_suffix(']'))
                .unwrap_or(host);
            (host, Some(port.parse::<u16>().map_err(|_| invalid())?))
        } else {
            (spec, None)
        };
        let name = if host.parse::<IpAddr>().is_ok() {
            None
        } else {
            if host.is_empty()
                || !host
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b".-_".contains(&c))
            {
                return Err(invalid());
            }
            Some(host.to_ascii_lowercase())
        };
        let before = self.grants.len();
        for addr in (host, 0)
            .to_socket_addrs()
            .map_err(|e| format!("--allow-net {spec}: {e}"))?
        {
            let address = addr.ip().to_canonical();
            self.grants.push(Grant {
                address,
                prefix: if address.is_ipv4() { 32 } else { 128 },
                port,
                name: name.clone(),
            });
        }
        if before == self.grants.len() {
            return Err(invalid());
        }
        Ok(())
    }

    fn permits(&self, addr: SocketAddr) -> bool {
        !self.restricted
            || self
                .grants
                .iter()
                .any(|g| g.port.is_none_or(|p| p == addr.port()) && g.matches(addr.ip()))
    }

    pub(in crate::runtime_cli) fn install(self) -> Result<(), String> {
        POLICY
            .set(self)
            .map_err(|_| "network policy already configured".into())
    }
}

static POLICY: OnceLock<Access> = OnceLock::new();

fn policy() -> &'static Access {
    POLICY.get_or_init(Access::default)
}

pub(in crate::runtime_cli) fn unrestricted() -> bool {
    !policy().restricted
}

pub(in crate::runtime_cli) fn allowed() -> bool {
    unrestricted() || !policy().grants.is_empty()
}

pub(in crate::runtime_cli) fn permits(address: SocketAddr) -> bool {
    policy().permits(address)
}

pub(in crate::runtime_cli) fn pinned(host: &str) -> Vec<SocketAddr> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return policy()
            .grants
            .iter()
            .any(|g| g.matches(ip))
            .then_some(SocketAddr::new(ip, 0))
            .into_iter()
            .collect();
    }
    policy()
        .grants
        .iter()
        .filter(|g| {
            g.name
                .as_deref()
                .is_some_and(|name| name.eq_ignore_ascii_case(host))
        })
        .map(|g| SocketAddr::new(g.address, 0))
        .collect()
}

// A proxy connection only checks the relay's address. Check the requested
// origin separately, even when the connection comes from a pool.
pub(in crate::runtime_cli) fn permits_host(host: &str, port: u16) -> bool {
    unrestricted()
        || pinned(crate::runtime_cli::tls::host_name(host))
            .into_iter()
            .any(|a| permits(SocketAddr::new(a.ip(), port)))
}

pub(in crate::runtime_cli) fn check_http_target(
    uri: &hyper::Uri,
) -> Result<(), wasmtime_wasi_http::Error> {
    use wasmtime_wasi_http::Error;
    if unrestricted() {
        return Ok(());
    }
    let host = uri.host().ok_or(Error::HttpRequestUriInvalid)?;
    let port = uri
        .port_u16()
        .unwrap_or(if uri.scheme_str() == Some("https") {
            443
        } else {
            80
        });
    permits_host(host, port)
        .then_some(())
        .ok_or(Error::HttpRequestDenied)
}

pub(in crate::runtime_cli) async fn endpoints(
    (host, port): (&str, u16),
) -> std::io::Result<std::vec::IntoIter<SocketAddr>> {
    let addresses: Vec<_> = if unrestricted() {
        tokio::net::lookup_host((host, port)).await?.collect()
    } else {
        pinned(host)
            .into_iter()
            .map(|mut address| {
                address.set_port(port);
                address
            })
            .filter(|a| permits(*a))
            .collect()
    };
    if addresses.is_empty() && !unrestricted() {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    Ok(addresses.into_iter())
}

pub(in crate::runtime_cli) fn configure_wasi(builder: &mut wasmtime_wasi::WasiCtxBuilder) {
    configure(builder, false);
}

pub(in crate::runtime_cli) fn configure_nio(builder: &mut wasmtime_wasi::WasiCtxBuilder) {
    configure(builder, true);
}

fn configure(builder: &mut wasmtime_wasi::WasiCtxBuilder, nio: bool) {
    use wasmtime_wasi::sockets::SocketAddrUse;
    builder
        .allow_tcp(allowed())
        .allow_udp(allowed())
        .allow_ip_name_lookup(unrestricted());
    if unrestricted() {
        builder.inherit_network();
    } else {
        builder.socket_addr_check(move |address, usage| {
            // Wasmtime checks the OS-assigned source port before a connect.
            // The private NIO context checks explicit binds in endpoint() and
            // socket_endpoint() before entering WASI. Raw WASI has no such gate.
            let implicit = nio
                && allowed()
                && address.port() == 0
                && address.ip().is_unspecified()
                && matches!(usage, SocketAddrUse::TcpBind | SocketAddrUse::UdpBind);
            Box::pin(async move { implicit || permits(address) })
        });
    }
}
