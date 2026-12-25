//! Endpoints selected by Java ProxySelector callbacks and the default selector.

use crate::runtime_cli::archive::object::RootedGcExt as _;
pub(in crate::runtime_cli) mod socks;

use std::collections::HashMap;

use unjw::wasm::archive_runtime::{Import, MODULE, http_proxy};
use tokio::net::TcpStream;
use wasmtime::{AsContextMut, Caller, EqRef, Linker, Result, Rooted, error::Context};
use wasmtime_wasi_http::Error;

use super::{
    GuestArray, array_field, char_array,
    local_address::{self, SocketOptions},
    reference_field, string,
};
use crate::runtime_cli::{
    archive::{Runtime, filesystem, integer_parse, object::Payload as _, uri},
    tls,
};

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::HttpDefaultProxy.name(),
        move |mut caller: Caller<'_, T>, address: GuestArray, release: i32| {
            let text = string(&mut caller, &address)?;
            let selected = uri::proxy_target(&text).and_then(|(scheme, host)| {
                select(runtime(caller.data_mut()), scheme, &host, release)
                    .map(|route| route.map(|(kind, host, port)| (kind, host.to_owned(), port)))
            });
            let (kind, port, host) = match selected {
                Ok(None) => return Ok((http_proxy::DIRECT, 0, None)),
                Ok(Some((kind, host, port))) => (kind, i32::from(port), host),
                Err(message) => (http_proxy::ARGUMENT_ERROR, 0, message),
            };
            char_array(&mut caller, &address, host.encode_utf16())
                .map(|chars| (kind, port, Some(chars)))
        },
    )?;
    Ok(())
}

type Property = (&'static str, &'static str);
const HTTP: Property = ("http.proxyHost", "http.proxyPort");
const HTTPS: Property = ("https.proxyHost", "https.proxyPort");
const FTP: Property = ("ftp.proxyHost", "ftp.proxyPort");
const LEGACY_FTP: Property = ("ftpProxyHost", "ftpProxyPort");
const PROXY: Property = ("proxyHost", "proxyPort");
const SOCKS: Property = ("socksProxyHost", "socksProxyPort");
const LOCAL_HOSTS: &str = "localhost|127.*|[::1]|0.0.0.0|[::0]";

fn net_properties(runtime: &Runtime, release: i32) -> HashMap<String, String> {
    let mut values = HashMap::new();
    let _ = filesystem::read_properties(runtime, filesystem::Configuration::Network, release, |(key, value)| {
        let Ok(key) = String::from_utf16(&key) else {
            return;
        };
        if [HTTP, HTTPS, FTP, LEGACY_FTP, PROXY, SOCKS]
            .iter()
            .any(|&(host, port)| key == host || key == port)
            || matches!(
                key.as_str(),
                "http.nonProxyHosts" | "ftp.nonProxyHosts" | "socksNonProxyHosts"
            )
        {
            let value = String::from_utf16_lossy(&value);
            // The bundled HTTP and FTP exclusions are already covered by
            // LOCAL_HOSTS. Don't repeat those matches for every request.
            if matches!(key.as_str(), "http.nonProxyHosts" | "ftp.nonProxyHosts")
                && !value.is_empty()
                && LOCAL_HOSTS.strip_prefix(&value).is_some_and(|rest| {
                    rest.is_empty() || rest.starts_with('|')
                })
            {
                values.remove(&key);
            } else {
                values.insert(key, value);
            }
        }
    });
    values
}

pub(super) fn select<'a>(
    runtime: &'a Runtime,
    scheme: &str,
    host: &str,
    release: i32,
) -> std::result::Result<Option<(i32, &'a str, u16)>, String> {
    let (candidates, exceptions, default_port): (&[Property], _, _) =
        match scheme.to_ascii_lowercase().as_str() {
            "http" => (&[HTTP, PROXY, SOCKS], "http.nonProxyHosts", 80),
            "https" => (&[HTTPS, PROXY, SOCKS], "http.nonProxyHosts", 443),
            "ftp" => (&[FTP, LEGACY_FTP, PROXY, SOCKS], "ftp.nonProxyHosts", 80),
            "socket" => (&[SOCKS], "socksNonProxyHosts", 1080),
            _ => return Ok(None),
        };
    let defaults = runtime
        .net_properties
        .get_or_init(|| net_properties(runtime, release));
    let get = |name: &str| runtime.properties.get(name).or_else(|| defaults.get(name));
    let Some((selected, proxy_host)) = candidates.iter().find_map(|&(name, port)| {
        let host = get(name)?.as_str();
        (!host.is_empty()).then_some(((name, port), host))
    }) else {
        return Ok(None);
    };
    let host = host.to_lowercase();
    // An explicitly empty list opts out of the default loopback exclusions.
    let excluded = match get(exceptions) {
        Some(patterns) if patterns.is_empty() => false,
        Some(patterns) => matches_hosts(patterns, &host) || matches_hosts(LOCAL_HOSTS, &host),
        None => matches_hosts(LOCAL_HOSTS, &host),
    };
    if !host.is_empty() && excluded {
        return Ok(None);
    }
    let property_port = |name| {
        get(name)
            .and_then(|port| decode_number(port, release))
            .filter(|&port| port != 0)
    };
    let socks = selected == SOCKS;
    let port = property_port(selected.1)
        .or_else(|| {
            if socks {
                return None;
            }
            candidates
                .iter()
                .filter(|&&candidate| candidate != selected && candidate != SOCKS)
                .find_map(|&(_, name)| property_port(name))
        })
        .unwrap_or(if socks { 1080 } else { default_port });
    let port = u16::try_from(port).map_err(|_| format!("port out of range:{port}"))?;
    let kind = if socks {
        http_proxy::SOCKS
    } else {
        http_proxy::HTTP
    };
    Ok(Some((kind, proxy_host, port)))
}

fn matches_hosts(patterns: &str, host: &str) -> bool {
    patterns
        .split('|')
        .filter(|pattern| !pattern.is_empty())
        .any(|pattern| {
            let pattern = pattern.to_lowercase();
            if pattern == "*" {
                return true;
            }
            if let Some(suffix) = pattern.strip_prefix('*') {
                return match suffix.strip_suffix('*') {
                    Some(infix) => host.contains(infix),
                    None => host.ends_with(suffix),
                };
            }
            match pattern.strip_suffix('*') {
                Some(prefix) => host.starts_with(prefix),
                None => host == pattern,
            }
        })
}

pub(in crate::runtime_cli::archive) fn decode_number(text: &str, release: i32) -> Option<i32> {
    let negative = text.starts_with('-');
    let text = text.strip_prefix(['-', '+']).unwrap_or(text);
    let (radix, digits) = if let Some(digits) = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .or_else(|| text.strip_prefix('#'))
    {
        (16, digits)
    } else if text.len() > 1
        && let Some(digits) = text.strip_prefix('0')
    {
        (8, digits)
    } else {
        (10, text)
    };
    if digits.starts_with(['-', '+']) {
        return None;
    }
    let digits: Vec<_> = digits.encode_utf16().collect();
    let number = integer_parse::parse(&digits, radix, release, true)?;
    i32::try_from(if negative { -number } else { number }).ok()
}

pub(super) struct AuthenticationRules {
    forward: Vec<String>,
    tunnel: Vec<String>,
}

impl AuthenticationRules {
    pub(super) fn new(properties: &HashMap<String, String>) -> Self {
        let schemes = |name: &str, default: &str| {
            properties
                .get(name)
                .map_or(default, String::as_str)
                .split(',')
                .map(str::trim)
                .filter(|scheme| !scheme.is_empty())
                .map(str::to_owned)
                .collect()
        };
        Self {
            forward: schemes("jdk.http.auth.proxying.disabledSchemes", ""),
            tunnel: schemes("jdk.http.auth.tunneling.disabledSchemes", "Basic"),
        }
    }

    pub(super) fn allows(&self, tunnel: bool, value: &[u8]) -> bool {
        let disabled = if tunnel { &self.tunnel } else { &self.forward };
        if disabled.is_empty() {
            return true;
        }
        if value.is_empty() {
            return false;
        }
        let split = value
            .iter()
            .position(u8::is_ascii_whitespace)
            .unwrap_or(value.len());
        !disabled
            .iter()
            .any(|scheme| scheme.as_bytes().eq_ignore_ascii_case(&value[..split]))
    }
}

pub(in crate::runtime_cli) struct Endpoint {
    pub(in crate::runtime_cli) socks: Option<Box<socks::Route>>,
    host: String,
    port: u16,
}

impl Endpoint {
    pub(super) fn new(host: &str, port: u16) -> Self {
        Self {
            socks: None,
            host: host.to_owned(),
            port,
        }
    }

    pub(super) fn address(&self) -> (&str, u16) {
        (&self.host, self.port)
    }

    pub(super) fn decode(store: &mut impl AsContextMut, address: Rooted<EqRef>) -> Result<Self> {
        let address = address
            .rooted_struct(store.as_context_mut())?
            .context("invalid HTTP proxy address")?;
        let text = reference_field(store.as_context_mut(), &address, 0)?
            .context("missing HTTP proxy host")?
            .rooted_struct(store.as_context_mut())?
            .context("invalid HTTP proxy host")?;
        let chars = array_field(store.as_context_mut(), &text, 0)?;
        let host = string(store, &chars)?;
        let port = address
            .payload_field(store.as_context_mut(), 1)?
            .unwrap_i32();
        Ok(Self {
            socks: None,
            host,
            port: u16::try_from(port).context("invalid HTTP proxy port")?,
        })
    }

    pub(in crate::runtime_cli) async fn connect(
        &self,
        local: Option<SocketOptions>,
    ) -> std::result::Result<TcpStream, Error> {
        local_address::connect(tls::host_name(&self.host), self.port, local).await
    }
}
