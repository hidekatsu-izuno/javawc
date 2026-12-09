use std::fmt::Write;

use hyper::{
    Method, Uri,
    header::{self, HeaderMap},
};
use javawc::wasm::archive_runtime as abi;
use wasmtime_wasi_http::Error;

use super::{RequestData, uri};

pub(super) const MAX_ATTEMPTS: usize = 5;

pub(super) fn next(
    request: &RequestData,
    status: u16,
    headers: &HeaderMap,
    policy: i32,
    attempts: usize,
) -> Result<Option<RequestData>, Error> {
    if policy == abi::HTTP_REDIRECT_NEVER || !matches!(status, 301 | 302 | 303 | 307 | 308) {
        return Ok(None);
    }
    let location: String = headers
        .get(header::LOCATION)
        .ok_or(Error::HttpProtocolError)?
        .as_bytes()
        .iter()
        .map(|&byte| char::from(byte))
        .collect();
    let address = resolve(&request.address, &location).ok_or(Error::HttpRequestUriInvalid)?;
    let (scheme, _) = address
        .split_once(':')
        .ok_or(Error::HttpRequestUriInvalid)?;
    let old_scheme = request
        .uri
        .scheme_str()
        .ok_or(Error::HttpRequestUriInvalid)?;
    if policy == abi::HTTP_REDIRECT_NORMAL
        && !scheme.eq_ignore_ascii_case(old_scheme)
        && !scheme.eq_ignore_ascii_case("https")
    {
        return Ok(None);
    }
    if attempts >= MAX_ATTEMPTS {
        return Ok(None);
    }
    let target = uri(&address).ok_or(Error::HttpRequestUriInvalid)?;
    let mut headers = request.headers.clone();
    if !same_origin(&request.uri, &target) {
        for name in [
            "authorization",
            "cookie",
            "origin",
            "referer",
            "host",
            "proxy-authorization",
        ] {
            headers.remove(name);
        }
    }
    let as_get = status == 303 || matches!(status, 301 | 302) && request.method == Method::POST;
    let (method, body) = if as_get {
        (Method::GET, None)
    } else {
        (request.method.clone(), request.body.clone())
    };
    Ok(Some(RequestData {
        address,
        uri: target,
        method,
        headers,
        body,
        version: request.version,
    }))
}

fn same_origin(left: &Uri, right: &Uri) -> bool {
    // Match Java's redirect check, which compares the original authority text.
    left.scheme() == right.scheme()
        && left.authority().map(|part| part.as_str()) == right.authority().map(|part| part.as_str())
}

fn resolve(base: &str, location: &str) -> Option<String> {
    if !valid_location(location) {
        return None;
    }
    let (scheme, rest) = base.split_once("://")?;
    if let Some(index) = location.find([':', '/', '?', '#'])
        && location.as_bytes()[index] == b':'
    {
        let mut scheme = location[..index].bytes();
        return (scheme.next().is_some_and(|byte| byte.is_ascii_alphabetic())
            && scheme
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.')))
        .then(|| location.to_owned());
    }
    let location = match location.strip_prefix("//") {
        Some("") => return None,
        Some(path) if path.starts_with(['/', '?', '#']) => path,
        Some(_) => return Some(format!("{scheme}:{location}")),
        None => location,
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let origin = &base[..scheme.len() + 3 + authority_end];
    if location.starts_with('/') {
        return Some(format!("{origin}{location}"));
    }
    let without_fragment = base.split_once('#').map_or(base, |(base, _)| base);
    if location.starts_with('#') {
        return Some(format!("{without_fragment}{location}"));
    }
    let path = rest[authority_end..].split(['?', '#']).next()?;
    let directory = path.rsplit_once('/').map_or("", |(dir, _)| dir);
    let boundary = location.find(['?', '#']).unwrap_or(location.len());
    if path.is_empty() && boundary == 0 {
        return Some(format!("{origin}{location}"));
    }
    let path = format!("{directory}/{}", &location[..boundary]);
    Some(format!(
        "{origin}{}{}",
        normalize(&path),
        &location[boundary..]
    ))
}

fn normalize(path: &str) -> String {
    let mut segments = Vec::new();
    let mut trailing_slash = false;
    for segment in path.split('/') {
        trailing_slash = match segment {
            "" | "." => true,
            ".." if segments.last().is_some_and(|previous| *previous != "..") => {
                segments.pop();
                true
            }
            segment => {
                segments.push(segment);
                false
            }
        };
    }
    let mut result = String::new();
    for segment in segments {
        write!(result, "/{segment}").expect("writing to a string");
    }
    if trailing_slash || result.is_empty() {
        result.push('/');
    }
    result
}

fn valid_location(location: &str) -> bool {
    let bytes = location.as_bytes();
    bytes.iter().enumerate().all(|(index, &byte)| match byte {
        0..=32 | 127 | b'\\' | b'<' | b'>' | b'"' | b'{' | b'}' | b'|' | b'^' | b'`' => false,
        b'%' => bytes
            .get(index + 1..index + 3)
            .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit)),
        _ => true,
    })
}

#[cfg(test)]
mod tests {
    use super::super::RequestBody;
    use super::*;
    use hyper::header::HeaderValue;

    #[test]
    fn normal_stops_at_an_https_downgrade_and_always_filters_headers() {
        let mut request_headers = HeaderMap::new();
        request_headers.insert(header::AUTHORIZATION, HeaderValue::from_static("example"));
        request_headers.insert(header::COOKIE, HeaderValue::from_static("key=value"));
        request_headers.insert("x-kept", HeaderValue::from_static("example"));
        let request = RequestData::new(
            "https://example.test/original".into(),
            "POST",
            request_headers,
            Some(RequestBody::Bytes("body".into())),
        )
        .unwrap();
        let mut response = HeaderMap::new();
        response.insert(
            header::LOCATION,
            HeaderValue::from_static("http://example.test/destination"),
        );
        assert!(
            next(&request, 307, &response, abi::HTTP_REDIRECT_NORMAL, 1)
                .unwrap()
                .is_none()
        );
        let redirected = next(&request, 307, &response, abi::HTTP_REDIRECT_ALWAYS, 1)
            .unwrap()
            .unwrap();
        assert_eq!(redirected.method, Method::POST);
        assert!(
            matches!(redirected.body, Some(RequestBody::Bytes(body)) if body.as_ref() == b"body")
        );
        assert!(!redirected.headers.contains_key(header::AUTHORIZATION));
        assert!(!redirected.headers.contains_key(header::COOKIE));
        assert_eq!(redirected.headers["x-kept"], "example");
        assert!(
            next(
                &request,
                307,
                &response,
                abi::HTTP_REDIRECT_ALWAYS,
                MAX_ATTEMPTS
            )
            .unwrap()
            .is_none()
        );
    }

    #[test]
    fn resolves_relative_locations_with_java_uri_path_semantics() {
        let base = "https://example.test/a/b/old?before=1#old";
        for (location, expected) in [
            ("../new?q=2#part", "https://example.test/a/new?q=2#part"),
            ("?after=2", "https://example.test/a/b/?after=2"),
            ("#part", "https://example.test/a/b/old?before=1#part"),
            ("//other.test/new", "https://other.test/new"),
            ("///new", "https://example.test/new"),
            ("./%2e/new", "https://example.test/a/b/%2e/new"),
        ] {
            assert_eq!(resolve(base, location).as_deref(), Some(expected));
        }
        assert!(resolve(base, "/new%Q0").is_none());
        assert!(resolve(base, "bad scheme:other").is_none());
        assert_eq!(
            resolve("http://example.test", "?q=1").as_deref(),
            Some("http://example.test?q=1")
        );
    }
}
