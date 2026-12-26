//! URI construction from unescaped Java component strings.

use std::fmt::Write;

use super::{Uri, broad, escape, parse, parse_ipv4, parse_ipv6, path_char, scope_char};

pub(super) struct Components<'a> {
    pub scheme: Option<&'a str>,
    pub authority: Authority<'a>,
    pub path: Option<&'a str>,
    pub query: Option<&'a str>,
    pub fragment: Option<&'a str>,
}

pub(super) enum Authority<'a> {
    Registry(Option<&'a str>),
    Server {
        user_info: Option<&'a str>,
        host: Option<&'a str>,
        port: i32,
    },
}

pub(super) struct Constructed {
    pub text: String,
    pub error: Option<(&'static str, i32)>,
}

type Failure = (&'static str, Option<usize>);

impl Components<'_> {
    pub(super) fn construct(self, release: i32) -> Constructed {
        let mut text = scheme_prefix(self.scheme);
        let server_required = matches!(self.authority, Authority::Server { .. });
        match self.authority {
            Authority::Registry(Some(authority)) => {
                text.push_str("//");
                // Preserve a bracketed IPv6 literal including its scope delimiter.
                let mut tail = authority;
                if authority.starts_with('[')
                    && authority.contains(':')
                    && let Some(end) = authority.find(']')
                {
                    text.push_str(&authority[..=end]);
                    tail = &authority[end + 1..];
                }
                quote(&mut text, tail, |byte| {
                    broad(byte) && !matches!(byte, b'/' | b'?')
                });
            }
            Authority::Server {
                user_info,
                host: Some(host),
                port,
            } => {
                text.push_str("//");
                if let Some(user_info) = user_info {
                    quote(&mut text, user_info, |byte| {
                        path_char(byte) && !matches!(byte, b'@' | b'/')
                    });
                    text.push('@');
                }
                if host.contains(':') && !host.starts_with('[') && !host.ends_with(']') {
                    write!(text, "[{host}]").expect("write URI host to a String");
                } else {
                    text.push_str(host);
                }
                if port != -1 {
                    write!(text, ":{port}").expect("write URI port to a String");
                }
            }
            _ => {}
        }
        if let Some(path) = self.path {
            if text.is_empty() && super::needs_dot_prefix(path) {
                text.push_str("./");
            }
            quote(&mut text, path, path_char);
        }
        if let Some(query) = self.query {
            text.push('?');
            quote(&mut text, query, broad);
        }
        append_fragment(&mut text, self.fragment);

        let result = if self.scheme.is_some()
            && self
                .path
                .is_some_and(|path| !path.is_empty() && !path.starts_with('/'))
        {
            Err(("Relative path in absolute URI", None))
        } else {
            validate(&text, release, server_required)
        };
        Constructed::new(text, result)
    }
}

impl Constructed {
    fn new(text: String, validation: Result<(), Failure>) -> Self {
        let error = validation.err().map(|(reason, index)| {
            let index = index.map_or(-1, |index| text[..index].encode_utf16().count() as i32);
            (reason, index)
        });
        Self { text, error }
    }
}

pub(super) fn specific(
    scheme: Option<&str>,
    part: Option<&str>,
    fragment: Option<&str>,
    release: i32,
) -> Constructed {
    let mut text = scheme_prefix(scheme);
    if let Some(part) = part {
        if part.starts_with("//[") {
            if let Some(end) = part.find(']').filter(|_| part.contains(':')) {
                let (address, tail) = part.split_at(end + 1);
                text.push_str(address);
                quote(&mut text, tail, broad);
            }
        } else {
            quote(&mut text, part, broad);
        }
    }
    append_fragment(&mut text, fragment);
    let validation = validate(&text, release, false);
    Constructed::new(text, validation)
}

fn scheme_prefix(scheme: Option<&str>) -> String {
    let mut text = String::new();
    if let Some(scheme) = scheme {
        text.push_str(scheme);
        text.push(':');
    }
    text
}

fn append_fragment(text: &mut String, fragment: Option<&str>) {
    if let Some(fragment) = fragment {
        text.push('#');
        quote(text, fragment, broad);
    }
}

pub(super) fn quote(output: &mut String, value: &str, permit: impl Fn(u8) -> bool) {
    for ch in value.chars() {
        let keep = if ch.is_ascii() {
            permit(ch as u8)
        } else {
            !ch.is_whitespace() && !ch.is_control()
        };
        if keep {
            output.push(ch);
        } else {
            let mut bytes = [0; 4];
            output.push_str(&escape(ch.encode_utf8(&mut bytes).as_bytes(), |_| false));
        }
    }
}

pub(super) fn validate(text: &str, release: i32, server_required: bool) -> Result<(), Failure> {
    match parse(text) {
        Ok(Uri {
            authority: Some(authority),
            ..
        }) if server_required => {
            let offset = text.find("//").expect("URI authority delimiter") + 2;
            authority_valid(authority, offset)
        }
        Ok(_) => Ok(()),
        Err(("Malformed IPv6 address", position)) => {
            // A bracket in the middle of a hostname is not an IPv6 prefix.
            // Validate from the authority boundary, including any user info.
            let start = text.find("//").expect("URI authority delimiter") + 2;
            let end = text[start..]
                .find(['/', '?', '#'])
                .map_or(text.len(), |end| start + end);
            authority_valid(&text[start..end], start)
                .and(Err(("Malformed IPv6 address", Some(position))))
        }
        Err((reason @ "Illegal character in authority", _)) if release < 21 => {
            Err((reason, text.find("//").map(|delimiter| delimiter + 2)))
        }
        Err((reason, position)) => Err((reason, Some(position))),
    }
}

pub(super) fn server_error(text: &str) -> Option<(&'static str, i32)> {
    // A derived relative path can look like an opaque URI when serialized.
    // Only a registry authority needs to be rechecked as a server.
    let uri = parse(text).ok()?;
    if uri.server.is_some() {
        return None;
    }
    let authority = uri.authority?;
    let start = text.find("//")? + 2;
    let (reason, index) = authority_valid(authority, start).err()?;
    Some((
        reason,
        index.map_or(-1, |i| text[..i].encode_utf16().count() as i32),
    ))
}

fn authority_valid(authority: &str, start: usize) -> Result<(), Failure> {
    let (address, offset) = authority
        .split_once('@')
        .map_or((authority, start), |(user, address)| {
            (address, start + user.len() + 1)
        });
    let suffix = if let Some(rest) = address.strip_prefix('[') {
        let end = rest.find(']').ok_or((
            "Expected closing bracket for IPv6 address",
            Some(offset + address.len()),
        ))?;
        if end == 0 {
            return Err((
                "Expected closing bracket for IPv6 address",
                Some(offset + 1),
            ));
        }
        let host = &rest[..end];
        let ip = if let Some((ip, scope)) = host.split_once('%') {
            if scope.is_empty() {
                return Err(("scope id expected", None));
            }
            if let Some(index) = scope.bytes().position(|byte| !scope_char(byte)) {
                return Err((
                    "Illegal character in scope id",
                    Some(offset + 1 + ip.len() + 1 + index),
                ));
            }
            ip
        } else {
            host
        };
        if !parse_ipv6(ip) {
            return Err(("Malformed IPv6 address", Some(offset + 1)));
        }
        &rest[end + 1..]
    } else {
        let (host, suffix) = address
            .find(':')
            .map_or((address, ""), |index| address.split_at(index));
        hostname_valid(host, offset)?;
        suffix
    };
    let port_index = offset + address.len() - suffix.len();
    if !suffix.is_empty() {
        let port = suffix
            .strip_prefix(':')
            .ok_or(("Expected port number", Some(port_index)))?;
        if let Some(index) = port.bytes().position(|byte| !byte.is_ascii_digit()) {
            return Err((
                "Illegal character in port number",
                Some(port_index + 1 + index),
            ));
        }
        if !port.is_empty() && port.parse::<i32>().is_err() {
            return Err(("Malformed port number", Some(port_index + 1)));
        }
    }
    Ok(())
}

fn hostname_valid(host: &str, offset: usize) -> Result<(), Failure> {
    let labels = host.strip_suffix('.').unwrap_or(host);
    if host.is_empty() {
        return Err(("Expected hostname", Some(offset)));
    }
    let failure = |index| ("Illegal character in hostname", Some(index));
    let mut start = offset;
    for label in labels.split('.') {
        if !label
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        {
            return Err(failure(start));
        }
        if let Some(index) = label
            .bytes()
            .position(|byte| !byte.is_ascii_alphanumeric() && byte != b'-')
        {
            return Err(failure(start + index));
        }
        if label.ends_with('-') {
            return Err(failure(start + label.len() - 1));
        }
        if start != offset
            && start + label.len() == offset + labels.len()
            && label.as_bytes()[0].is_ascii_digit()
            && parse_ipv4(host).is_none()
        {
            return Err(failure(start));
        }
        start += label.len() + 1;
    }
    Ok(())
}
