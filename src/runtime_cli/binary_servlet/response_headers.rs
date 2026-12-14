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
    entries: Vec<Field>,
}

struct Field {
    name: HeaderName,
    spelling: String,
    text: String,
    sendable: bool,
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

    pub(super) fn set(&mut self, name: HeaderName, value: HeaderValue, spelling: &str) {
        let text = header_text(&value);
        self.store(name, spelling, text, Some(value), false);
    }

    pub(super) fn append(&mut self, name: HeaderName, value: HeaderValue) {
        let spelling = conventional_name(&name).to_owned();
        let text = header_text(&value);
        self.store(name, &spelling, text, Some(value), true);
    }

    pub(super) fn set_text(
        &mut self,
        name: HeaderName,
        spelling: &str,
        text: &str,
        append: bool,
    ) -> bool {
        if text
            .bytes()
            .any(|byte| byte < b' ' && byte != b'\t' || byte == 0x7f)
        {
            return false;
        }
        let bytes = text
            .chars()
            .map(|character| u8::try_from(u32::from(character)))
            .collect::<std::result::Result<Vec<_>, _>>()
            .ok();
        let Ok(wire) = bytes.as_deref().map(HeaderValue::from_bytes).transpose() else {
            return false;
        };
        self.store(name, spelling, text.to_owned(), wire, append);
        true
    }

    fn store(
        &mut self,
        name: HeaderName,
        spelling: &str,
        text: String,
        wire: Option<HeaderValue>,
        append: bool,
    ) {
        let mut value = Some((text, wire.is_some()));
        if !append {
            self.entries.retain_mut(|entry| {
                if entry.name != name {
                    return true;
                }
                let Some((text, sendable)) = value.take() else {
                    return false;
                };
                entry.text = text;
                entry.sendable = sendable;
                true
            });
        }
        if let Some((text, sendable)) = value {
            self.entries.push(Field {
                name: name.clone(),
                spelling: spelling.to_owned(),
                text,
                sendable,
            });
        }
        match wire {
            Some(value) if append => {
                self.wire.append(name, value);
            }
            Some(value) => {
                self.wire.insert(name, value);
            }
            None if !append => {
                self.wire.remove(name);
            }
            None => {}
        }
    }

    fn values<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        self.entries
            .iter()
            .filter(move |entry| entry.name.as_str().eq_ignore_ascii_case(name))
            .map(|entry| entry.text.as_str())
    }

    pub(super) fn commit(&mut self) {
        // An unrepresentable value is visible to the servlet until serialization.
        self.entries.retain(|entry| entry.sendable);
    }

    pub(super) fn remove(&mut self, name: HeaderName) {
        self.entries.retain(|entry| entry.name != name);
        self.wire.remove(name);
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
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
            .values(name)
            .next()
            .map(str::to_owned)
            .or_else(|| self.session_cookie(name).map(header_text))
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
            .values(name)
            .map(str::to_owned)
            .chain(self.session_cookie(name).map(header_text))
            .collect();
        (false, values.into_iter().collect())
    }

    fn response_header_names(&self) -> Vec<String> {
        let mut names = self
            .headers
            .entries
            .iter()
            .filter(|entry| {
                entry.name != header::CONTENT_TYPE && entry.name != header::CONTENT_LENGTH
            })
            .map(|entry| entry.spelling.clone())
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
                        exchange.headers.values(&name).next().is_some()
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
