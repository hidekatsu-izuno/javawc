//! Header snapshots specific to the legacy URLConnection cookie contract.

use std::collections::HashMap;

use indexmap::IndexMap;
use wasmtime::{AsContextMut, Result, Rooted, StructRef, Val};

use super::super::{GuestArray, HeaderMap, char_array, entry, header, struct_like, structure};
use crate::runtime_cli::http_tls::ResponseHead;

pub(in crate::runtime_cli::archive::http) struct Witnesses<'a> {
    pub chars: &'a GuestArray,
    pub objects: &'a GuestArray,
    pub string: &'a Rooted<StructRef>,
    pub list: &'a Rooted<StructRef>,
}

pub(super) fn entries(
    store: &mut impl AsContextMut,
    witnesses: Witnesses<'_>,
    headers: &HeaderMap,
    response: bool,
    head: Option<&ResponseHead>,
    release: i32,
    request_names: &HashMap<header::HeaderName, String>,
) -> Result<GuestArray> {
    let Witnesses {
        chars,
        objects,
        string,
        list,
    } = witnesses;
    let mut groups = IndexMap::<Option<&str>, Vec<&str>>::new();
    if let Some(head) = head {
        groups.insert(None, vec![&head.status_line]);
        for (name, value) in &head.fields {
            groups.entry(Some(name)).or_default().push(value);
        }
    } else {
        for (name, value) in headers {
            if !response
                && matches!(
                    name.as_str(),
                    "cookie" | "cookie2" | "authorization" | "proxy-authorization"
                )
            {
                continue;
            }
            if let Ok(text) = value.to_str() {
                let generated = match name.as_str() {
                    "accept" => "Accept",
                    "content-length" => "Content-Length",
                    "content-type" => "Content-Type",
                    "transfer-encoding" => "Transfer-Encoding",
                    other => other,
                };
                let spelling = request_names.get(name).map_or(generated, String::as_str);
                groups.entry(Some(spelling)).or_default().push(text);
            }
        }
    }
    let mut entries = Vec::with_capacity(groups.len() * 2);
    for (name, mut values) in groups {
        let key = name
            .map(|name| java_string(store, chars, string, name))
            .transpose()?;
        entries.push(key.map_or(Val::AnyRef(None), structure));
        if release < 21 {
            values.reverse();
        }
        let values = values
            .into_iter()
            .map(|value| java_string(store, chars, string, value).map(structure))
            .collect::<Result<Vec<_>>>()?;
        let values = super::super::array(&mut *store, objects, &values)?;
        entries.push(structure(struct_like(
            store,
            list,
            &[Val::I32(0), entry(values)],
        )?));
    }
    super::super::array(store, objects, &entries)
}

fn java_string(
    store: &mut impl AsContextMut,
    chars: &GuestArray,
    string: &Rooted<StructRef>,
    text: &str,
) -> Result<Rooted<StructRef>> {
    let units = char_array(store, chars, text.encode_utf16())?;
    struct_like(store, string, &[entry(units)])
}

pub(super) fn apply(headers: &mut HeaderMap, from_handler: &HeaderMap) {
    for name in [header::COOKIE, header::HeaderName::from_static("cookie2")] {
        let user = headers.get_all(&name).iter().last().cloned();
        headers.remove(&name);
        let mut values = from_handler.get_all(&name).iter();
        let mut joined = values
            .next()
            .map_or_else(Vec::new, |first| first.as_bytes().to_vec());
        for value in values {
            joined.extend_from_slice(b"; ");
            joined.extend_from_slice(value.as_bytes());
        }
        if let Some(user) = user {
            if !joined.is_empty() {
                joined.push(b';');
            }
            joined.extend_from_slice(user.as_bytes());
        }
        if !joined.is_empty()
            && let Ok(value) = header::HeaderValue::from_bytes(&joined)
        {
            headers.insert(name, value);
        }
    }
}
