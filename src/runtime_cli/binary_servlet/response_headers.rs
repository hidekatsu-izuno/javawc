//! Header queries and typed writes against the active Servlet response.

use std::ops::Deref;

use hyper::header::{self, HeaderMap, HeaderName, HeaderValue};
use indexmap::IndexSet;
use javawc::wasm::archive_runtime::{Import, MODULE, SERVLET_HEADER_INTEGER};
use wasmtime::{ArrayRefPre, Caller, Linker, Result, Rooted, StructRef};

use crate::runtime_cli::archive::{object::PayloadAllocator, servlet_http_date};

use super::{Exchange, GuestArray, Host, active, parameters::text_values, string};

/// Keep the field spelling and occurrences available to Servlet code alongside the wire fields.
#[derive(Default)]
pub(super) struct Fields {
    wire: HeaderMap,
    names: Vec<(HeaderName, String)>,
}

impl Deref for Fields {
    type Target = HeaderMap;

    fn deref(&self) -> &Self::Target {
        &self.wire
    }
}

impl Fields {
    pub(super) fn insert(&mut self, name: HeaderName, value: HeaderValue) {
        let spelling = conventional_name(&name).to_owned();
        self.set(name, value, &spelling);
    }

    pub(super) fn append(&mut self, name: HeaderName, value: HeaderValue) {
        let spelling = conventional_name(&name).to_owned();
        self.add(name, value, &spelling);
    }

    pub(super) fn set(&mut self, name: HeaderName, value: HeaderValue, spelling: &str) {
        let mut found = false;
        self.names.retain(|(key, _)| {
            if *key != name {
                return true;
            }
            !std::mem::replace(&mut found, true)
        });
        if !found {
            self.names.push((name.clone(), spelling.to_owned()));
        }
        self.wire.insert(name, value);
    }

    pub(super) fn add(&mut self, name: HeaderName, value: HeaderValue, spelling: &str) {
        self.names.push((name.clone(), spelling.to_owned()));
        self.wire.append(name, value);
    }

    pub(super) fn remove(&mut self, name: HeaderName) {
        self.names.retain(|(key, _)| *key != name);
        self.wire.remove(name);
    }

    pub(super) fn clear(&mut self) {
        self.names.clear();
        self.wire.clear();
    }
}

fn conventional_name(name: &HeaderName) -> &str {
    match name.as_str() {
        "content-type" => "Content-Type",
        "content-length" => "Content-Length",
        "set-cookie" => "Set-Cookie",
        "location" => "Location",
        name => name,
    }
}

impl Exchange {
    pub(super) fn response_header(&self, name: &str) -> Option<String> {
        if name.eq_ignore_ascii_case(header::CONTENT_LENGTH.as_str()) {
            return self.content_length().map(|length| length.to_string());
        }
        self.headers
            .get(name)
            .or_else(|| self.session_cookie(name))
            .map(header_text)
    }

    fn session_cookie(&self, name: &str) -> Option<&HeaderValue> {
        name.eq_ignore_ascii_case(header::SET_COOKIE.as_str())
            .then_some(self.session.cookie.as_ref())
            .flatten()
    }

    fn response_header_values(&self, name: Option<&str>) -> (bool, Vec<String>) {
        let Some(name) = name.filter(|name| !name.is_empty()) else {
            return (true, Vec::new());
        };
        if name.eq_ignore_ascii_case(header::CONTENT_LENGTH.as_str())
            || name.eq_ignore_ascii_case(header::CONTENT_TYPE.as_str())
        {
            return (true, self.response_header(name).into_iter().collect());
        }
        let values: IndexSet<_> = self
            .headers
            .get_all(name)
            .iter()
            .chain(self.session_cookie(name))
            .map(header_text)
            .collect();
        (false, values.into_iter().collect())
    }

    fn response_header_names(&self) -> Vec<String> {
        let mut names = self
            .headers
            .names
            .iter()
            .filter(|(key, _)| *key != header::CONTENT_TYPE && *key != header::CONTENT_LENGTH)
            .map(|(_, name)| name.clone())
            .collect::<Vec<_>>();
        if self.session.cookie.is_some() {
            names.push("Set-Cookie".into());
        }
        if self.headers.contains_key(header::CONTENT_TYPE) {
            names.push("Content-Type".into());
        }
        if self.content_length().is_some() {
            names.push("Content-Length".into());
        }
        names
    }
}

fn header_text(value: &HeaderValue) -> String {
    String::from_utf8_lossy(value.as_bytes()).into_owned()
}

pub(super) fn link(linker: &mut Linker<Host>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ServletContainsHeader.name(),
        |mut caller: Caller<'_, Host>, token: i64, name: Option<GuestArray>| {
            let Some(name) = name else { return Ok(0) };
            let name = string(&mut caller, &name)?;
            Ok(i32::from(active(&mut caller, token).is_some_and(
                |exchange| {
                    if name.eq_ignore_ascii_case(header::CONTENT_LENGTH.as_str()) {
                        exchange.content_length().is_some()
                    } else {
                        exchange.headers.contains_key(name.as_str())
                            || exchange.session_cookie(&name).is_some()
                    }
                },
            )))
        },
    )?;
    linker.func_wrap(MODULE, Import::ServletResponseHeaders.name(), headers)?;
    linker.func_wrap(
        MODULE,
        Import::ServletDateHeader.name(),
        |mut caller: Caller<'_, Host>,
         token: i64,
         name: Option<GuestArray>,
         value: i64,
         mode: i32| {
            let Some(name) = name else { return Ok(()) };
            let name = string(&mut caller, &name)?;
            if let Some(exchange) = active(&mut caller, token)
                && !name.is_empty()
                && !exchange.is_committed()
                && !exchange.including()
            {
                let value = if mode & SERVLET_HEADER_INTEGER != 0 {
                    value.to_string()
                } else {
                    servlet_http_date(value)
                };
                exchange.header(&name, Some(&value), mode & 1);
            }
            Ok(())
        },
    )?;
    Ok(())
}

fn headers(
    mut caller: Caller<'_, Host>,
    token: i64,
    names: i32,
    name: Option<GuestArray>,
    array: GuestArray,
    text: Rooted<StructRef>,
    chars: GuestArray,
) -> Result<(i32, GuestArray)> {
    let name = name.map(|name| string(&mut caller, &name)).transpose()?;
    let (immutable, headers) = match active(&mut caller, token) {
        Some(exchange) if names != 0 => (false, exchange.response_header_names()),
        Some(exchange) => exchange.response_header_values(name.as_deref()),
        None => (false, Vec::new()),
    };
    let text_type = text.ty(&caller)?;
    let array_type = array.ty(&caller)?;
    let allocator = PayloadAllocator::new(&mut caller, text_type);
    let array = ArrayRefPre::new(&mut caller, array_type);
    Ok((
        i32::from(immutable),
        text_values(&mut caller, &allocator, &array, &chars, &headers)?,
    ))
}
