//! Servlet application cookies and the HTTP fields that carry them.

use std::{
    fmt::Write,
    time::{Duration, SystemTime},
};

use hyper::header::{self, HeaderMap, HeaderValue};
use javawc::wasm::archive_runtime::{self as abi, Import};
use wasmtime::{ArrayRefPre, Caller, Linker, Result, Rooted, StructRef};

use crate::runtime_cli::archive::{
    object::{Payload, PayloadAllocator},
    servlet_cookie::{NAME, VALUE, entries, text, token},
};

use super::{GuestArray, Host, active, parameters::text_values};

pub(super) fn link(linker: &mut Linker<Host>) -> Result<()> {
    linker.func_wrap(abi::MODULE, Import::ServletRequestCookies.name(), request)?;
    linker.func_wrap(abi::MODULE, Import::ServletAddCookie.name(), add)?;
    Ok(())
}

fn request(
    mut caller: Caller<'_, Host>,
    token: i64,
    pairs: GuestArray,
    text: Rooted<StructRef>,
    chars: GuestArray,
) -> Result<Option<GuestArray>> {
    let Some(exchange) = active(&mut caller, token) else {
        return Ok(None);
    };
    let values: Vec<_> = request_pairs(&exchange.request_headers)
        .flat_map(|(name, value)| [name.to_owned(), String::from_utf8_lossy(value).into_owned()])
        .collect();
    if values.is_empty() {
        return Ok(None);
    }
    let text_type = text.ty(&caller)?;
    let text = PayloadAllocator::new(&mut caller, text_type);
    let array_type = pairs.ty(&caller)?;
    let array = ArrayRefPre::new(&mut caller, array_type);
    text_values(&mut caller, &text, &array, &chars, &values).map(Some)
}

pub(super) fn request_pairs(headers: &HeaderMap) -> impl Iterator<Item = (&str, &[u8])> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .flat_map(|line| line.as_bytes().split(|&byte| byte == b';'))
        .filter_map(request_pair)
}

fn request_pair(pair: &[u8]) -> Option<(&str, &[u8])> {
    let (name, value) = pair
        .iter()
        .position(|&byte| byte == b'=')
        .map_or((pair, &[][..]), |equals| {
            (&pair[..equals], &pair[equals + 1..])
        });
    let name = name.trim_ascii();
    let value = value.trim_ascii();
    if !token(name) || !valid_cookie_value(value) {
        return None;
    }
    Some((std::str::from_utf8(name).ok()?, value))
}

pub(super) fn unquote(value: &[u8]) -> &[u8] {
    value
        .strip_prefix(b"\"")
        .and_then(|value| value.strip_suffix(b"\""))
        .unwrap_or(value)
}

fn valid_cookie_value(value: &[u8]) -> bool {
    unquote(value)
        .iter()
        .copied()
        .all(|byte| byte >= 0x21 && !matches!(byte, b'"' | b',' | b';' | b'\\' | 0x7f))
}

fn valid_domain(domain: &str) -> bool {
    domain.split('.').all(|label| {
        let alphabetic = |byte: &u8| byte.is_ascii_alphanumeric();
        let bytes = label.as_bytes();
        bytes.first().is_some_and(alphabetic)
            && bytes.last().is_some_and(alphabetic)
            && bytes.iter().all(|byte| alphabetic(byte) || *byte == b'-')
    })
}

fn valid_attribute(value: &str) -> bool {
    value
        .bytes()
        .all(|byte| (0x20..=0x7e).contains(&byte) && byte != b';')
}

pub(super) fn serialize(
    name: &str,
    value: &str,
    attributes: &[(String, String)],
) -> Option<HeaderValue> {
    if !token(name.as_bytes()) || !valid_cookie_value(value.as_bytes()) {
        return None;
    }
    let attr = |name: &str| {
        attributes
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    };
    let mut header = format!("{name}={value}");
    if let Some(age) = attr("Max-Age").and_then(|value| value.parse::<i32>().ok()) {
        if age == 0 {
            header.push_str("; Expires=Thu, 01 Jan 1970 00:00:10 GMT");
        } else if age > 0 {
            let expires = SystemTime::now().checked_add(Duration::from_secs(age as u64))?;
            write!(
                header,
                "; Expires={}; Max-Age={age}",
                httpdate::fmt_http_date(expires)
            )
            .ok()?;
        }
    }
    if let Some(domain) = attr("Domain").filter(|domain| !domain.is_empty()) {
        if !valid_domain(domain) {
            return None;
        }
        write!(header, "; Domain={domain}").ok()?;
    }
    if let Some(path) = attr("Path").filter(|path| !path.is_empty()) {
        if !valid_attribute(path) {
            return None;
        }
        write!(header, "; Path={path}").ok()?;
    }
    for flag in ["Secure", "HttpOnly"] {
        if attr(flag) == Some("") {
            write!(header, "; {flag}").ok()?;
        }
    }
    if let Some(same_site) = attr("SameSite") {
        if !valid_attribute(same_site) {
            return None;
        }
        write!(header, "; SameSite={same_site}").ok()?;
    }
    if attr("Partitioned") == Some("") {
        header.push_str("; Partitioned");
    }
    for (key, value) in attributes {
        if matches!(
            key.to_ascii_lowercase().as_str(),
            "comment"
                | "domain"
                | "path"
                | "max-age"
                | "secure"
                | "httponly"
                | "samesite"
                | "partitioned"
        ) {
            continue;
        }
        if !token(key.as_bytes()) || !valid_attribute(value) {
            return None;
        }
        write!(header, "; {key}").ok()?;
        if !value.is_empty() {
            write!(header, "={value}").ok()?;
        }
    }
    HeaderValue::from_bytes(header.as_bytes()).ok()
}

fn add(mut caller: Caller<'_, Host>, token: i64, cookie: Option<Rooted<StructRef>>) -> Result<i32> {
    let Some(exchange) = active(&mut caller, token) else {
        return Ok(abi::SERVLET_COOKIE_OK);
    };
    if exchange.is_committed() || exchange.including() {
        return Ok(abi::SERVLET_COOKIE_OK);
    }
    let Some(cookie) = cookie else {
        return Ok(abi::SERVLET_COOKIE_NULL);
    };
    let name = cookie.payload_field(&mut caller, NAME)?;
    let name = text(&mut caller, &name)?;
    let value = cookie.payload_field(&mut caller, VALUE)?;
    let value = text(&mut caller, &value)?;
    let entries = entries(&mut caller, &cookie)?;
    let attributes = entries
        .chunks_exact(2)
        .map(|entry| Ok((text(&mut caller, &entry[0])?, text(&mut caller, &entry[1])?)))
        .collect::<Result<Vec<_>>>()?;
    let Some(header) = serialize(&name, &value, &attributes) else {
        return Ok(abi::SERVLET_COOKIE_INVALID);
    };
    if let Some(exchange) = active(&mut caller, token) {
        exchange.headers.append(header::SET_COOKIE, header);
    }
    Ok(abi::SERVLET_COOKIE_OK)
}
