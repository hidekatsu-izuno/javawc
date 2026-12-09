//! Embedded Wasmtime execution for Servlet deployments compiled from classfiles.

mod asynchronous;
mod context_resources;
mod dispatch;
mod error;
mod multipart;
mod parameters;
mod response_output;
mod session_urls;
mod sessions;
mod static_files;
mod trailers;
mod upgrade;

use anyhow::{Context, Result};
use http_body_util::{BodyExt, Full};
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Body, Bytes},
    header::{self, HeaderMap, HeaderName, HeaderValue},
    http::uri::Authority,
};
use javawc::wasm::archive_runtime::{self as abi, Import, ServletMappings};
use std::path::PathBuf;
use tokio::sync::oneshot;
use wasmtime::{Caller, Linker, Module, Store, TypedFunc};
use wasmtime_wasi::{FsPerms, WasiCtx};
use wasmtime_wasi_http::{Error, WasiBody};

use self::dispatch::{Dispatch, RequestPath, Routing};
use self::response_output::{COPY_SIZE, Delivery, flush_pending};
use super::{
    archive::{
        self,
        http::{GuestArray, char_array, string},
        stages::{self, IoEvents},
    },
    http_io::{BodyFrames, GuestBytes, bytes_array},
    servlet_host::empty_response,
    servlet_path::RoutePath,
};
pub(super) use asynchronous::Pending;
pub(super) use upgrade::Handshake;

pub(super) enum Work {
    Async(Pending),
    Upgrade(Handshake),
}

pub(super) fn routes(bytes: &[u8]) -> Option<&[u8]> {
    section(bytes, abi::SERVLET_SECTION)
}

fn section<'a>(bytes: &'a [u8], name: &str) -> Option<&'a [u8]> {
    use wasmparser::{Parser, Payload};
    if !Parser::is_core_wasm(bytes) {
        return None;
    }
    Parser::new(0)
        .parse_all(bytes)
        .map_while(Result::ok)
        .find_map(|section| match section {
            Payload::CustomSection(section) if section.name() == name => Some(section.data()),
            _ => None,
        })
}

pub(super) struct Deployment {
    store: Store<Host>,
    handle: TypedFunc<(i32, i64), ()>,
    stop: TypedFunc<(), ()>,
    expire_session: Option<sessions::Expire>,
    future_tick: Option<TypedFunc<(), ()>>,
    token: i64,
    asynchronous: Option<asynchronous::Exports>,
    stream_callbacks: asynchronous::StreamCallbacks,
    upgrade: Option<upgrade::Exports>,
}

struct Host {
    archive: archive::Runtime,
    exchange: Option<Exchange>,
    sessions: sessions::Sessions,
    routing: Routing,
    resources: context_resources::Catalogue,
}

impl Deployment {
    pub(super) fn instantiate(
        bytes: &[u8],
        metadata: &[u8],
        environment: &[(String, String)],
        directories: &[(PathBuf, String)],
    ) -> Result<Self> {
        let mappings =
            ServletMappings::decode(metadata).context("reading binary Servlet mappings")?;
        let sessions = sessions::Sessions::new(&mappings.sessions)?;
        let web = section(bytes, abi::web::SECTION)
            .map(|metadata| abi::web::Resources::decode(metadata, bytes))
            .or_else(|| {
                section(bytes, abi::web::LEGACY_SECTION).map(abi::web::Resources::decode_legacy)
            })
            .transpose()
            .context("reading embedded Servlet resources")?;
        let resources = web
            .as_ref()
            .map(context_resources::Catalogue::new)
            .transpose()?
            .unwrap_or_default();
        let routing = Routing::new(mappings, web)?;
        let engine = super::archive_engine(
            javawc::wasm::uses_thread_scheduler(bytes),
            archive::stack_trace::section(bytes).is_some(),
        )?;
        let module = Module::new(&engine, bytes)?;
        let mut linker = Linker::new(&engine);
        archive::link(&mut linker, |host: &mut Host| &mut host.archive, None)?;
        link(&mut linker)?;
        dispatch::link(&mut linker)?;
        asynchronous::link(&mut linker)?;
        error::link(&mut linker)?;
        sessions::link(&mut linker)?;
        static_files::link(&mut linker)?;
        context_resources::link(&mut linker)?;
        response_output::link(&mut linker)?;
        upgrade::link(&mut linker)?;
        let mut wasi = WasiCtx::builder();
        for (host, guest) in directories {
            wasi.preopened_dir(host, guest, FsPerms::ReadWrite)
                .map_err(|error| {
                    error.context(format!("preopening {} for {guest}", host.display()))
                })?;
        }
        let mounts = super::unix_filesystem::mounts(&mut wasi.build_p1())?;
        let mut store = Store::new(
            &engine,
            Host {
                archive: archive::Runtime::new(&[], environment, mounts),
                exchange: None,
                sessions,
                routing,
                resources,
            },
        );
        store
            .data_mut()
            .archive
            .register_trace_map(&module, bytes)?;
        let instance = linker.instantiate(&mut store, &module)?;
        let asynchronous = asynchronous::Exports::from_instance(&mut store, &instance)?;
        let stream_callbacks = asynchronous::StreamCallbacks::from_instance(&mut store, &instance)?;
        let upgrade = upgrade::Exports::from_instance(&mut store, &instance)?;
        let start = instance.get_typed_func::<(), ()>(&mut store, abi::SERVLET_START)?;
        let handle = instance.get_typed_func(&mut store, abi::SERVLET_HANDLE)?;
        let stop = instance.get_typed_func(&mut store, abi::SERVLET_STOP)?;
        let expire_session = instance
            .get_func(&mut store, abi::SERVLET_EXPIRE_SESSION)
            .map(|function| function.typed(&store))
            .transpose()?;
        let future_tick = instance
            .get_func(&mut store, abi::FUTURE_TICK)
            .map(|function| function.typed(&store))
            .transpose()?;
        if let Err(error) = start.call(&mut store, ()) {
            sessions::discard_exception(&mut store, &error);
            if let Err(cleanup) = stop.call(&mut store, ()) {
                eprintln!("error cleaning up binary Servlet deployment: {cleanup:#}");
            }
            return Err(error.context("starting binary Servlet deployment").into());
        }
        Ok(Self {
            store,
            handle,
            stop,
            expire_session,
            future_tick,
            token: 0,
            asynchronous,
            stream_callbacks,
            upgrade,
        })
    }

    pub(super) fn handle<B>(
        &mut self,
        request: Request<B>,
        reply: oneshot::Sender<Response<WasiBody>>,
    ) -> Option<Work>
    where
        B: Body<Data = Bytes> + Send + 'static,
        B::Error: Into<Error>,
    {
        let mut reply = Some(reply);
        match self.dispatch(request, &mut reply) {
            Ok(pending) => pending,
            Err(status) => {
                if let Some(reply) = reply {
                    let _ = reply.send(empty_response(status));
                }
                None
            }
        }
    }

    fn dispatch<B>(
        &mut self,
        mut request: Request<B>,
        reply: &mut Option<oneshot::Sender<Response<WasiBody>>>,
    ) -> std::result::Result<Option<Work>, StatusCode>
    where
        B: Body<Data = Bytes> + Send + 'static,
        B::Error: Into<Error>,
    {
        let path = match RoutePath::from_target(request.uri().path_and_query()) {
            RoutePath::Invalid => return Err(StatusCode::BAD_REQUEST),
            RoutePath::RequestPath => request.uri().path().to_owned(),
            RoutePath::Normalized(path) => path,
        };
        let routing = &self.store.data().routing;
        let (servlet, pattern, mapped) = match routing.select(&path, false) {
            Some(route) => route,
            None if routing.error_page(404).is_some() => {
                (-1, "/", std::borrow::Cow::Borrowed(path.as_str()))
            }
            None => return Err(StatusCode::NOT_FOUND),
        };
        let name = if servlet < 0 {
            "default"
        } else {
            routing.name(servlet)
        };
        let filters = if servlet >= 0 {
            routing.filters(servlet, Some(&mapped), abi::DISPATCH_REQUEST)
        } else {
            Vec::new()
        };
        let view = RequestPath::new(
            request.uri().path(),
            request.uri().query(),
            &mapped,
            pattern,
            name,
        );
        let default_encoding = routing.request_encoding().map(str::to_owned);
        let multipart = routing.multipart_config(servlet).cloned();
        let async_allowed =
            self.asynchronous.is_some() && routing.async_supported(servlet, &filters);
        if let Err(error) = self.expire_sessions() {
            eprintln!("error expiring binary Servlet sessions: {error:#}");
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
        let Some(token) = self.token.checked_add(1) else {
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        };
        self.token = token;
        let session = self
            .store
            .data_mut()
            .sessions
            .begin(request.headers(), request.uri().path());
        let upgrade = upgrade::offered(&mut request);
        let delivery = Delivery::Pending(reply.take().expect("request response sender"));
        let mut exchange = Exchange::new(
            token,
            request,
            view,
            filters,
            session,
            delivery,
            default_encoding,
        );
        exchange.multipart.config = multipart;
        exchange.upgrade = upgrade;
        exchange.async_allowed = async_allowed;
        exchange.can_start_async = true;
        if servlet < 0 {
            let missing = error::missing_resource(&exchange.view.uri);
            exchange.send_error(404, Some(missing));
        }
        self.store.data_mut().exchange = Some(exchange);
        let result = self.handle.call(&mut self.store, (servlet, token));
        let mut exchange = self
            .store
            .data_mut()
            .exchange
            .take()
            .expect("active Servlet exchange");
        if result.is_ok() && exchange.async_cycle.is_some() {
            exchange.arm_async_timeout();
            return Ok(Some(Work::Async(self.park(exchange))));
        }
        self.store.data_mut().sessions.finish(&exchange.session);
        if let Err(error) = &result {
            sessions::discard_exception(&mut self.store, error);
            eprintln!("error calling binary Servlet deployment: {error:#}");
        }
        Ok(upgrade::finish_http(exchange, result.is_ok()).map(Work::Upgrade))
    }

    fn active_exchange(&mut self) -> &mut Exchange {
        self.store
            .data_mut()
            .exchange
            .as_mut()
            .expect("active Servlet exchange")
    }

    pub(super) fn stop(&mut self) -> Result<()> {
        self.stop
            .call(&mut self.store, ())
            .map_err(|error| error.context("stopping binary Servlet deployment").into())
    }

    pub(super) fn expire_sessions(&mut self) -> Result<()> {
        if let Some(tick) = &self.future_tick {
            tick.call(&mut self.store, ())?;
        }
        sessions::expire(&mut self.store, self.expire_session.as_ref(), false).map_err(Into::into)
    }
}

struct Exchange {
    token: i64,
    session: sessions::RequestSession,
    filters: Vec<i32>,
    dispatches: Vec<Dispatch>,
    method: Method,
    view: RequestPath,
    authority: Option<Authority>,
    request_headers: HeaderMap,
    request_body: RequestBody,
    parameters_state: parameters::RequestParameters,
    multipart: multipart::Multipart,
    status: StatusCode,
    headers: HeaderMap,
    body: Vec<u8>,
    body_sent: usize,
    delivery: Delivery,
    encoding: Encoding,
    output: response_output::Mode,
    write_listener: Option<response_output::WriteRegistration>,
    buffer_size: usize,
    committed: bool,
    closed: bool,
    pending_error: Option<error::Report>,
    active_error: Option<error::Dispatch>,
    async_allowed: bool,
    can_start_async: bool,
    async_generation: i64,
    async_cycle: Option<asynchronous::Cycle>,
    async_dispatch_cycle: Option<asynchronous::Cycle>,
    async_original: Option<RequestPath>,
    upgrade: upgrade::State,
}

enum RedirectBody {
    Keep,
    Empty,
    Message,
}

impl Exchange {
    fn new<B>(
        token: i64,
        request: Request<B>,
        view: RequestPath,
        filters: Vec<i32>,
        session: sessions::RequestSession,
        delivery: Delivery,
        default_encoding: Option<String>,
    ) -> Self
    where
        B: Body<Data = Bytes> + Send + 'static,
        B::Error: Into<Error>,
    {
        let (request, body) = request.into_parts();
        let trailers_possible = trailers::request_can_have_trailers(&request);
        let parameters_state = parameters::RequestParameters::new(
            parameters::request_encoding(&request.headers),
            default_encoding,
        );
        let authority = request.uri.authority().cloned().or_else(|| {
            request
                .headers
                .get(header::HOST)?
                .to_str()
                .ok()?
                .parse()
                .ok()
        });
        Self {
            token,
            session,
            filters,
            dispatches: Vec::new(),
            method: request.method,
            view,
            authority,
            request_headers: request.headers,
            request_body: RequestBody {
                frames: BodyFrames::new(body.map_err(Into::into).boxed_unsync()),
                trailers_possible,
                closed: false,
                listener: None,
            },
            parameters_state,
            multipart: multipart::Multipart::default(),
            status: StatusCode::OK,
            headers: HeaderMap::new(),
            body: Vec::new(),
            body_sent: 0,
            delivery,
            encoding: Encoding::Latin1,
            output: response_output::Mode::Unselected,
            write_listener: None,
            buffer_size: response_output::DEFAULT_BUFFER_SIZE,
            committed: false,
            closed: false,
            pending_error: None,
            active_error: None,
            async_allowed: false,
            can_start_async: false,
            async_generation: 0,
            async_cycle: None,
            async_dispatch_cycle: None,
            async_original: None,
            upgrade: upgrade::State::Unavailable,
        }
    }

    fn text(&self, kind: i32, name: Option<&str>) -> Option<Vec<u16>> {
        if matches!(
            kind,
            abi::SERVLET_HEADER_VALUE | abi::SERVLET_REQUEST_CONTENT_TYPE
        ) {
            let header = if kind == abi::SERVLET_REQUEST_CONTENT_TYPE {
                self.request_headers.get(header::CONTENT_TYPE)?
            } else {
                self.request_headers.get(name?)?
            };
            return Some(
                header
                    .as_bytes()
                    .iter()
                    .map(|&byte| u16::from(byte))
                    .collect(),
            );
        }
        if kind == abi::SERVLET_PARAMETER {
            let name = name?;
            return self
                .parameters()
                .flat_map(|query| query.split('&'))
                .map(|entry| entry.split_once('=').unwrap_or((entry, "")))
                .find(|(key, _)| parameters::decode_query(key).as_deref() == Some(name))
                .and_then(|(_, value)| parameters::decode_query(value))
                .map(|part| part.encode_utf16().collect());
        }
        let text = match kind {
            abi::SERVLET_METHOD => self.dispatch_method().as_str(),
            abi::SERVLET_URI => &self.view.uri,
            abi::SERVLET_QUERY => self.view.query.as_deref()?,
            abi::SERVLET_PATH => &self.view.servlet_path,
            abi::SERVLET_PATH_INFO => self.view.path_info.as_deref()?,
            abi::SERVLET_CONTEXT => "",
            abi::SERVLET_DISPATCH_ATTRIBUTE | abi::SERVLET_LEGACY_DISPATCH_ATTRIBUTE => {
                self.dispatch_attribute(name?, kind == abi::SERVLET_LEGACY_DISPATCH_ATTRIBUTE)?
            }
            abi::SERVLET_MAPPING_PATTERN..=abi::SERVLET_MAPPING_KIND => {
                self.mapping_text(kind, name?)?
            }
            abi::SERVLET_ERROR_ATTRIBUTE => self.error_text(name?)?,
            abi::SERVLET_RESPONSE_ENCODING => self.encoding.name(),
            abi::SERVLET_REQUEST_ENCODING => self.parameters_state.encoding()?,
            abi::SERVLET_CONTENT_TYPE => self.headers.get(header::CONTENT_TYPE)?.to_str().ok()?,
            _ => return None,
        };
        Some(text.encode_utf16().collect())
    }

    fn buffered_response(&mut self) -> Response<WasiBody> {
        let head = self.method == Method::HEAD;
        if !head && let Some(length) = self.content_length() {
            if self.body.len() < length {
                self.headers.remove(header::CONTENT_LENGTH);
            } else {
                self.body.truncate(length);
            }
        }
        let size = self.body.len();
        let data = if self.sends_body() {
            Bytes::from(std::mem::take(&mut self.body))
        } else {
            Bytes::new()
        };
        let body = Full::new(data)
            .map_err(|never| match never {})
            .boxed_unsync();
        let mut response = self.response_with_body(body);
        if head && self.status_allows_body() {
            response
                .headers_mut()
                .entry(header::CONTENT_LENGTH)
                .or_insert_with(|| HeaderValue::from(size));
        }
        response
    }

    fn response_with_body(&mut self, body: WasiBody) -> Response<WasiBody> {
        let mut response = Response::new(body);
        *response.status_mut() = self.status;
        *response.headers_mut() = self.headers.clone();
        self.add_session_cookie(&mut response);
        response
    }

    fn add_session_cookie(&mut self, response: &mut Response<WasiBody>) {
        if let Some(cookie) = self.session.cookie.take() {
            response.headers_mut().append(header::SET_COOKIE, cookie);
        }
    }

    fn sends_body(&self) -> bool {
        self.method != Method::HEAD && self.status_allows_body()
    }

    fn status_allows_body(&self) -> bool {
        !self.status.is_informational()
            && !matches!(
                self.status,
                StatusCode::NO_CONTENT | StatusCode::RESET_CONTENT | StatusCode::NOT_MODIFIED
            )
    }

    fn status(&mut self, status: i32) -> i32 {
        if status == 0 {
            return i32::from(self.status.as_u16());
        }
        let Some(status) = u16::try_from(status)
            .ok()
            .and_then(|code| StatusCode::from_u16(code).ok())
        else {
            return 0;
        };
        if !self.is_committed() && !self.including() {
            self.status = status;
        }
        1
    }

    fn header(&mut self, name: &str, value: &str, mode: i32) -> bool {
        if self.is_committed() || self.including() {
            return true;
        }
        let (name, value) = match mode {
            2 => (header::CONTENT_TYPE, name),
            3 => {
                if self.output != response_output::Mode::Writer
                    && let Some(encoding) = Encoding::lookup(name)
                {
                    self.encoding = encoding;
                }
                return true;
            }
            0 | 1 => {
                let Ok(name) = name.parse::<HeaderName>() else {
                    return false;
                };
                (name, value)
            }
            _ => return false,
        };
        let output_type;
        let value = if name == header::CONTENT_TYPE {
            if self.output == response_output::Mode::Writer {
                output_type = content_type_with_encoding(value, self.encoding);
                output_type.as_str()
            } else {
                if let Some(encoding) = charset(value).and_then(Encoding::lookup) {
                    self.encoding = encoding;
                }
                value
            }
        } else {
            value
        };
        let Ok(value) = HeaderValue::from_str(value) else {
            return false;
        };
        if mode == 1 {
            self.headers.append(name, value);
        } else {
            self.headers.insert(name, value);
        }
        true
    }

    fn redirect(&mut self, location: Option<&str>, status: i32, body: RedirectBody) -> i32 {
        if self.including() {
            return 1;
        }
        if self.is_committed() {
            return 0;
        }
        let Some(location) = location.filter(|location| session_urls::valid_reference(location))
        else {
            return abi::SERVLET_REDIRECT_BAD_INPUT;
        };
        let Ok(location_header) = HeaderValue::from_str(location) else {
            return abi::SERVLET_REDIRECT_BAD_INPUT;
        };
        if status < 100 || self.status(status) == 0 {
            return abi::SERVLET_REDIRECT_BAD_INPUT;
        }
        if !matches!(body, RedirectBody::Keep) {
            self.body.clear();
            self.headers.remove(header::CONTENT_LENGTH);
        }
        if matches!(body, RedirectBody::Message) {
            self.body.extend_from_slice(b"Redirecting to ");
            self.body.extend_from_slice(location.as_bytes());
            self.headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/plain; charset=UTF-8"),
            );
        }
        self.headers.insert(header::LOCATION, location_header);
        self.committed = true;
        self.closed = true;
        1
    }

    fn write(&mut self, text: &str, mode: i32) -> bool {
        if mode != -3 && self.pending_error.is_some() {
            return true;
        }
        match mode {
            -3 => {
                if self.output == response_output::Mode::Stream {
                    return false;
                }
                if self.output == response_output::Mode::Writer {
                    return true;
                }
                self.output = response_output::Mode::Writer;
                if let Some(content_type) = self
                    .headers
                    .get(header::CONTENT_TYPE)
                    .and_then(|value| value.to_str().ok())
                    && let Ok(value) = HeaderValue::from_str(&content_type_with_encoding(
                        content_type,
                        self.encoding,
                    ))
                {
                    self.headers.insert(header::CONTENT_TYPE, value);
                }
            }
            -2 => {
                self.closed = true;
                self.committed = true;
            }
            -1 => return self.commit_buffer(),
            0 | 1 if !self.closed => {
                return match self.encoding {
                    Encoding::Utf8 => self.write_bytes(text.as_bytes()),
                    Encoding::Latin1 | Encoding::Ascii => {
                        let max = if matches!(self.encoding, Encoding::Latin1) {
                            255
                        } else {
                            127
                        };
                        let bytes: Vec<_> = text
                            .chars()
                            .map(|ch| if u32::from(ch) <= max { ch as u8 } else { b'?' })
                            .collect();
                        self.write_bytes(&bytes)
                    }
                };
            }
            0 | 1 => {}
            _ => return false,
        }
        true
    }
}

struct RequestBody {
    frames: BodyFrames,
    trailers_possible: bool,
    closed: bool,
    listener: Option<asynchronous::ReadRegistration>,
}

impl RequestBody {
    fn trailers_ready(&self) -> bool {
        !self.trailers_possible || self.frames.completed()
    }

    async fn read(&mut self, count: usize) -> Result<Bytes, Error> {
        if self.closed {
            return Err(Error::ConnectionTerminated);
        }
        let result = self.frames.read(count).await;
        if result.is_err() {
            self.closed = true;
        }
        result
    }

    fn state(&mut self, operation: i32) -> i32 {
        match operation {
            abi::SERVLET_BODY_AVAILABLE => self.frames.available().min(i32::MAX as usize) as i32,
            abi::SERVLET_BODY_FINISHED => i32::from(self.frames.at_end()),
            abi::SERVLET_BODY_READY => i32::from(self.is_ready()),
            abi::SERVLET_BODY_BLOCKING => i32::from(self.listener.is_none()),
            abi::SERVLET_BODY_TRAILERS_READY => i32::from(self.trailers_ready()),
            abi::SERVLET_BODY_CLOSE => {
                self.frames.discard();
                self.closed = true;
                0
            }
            _ => 0,
        }
    }
}

fn link(linker: &mut Linker<Host>) -> wasmtime::Result<()> {
    parameters::link(linker)?;
    multipart::link(linker)?;
    trailers::link(linker)?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletText.name(),
        |mut caller: Caller<'_, Host>,
         token: i64,
         kind: i32,
         name: Option<GuestArray>,
         template: GuestArray| {
            let name = name.map(|name| string(&mut caller, &name)).transpose()?;
            let value = active(&mut caller, token)
                .and_then(|exchange| exchange.text(kind, name.as_deref()));
            value
                .map(|units| char_array(&mut caller, &template, units))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletMethod.name(),
        |mut caller: Caller<'_, Host>, token: i64| {
            active(&mut caller, token).map_or(
                abi::SERVLET_REQUEST_OTHER,
                |exchange| match *exchange.dispatch_method() {
                    Method::GET => abi::SERVLET_REQUEST_GET,
                    Method::HEAD => abi::SERVLET_REQUEST_HEAD,
                    Method::POST => abi::SERVLET_REQUEST_POST,
                    Method::PUT => abi::SERVLET_REQUEST_PUT,
                    Method::DELETE => abi::SERVLET_REQUEST_DELETE,
                    _ => abi::SERVLET_REQUEST_OTHER,
                },
            )
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletStatus.name(),
        |mut caller: Caller<'_, Host>, token: i64, status: i32| {
            active(&mut caller, token).map_or(0, |exchange| exchange.status(status))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletIsCommitted.name(),
        |mut caller: Caller<'_, Host>, token: i64| {
            i32::from(active(&mut caller, token).is_some_and(|exchange| exchange.is_committed()))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletHeader.name(),
        |mut caller: Caller<'_, Host>,
         token: i64,
         name: GuestArray,
         value: GuestArray,
         mode: i32|
         -> wasmtime::Result<i32> {
            let name = string(&mut caller, &name)?;
            let value = string(&mut caller, &value)?;
            Ok(i32::from(active(&mut caller, token).is_some_and(
                |exchange| exchange.header(&name, &value, mode),
            )))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletRedirect.name(),
        |mut caller: Caller<'_, Host>,
         token: i64,
         location: Option<GuestArray>,
         status: i32,
         clear: i32|
         -> wasmtime::Result<i32> {
            let location = location
                .map(|value| string(&mut caller, &value))
                .transpose()?;
            let result = active(&mut caller, token).map_or(0, |exchange| {
                let body = if clear != 0 {
                    RedirectBody::Message
                } else {
                    RedirectBody::Keep
                };
                exchange.redirect(location.as_deref(), status, body)
            });
            if result == 1 {
                flush_pending(&mut caller, token)?;
            }
            Ok(result)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletWrite.name(),
        |mut caller: Caller<'_, Host>,
         token: i64,
         text: Option<GuestArray>,
         mode: i32|
         -> wasmtime::Result<i32> {
            if mode == -1
                && let Some(exchange) = active(&mut caller, token)
                && exchange.write_listener.is_some()
            {
                let status = exchange.write_status();
                if status != 1 {
                    return Ok(status);
                }
            }
            let text = text
                .map(|text| string(&mut caller, &text))
                .transpose()?
                .unwrap_or_default();
            write_text(&mut caller, token, &text, mode).map(i32::from)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletWriteChars.name(),
        |mut caller: Caller<'_, Host>, token: i64, text: GuestArray, offset: i32, length: i32| {
            let units = archive::char_range(&mut caller, &text, offset, length)?;
            write_text(&mut caller, token, &String::from_utf16_lossy(&units), 0).map(i32::from)
        },
    )?;
    linker.func_wrap(abi::MODULE, Import::ServletReadBody.name(), read_body)?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletReadAll.name(),
        |mut caller: Caller<'_, Host>,
         token: i64,
         limit: i32,
         template: GuestArray|
         -> wasmtime::Result<Option<GuestArray>> {
            let data = read_all(&mut caller, token, limit)?;
            data.map(|data| bytes_array(&mut caller, &template, &data))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletBodyState.name(),
        |mut caller: Caller<'_, Host>, token: i64, operation: i32| {
            active(&mut caller, token).map_or(0, |exchange| {
                if operation == abi::SERVLET_BODY_SELECT {
                    if exchange.multipart.reading() {
                        abi::servlet_parameters::REENTRANT
                    } else {
                        exchange.parameters_state.select_input()
                    }
                } else {
                    exchange.request_body.state(operation)
                }
            })
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletFilterAt.name(),
        |mut caller: Caller<'_, Host>, token: i64, index: i32| {
            active(&mut caller, token).map_or(abi::SERVLET_FILTER_INACTIVE, |exchange| {
                exchange
                    .filters
                    .get(index as usize)
                    .copied()
                    .unwrap_or(abi::SERVLET_FILTER_END)
            })
        },
    )?;
    Ok(())
}

fn write_text(
    caller: &mut Caller<'_, Host>,
    token: i64,
    mut text: &str,
    mode: i32,
) -> wasmtime::Result<bool> {
    if mode < 0 {
        let accepted = active(caller, token).is_some_and(|exchange| exchange.write(text, mode));
        return Ok(accepted && (mode == -3 || flush_pending(caller, token)?));
    }
    while !text.is_empty() {
        let (chunk, rest) = text.split_at(text.floor_char_boundary(COPY_SIZE));
        let accepted = active(caller, token).is_some_and(|exchange| exchange.write(chunk, mode));
        if !accepted || !flush_pending(caller, token)? {
            return Ok(false);
        }
        text = rest;
    }
    if mode == 1 {
        let newline = if cfg!(windows) { "\r\n" } else { "\n" };
        let accepted = active(caller, token).is_some_and(|exchange| exchange.write(newline, 0));
        return Ok(accepted && flush_pending(caller, token)?);
    }
    Ok(true)
}

fn read_body(
    mut caller: Caller<'_, Host>,
    token: i64,
    output: Option<GuestArray>,
    offset: i32,
    length: i32,
    fill: i32,
) -> wasmtime::Result<i32> {
    let output = output
        .as_ref()
        .map(|output| GuestBytes::new(&caller, output, offset, length))
        .transpose()?;
    if output.is_none() {
        wasmtime::ensure!(
            offset == 0 && length == 1,
            "single-byte read requires length one"
        );
    }
    let length = length as usize;
    let mut count = 0;
    while count < length {
        let bytes = match read_chunk(&mut caller, token, length - count)? {
            Ok(bytes) => bytes,
            Err(status) => return Ok(status),
        };
        if bytes.is_empty() {
            return Ok(if count == 0 && fill == 0 {
                -1
            } else {
                count as i32
            });
        }
        let Some(output) = &output else {
            return Ok(i32::from(bytes[0]));
        };
        output.copy_from(&mut caller, count, &bytes)?;
        count += bytes.len();
        if fill == 0 {
            break;
        }
    }
    Ok(count as i32)
}

fn read_all(
    caller: &mut Caller<'_, Host>,
    token: i64,
    limit: i32,
) -> wasmtime::Result<Option<Vec<u8>>> {
    if active(caller, token).is_none() {
        return Ok(None);
    }
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    let mut data = Vec::new();
    while data.len() < limit {
        let Ok(bytes) = read_chunk(caller, token, limit - data.len())? else {
            return Ok(None);
        };
        if bytes.is_empty() {
            break;
        }
        if bytes.len() > i32::MAX as usize - data.len() || data.try_reserve(bytes.len()).is_err() {
            return Ok(None);
        }
        data.extend_from_slice(&bytes);
    }
    Ok(Some(data))
}

fn read_chunk(
    caller: &mut Caller<'_, Host>,
    token: i64,
    length: usize,
) -> wasmtime::Result<std::result::Result<Bytes, i32>> {
    loop {
        let events = IoEvents::new(&caller.data().archive);
        let Some(exchange) = active(caller, token) else {
            return Ok(Err(abi::SERVLET_BODY_ERROR));
        };
        if let Some(bytes) = exchange.request_body.nonblocking_read(length) {
            return Ok(bytes);
        }
        if let Some(data) = events.wait(exchange.request_body.read(length)) {
            return Ok(data.map_err(|_| abi::SERVLET_BODY_ERROR));
        }
        // Release the exchange borrow before entering Java on the owning store.
        stages::poll_ready(caller, |host| &mut host.archive)?;
    }
}

fn active<'a>(caller: &'a mut Caller<'_, Host>, token: i64) -> Option<&'a mut Exchange> {
    caller
        .data_mut()
        .exchange
        .as_mut()
        .filter(|exchange| exchange.token == token)
}

#[derive(Clone, Copy)]
enum Encoding {
    Utf8,
    Latin1,
    Ascii,
}

impl Encoding {
    fn lookup(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "utf-8" | "utf8" => Some(Self::Utf8),
            "iso-8859-1" | "iso8859-1" | "latin1" => Some(Self::Latin1),
            "us-ascii" | "ascii" => Some(Self::Ascii),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Latin1 => "ISO-8859-1",
            Self::Ascii => "US-ASCII",
        }
    }
}

fn charset(content_type: &str) -> Option<&str> {
    content_type.split(';').skip(1).find_map(|parameter| {
        let (key, value) = parameter.split_once('=')?;
        key.trim()
            .eq_ignore_ascii_case("charset")
            .then(|| value.trim().trim_matches('"'))
    })
}

fn content_type_with_encoding(content_type: &str, encoding: Encoding) -> String {
    use std::fmt::Write;

    let mut parts = content_type.split(';');
    let mut value = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        if !part
            .split_once('=')
            .is_some_and(|(key, _)| key.trim().eq_ignore_ascii_case("charset"))
        {
            value.push(';');
            value.push_str(part);
        }
    }
    write!(value, ";charset={}", encoding.name()).unwrap();
    value
}
