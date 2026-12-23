//! Normalizes the HTTP request path used for Servlet and filter mapping.

use std::{borrow::Cow, fmt::Write};

use hyper::http::uri::PathAndQuery;

#[derive(Debug)]
pub(super) enum RoutePath {
    Invalid,
    RequestPath,
    Normalized(String),
}

impl RoutePath {
    pub(super) fn from_target(target: Option<&PathAndQuery>) -> Self {
        let Some(target) = target else {
            return Self::RequestPath;
        };
        match canonical(target.as_str()) {
            None => Self::Invalid,
            Some(Cow::Borrowed(_)) => Self::RequestPath,
            Some(Cow::Owned(path)) => Self::Normalized(path),
        }
    }
}

// Keep the result in step with ServletPath.canonical for requests handled by
// an external WASI host and for dispatches within the Java application.
pub(super) fn canonical(target: &str) -> Option<Cow<'_, str>> {
    canonical_checked(target).ok()
}

#[derive(Debug)]
pub(super) enum InvalidTarget {
    MalformedEscape,
    Unavailable,
}

pub(super) fn canonical_checked(target: &str) -> Result<Cow<'_, str>, InvalidTarget> {
    use InvalidTarget::Unavailable;

    if target == "*" {
        return Ok(Cow::Borrowed(target));
    }
    if target.contains('#') {
        return Err(Unavailable);
    }
    let path = target.split_once('?').map_or(target, |(path, _)| path);
    let relative = path.strip_prefix('/').ok_or(Unavailable)?;
    if path
        .bytes()
        .all(|byte| matches!(byte, b' '..=b'~') && !matches!(byte, b'\\' | b'%' | b';'))
        && !path.contains("//")
        && !relative
            .split('/')
            .any(|segment| matches!(segment, "." | ".."))
    {
        return Ok(Cow::Borrowed(path));
    }

    let mut mapped = String::with_capacity(path.len());
    let mut segments = relative.split('/').peekable();
    while let Some(raw) = segments.next() {
        let segment = decode_segment(raw)?;
        match segment.as_ref() {
            "." | ".." => {
                if segment != raw {
                    return Err(Unavailable);
                }
                if segment == ".." {
                    mapped.truncate(mapped.rfind('/').ok_or(Unavailable)?);
                }
            }
            "" if segments.peek().is_some() => {
                if !raw.is_empty() {
                    return Err(Unavailable);
                }
            }
            _ => {
                mapped.push('/');
                mapped.push_str(&segment);
            }
        }
    }
    if mapped.is_empty() {
        mapped.push('/');
    }
    Ok(Cow::Owned(mapped))
}

pub(super) fn decode_segment(raw: &str) -> Result<Cow<'_, str>, InvalidTarget> {
    use InvalidTarget::{MalformedEscape, Unavailable};

    if !raw.contains(['%', ';']) {
        return valid_segment(raw)
            .then_some(Cow::Borrowed(raw))
            .ok_or(Unavailable);
    }
    let mut decoded = Vec::with_capacity(raw.len());
    let mut parameters = None;
    let mut input = raw.bytes();
    while let Some(byte) = input.next() {
        let value = match byte {
            b'%' => {
                let mut digit = || {
                    input
                        .next()
                        .and_then(|byte| char::from(byte).to_digit(16))
                        .ok_or(MalformedEscape)
                };
                let high = digit()? as u8;
                let low = digit()? as u8;
                (high << 4) | low
            }
            b';' => {
                parameters.get_or_insert(decoded.len());
                byte
            }
            _ => byte,
        };
        decoded.push(value);
    }
    let mut decoded = String::from_utf8(decoded).map_err(|_| MalformedEscape)?;
    // Validate parameters too. An encoded semicolon is part of the path.
    if !valid_segment(&decoded) {
        return Err(Unavailable);
    }
    if let Some(start) = parameters {
        decoded.truncate(start);
    }
    Ok(Cow::Owned(decoded))
}

fn valid_segment(segment: &str) -> bool {
    !segment.contains(|unit: char| unit.is_control() || matches!(unit, '/' | '\\'))
}

// Encode only the decoded request directory. The caller-supplied relative
// target may already contain escapes and a query string.
pub(super) fn join_directory(directory: &str, path: &str) -> String {
    let mut joined = String::with_capacity(directory.len() + path.len() + 1);
    for byte in directory.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@/".contains(&byte) {
            joined.push(char::from(byte));
        } else {
            write!(joined, "%{byte:02X}").expect("writing to a String");
        }
    }
    joined.push('/');
    joined.push_str(path);
    joined
}

// The CLI takes a decoded deployment name. Keep URI delimiters out of
// deployment names so the encoded form has unambiguous segment boundaries.
pub(super) fn valid_context(path: &str) -> bool {
    path.is_empty()
        || path.strip_prefix('/').is_some_and(|tail| {
            tail.split('/').all(|part| {
                !matches!(part, "" | "." | "..")
                    && valid_segment(part)
                    && !part.contains(['%', '?', '#', ';'])
            })
        })
}

// ServletRequest exposes the prefix as received, including escaped octets
// and path parameters. Only the decoded segments participate in routing.
pub(super) fn context_prefix<'a>(raw: &'a str, context: &str) -> Option<&'a str> {
    if context.is_empty() {
        return Some("");
    }
    if raw
        .strip_prefix(context)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    {
        return Some(&raw[..context.len()]);
    }
    let mut rest = raw;
    for expected in context.strip_prefix('/')?.split('/') {
        let path = rest.strip_prefix('/')?;
        let end = path.find('/').unwrap_or(path.len());
        if decode_segment(&path[..end]).ok()? != expected {
            return None;
        }
        rest = &path[end..];
    }
    Some(&raw[..raw.len() - rest.len()])
}

#[cfg(test)]
mod tests {
    use super::{context_prefix, valid_context};

    #[test]
    fn decoded_mounts_preserve_the_received_prefix() {
        let context = "/team/東京 shop";
        let prefix = "/team;v=1/%E6%9D%B1%E4%BA%AC%20%73hop;jsessionid=a";
        assert!(valid_context(context));
        assert_eq!(
            context_prefix(&format!("{prefix}/orders"), context),
            Some(prefix)
        );
        assert_eq!(context_prefix("/shopper/items", "/shop"), None);
        assert_eq!(context_prefix("/%73hop/items", "/shop"), Some("/%73hop"));
        assert_eq!(context_prefix("/shop;v=1", "/shop"), Some("/shop;v=1"));
        for path in [
            "shop", "/shop/", "/a//b", "/a/../b", "/%2f", "/a;b", "/a#b", "/a?b", "/a\\b", "/a\nb",
        ] {
            assert!(!valid_context(path), "{path}");
        }
    }
}
