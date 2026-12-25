//! The CookieManager default store and its URI-based cookie selection.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use crate::runtime_cli::MutexExt;
mod index;
mod legacy;
use std::sync::{Arc, Mutex};

use unjw::wasm::archive_runtime::{self as abi, Import, cookie::*};
use wasmtime::{
    Caller, ExternRef, Linker, OwnedRooted, Result, Rooted, StructRef, Val, error::Context,
};

use super::{
    GuestArray, array, array_field,
    cookie_value::{self, Cookie, Object, new_string, read_cookie, read_string, string_field},
    struct_like, structure,
};
use crate::runtime_cli::archive::{object::Payload as _, uri::cookie_target};

type Store = Arc<Mutex<index::Jar>>;
type Outcome = (i32, Option<GuestArray>);

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::NewHttpCookieStore.name(),
        |mut caller: Caller<'_, T>| ExternRef::new(&mut caller, Store::default()),
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::HttpCookieStoreOperation.name(),
        |caller: Caller<'_, T>, op, store, uri, object, template, witness| {
            operate(caller, op, store, uri, object, template, witness)
        },
    )?;
    Ok(())
}

fn operate<T>(
    mut caller: Caller<'_, T>,
    op: i32,
    store: Option<Rooted<ExternRef>>,
    uri: Option<Object>,
    object: Option<Object>,
    template: Option<GuestArray>,
    witness: Option<Object>,
) -> Result<Outcome> {
    let uri_text = uri
        .as_ref()
        .map(|uri| uri_string(&mut caller, uri))
        .transpose()?;
    let target = uri_text.as_deref().map(target).transpose()?;
    if matches!(op, PREPARE | POLICY_MATCH | SELECT | SELECT_LEGACY) {
        let target = target.context("missing cookie URI")?;
        return match op {
            PREPARE => Ok((
                i32::from(prepare(
                    &mut caller,
                    &target,
                    &object.context("missing prepared cookie")?,
                )?),
                None,
            )),
            POLICY_MATCH => {
                let cookie = read_cookie(&mut caller, &object.context("missing policy cookie")?)?;
                Ok((
                    i32::from(cookie_value::domain_matches(
                        cookie.domain.as_deref(),
                        target.host,
                        false,
                    )),
                    None,
                ))
            }
            SELECT | SELECT_LEGACY => {
                let objects = template.context("missing cookie selection list")?;
                let text = witness.context("missing cookie output string witness")?;
                select(&mut caller, &target, &objects, &text, op == SELECT_LEGACY)
            }
            _ => unreachable!(),
        };
    }

    // Root store entries independently of application references to keep the
    // exact HttpCookie instance returned by CookieStore.get and getCookies.
    let handle = store.context("missing HTTP cookie store")?;
    let store = handle
        .data(&caller)?
        .context("null cookie store")?
        .downcast_ref::<Store>()
        .context("invalid cookie store")?
        .clone();
    let mut store = store.lock_unpoisoned();
    let result = match op {
        ADD | REMOVE => {
            let object = object.context("missing stored cookie")?;
            let changed = store.change(&mut caller, object, target.map(|t| t.origin), op == ADD)?;
            (i32::from(changed), None)
        }
        CLEAR => {
            let removed = !store.members.is_empty();
            if removed {
                *store = index::Jar::default();
            }
            (i32::from(removed), None)
        }
        MEMBERS | GET | GET_ALL | GET_URIS => {
            let template = template.context("missing cookie list witness")?;
            let before = store.members.len();
            let values = match op {
                GET_URIS => store.uris(
                    &mut caller,
                    &witness.context("missing cookie URI template")?,
                )?,
                GET => store.get(&mut caller, &target.context("missing cookie URI")?)?,
                _ => store.all(&mut caller, op == GET_ALL)?,
            };
            (
                i32::from(before != store.members.len()),
                Some(array(&mut caller, &template, &values)?),
            )
        }
        _ => wasmtime::bail!("invalid HTTP cookie store operation"),
    };
    Ok(result)
}

struct Target<'a> {
    scheme: Option<&'a str>,
    host: Option<&'a str>,
    path: Option<String>,
    port: i32,
    origin: String,
}

impl Target<'_> {
    fn secure(&self) -> bool {
        self.scheme
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case("https"))
    }

    fn effective_port(&self) -> i32 {
        if self.port == -1 {
            if self.scheme == Some("https") {
                443
            } else {
                80
            }
        } else {
            self.port
        }
    }
}

fn target(text: &str) -> Result<Target<'_>> {
    let (scheme, host, path, port) = cookie_target(text).context("invalid cookie URI")?;
    let origin = host.map_or_else(|| text.to_owned(), |host| format!("http://{host}"));
    Ok(Target {
        scheme,
        host,
        path,
        port,
        origin,
    })
}

fn uri_string<T>(caller: &mut Caller<'_, T>, uri: &Object) -> Result<String> {
    let text = string_field(caller, uri, 0)?;
    read_string(caller, text)?.context("missing cookie URI text")
}

fn prepare<T>(caller: &mut Caller<'_, T>, target: &Target<'_>, object: &Object) -> Result<bool> {
    let cookie = read_cookie(caller, object)?;
    let text = string_field(caller, object, NAME)?.context("missing cookie name")?;
    let chars = array_field(&mut *caller, &text, 0)?;
    let mut set = |field, value: &str| {
        let value = new_string(caller, &text, &chars, value)?;
        object.set_payload_field(&mut *caller, field as usize, structure(value))
    };
    if cookie.path.is_none() {
        let path = target.path.as_deref().unwrap_or("");
        let directory = path.rfind('/').map_or("/", |end| &path[..=end]);
        set(PATH, directory)?;
    }
    if cookie.domain.is_none() {
        if let Some(host) = target.host {
            let domain = if host.contains('.') {
                host.to_lowercase()
            } else {
                format!("{}.local", host.to_lowercase())
            };
            set(DOMAIN, &domain)?;
        }
    }
    if let Some(ports) = cookie.ports {
        let port = target.effective_port();
        if ports.is_empty() {
            set(PORTS, &port.to_string())?;
        } else if !contains_port(&ports, port) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn contains_port(ports: &str, port: i32) -> bool {
    ports
        .split(',')
        .take_while(|value| !value.is_empty())
        .any(|value| cookie_value::decimal(value) == Some(i64::from(port)))
}

fn select<T>(
    caller: &mut Caller<'_, T>,
    target: &Target<'_>,
    list: &GuestArray,
    text: &Object,
    legacy_order: bool,
) -> Result<Outcome> {
    let elements: Vec<_> = crate::runtime_cli::archive::object::rooted_elems(&list, &mut *caller)?;
    let mut cookies = Vec::<Cookie>::new();
    let mut selected = Vec::new();
    let path = target
        .path
        .as_deref()
        .filter(|value| !value.is_empty())
        .unwrap_or("/");
    for element in elements {
        let object = element
            .anyref()
            .flatten()
            .context("missing selected cookie")?
            .rooted_struct(&mut *caller)?
            .context("invalid selected cookie")?;
        let cookie = read_cookie(caller, &object)?;
        if !cookie
            .path
            .as_deref()
            .is_some_and(|prefix| path.starts_with(prefix))
            || !target.secure() && cookie.flags & SECURE != 0
            || cookie.flags & HTTP_ONLY != 0
                && !target.scheme.is_some_and(|s| {
                    s.eq_ignore_ascii_case("https") || s.eq_ignore_ascii_case("http")
                })
            || cookie.ports.as_deref().is_some_and(|ports| {
                !ports.is_empty() && !contains_port(ports, target.effective_port())
            })
        {
            continue;
        }
        if legacy_order {
            selected.push(object);
        }
        cookies.push(cookie);
    }
    if legacy_order {
        // A custom store may return the same Java object more than once.
        // Do not allocate guest objects while using the GC reference hashes.
        use std::{
            collections::HashMap,
            hash::{DefaultHasher, Hasher},
        };
        let mut identities = HashMap::<u64, Vec<usize>>::new();
        let mut ordered = Vec::with_capacity(selected.len());
        'next: for (i, object) in selected.iter().enumerate() {
            let mut key = DefaultHasher::new();
            object.ref_hash(&*caller, &mut key)?;
            let bucket = identities.entry(key.finish()).or_default();
            for &index in bucket.iter() {
                if Rooted::ref_eq(&*caller, object, &selected[index])? {
                    ordered.push(&cookies[index]);
                    continue 'next;
                }
            }
            bucket.push(i);
            ordered.push(&cookies[i]);
        }
        if !legacy::sort(&mut ordered) {
            return Ok((1, None));
        }
        return header(caller, list, text, ordered.into_iter());
    }
    cookies.sort_by_cached_key(|cookie| {
        let length = cookie.path.as_deref().unwrap_or("").encode_utf16().count();
        (std::cmp::Reverse(length), cookie.created)
    });
    header(caller, list, text, cookies.iter())
}

fn header<'a, T>(
    caller: &mut Caller<'_, T>,
    list: &GuestArray,
    text: &Object,
    cookies: impl Iterator<Item = &'a Cookie>,
) -> Result<Outcome> {
    let mut cookies = cookies.peekable();
    let chars = array_field(&mut *caller, text, 0)?;
    let mut values = Vec::new();
    if cookies.peek().is_some_and(|cookie| cookie.version > 0) {
        values.push(structure(new_string(
            caller,
            text,
            &chars,
            "$Version=\"1\"",
        )?));
    }
    for cookie in cookies {
        values.push(structure(new_string(caller, text, &chars, &cookie.text())?));
    }
    Ok((0, Some(array(caller, list, &values)?)))
}
