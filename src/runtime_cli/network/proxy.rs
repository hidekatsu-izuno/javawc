//! Proxy settings supplied to the WASI guest.

use std::net::IpAddr;

use hyper::http::uri::Authority;

pub(super) struct Settings {
    routes: [Option<Route>; 4],
    fallback: Option<Route>,
    bypass: Vec<Exclusion>,
}

pub(super) struct Route {
    pub host: String,
    pub port: i32,
}

struct Exclusion {
    host: HostPattern,
    port: Option<u16>,
}

enum HostPattern {
    Any,
    Domain(String),
    Address(IpAddr, u32),
}

impl Settings {
    pub fn new(environment: &[(String, String)]) -> Self {
        let setting = |lower: &str, upper: &str| {
            let find = |name| {
                environment
                    .iter()
                    .rev()
                    .find_map(|(key, value)| (key == name).then_some(value.as_str().trim()))
            };
            find(lower)
                .or_else(|| find(upper))
                .filter(|value| !value.is_empty())
        };
        let routes = [
            ("http_proxy", "HTTP_PROXY"),
            ("https_proxy", "HTTPS_PROXY"),
            ("ftp_proxy", "FTP_PROXY"),
            ("socks_proxy", "SOCKS_PROXY"),
        ]
        .map(|(lower, upper)| {
            let scheme = if lower == "socks_proxy" {
                "socks"
            } else {
                "http"
            };
            Route::parse(setting(lower, upper)?, scheme)
        });
        Self {
            routes,
            fallback: setting("all_proxy", "ALL_PROXY")
                .and_then(|value| Route::parse(value, "http")),
            bypass: setting("no_proxy", "NO_PROXY")
                .unwrap_or_default()
                .split(',')
                .filter_map(Exclusion::parse)
                .collect(),
        }
    }

    pub fn available(&self) -> bool {
        self.routes.iter().any(Option::is_some) || self.fallback.is_some()
    }

    pub fn select(&self, protocol: i32, host: &str) -> Option<&Route> {
        let (index, port) = match protocol {
            1 => (0, Some(80)),
            2 => (1, Some(443)),
            3 => (2, Some(21)),
            4 => (3, None),
            _ => return None,
        };
        let route = self.routes[index].as_ref().or(self.fallback.as_ref())?;
        let hostname = normalize(host);
        let address = hostname.parse().ok();
        if self
            .bypass
            .iter()
            .any(|rule| rule.matches(hostname, address, port))
        {
            return None;
        }
        Some(route)
    }
}

impl Route {
    fn parse(value: &str, default_scheme: &str) -> Option<Self> {
        let (scheme, address) = value.split_once("://").unwrap_or((default_scheme, value));
        let (sign, default_port) = match scheme.to_ascii_lowercase().as_str() {
            "http" => (1, 80),
            "socks" | "socks4" | "socks4a" | "socks5" | "socks5h" => (-1, 1080),
            _ => return None,
        };
        let authority = address.split(['/', '?', '#']).next()?;
        // The Java Authenticator supplies credentials when a proxy requests them.
        let authority = authority
            .rsplit_once('@')
            .map_or(authority, |(_, host)| host);
        let authority = authority.parse::<Authority>().ok()?;
        let host = authority.host();
        let port = if host == authority.as_str() {
            default_port
        } else {
            authority.port_u16()?
        };
        if host.is_empty() || port == 0 {
            return None;
        }
        Some(Self {
            host: unbracket(host).to_owned(),
            port: sign * i32::from(port),
        })
    }
}

impl Exclusion {
    fn parse(value: &str) -> Option<Self> {
        let value = value.trim();
        if value == "*" {
            return Some(Self {
                host: HostPattern::Any,
                port: None,
            });
        }
        if let Some((address, prefix)) = value.split_once('/') {
            let address: IpAddr = normalize(address).parse().ok()?;
            let prefix = prefix.parse().ok()?;
            return (prefix <= address_bits(address)).then_some(Self {
                host: HostPattern::Address(address, prefix),
                port: None,
            });
        }

        let (name, port) = if let Ok(address) = normalize(value).parse::<IpAddr>() {
            return Some(Self {
                host: HostPattern::Address(address, address_bits(address)),
                port: None,
            });
        } else if let Some((name, port)) = value.rsplit_once(':') {
            (name, Some(port.parse().ok()?))
        } else {
            (value, None)
        };
        let name = normalize(name.trim_start_matches("*.").trim_start_matches('.'));
        if name.is_empty() {
            return None;
        }
        let host = match name.parse() {
            Ok(address) => HostPattern::Address(address, address_bits(address)),
            Err(_) => HostPattern::Domain(name.to_ascii_lowercase()),
        };
        Some(Self { host, port })
    }

    fn matches(&self, host: &str, address: Option<IpAddr>, port: Option<u16>) -> bool {
        if self.port.is_some() && self.port != port {
            return false;
        }
        match self.host {
            HostPattern::Any => true,
            HostPattern::Domain(ref domain) if address.is_none() => {
                let host = host.to_ascii_lowercase();
                host == *domain
                    || host
                        .strip_suffix(domain)
                        .is_some_and(|prefix| prefix.ends_with('.'))
            }
            HostPattern::Address(IpAddr::V4(base), prefix) => {
                matches!(address, Some(IpAddr::V4(ip)) if (u32::from(base) ^ u32::from(ip)).leading_zeros() >= prefix)
            }
            HostPattern::Address(IpAddr::V6(base), prefix) => {
                matches!(address, Some(IpAddr::V6(ip)) if (u128::from(base) ^ u128::from(ip)).leading_zeros() >= prefix)
            }
            _ => false,
        }
    }
}

fn normalize(host: &str) -> &str {
    unbracket(host.trim_end_matches('.'))
}

fn unbracket(host: &str) -> &str {
    host.strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'))
        .unwrap_or(host)
}

fn address_bits(address: IpAddr) -> u32 {
    if address.is_ipv4() { 32 } else { 128 }
}
