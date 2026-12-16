//! URLPermission describes a grant. It never resolves hostnames or opens sockets.
use super::*;
use std::net::{Ipv4Addr, Ipv6Addr};

#[derive(PartialEq)]
struct Rule {
    scheme: String,
    wildcard: bool,
    host: String,
    range: (i32, i32),
    path: Option<String>,
    methods: Vec<String>,
    headers: Vec<String>,
}

fn actions(input: &str, headers: bool) -> Option<Vec<String>> {
    if input.contains([' ', '\t', ':']) {
        return None;
    }
    let mut values = input
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|word| {
            let mut upper = true;
            word.chars()
                .map(|ch| {
                    let c = if upper { ch.to_ascii_uppercase() } else { ch };
                    upper = !headers || ch == '-';
                    c
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>();
    values.sort_unstable_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    Some(values)
}

fn includes(granted: &[String], requested: &[String]) -> bool {
    requested.is_empty()
        || granted.first().is_some_and(|s| s == "*")
        || granted
            .windows(requested.len())
            .any(|part| part == requested)
}

fn port_range(scheme: &str, port: &str) -> (i32, i32) {
    let default = match scheme {
        "http" => (80, 80),
        "https" => (443, 443),
        _ => (-1, -1),
    };
    if port.is_empty() {
        return default;
    }
    let Some((lo, hi)) = ports(port) else {
        return default;
    };
    match (i32::try_from(lo), i32::try_from(hi)) {
        (Ok(lo), Ok(hi)) => (lo, hi),
        _ => default,
    }
}

fn ipv4(host: &str) -> Option<String> {
    let mut parts = host.split('.').peekable();
    let mut address = 0u32;
    let mut shift = 32u32;
    while let Some(part) = parts.next() {
        let n = part.parse::<u32>().ok()?;
        if parts.peek().is_some() {
            if shift <= 8 || n > 255 {
                return None;
            }
            shift -= 8;
            address |= n << shift;
        } else {
            if shift < 32 && n >= 1 << shift {
                return None;
            }
            address |= n;
        }
    }
    Some(
        Ipv4Addr::from(address)
            .octets()
            .map(|b| (b as i8).to_string())
            .join("."),
    )
}

impl Rule {
    fn parse(name: &str, spec: &str) -> Option<Self> {
        let (scheme, rest) = name.split_once(':')?;
        let scheme = scheme.to_lowercase();
        let (authority, path) = if rest == "*" {
            ("*", None)
        } else {
            let rest = rest.strip_prefix("//")?;
            let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
            (authority, Some(path.to_owned()))
        };
        let authority = authority.split_once('@').map_or(authority, |pair| pair.1);
        let (host, port, wildcard) = if let Some(v6) = authority.strip_prefix('[') {
            let (literal, tail) = v6.split_once(']')?;
            let addr = literal.parse::<Ipv6Addr>().ok()?;
            let host = addr.segments().map(|n| format!("{n:04x}")).join(":");
            (host, tail.split_once(':').map_or("", |pair| pair.1), false)
        } else {
            let (host, port) = authority.split_once(':').unwrap_or((authority, ""));
            let wildcard = host.starts_with('*');
            let host = host.strip_prefix('*').unwrap_or(host);
            if (wildcard && !host.is_empty() && !host.starts_with('.'))
                || host.contains('*')
                || authority.is_empty()
            {
                return None;
            }
            let host = if !wildcard
                && host.len() > 1
                && host
                    .rsplit_once('.')
                    .is_some_and(|(_, last)| last.bytes().all(|b| b.is_ascii_digit()))
            {
                ipv4(host)?
            } else {
                if (wildcard || host.contains('.'))
                    && !host
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
                {
                    return None;
                }
                host.to_lowercase()
            };
            (host, port, wildcard)
        };
        let range = port_range(&scheme, port);
        let (methods, headers) = spec.split_once(':').unwrap_or((spec, ""));
        Some(Self {
            scheme,
            wildcard,
            host,
            range,
            path,
            methods: actions(methods, false)?,
            headers: actions(headers, true)?,
        })
    }

    fn implies(&self, that: &Self) -> bool {
        if self.scheme != that.scheme
            || !includes(&self.methods, &that.methods)
            || !includes(&self.headers, &that.headers)
        {
            return false;
        }
        let Some(path) = &self.path else { return true };
        let Some(target) = &that.path else {
            return false;
        };
        if self.host != that.host && !(self.wildcard && that.host.ends_with(&self.host)) {
            return false;
        }
        if self.range.0 != -1 && (that.range.0 < self.range.0 || that.range.1 > self.range.1) {
            return false;
        }
        if path.ends_with("/-") {
            return target.starts_with(&path[..path.len() - 1]);
        }
        if path.ends_with("/*") {
            return target
                .strip_prefix(&path[..path.len() - 1])
                .is_some_and(|suffix| !suffix.contains('/') && suffix != "-");
        }
        target == path
    }

    fn hash(&self, actions: &str) -> i32 {
        [
            actions,
            &self.scheme,
            &self.host,
            self.path.as_deref().unwrap_or(""),
        ]
        .iter()
        .map(|s| {
            s.encode_utf16()
                .fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(i32::from(c)))
        })
        .fold(self.range.0.wrapping_add(self.range.1), i32::wrapping_add)
    }
}

fn rule<'a, T>(caller: &'a Caller<'_, T>, handle: &'a Handle) -> Result<&'a Rule> {
    handle
        .data(caller)?
        .and_then(|v| v.downcast_ref())
        .context("invalid URLPermission")
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::UrlPermissionOpen.name(),
        |mut caller: Caller<'_, T>, name: GuestArray, actions: GuestArray| {
            let text = String::from_utf16_lossy(&units(&mut caller, &name)?);
            let end = text
                .find('?')
                .or_else(|| text.find('#'))
                .unwrap_or(text.len());
            let normalized = &text[..end];
            let spec = String::from_utf16_lossy(&units(&mut caller, &actions)?);
            let Some(rule) = Rule::parse(normalized, &spec) else {
                return Ok((None, name, actions, 0));
            };
            let canonical = format!("{}:{}", rule.methods.join(","), rule.headers.join(","));
            let hash = rule.hash(&canonical);
            Ok((
                Some(ExternRef::new(&mut caller, rule)?),
                char_array(&mut caller, &name, normalized.encode_utf16())?,
                char_array(&mut caller, &actions, canonical.encode_utf16())?,
                hash,
            ))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::UrlPermissionImplies.name(),
        |caller: Caller<'_, T>, left: Handle, right: Handle, equal: i32| -> Result<i32> {
            let a = rule(&caller, &left)?;
            let b = rule(&caller, &right)?;
            Ok(i32::from(if equal != 0 { a == b } else { a.implies(b) }))
        },
    )?;
    Ok(())
}
