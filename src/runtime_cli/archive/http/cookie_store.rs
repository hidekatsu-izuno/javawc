//! The CookieManager default store and its URI-based cookie selection.

use std::sync::{Arc, Mutex};

use javawc::wasm::archive_runtime::{self as abi, Import, cookie::*};
use wasmtime::{
    Caller, ExternRef, Linker, OwnedRooted, Result, Rooted, StructRef, Val, error::Context,
};

use super::{
    GuestArray, array, array_field,
    cookie_value::{self, Cookie, Object, new_string, read_cookie, read_string, string_field},
    struct_like, structure,
};
use crate::runtime_cli::archive::{object::Payload as _, uri::cookie_target};

type Store = Arc<Mutex<Vec<Entry>>>;
type Outcome = (i32, Option<GuestArray>);

struct Entry {
    origin: Option<String>,
    indexed_domain: Option<String>,
    cookie: OwnedRooted<StructRef>,
}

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
    if matches!(op, PREPARE | POLICY_MATCH | SELECT) {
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
            SELECT => {
                let objects = template.context("missing cookie selection list")?;
                let text = witness.context("missing cookie output string witness")?;
                select(&mut caller, &target, &objects, &text).map(|array| (0, Some(array)))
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
    let mut store = store.lock().expect("HTTP cookie store");
    let result = match op {
        ADD | REMOVE => {
            let object = object.context("missing stored cookie")?;
            let cookie = read_cookie(&mut caller, &object)?;
            let mut removed = false;
            for index in (0..store.len()).rev() {
                let existing = store[index].cookie.to_rooted(&mut caller);
                if cookie.same_key(&read_cookie(&mut caller, &existing)?) {
                    store.remove(index);
                    removed = true;
                }
            }
            let added = op == ADD && cookie.max_age != 0;
            if added {
                store.push(Entry {
                    origin: target.map(|target| target.origin),
                    indexed_domain: cookie.domain,
                    cookie: object.to_owned_rooted(&mut caller)?,
                });
            }
            (i32::from(added || removed), None)
        }
        CLEAR => {
            let removed = !store.is_empty();
            store.clear();
            (i32::from(removed), None)
        }
        MEMBERS => {
            let template = template.context("missing cookie list witness")?;
            let members: Vec<_> = store
                .iter()
                .map(|entry| structure(entry.cookie.to_rooted(&mut caller)))
                .collect();
            (0, Some(array(&mut caller, &template, &members)?))
        }
        GET | GET_ALL | GET_URIS => {
            let template = template.context("missing cookie list witness")?;
            let mut values = Vec::new();
            let mut origins = Vec::new();
            let mut expired = Vec::new();
            for (index, entry) in store.iter().enumerate() {
                if op == GET_URIS {
                    if let Some(origin) = entry.origin.as_deref() {
                        if !origins.contains(&origin) {
                            origins.push(origin);
                        }
                    }
                    continue;
                }
                let object = entry.cookie.to_rooted(&mut caller);
                let cookie = read_cookie(&mut caller, &object)?;
                if let Some(target) = target.as_ref() {
                    let matches = entry
                        .origin
                        .as_ref()
                        .is_some_and(|origin| origin.eq_ignore_ascii_case(&target.origin))
                        || cookie_value::domain_matches(
                            entry.indexed_domain.as_deref(),
                            target.host,
                            cookie.version == 0,
                        );
                    if !matches {
                        continue;
                    }
                }
                if cookie.expired() {
                    expired.push(index);
                    continue;
                }
                if target.as_ref().is_some_and(|target| !target.secure())
                    && cookie.flags & SECURE != 0
                {
                    continue;
                }
                values.push(structure(object));
            }
            if op == GET_URIS {
                let uri = witness.context("missing cookie URI template")?;
                let text = string_field(&mut caller, &uri, 0)?
                    .context("missing cookie URI string template")?;
                let chars = array_field(&mut caller, &text, 0)?;
                for origin in origins {
                    let text = new_string(&mut caller, &text, &chars, origin)?;
                    values.push(structure(struct_like(
                        &mut caller,
                        &uri,
                        &[structure(text), Val::AnyRef(None)],
                    )?));
                }
            }
            let removed = !expired.is_empty();
            for index in expired.into_iter().rev() {
                store.remove(index);
            }
            (
                i32::from(removed),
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
        .any(|value| value.parse::<i32>() == Ok(port))
}

fn select<T>(
    caller: &mut Caller<'_, T>,
    target: &Target<'_>,
    list: &GuestArray,
    text: &Object,
) -> Result<GuestArray> {
    let elements: Vec<_> = list.elems(&mut *caller)?.collect();
    let mut cookies = Vec::<Cookie>::new();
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
            .as_struct(&*caller)?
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
        cookies.push(cookie);
    }
    cookies.sort_by(|left, right| {
        let length = |cookie: &Cookie| cookie.path.as_deref().unwrap_or("").encode_utf16().count();
        length(right)
            .cmp(&length(left))
            .then_with(|| left.created.cmp(&right.created))
    });
    let chars = array_field(&mut *caller, text, 0)?;
    let mut values = Vec::new();
    if cookies.first().is_some_and(|cookie| cookie.version > 0) {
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
    array(caller, list, &values)
}
