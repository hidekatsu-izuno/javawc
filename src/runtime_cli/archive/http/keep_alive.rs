//! Per-client idle connections for HTTP/1.1 exchanges.
use crate::runtime_cli::MutexExt;
use std::{
    collections::{HashMap, VecDeque},
    pin::Pin,
    sync::{Arc, Mutex, OnceLock, Weak},
    task::{Context, Poll},
    time::Duration,
};

use hyper::{
    Request, Response, Version,
    body::{Body, Bytes, Frame, Incoming, SizeHint},
    client::conn::http1,
    header,
    http::uri::Authority,
};
use hyper_util::rt::TokioIo;
use tokio::time::{self, Instant};
use wasmtime_wasi::runtime::{self, AbortOnDropJoinHandle};
use wasmtime_wasi_http::{Error, RequestOptions, WasiBody};

use super::{
    local_address::{self, SocketOptions},
    proxy,
};
use crate::runtime_cli::{
    archive::Runtime,
    http_tls::{
        ClientTls, ConnectionLabel, Driver, Session, deadline_after, expect, prepare_http1,
        timed_response, until,
    },
    tls,
};

#[derive(Clone, Copy)]
pub(in crate::runtime_cli::archive) struct Policy {
    reuse_forward_proxy: bool,
    maximum: usize,
    timeout: Duration,
    h2_timeout: Option<Duration>,
}

type ProxyAddress = (String, u16);
type SecureRoute = (Authority, Option<ProxyAddress>);

#[derive(Default)]
pub(super) struct Pool {
    http1_only: Mutex<HashMap<SecureRoute, ClientTls>>,
    policy: OnceLock<Policy>,
    idle: Arc<Mutex<VecDeque<Idle>>>,
}

struct Idle {
    connection: Connection,
    expires: Instant,
    _timer: AbortOnDropJoinHandle<()>,
}

#[derive(Clone)]
enum Destination {
    Direct(Authority),
    Forward(ProxyAddress),
    Secure(SecureRoute, ClientTls),
}

impl Destination {
    fn matches(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Direct(a), Self::Direct(b)) => a == b,
            (Self::Forward(a), Self::Forward(b)) => a == b,
            (Self::Secure(a, ca), Self::Secure(b, cb)) => a == b && ca.matches(cb),
            _ => false,
        }
    }
}

// Pass the route through protocol negotiation, consuming it only for HTTP/1.1.
#[derive(Clone)]
pub(in crate::runtime_cli) struct Route {
    pool: Arc<Pool>,
    offered_http2: bool,
    destination: Destination,
}

pub(in crate::runtime_cli) struct Connection {
    destination: Destination,
    pub(super) session: Option<Session>,
    pub(super) label: ConnectionLabel,
    pub(super) sender: http1::SendRequest<WasiBody>,
    settings: std::sync::mpsc::Sender<expect::Settings>,
    pub(super) driver: AbortOnDropJoinHandle<Result<(), Error>>,
}

impl Connection {
    pub(in crate::runtime_cli) fn new(
        route: &Route,
        sender: http1::SendRequest<WasiBody>,
        driver: Driver,
        settings: std::sync::mpsc::Sender<expect::Settings>,
        session: Option<Session>,
    ) -> Self {
        // A successful TLS handshake that selected HTTP/1.1 after an h2
        // offer lets later requests use this route's HTTP/1.1 pool.
        if route.offered_http2
            && let Destination::Secure(key, config) = &route.destination
        {
            route
                .pool
                .http1_only
                .lock_unpoisoned()
                .insert(key.clone(), config.clone());
        }
        Self {
            destination: route.destination.clone(),
            session,
            label: ConnectionLabel::new(),
            sender,
            settings,
            driver: runtime::spawn(driver),
        }
    }

    pub(in crate::runtime_cli) async fn exchange(
        mut self,
        mut request: Request<WasiBody>,
        options: RequestOptions,
    ) -> Result<Response<WasiBody>, Error> {
        let route = request
            .extensions_mut()
            .remove::<Route>()
            .expect("HTTP/1.1 pool route");
        if matches!(self.destination, Destination::Secure((_, Some(_)), _)) {
            // A reused tunnel has already completed CONNECT.
            request
                .headers_mut()
                .retain(|name, _| !name.as_str().starts_with("proxy-"));
        }
        let settings = request
            .extensions_mut()
            .remove::<expect::Settings>()
            .expect("HTTP/1.1 exchange settings");
        prepare_http1(
            &mut request,
            matches!(self.destination, Destination::Forward(_)),
        )?;
        let reusable = !close(request.headers());
        let mut response = until(
            deadline_after(options.first_byte_timeout),
            self.sender.send_request(request),
        )
        .await
        .map_err(|_| Error::ConnectionReadTimeout)??;
        settings.restore(&mut response);
        Ok(route.pool.response(self, response, options, reusable))
    }
}

impl Pool {
    pub(super) fn route(
        self: &Arc<Self>,
        request: &mut Request<WasiBody>,
        proxy: Option<&proxy::Endpoint>,
        tls: &ClientTls,
        prefer_http2: &mut bool,
    ) -> Result<Option<Connection>, Error> {
        let proxy = proxy.map(|endpoint| {
            let (host, port) = endpoint.address();
            (host.to_ascii_lowercase(), port)
        });
        let secure = request.uri().scheme_str() == Some("https");
        let destination = if secure {
            let authority = request
                .uri()
                .authority()
                .ok_or(Error::HttpRequestUriInvalid)?;
            let key = (authority.clone(), proxy);
            if *prefer_http2
                && self
                    .http1_only
                    .lock_unpoisoned()
                    .get(&key)
                    .is_some_and(|cached| cached.matches(tls))
            {
                *prefer_http2 = false;
            }
            Destination::Secure(key, tls.clone())
        } else {
            // In OpenJDK 11 the lookup includes the origin but a returned
            // plain proxy connection is indexed only by proxy. It never hits.
            if !self
                .policy
                .get()
                .is_some_and(|policy| policy.reuse_forward_proxy)
            {
                return Ok(None);
            }
            Destination::Forward(proxy.expect("forward proxy"))
        };
        let settings = expect::Settings::for_request(request);
        let socket = if secure && *prefer_http2 {
            None
        } else {
            self.take(&destination, &settings)
        };
        request.extensions_mut().insert(Route {
            pool: self.clone(),
            offered_http2: secure && *prefer_http2,
            destination,
        });
        request.extensions_mut().insert(settings);
        Ok(socket)
    }

    pub(super) fn configure(&self, runtime: &mut Runtime, release: i32) {
        self.policy.get_or_init(|| {
            *runtime.http_keep_alive.get_or_insert_with(|| {
                let maximum = runtime
                    .properties
                    .get("jdk.httpclient.connectionPoolSize")
                    .and_then(|s| proxy::decode_number(s, release))
                    .and_then(|v| usize::try_from(v).ok())
                    .unwrap_or(0);
                let seconds = runtime
                    .properties
                    .get("jdk.httpclient.keepalive.timeout")
                    .and_then(|s| s.parse::<i64>().ok())
                    .and_then(|v| u64::try_from(v).ok())
                    .unwrap_or(if release >= 21 { 30 } else { 1200 });
                Policy {
                    reuse_forward_proxy: release >= 17,
                    maximum,
                    timeout: Duration::from_secs(seconds),
                    h2_timeout: (release >= 21).then(|| {
                        let seconds = runtime.properties.get("jdk.httpclient.keepalive.timeout.h2")
                            .and_then(|s| s.parse::<i64>().ok())
                            .and_then(|v| u64::try_from(v).ok())
                            .unwrap_or(seconds);
                        Duration::from_secs(seconds)
                    }),
                }
            })
        });
    }

    pub(super) fn h2_timeout(&self) -> Option<Duration> {
        self.policy.get().and_then(|policy| policy.h2_timeout)
    }

    pub(super) fn configured(&self) -> bool {
        self.policy.get().is_some()
    }

    pub(super) fn clear(&self) {
        self.http1_only.lock_unpoisoned().clear();
        self.idle.lock_unpoisoned().clear();
    }

    fn take(&self, destination: &Destination, settings: &expect::Settings) -> Option<Connection> {
        let mut idle = self.idle.lock_unpoisoned();
        let now = Instant::now();
        idle.retain(|entry| entry.expires > now && !entry.connection.driver.is_finished());
        while let Some(index) = idle
            .iter()
            .position(|entry| entry.connection.destination.matches(destination))
        {
            let connection = idle.remove(index)?.connection;
            if connection.sender.is_ready() && connection.settings.send(settings.clone()).is_ok() {
                return Some(connection);
            }
        }
        None
    }

    pub(super) async fn acquire(
        &self,
        origin: &Authority,
        local: Option<SocketOptions>,
        options: RequestOptions,
        settings: &expect::Settings,
    ) -> Result<Connection, Error> {
        if origin.as_str().contains('@') {
            return Err(Error::HttpRequestUriInvalid);
        }
        let destination = Destination::Direct(origin.clone());
        let connection = match self.take(&destination, settings) {
            Some(connection) => connection,
            None => {
                let host = tls::host_name(origin.host());
                let port = origin.port_u16().unwrap_or(80);
                let (tx, rx) = std::sync::mpsc::channel();
                let (sender, io) = until(deadline_after(options.connect_timeout), async {
                    let tcp = local_address::connect(host, port, local).await?;
                    let stream = expect::Io::reusable(tcp, settings.clone(), rx);
                    http1::handshake(TokioIo::new(stream))
                        .await
                        .map_err(Error::from)
                })
                .await
                .map_err(|_| Error::ConnectionTimeout)??;
                Connection {
                    destination,
                    session: None,
                    sender,
                    settings: tx,
                    label: ConnectionLabel::new(),
                    driver: runtime::spawn(
                        async move { io.with_upgrades().await.map_err(Error::from) },
                    ),
                }
            }
        };
        Ok(connection)
    }

    pub(super) fn response(
        &self,
        connection: Connection,
        response: Response<Incoming>,
        options: RequestOptions,
        reusable: bool,
    ) -> Response<WasiBody> {
        let reuse = reusable
            && response.version() == Version::HTTP_11
            && !close(response.headers())
            && !response.status().is_informational()
            // Hyper considers a 204 complete at the end of its headers.
            // Reject invalid framing before the lease can be returned.
            && !super::invalid_no_content(response.status(), response.headers());
        let response = connection.label.attach(response).map(|body| {
            let mut lease = Lease {
                body,
                connection: Some(connection),
                pool: Arc::downgrade(&self.idle),
                policy: self.policy.get().copied().filter(|_| reuse),
            };
            if lease.body.is_end_stream() {
                lease.release();
            }
            lease
        });
        timed_response(response, options, ())
    }
}

pub(super) fn close(headers: &header::HeaderMap) -> bool {
    headers
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .any(|v| v.trim().eq_ignore_ascii_case("close"))
}

// Dropping a partial body, timing out or cancelling drops its driver. Only a
// clean HTTP message boundary can transfer ownership back to the client.
struct Lease {
    body: Incoming,
    connection: Option<Connection>,
    pool: Weak<Mutex<VecDeque<Idle>>>,
    policy: Option<Policy>,
}

impl Lease {
    fn release(&mut self) {
        let Some(connection) = self.connection.take() else {
            return;
        };
        let Some(policy) = self.policy else { return };
        if policy.timeout.is_zero() || connection.sender.is_closed() {
            return;
        }
        let Some(pool) = self.pool.upgrade() else {
            return;
        };
        let weak = self.pool.clone();
        let expires = Instant::now() + policy.timeout.min(Duration::from_secs(i32::MAX as u64));
        let label = connection.label.token();
        let mut idle = pool.lock_unpoisoned();
        if policy.maximum > 0 && idle.len() >= policy.maximum {
            idle.pop_front();
        }
        let timer = runtime::spawn(async move {
            time::sleep_until(expires).await;
            if let Some(pool) = weak.upgrade() {
                pool.lock_unpoisoned().retain(|entry| {
                    entry.connection.label.token() != label || entry.expires != expires
                });
            }
        });
        idle.push_back(Idle {
            connection,
            expires,
            _timer: timer,
        });
    }
}

impl Body for Lease {
    type Data = Bytes;
    type Error = Error;
    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Error>>> {
        let frame = std::task::ready!(Pin::new(&mut self.body).poll_frame(cx));
        if frame.as_ref().is_some_and(Result::is_err) {
            self.connection.take();
        } else if frame.is_none() || self.body.is_end_stream() {
            self.release();
        }
        Poll::Ready(frame.map(|frame| frame.map_err(Error::from)))
    }
    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }
    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}
