//! Validation and wire formatting for Java HttpRequest headers.

use hyper::{
    Request,
    header::{self, HeaderName, HeaderValue},
};
use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{AsContextMut, Caller, Linker, Result};
use wasmtime_wasi_http::Error;

use crate::runtime_cli::archive::Runtime;

use super::{GuestArray, array, char_array, entry, pair_arrays, string, units};

const RESTRICTED_PROPERTY: &str = "jdk.httpclient.allowRestrictedHeaders";
const RESTRICTED: &[&str] = &["connection", "content-length", "expect", "host", "upgrade"];

#[derive(Default)]
pub(in crate::runtime_cli::archive) struct Settings {
    restrictions: Option<u8>,
    agent: Option<HeaderValue>,
    url_agent: Option<HeaderValue>,
}

#[derive(Clone, Copy)]
pub(in crate::runtime_cli) struct ArchiveRequest {
    pub(super) empty_http1_length: bool,
    pub(super) explicit_length: bool,
    pub(super) target_form: super::TargetForm,
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::InitializeHttpHeaders.name(),
        move |mut caller: Caller<'_, T>| {
            restrictions(runtime(caller.data_mut()));
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::WriteHttpRequestHeader.name(),
        move |mut caller: Caller<'_, T>,
              fields: GuestArray,
              name: GuestArray,
              value: GuestArray,
              replace: i32| {
            let mask = restrictions(runtime(caller.data_mut()));
            let key = string(&mut caller, &name)?;
            let (key, prefix, argument) = match key.parse::<HeaderName>() {
                Err(_) => (None, "invalid header name", &name),
                Ok(key) if restricted(&key, mask) => (None, "restricted header name", &name),
                Ok(key) => (Some(key), "invalid header value", &value),
            };
            if let Some(key) = key {
                let text = units(&mut caller, &value)?;
                if parse_value(&text).is_some() {
                    let trimmed = trim(&text);
                    let value = super::char_array_from_slice(&mut caller, &value, trimmed)?;
                    return Ok((
                        Some(add(
                            &mut caller,
                            fields,
                            name,
                            value,
                            &key,
                            replace != 0,
                            true,
                        )?),
                        None,
                    ));
                }
            }
            let text = units(&mut caller, argument)?;
            let message = prefix
                .encode_utf16()
                .chain(": \"".encode_utf16())
                .chain(text)
                .chain([u16::from(b'"')]);
            Ok((None, Some(char_array(&mut caller, argument, message)?)))
        },
    )?;
    Ok(())
}

fn trim(text: &[u16]) -> &[u16] {
    let start = text
        .iter()
        .position(|unit| *unit > 32)
        .unwrap_or(text.len());
    let end = text
        .iter()
        .rposition(|unit| *unit > 32)
        .map_or(start, |last| last + 1);
    &text[start..end]
}

pub(super) fn restrictions(runtime: &mut Runtime) -> u8 {
    *runtime.http_headers.restrictions.get_or_insert_with(|| {
        let allow = runtime
            .properties
            .get(RESTRICTED_PROPERTY)
            .map(|property| property.trim_matches(|ch| ch <= ' ').split(','));
        RESTRICTED
            .iter()
            .enumerate()
            .fold(0, |mask, (index, name)| {
                if allow.clone().is_some_and(|mut names| {
                    names.any(|allowed| allowed.eq_ignore_ascii_case(name))
                }) {
                    mask
                } else {
                    mask | (1 << index)
                }
            })
    })
}

pub(super) fn restricted(key: &HeaderName, mask: u8) -> bool {
    RESTRICTED
        .iter()
        .enumerate()
        .any(|(index, name)| key.as_str() == *name && mask & (1 << index) != 0)
}

pub(super) fn user_agent(runtime: &mut Runtime, release: i32) -> HeaderValue {
    runtime
        .http_headers
        .agent
        .get_or_insert_with(|| {
            let release = release.max(11).to_string();
            let version = runtime
                .properties
                .get("java.version")
                .map_or(release.as_str(), String::as_str);
            HeaderValue::from_str(&format!("Java-http-client/{version}")).unwrap_or_else(|_| {
                HeaderValue::from_str(&format!("Java-http-client/{release}"))
                    .expect("HTTP user agent")
            })
        })
        .clone()
}

// HttpURLConnection initializes its own default when the first connection
// is opened. The HttpClient implementation has a separate class and cache.
pub(super) fn url_user_agent(runtime: &mut Runtime, release: i32) -> HeaderValue {
    runtime
        .http_headers
        .url_agent
        .get_or_insert_with(|| {
            let fallback = release.to_string();
            let version = runtime.properties.get("java.version").unwrap_or(&fallback);
            let mut value = String::new();
            if let Some(prefix) = runtime.properties.get("http.agent") {
                value.push_str(prefix);
                value.push(' ');
            }
            value.push_str("Java/");
            value.push_str(version);
            HeaderValue::from_str(&value).unwrap_or_else(|_| {
                HeaderValue::from_str(&format!("Java/{release}")).expect("URL user agent")
            })
        })
        .clone()
}

pub(super) fn add_legacy<T>(
    caller: &mut Caller<'_, T>,
    fields: GuestArray,
    name: GuestArray,
    value: GuestArray,
    replace: bool,
) -> Result<Option<GuestArray>> {
    let Some((key, _)) = parse_legacy(caller, &name, &value)? else {
        return Ok(None);
    };
    add(caller, fields, name, value, &key, replace, false).map(Some)
}

fn add<T>(
    caller: &mut Caller<'_, T>,
    fields: GuestArray,
    mut name: GuestArray,
    value: GuestArray,
    key: &HeaderName,
    replace: bool,
    keep_case: bool,
) -> Result<GuestArray> {
    let mut entries = Vec::new();
    let mut found = false;
    for (existing, existing_value) in pair_arrays(caller, &fields)? {
        let same_name = string(caller, &existing)?.eq_ignore_ascii_case(key.as_str());
        if same_name && keep_case && !found {
            name = existing;
            found = true;
        }
        if !replace || !same_name {
            entries.extend([entry(existing), entry(existing_value)]);
        }
    }
    entries.extend([entry(name), entry(value)]);
    array(caller, &fields, &entries)
}

pub(super) fn parse_legacy(
    caller: &mut impl AsContextMut,
    name: &GuestArray,
    value: &GuestArray,
) -> Result<Option<(HeaderName, HeaderValue)>> {
    Ok(parse(caller, name, value)?.filter(|(key, _)| !restricted(key, u8::MAX)))
}

pub(super) fn parse(
    caller: &mut impl AsContextMut,
    name: &GuestArray,
    value: &GuestArray,
) -> Result<Option<(HeaderName, HeaderValue)>> {
    let Ok(name) = string(caller, name)?.parse::<HeaderName>() else {
        return Ok(None);
    };
    Ok(parse_value(&units(caller, value)?).map(|value| (name, value)))
}

pub(super) fn parse_value(value: &[u16]) -> Option<HeaderValue> {
    let bytes = value
        .iter()
        .copied()
        .map(u8::try_from)
        .collect::<std::result::Result<Vec<_>, _>>()
        .ok()?;
    HeaderValue::from_bytes(&bytes).ok()
}

pub(in crate::runtime_cli) fn prepare_http1<B>(
    request: &mut Request<B>,
) -> std::result::Result<(), Error> {
    let empty_length = request
        .extensions()
        .get::<ArchiveRequest>()
        .is_some_and(|request| request.empty_http1_length);
    let authority = request
        .uri()
        .authority()
        .ok_or(Error::HttpRequestUriInvalid)?;
    let default_port = match request.uri().scheme_str() {
        Some("https") => 443,
        _ => 80,
    };
    let host = if authority.port_u16() == Some(default_port) {
        authority.host()
    } else {
        authority.as_str()
    };
    let host = HeaderValue::from_str(host).map_err(|_| Error::HttpRequestUriInvalid)?;
    // The builder checks exact case, but OpenJDK's HTTP/1.1 header
    // filter treats all spellings of CONNECT alike. Keep framing for
    // nonempty bodies so the peer always knows where the request ends.
    let connect = request.method().as_str().eq_ignore_ascii_case("CONNECT");
    let headers = request.headers_mut();
    headers.entry(header::HOST).or_insert(host);
    if connect {
        if headers
            .get(header::CONTENT_LENGTH)
            .is_some_and(|value| value == "0")
        {
            headers.remove(header::CONTENT_LENGTH);
        }
    } else if empty_length && !headers.contains_key(header::TRANSFER_ENCODING) {
        headers
            .entry(header::CONTENT_LENGTH)
            .or_insert(HeaderValue::from_static("0"));
    }
    headers.iter_mut().for_each(|(_, value)| ascii_value(value));
    Ok(())
}

pub(super) fn ascii_value(value: &mut HeaderValue) {
    if value.as_bytes().is_ascii() {
        return;
    }
    let ascii: Vec<_> = value
        .as_bytes()
        .iter()
        .map(|&byte| if byte.is_ascii() { byte } else { b'?' })
        .collect();
    let mut replacement = HeaderValue::from_bytes(&ascii).expect("ASCII HTTP header value");
    replacement.set_sensitive(value.is_sensitive());
    *value = replacement;
}

pub(super) fn prepare_http2(head: &mut hyper::http::request::Parts) -> Result<(), Error> {
    use hyper::http::uri::PathAndQuery;

    let Some(request) = head.extensions.get::<ArchiveRequest>() else {
        head.headers.remove(header::HOST);
        return Ok(());
    };
    // HTTP/1.1 framing and transport size hints can supply a zero before
    // negotiation. HttpClient only synthesizes positive lengths for HTTP/2.
    if !request.explicit_length
        && head
            .headers
            .get(header::CONTENT_LENGTH)
            .is_some_and(|value| value == "0")
    {
        head.headers.remove(header::CONTENT_LENGTH);
    }
    // Keep the routing URI intact until the connection has selected HTTP/2.
    let form = request.target_form;
    let path = if form.empty_path && head.method.as_str().eq_ignore_ascii_case("OPTIONS") {
        // The asterisk form cannot carry a query. Never silently discard
        // one and send an OPTIONS request for the entire server.
        if form.empty_query || head.uri.query().is_some() {
            return Err(Error::HttpProtocolError);
        }
        PathAndQuery::from_static("*")
    } else if form.empty_query {
        format!("{}?", head.uri.path())
            .parse()
            .map_err(|_| Error::HttpRequestUriInvalid)?
    } else {
        return Ok(());
    };
    let mut parts = head.uri.clone().into_parts();
    parts.path_and_query = Some(path);
    head.uri = hyper::Uri::from_parts(parts).map_err(|_| Error::HttpRequestUriInvalid)?;
    Ok(())
}
