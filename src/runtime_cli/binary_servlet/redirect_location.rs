//! Resolve Servlet redirect locations for HTTP versions requiring an absolute URI.

use std::{borrow::Cow, fmt::Write};

use hyper::Version;

use super::{Exchange, request_origin, session_urls::valid_reference};
use crate::runtime_cli::servlet_path;

pub(super) enum Resolution<'a> {
    Location(Cow<'a, str>),
    AboveRoot,
}

pub(super) fn resolve<'a>(exchange: &Exchange, location: &'a str) -> Option<Resolution<'a>> {
    if !valid_reference(location) {
        return None;
    }
    if has_scheme(location)
        || (exchange.relative_redirects
            && !matches!(exchange.version, Version::HTTP_09 | Version::HTTP_10))
    {
        return Some(Resolution::Location(Cow::Borrowed(location)));
    }
    if location.starts_with("//") {
        return Some(Resolution::Location(Cow::Owned(format!(
            "{}:{location}",
            request_origin::scheme(exchange)
        ))));
    }

    let (path, suffix) = location.split_at(location.find(['?', '#']).unwrap_or(location.len()));
    let path = if path.starts_with('/') {
        Cow::Borrowed(path)
    } else {
        let request_path = servlet_path::canonical(&exchange.view.uri)?;
        let (directory, _) = request_path.rsplit_once('/')?;
        Cow::Owned(join_directory(directory, path))
    };
    let mut absolute = request_origin::origin(exchange);
    if normalize_path(&path, &mut absolute).is_none() {
        return Some(Resolution::AboveRoot);
    }
    absolute.push_str(suffix);
    Some(Resolution::Location(Cow::Owned(absolute)))
}

pub(super) fn message(location: &str) -> String {
    let mut escaped = String::new();
    super::error::escape_html(location, &mut escaped);
    // Tomcat's HTML element escaping also quotes forward slashes.
    let escaped = escaped.replace('/', "&#47;");
    format!(r#"<html><body><p>Redirecting to <a href="{escaped}">{escaped}</a></p></body></html>"#)
}

fn has_scheme(location: &str) -> bool {
    location.split_once(':').is_some_and(|(scheme, _)| {
        scheme
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic)
            && scheme
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"+.-".contains(&byte))
    })
}

fn join_directory(directory: &str, path: &str) -> String {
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

fn normalize_path(path: &str, absolute: &mut String) -> Option<()> {
    let mut segments = path.strip_prefix('/')?.split('/').peekable();
    let mut kept = Vec::new();
    while let Some(segment) = segments.next() {
        match segment {
            "." | ".." => {
                if segment == ".." {
                    kept.pop()?;
                }
                if segments.peek().is_none() {
                    kept.push("");
                }
            }
            _ => kept.push(segment),
        }
    }
    for segment in kept {
        absolute.push('/');
        absolute.push_str(segment);
    }
    Some(())
}
