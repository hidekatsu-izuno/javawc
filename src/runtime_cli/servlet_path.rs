//! Normalizes the HTTP request path used for Servlet and filter mapping.

use std::borrow::Cow;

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
    if target == "*" {
        return Some(Cow::Borrowed(target));
    }
    if target.contains('#') {
        return None;
    }
    let path = target.split_once('?').map_or(target, |(path, _)| path);
    let relative = path.strip_prefix('/')?;
    if path
        .bytes()
        .all(|byte| matches!(byte, b' '..=b'~') && !matches!(byte, b'\\' | b'%' | b';'))
        && !path.contains("//")
        && !relative
            .split('/')
            .any(|segment| matches!(segment, "." | ".."))
    {
        return Some(Cow::Borrowed(path));
    }

    let mut mapped = String::with_capacity(path.len());
    let mut segments = relative.split('/').peekable();
    while let Some(raw) = segments.next() {
        let segment = decode_segment(raw)?;
        match segment.as_ref() {
            "." | ".." => {
                if segment != raw {
                    return None;
                }
                if segment == ".." {
                    mapped.truncate(mapped.rfind('/')?);
                }
            }
            "" if segments.peek().is_some() => {
                if !raw.is_empty() {
                    return None;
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
    Some(Cow::Owned(mapped))
}

fn decode_segment(raw: &str) -> Option<Cow<'_, str>> {
    if !raw.contains(['%', ';']) {
        return valid_segment(raw).then_some(Cow::Borrowed(raw));
    }
    let mut decoded = Vec::with_capacity(raw.len());
    let mut parameters = None;
    let mut input = raw.bytes();
    while let Some(byte) = input.next() {
        let value = match byte {
            b'%' => {
                let high = char::from(input.next()?).to_digit(16)? as u8;
                let low = char::from(input.next()?).to_digit(16)? as u8;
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
    let mut decoded = String::from_utf8(decoded).ok()?;
    // Validate parameters too. An encoded semicolon is part of the path.
    if !valid_segment(&decoded) {
        return None;
    }
    if let Some(start) = parameters {
        decoded.truncate(start);
    }
    Some(Cow::Owned(decoded))
}

fn valid_segment(segment: &str) -> bool {
    !segment.contains(|unit: char| unit.is_control() || matches!(unit, '/' | '\\'))
}
