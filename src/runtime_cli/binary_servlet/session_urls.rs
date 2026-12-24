//! Servlet session identifiers in URL path parameters.

use std::{borrow::Cow, fmt::Write, ops::Range};

use anyhow::{Context, Result};
use hyper::{header::HeaderName, http::uri::Authority};

use crate::runtime_cli::servlet_path::canonical;

#[derive(Clone)]
pub(super) struct UrlTracking {
    name: String,
    encoded_name: String,
}

impl UrlTracking {
    pub(super) fn new(name: &str) -> Result<Self> {
        HeaderName::try_from(name).context("invalid Servlet session URL parameter name")?;
        let mut encoded_name = String::new();
        for byte in name.bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
                encoded_name.push(char::from(byte));
            } else {
                write!(encoded_name, "%{byte:02X}").expect("writing to a string");
            }
        }
        Ok(Self {
            name: name.into(),
            encoded_name,
        })
    }

    pub(super) fn requested_id(&self, path: &str) -> Option<String> {
        let (_, _, value) = parameters(path).find(|(_, name, _)| self.matches(name))?;
        decode(value).map(Cow::into_owned)
    }

    pub(super) fn append_requested_id(&self, raw: &str, location: &mut String) {
        if let Some((_, _, value)) = parameters(raw).find(|(_, name, _)| self.matches(name)) {
            write!(location, ";{}={value}", self.encoded_name).expect("writing to a string");
        }
    }

    pub(super) fn encode(
        &self,
        reference: &str,
        context_path: &str,
        request_path: &str,
        request_query: Option<&str>,
        authority: Option<&Authority>,
        scheme: &str,
        id: &str,
    ) -> Option<String> {
        if reference.starts_with('#') || !valid_reference(reference) {
            return None;
        }
        let (location, suffix) =
            reference.split_at(reference.find(['?', '#']).unwrap_or(reference.len()));
        let (prefix, mut path) = local_path(location, authority, scheme)?;
        if path.is_empty() {
            path = if prefix.is_empty() && request_path.starts_with('/') {
                request_path
            } else {
                "/"
            };
        }
        let relative;
        let absolute = if path.starts_with('/') {
            path
        } else {
            let directory = request_path.rsplit_once('/').map_or("", |(dir, _)| dir);
            relative = format!("{directory}/{path}");
            &relative
        };
        let resolved = canonical(absolute)?;
        if !context_path.is_empty()
            && !resolved
                .strip_prefix(context_path)
                .is_some_and(|tail| tail.is_empty() || tail.starts_with('/'))
        {
            return None;
        }

        let mut encoded = prefix.to_owned();
        let path_start = encoded.len();
        let mut start = 0;
        for (range, _, _) in parameters(path).filter(|(_, name, _)| self.matches(name)) {
            encoded.push_str(&path[start..range.start]);
            start = range.end;
        }
        encoded.push_str(&path[start..]);
        if prefix.is_empty() && encoded.starts_with("//") {
            let slashes = encoded.len() - encoded.trim_start_matches('/').len();
            encoded.replace_range(..slashes - 1, "");
        }
        if matches!(encoded[path_start..].rsplit('/').next(), Some("." | "..")) {
            encoded.push('/');
        }
        write!(encoded, ";{}={id}", self.encoded_name).expect("writing to a string");
        if reference.is_empty()
            && let Some(query) = request_query
        {
            encoded.push('?');
            encoded.push_str(query);
        }
        encoded.push_str(suffix);
        (encoded != reference).then_some(encoded)
    }

    fn matches(&self, name: &str) -> bool {
        decode(name).is_some_and(|name| name == self.name)
    }
}

fn parameters(path: &str) -> impl Iterator<Item = (Range<usize>, &str, &str)> {
    path.match_indices(';').filter_map(move |(start, _)| {
        let rest = &path[start + 1..];
        let size = rest.find([';', '/']).unwrap_or(rest.len());
        let (name, value) = rest[..size].split_once('=')?;
        Some((start..start + 1 + size, name, value))
    })
}

fn local_path<'a>(
    location: &'a str,
    origin: Option<&Authority>,
    scheme: &str,
) -> Option<(&'a str, &'a str)> {
    let authority = if let Some(authority) = location.strip_prefix("//") {
        authority
    } else if location
        .split('/')
        .next()
        .is_some_and(|segment| segment.contains(':'))
    {
        let (protocol, authority) = location.split_once("://")?;
        if !protocol.eq_ignore_ascii_case(scheme) {
            return None;
        }
        authority
    } else {
        return Some(("", location));
    };
    let host = authority.split('/').next()?;
    let origin = origin?;
    let target: Authority = host.parse().ok()?;
    let default = if scheme == "https" { 443 } else { 80 };
    let origin_port = port(origin, default)?;
    if !target.host().eq_ignore_ascii_case(origin.host()) || port(&target, default)? != origin_port
    {
        return None;
    }
    Some(location.split_at(location.len() - authority.len() + host.len()))
}

fn port(authority: &Authority, default: u16) -> Option<u16> {
    let suffix = authority.as_str().strip_prefix(authority.host())?;
    if suffix.is_empty() {
        return Some(default);
    }
    let port = suffix.strip_prefix(':')?;
    port.bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| port.parse().ok())
        .flatten()
}

pub(super) fn valid_reference(reference: &str) -> bool {
    let mut bytes = reference.bytes();
    while let Some(byte) = bytes.next() {
        match byte {
            0..=b' ' | 127 | b'\\' => return false,
            b'%' if escape(&mut bytes).is_none() => return false,
            _ => {}
        }
    }
    true
}

fn decode(value: &str) -> Option<Cow<'_, str>> {
    if !value.contains('%') {
        return Some(Cow::Borrowed(value));
    }
    let mut input = value.bytes();
    let mut output = Vec::with_capacity(value.len());
    while let Some(byte) = input.next() {
        output.push(if byte == b'%' {
            escape(&mut input)?
        } else {
            byte
        });
    }
    String::from_utf8(output).ok().map(Cow::Owned)
}

fn escape(bytes: &mut impl Iterator<Item = u8>) -> Option<u8> {
    let high = char::from(bytes.next()?).to_digit(16)? as u8;
    let low = char::from(bytes.next()?).to_digit(16)? as u8;
    Some(high * 16 + low)
}

#[cfg(test)]
mod tests {
    use super::UrlTracking;

    #[test]
    fn replaces_the_session_parameter_without_changing_query_or_fragment() {
        let tracking = UrlTracking::new("Session#Id").unwrap();
        let encode = |url| tracking.encode(url, "", "/app/start", Some("x=2"), None, "http", "new");
        let rewritten = encode("item;Session%23Id=old;x=1/file?q=a#top").unwrap();
        assert_eq!(rewritten, "item;x=1/file;Session%23Id=new?q=a#top");
        assert_eq!(
            tracking
                .requested_id(&rewritten[..rewritten.find('?').unwrap()])
                .as_deref(),
            Some("new")
        );
        assert_eq!(
            tracking.requested_id("/item;Session%23Id=a+b").as_deref(),
            Some("a+b")
        );
        assert_eq!(
            encode("?q=changed").as_deref(),
            Some("/app/start;Session%23Id=new?q=changed")
        );
        assert_eq!(
            encode("").as_deref(),
            Some("/app/start;Session%23Id=new?x=2")
        );
        assert!(encode("#anchor").is_none());
    }

    #[test]
    fn session_id_stays_inside_the_deployment() {
        let tracking = UrlTracking::new("jsessionid").unwrap();
        let encode =
            |url| tracking.encode(url, "/shop", "/shop/api/start", None, None, "http", "new");
        assert_eq!(encode("../item").as_deref(), Some("../item;jsessionid=new"));
        assert_eq!(
            encode("/shop/item").as_deref(),
            Some("/shop/item;jsessionid=new")
        );
        for path in ["/", "/shopper", "/shop/../item", "../../item"] {
            assert!(encode(path).is_none(), "{path}");
        }
    }

    #[test]
    fn rewrites_only_local_urls_and_preserves_valid_relative_paths() {
        let tracking = UrlTracking::new("jsessionid").unwrap();
        let origin = "example.test:8080".parse().unwrap();
        let encode =
            |url| tracking.encode(url, "", "/app/start", None, Some(&origin), "http", "new");
        for (url, expected) in [
            ("../item", "../item;jsessionid=new"),
            ("..", "../;jsessionid=new"),
            (
                "http://EXAMPLE.test:8080/a",
                "http://EXAMPLE.test:8080/a;jsessionid=new",
            ),
            (
                "//example.test:8080/a",
                "//example.test:8080/a;jsessionid=new",
            ),
        ] {
            assert_eq!(encode(url).as_deref(), Some(expected));
        }
        for reference in [
            "https://example.test:8080/a",
            "http://example.test/a",
            "//example.test:8081/a",
            "//another.test/a",
            "http://user@example.test:8080/a",
            "//example.test:8080@another.test/a",
            "/%2f%2fanother.test/a",
            "/\\another.test/a",
            "/../../a",
            "/a?x=%zz",
            "/a;jsessionid=new",
        ] {
            assert!(encode(reference).is_none(), "{reference}");
        }
    }
}
