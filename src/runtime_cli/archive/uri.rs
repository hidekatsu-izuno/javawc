use javawc::wasm::archive_runtime::{self as abi, Import, uri};
use wasmtime::{Caller, Linker, Result, error::Context};

use super::http::{GuestArray, char_array, units};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::UriCheck.name(),
        |mut caller: Caller<'_, T>, input: GuestArray| {
            let text = read(&mut caller, &input)?;
            match parse(&text) {
                Ok(_) => Ok((-1, None)),
                Err((reason, offset)) => {
                    let index = text[..offset].encode_utf16().count() as i32;
                    Ok((
                        index,
                        Some(char_array(&mut caller, &input, reason.encode_utf16())?),
                    ))
                }
            }
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::UriComponent.name(),
        |mut caller: Caller<'_, T>, input: GuestArray, component: i32, decoded: i32| {
            let text = read(&mut caller, &input)?;
            let parsed = parse(&text).ok().context("invalid stored URI")?;
            let raw = match component {
                uri::SCHEME => parsed.scheme,
                uri::SPECIFIC => Some(parsed.specific),
                uri::AUTHORITY => parsed.authority,
                uri::USER_INFO => parsed.server.and_then(|server| server.user_info),
                uri::HOST => parsed.server.map(|server| server.host),
                uri::PATH => parsed.path,
                uri::QUERY => parsed.query,
                uri::FRAGMENT => parsed.fragment,
                uri::ASCII => {
                    let normalized =
                        icu_normalizer::ComposingNormalizer::new_nfc().normalize(&text);
                    let ascii = escape(normalized.as_bytes(), |byte| byte.is_ascii());
                    return char_array(&mut caller, &input, ascii.encode_utf16()).map(Some);
                }
                _ => wasmtime::bail!("invalid URI component"),
            };
            raw.map(|value| {
                let value = if decoded != 0 {
                    decode(value)
                } else {
                    value.to_owned()
                };
                char_array(&mut caller, &input, value.encode_utf16())
            })
            .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::UriPort.name(),
        |mut caller: Caller<'_, T>, input: GuestArray| -> Result<i32> {
            let text = read(&mut caller, &input)?;
            let parsed = parse(&text).ok().context("invalid stored URI")?;
            Ok(parsed.server.map_or(-1, |server| server.port))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::FileUriPath.name(),
        |mut caller: Caller<'_, T>, input: GuestArray, root_only: i32| {
            let text = read(&mut caller, &input)?;
            let parsed = parse(&text).ok().context("invalid stored URI")?;
            let (status, value) = match file_path(&text, parsed, root_only != 0) {
                Ok(path) => (uri::FILE_OK, path),
                Err(message) if message.is_empty() => (uri::FILE_NULL_SCHEME, String::new()),
                Err(message) => (uri::FILE_ARGUMENT, message.to_owned()),
            };
            char_array(&mut caller, &input, value.encode_utf16()).map(|array| (status, array))
        },
    )?;
    Ok(())
}

fn read<T>(caller: &mut Caller<'_, T>, input: &GuestArray) -> Result<String> {
    Ok(String::from_utf16_lossy(&units(caller, input)?))
}

struct Uri<'a> {
    scheme: Option<&'a str>,
    specific: &'a str,
    authority: Option<&'a str>,
    server: Option<Server<'a>>,
    path: Option<&'a str>,
    query: Option<&'a str>,
    fragment: Option<&'a str>,
}

#[derive(Clone, Copy)]
struct Server<'a> {
    user_info: Option<&'a str>,
    host: &'a str,
    port: i32,
}

type SyntaxError = (&'static str, usize);

fn parse(text: &str) -> std::result::Result<Uri<'_>, SyntaxError> {
    let (head, fragment) = text
        .split_once('#')
        .map_or((text, None), |(head, frag)| (head, Some(frag)));
    let colon = head
        .find(':')
        .filter(|&index| !head[..index].contains(['/', '?']));
    let (scheme, offset) = if let Some(index) = colon {
        let scheme = &head[..index];
        if !scheme
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic)
        {
            return Err(("Illegal character in scheme name", 0));
        }
        if let Some(invalid) = scheme
            .bytes()
            .position(|byte| !byte.is_ascii_alphanumeric() && !matches!(byte, b'+' | b'-' | b'.'))
        {
            return Err(("Illegal character in scheme name", invalid));
        }
        (Some(scheme), index + 1)
    } else {
        (None, 0)
    };
    let specific = &head[offset..];
    let mut uri = Uri {
        scheme,
        specific,
        authority: None,
        server: None,
        path: None,
        query: None,
        fragment,
    };
    if scheme.is_some() && !specific.starts_with('/') {
        if specific.is_empty() {
            return Err(("Expected scheme-specific part", offset));
        }
        validate(specific, offset, "Illegal character in opaque part", broad)?;
    } else {
        let (body, query) = specific
            .split_once('?')
            .map_or((specific, None), |(body, query)| (body, Some(query)));
        let (path, start) = if let Some(rest) = body.strip_prefix("//") {
            let authority_end = rest.find('/').unwrap_or(rest.len());
            let authority = &rest[..authority_end];
            if authority.is_empty() && rest.is_empty() && query.is_none() && fragment.is_none() {
                return Err(("Expected authority", offset + 2));
            }
            validate(
                authority,
                offset + 2,
                "Illegal character in authority",
                |byte| broad(byte) && byte != b'?',
            )?;
            if !authority.is_empty() {
                uri.authority = Some(authority);
                uri.server = server(authority);
                if let Some(bracket) = authority.find(['[', ']'])
                    && uri.server.is_none()
                {
                    return Err(("Malformed IPv6 address", offset + 2 + bracket));
                }
            }
            (&rest[authority_end..], offset + 2 + authority_end)
        } else {
            (body, offset)
        };
        validate(path, start, "Illegal character in path", path_char)?;
        if let Some(query) = query {
            validate(
                query,
                offset + body.len() + 1,
                "Illegal character in query",
                broad,
            )?;
        }
        uri.path = Some(path);
        uri.query = query;
    }
    if let Some(fragment) = fragment {
        validate(
            fragment,
            head.len() + 1,
            "Illegal character in fragment",
            broad,
        )?;
    }
    Ok(uri)
}

fn validate(
    text: &str,
    start: usize,
    reason: &'static str,
    permitted: impl Fn(u8) -> bool,
) -> std::result::Result<(), SyntaxError> {
    for (index, ch) in text.char_indices() {
        if ch == '%' {
            if !text
                .as_bytes()
                .get(index + 1..index + 3)
                .is_some_and(|bytes| bytes.iter().all(u8::is_ascii_hexdigit))
            {
                return Err(("Malformed escape pair", start + index));
            }
        } else if ch.is_ascii() && !permitted(ch as u8)
            || !ch.is_ascii() && (ch.is_whitespace() || ch.is_control())
        {
            return Err((reason, start + index));
        }
    }
    Ok(())
}

fn server(authority: &str) -> Option<Server<'_>> {
    let (user_info, address) = authority
        .split_once('@')
        .map_or((None, authority), |(user, address)| (Some(user), address));
    let (host, suffix) = if let Some(address_without_bracket) = address.strip_prefix('[') {
        let closing = address_without_bracket.find(']')? + 2;
        let ip = &address[1..closing - 1];
        let ipv6 = ip.split_once('%').map_or(ip, |(ip, _)| ip);
        ipv6.parse::<std::net::Ipv6Addr>().ok()?;
        (&address[..closing], &address[closing..])
    } else {
        let end = address.find(':').unwrap_or(address.len());
        let host = &address[..end];
        let labels = host.strip_suffix('.').unwrap_or(host);
        if labels.is_empty()
            || !labels.split('.').all(|label| {
                !label.is_empty()
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .bytes()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == b'-')
            })
        {
            return None;
        }
        if labels.contains('.')
            && labels
                .rsplit_once('.')
                .is_some_and(|(_, tld)| tld.as_bytes()[0].is_ascii_digit())
            && labels.parse::<std::net::Ipv4Addr>().is_err()
        {
            return None;
        }
        (host, &address[end..])
    };
    let port = match suffix {
        "" | ":" => -1,
        port => {
            let port = port.strip_prefix(':')?;
            if !port.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            port.parse().ok()?
        }
    };
    Some(Server {
        user_info,
        host,
        port,
    })
}

fn broad(byte: u8) -> bool {
    path_char(byte) || matches!(byte, b'?' | b'[' | b']')
}

pub(super) fn path_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"-_.!~*'();:@&=+$,/".contains(&byte)
}

pub(super) fn escape(bytes: &[u8], literal: impl Fn(u8) -> bool) -> String {
    use std::fmt::Write;
    let mut text = String::with_capacity(bytes.len());
    for &byte in bytes {
        if literal(byte) {
            text.push(char::from(byte));
        } else {
            write!(text, "%{byte:02X}").expect("printing to String");
        }
    }
    text
}

fn decode(text: &str) -> String {
    let mut result = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, remaining)) = rest.split_first() {
        if byte == b'%' {
            let upper = char::from(remaining[0])
                .to_digit(16)
                .expect("validated escape");
            let lower = char::from(remaining[1])
                .to_digit(16)
                .expect("validated escape");
            result.push((upper * 16 + lower) as u8);
            rest = &remaining[2..];
        } else {
            result.push(byte);
            rest = remaining;
        }
    }
    String::from_utf8_lossy(&result).into_owned()
}

fn file_path(
    text: &str,
    uri: Uri<'_>,
    root_only: bool,
) -> std::result::Result<String, &'static str> {
    let Some(scheme) = uri.scheme else {
        return Err(if root_only { "" } else { "URI is not absolute" });
    };
    if !root_only && uri.path.is_none() {
        return Err("URI is not hierarchical");
    }
    if !scheme.eq_ignore_ascii_case("file") {
        return Err(if root_only {
            "URI does not match this provider"
        } else {
            "URI scheme is not \"file\""
        });
    }
    if uri.authority.is_some() {
        return Err(if root_only {
            "Authority component present"
        } else {
            "URI has an authority component"
        });
    }
    let path = uri.path.ok_or("Path component is undefined")?;
    if root_only && decode(path) != "/" {
        return Err("Path component should be '/'");
    }
    if !root_only && uri.fragment.is_some() {
        return Err("URI has a fragment component");
    }
    if uri.query.is_some() {
        return Err(if root_only {
            "Query component present"
        } else {
            "URI has a query component"
        });
    }
    if uri.fragment.is_some() {
        return Err("Fragment component present");
    }
    if path.is_empty() {
        return Err("URI path component is empty");
    }
    if text.starts_with("file:///") && !path.is_ascii() {
        return Err("Bad escape");
    }
    let path = decode(path);
    if path.contains('\0') {
        return Err("Nul character not allowed");
    }
    Ok(path)
}
