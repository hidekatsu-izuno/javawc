//! HTTP Basic protection spaces for the legacy URLConnection facade.

#[path = "auth/cookies.rs"]
pub(super) mod cookie_drive;

use std::net::IpAddr;

use wasmtime::EqRef;

use super::*;
use crate::runtime_cli::archive::Runtime;

#[derive(Default)]
pub(in crate::runtime_cli::archive) struct Cache(Mutex<Vec<Entry>>);

#[derive(Clone, Eq, PartialEq)]
struct Origin {
    scheme: String,
    host: String,
    port: u16,
}

struct Target {
    origin: Origin,
    directory: String,
}

#[derive(Clone)]
struct Entry {
    origin: Origin,
    directory: String,
    realm: String,
    header: HeaderValue,
}

struct Challenge {
    target: Target,
    realm: String,
    utf8: bool,
}

#[derive(Default)]
pub(super) struct State {
    started: bool,
    done: bool,
    pending: Option<Challenge>,
    credential: Option<Entry>,
    pub(super) attempts: usize,
    pub(super) exhausted: bool,
    pub(super) body: Option<RequestBody>,
}

impl State {
    pub(super) fn save_body(&mut self, body: RequestBody) -> RequestBody {
        if self.started && !self.done {
            self.body = Some(body.clone());
        }
        body
    }

    pub(super) fn apply(&self, address: &str, headers: &mut HeaderMap) {
        if let Some(credential) = &self.credential
            && Target::from_address(address)
                .is_some_and(|target| target.origin == credential.origin)
        {
            headers.insert(header::AUTHORIZATION, credential.header.clone());
        }
    }

    pub(super) fn strip_generated_header(&self, headers: &mut HeaderMap) {
        if let Some(credential) = &self.credential
            && headers.get(header::AUTHORIZATION) == Some(&credential.header)
        {
            headers.remove(header::AUTHORIZATION);
        }
    }

    fn finish(&mut self) {
        self.done = true;
        self.pending = None;
        self.credential = None;
        self.body = None;
    }
}

impl Target {
    fn from_address(address: &str) -> Option<Self> {
        let uri = url_input::transport_uri(address)?;
        let scheme = uri.scheme_str()?;
        let port = uri
            .port_u16()
            .unwrap_or(if scheme == "https" { 443 } else { 80 });
        let origin = Origin {
            scheme: scheme.to_owned(),
            host: uri.host()?.to_ascii_lowercase(),
            port,
        };
        let path = redirect::normalize(uri.path());
        let base = path.rsplit_once('/').map_or("", |(base, _)| base);
        Some(Self {
            origin,
            directory: format!("{base}/"),
        })
    }
}

impl Cache {
    fn preempt(&self, target: &Target) -> Option<Entry> {
        self.0
            .lock()
            .expect("URL authentication cache")
            .iter()
            .rev()
            .filter(|entry| {
                entry.origin == target.origin && target.directory.starts_with(&entry.directory)
            })
            .max_by_key(|entry| entry.directory.len())
            .cloned()
    }

    fn challenge(&self, target: &Target, realm: &str) -> Option<Entry> {
        self.0
            .lock()
            .expect("URL authentication cache")
            .iter()
            .rev()
            .find(|entry| entry.origin == target.origin && entry.realm == realm)
            .cloned()
    }

    fn remove(&self, entry: &Entry) {
        self.0
            .lock()
            .expect("URL authentication cache")
            .retain(|value| {
                value.origin != entry.origin
                    || value.realm != entry.realm
                    || value.header != entry.header
            });
    }

    fn accept(&self, mut entry: Entry, final_path: &str) {
        let mut entries = self.0.lock().expect("URL authentication cache");
        if let Some(previous) = entries.iter().find(|previous| {
            previous.origin == entry.origin
                && previous.realm == entry.realm
                && previous.header == entry.header
        }) {
            entry.directory.clone_from(&previous.directory);
        }
        while !final_path.starts_with(&entry.directory) {
            let length = entry.directory[..entry.directory.len() - 1]
                .rfind('/')
                .map_or(1, |index| index + 1);
            entry.directory.truncate(length);
        }
        entries.retain(|previous| previous.origin != entry.origin || previous.realm != entry.realm);
        entries.push(entry);
    }
}

fn prepare(connection: &mut Connection, cache: &Cache) {
    if !connection.auth.started {
        connection.auth.started = true;
        if connection.response.is_none()
            && !connection
                .request_headers
                .contains_key(header::AUTHORIZATION)
        {
            connection.auth.credential =
                Target::from_address(&connection.address).and_then(|target| cache.preempt(&target));
        }
    }
}

fn step(
    connection: &mut Connection,
    cache: &Cache,
    defer: bool,
) -> Option<(String, Option<IpAddr>)> {
    if connection.auth.done || connection.auth.pending.is_some() {
        return None;
    }
    prepare(connection, cache);
    if connection.framing().is_some() {
        return None;
    }

    // A rejected cached credential can immediately select another one for
    // the realm. Only a fresh password request needs to return to Java.
    loop {
        if defer && connection.response.is_none() {
            return None;
        }
        let response = match connection.response() {
            Ok(response) => response,
            Err(_) => {
                connection.auth.finish();
                return None;
            }
        };
        let status = response.status;
        let challenge = (status == 401)
            .then(|| authentication::basic_origin_challenge(&response.headers))
            .flatten();
        let peer = response.peer;
        let target = Target::from_address(&connection.address)?;
        if status != 401 {
            if let Some(entry) = connection.auth.credential.take()
                && entry.origin == target.origin
            {
                cache.accept(entry, &target.directory);
            }
            connection.auth.finish();
            return None;
        }
        if let Some(entry) = connection.auth.credential.take()
            && entry.origin == target.origin
        {
            cache.remove(&entry);
        }
        let Some((realm, utf8)) = challenge else {
            connection.auth.finish();
            return None;
        };
        let realm = realm.unwrap_or_default();
        if let Some(entry) = cache.challenge(&target, &realm) {
            if !retry(connection, entry) {
                return None;
            }
            continue;
        }
        connection.auth.pending = Some(Challenge {
            target,
            realm: realm.clone(),
            utf8,
        });
        return Some((realm, peer));
    }
}

fn retry(connection: &mut Connection, entry: Entry) -> bool {
    if let Some(Ok(previous)) = &connection.response {
        previous.body.close();
    }
    connection.connected = false;
    connection.auth.attempts += 1;
    if connection.auth.attempts >= connection.redirect_limit {
        connection.auth.finish();
        // The final challenge is still visible through getResponseCode()
        // and the header accessors. Only reading the body reports exhaustion.
        connection.auth.exhausted = true;
        return false;
    }
    connection.response = None;
    connection.auth.credential = Some(entry);
    true
}

fn selected_cache<T: 'static>(
    caller: &mut Caller<'_, T>,
    cache: Option<Rooted<ExternRef>>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<Arc<Cache>> {
    if let Some(cache) = cache {
        cache
            .data(&*caller)?
            .and_then(|value| value.downcast_ref::<Arc<Cache>>())
            .cloned()
            .context("invalid URL authentication cache")
    } else {
        Ok(Arc::clone(&runtime(caller.data_mut()).url_auth_cache))
    }
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::NewHttpUrlAuthCache.name(),
        |mut caller: Caller<'_, T>| ExternRef::new(&mut caller, Arc::new(Cache::default())),
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::PrepareHttpUrlAuth.name(),
        move |mut caller: Caller<'_, T>,
              reference: Rooted<ExternRef>,
              cache: Option<Rooted<ExternRef>>| {
            let cache = selected_cache(&mut caller, cache, runtime)?;
            let mut connection = connection(&caller, &reference)?
                .lock()
                .expect("HTTP URL connection");
            if connection.do_output && connection.framing().is_some() {
                prepare(&mut connection, &cache);
            }
            Ok(())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::HttpUrlAuthChallenge.name(),
        move |mut caller: Caller<'_, T>,
              reference: Rooted<ExternRef>,
              cache: Option<Rooted<ExternRef>>,
              chars: GuestArray,
              bytes: GuestArray| {
            let cache = selected_cache(&mut caller, cache, runtime)?;
            let pending = step(
                &mut connection(&caller, &reference)?
                    .lock()
                    .expect("HTTP URL connection"),
                &cache,
                false,
            );
            let Some((realm, address)) = pending else {
                return Ok((0, None, None));
            };
            let realm = char_array(&mut caller, &chars, realm.encode_utf16())?;
            let address = address
                .map(|address| match address {
                    IpAddr::V4(address) => bytes_array(&mut caller, &bytes, &address.octets()),
                    IpAddr::V6(address) => bytes_array(&mut caller, &bytes, &address.octets()),
                })
                .transpose()?;
            Ok((1, Some(realm), address))
        },
    )?;
    for (import, streaming) in [
        (Import::HttpUrlAuthWithCookies, false),
        (Import::HttpUrlAuthWithCookieStreaming, true),
    ] {
        linker.func_wrap(
            abi::MODULE,
            import.name(),
            move |mut caller: Caller<'_, T>,
                  reference: Rooted<ExternRef>,
                  cache: Option<Rooted<ExternRef>>,
                  handler: Option<Rooted<EqRef>>,
                  chars: GuestArray,
                  bytes: GuestArray,
                  objects: GuestArray,
                  string: Rooted<StructRef>,
                  list: Rooted<StructRef>| {
                let cache = selected_cache(&mut caller, cache, runtime)?;
                let (release, request_names, use_cookies) = {
                    let mut state = connection(&caller, &reference)?
                        .lock()
                        .expect("HTTP URL connection");
                    if state.receiving {
                        return Ok((0, None, None, None));
                    }
                    prepare(&mut state, &cache);
                    (
                        state.release,
                        Arc::new(state.request_header_names.clone()),
                        (streaming || state.framing().is_none()) && state.response.is_none(),
                    )
                };
                let pending = if let Some(handler) = handler.filter(|_| use_cookies) {
                    let witnesses = cookies::LegacyWitnesses {
                        chars: &chars,
                        objects: &objects,
                        string: &string,
                        list: &list,
                    };
                    let source = cookies::register_legacy(
                        &mut caller,
                        handler,
                        witnesses,
                        release,
                        request_names,
                        runtime,
                    )?;
                    match cookie_drive::drive(&mut caller, &reference, &cache, &source, runtime)? {
                        cookie_drive::Result::Failure(failure) => {
                            return Ok((0, None, None, Some(failure.to_eqref())));
                        }
                        cookie_drive::Result::Challenge(pending) => pending,
                    }
                } else {
                    step(
                        &mut connection(&caller, &reference)?
                            .lock()
                            .expect("HTTP URL connection"),
                        &cache,
                        false,
                    )
                };
                let Some((realm, address)) = pending else {
                    return Ok((0, None, None, None));
                };
                let realm = char_array(&mut caller, &chars, realm.encode_utf16())?;
                let address = address
                    .map(|address| match address {
                        IpAddr::V4(address) => bytes_array(&mut caller, &bytes, &address.octets()),
                        IpAddr::V6(address) => bytes_array(&mut caller, &bytes, &address.octets()),
                    })
                    .transpose()?;
                Ok((1, Some(realm), address, None))
            },
        )?;
    }
    linker.func_wrap(
        abi::MODULE,
        Import::HttpUrlAuthRetry.name(),
        |mut caller: Caller<'_, T>,
         reference: Rooted<ExternRef>,
         password: Option<Rooted<EqRef>>| {
            let password = password
                .map(|value| authentication::Password::decode(&mut caller, value))
                .transpose()?;
            let mut connection = connection(&caller, &reference)?
                .lock()
                .expect("HTTP URL connection");
            let Some(challenge) = connection.auth.pending.take() else {
                return Ok(0);
            };
            let Some(password) = password else {
                connection.auth.finish();
                return Ok(0);
            };
            if !Target::from_address(&connection.address)
                .is_some_and(|target| target.origin == challenge.target.origin)
            {
                connection.auth.finish();
                return Ok(0);
            }
            let header = password.header(challenge.utf8 && connection.release >= 14)?;
            let retry = retry(
                &mut connection,
                Entry {
                    origin: challenge.target.origin,
                    directory: challenge.target.directory,
                    realm: challenge.realm,
                    header,
                },
            );
            Ok(i32::from(retry))
        },
    )?;
    Ok(())
}
