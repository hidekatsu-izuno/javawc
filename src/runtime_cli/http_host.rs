//! WASI HTTP host state and the per-request Java proxy routing extension.

use std::{future::Future, sync::Arc, time::Duration};

use http_body_util::{BodyExt, Empty};
use hyper::{
    Method, Request, Response, StatusCode, Uri,
    body::Bytes,
    client::conn::http1,
    header::{self, HeaderValue},
    http::uri::{Authority, Scheme},
    upgrade::Upgraded,
};
use hyper_util::rt::TokioIo;
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
    time,
};
use wasmtime::component::{Linker, ResourceTable};
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};
use wasmtime_wasi_http::{
    DEFAULT_FORBIDDEN_HEADERS, Error, ForbiddenHeaderFilter, RequestOptions, WasiBody, WasiHttpCtx,
    WasiHttpCtxView, WasiHttpHooks, WasiHttpView,
};

use super::{
    http_tls, network, servlet_connection::RequestConnection, servlet_realm::Realm, servlet_routing,
};

pub(super) const ROUTING: &str = "javawc:http-routing/proxy";
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(600);

pub(super) struct HostState {
    wasi: WasiCtx,
    http: WasiHttpCtx,
    pub(super) table: ResourceTable,
    routing: Routing,
    pub(super) realm: Realm,
    pub(super) servlet_connection: RequestConnection,
    pub(super) servlet_routing: servlet_routing::Routing,
    pub(super) network: network::Network,
    pub(super) datagrams: super::datagrams::Datagrams,
    pub(super) timezone: super::timezone::Output,
    pub(super) native_memory: super::native_memory::Memory,
    pub(super) file_locks: super::file_locks::Locks,
    pub(super) direct_files: super::file_channel::direct::Files,
    pub(super) container_metrics: Option<super::container_metrics::Snapshot>,
    pub(super) zip_streams: super::zip_stream::Streams,
    pub(super) terminal_echo: super::terminal_echo::Echo,
    pub(super) signals: super::signals::Signals,
}

impl HostState {
    pub(super) fn new(wasi: WasiCtx) -> Self {
        Self {
            wasi,
            http: WasiHttpCtx::new(),
            table: ResourceTable::new(),
            routing: Routing::default(),
            realm: Realm::default(),
            servlet_connection: RequestConnection::default(),
            servlet_routing: servlet_routing::Routing::default(),
            network: network::Network::default(),
            datagrams: super::datagrams::Datagrams::default(),
            timezone: super::timezone::Output::default(),
            native_memory: super::native_memory::Memory::default(),
            file_locks: super::file_locks::Locks::default(),
            direct_files: super::file_channel::direct::Files::default(),
            container_metrics: None,
            zip_streams: super::zip_stream::Streams::default(),
            terminal_echo: super::terminal_echo::Echo::default(),
            signals: super::signals::Signals::default(),
        }
    }

    pub(super) fn link(linker: &mut Linker<Self>) -> anyhow::Result<()> {
        wasmtime_wasi::p2::add_to_linker_async(linker)?;
        wasmtime_wasi_http::p2::add_only_http_to_linker_async(linker)?;
        Realm::link(linker)?;
        super::unix_filesystem::link(linker)?;
        super::heap::link(linker)?;
        network::link(linker)?;
        super::timezone::link(linker)?;
        super::native_memory::link(linker)?;
        super::file_channel::link_component(linker)?;
        super::file_channel::direct::link(linker)?;
        super::file_channel::copy::link(linker)?;
        super::file_locks::link(linker)?;
        super::container_metrics::link(linker)?;
        super::checksum::link(linker)?;
        super::zip_stream::link(linker)?;
        super::terminal_echo::link(linker)?;
        super::signals::link(linker)?;
        linker.instance(ROUTING)?.func_wrap(
            "select",
            |mut store, (authority, authorization): (String, String)| {
                let selected = store.data_mut().routing.select(&authority, &authorization);
                Ok((if selected { 0_i32 } else { -1_i32 },))
            },
        )?;
        Ok(())
    }
}

impl WasiView for HostState {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

impl WasiHttpView for HostState {
    fn http(&mut self) -> WasiHttpCtxView<'_> {
        WasiHttpCtxView {
            ctx: &mut self.http,
            table: &mut self.table,
            hooks: &mut self.routing,
        }
    }
}

#[derive(Default)]
struct Routing {
    next: Option<ProxyRoute>,
}

struct ProxyRoute {
    authority: Authority,
    authorization: Option<HeaderValue>,
}

impl Routing {
    fn select(&mut self, authority: &str, authorization: &str) -> bool {
        self.next = None;
        if authority.is_empty() {
            return authorization.is_empty();
        }
        let Ok(authority) = authority.parse::<Authority>() else {
            return false;
        };
        if authority.host().is_empty()
            || authority.as_str().contains('@')
            || authority.port_u16().is_none_or(|port| port == 0)
        {
            return false;
        }
        let authorization = if authorization.is_empty() {
            None
        } else {
            let Ok(mut value) = HeaderValue::from_str(authorization) else {
                return false;
            };
            value.set_sensitive(true);
            Some(value)
        };
        self.next = Some(ProxyRoute {
            authority,
            authorization,
        });
        true
    }
}

type Io = Box<dyn Future<Output = Result<(), Error>> + Send>;
type Outgoing = Box<dyn Future<Output = Result<(Response<WasiBody>, Io), Error>> + Send>;

impl WasiHttpHooks for Routing {
    fn forbidden_header_filter(&mut self) -> ForbiddenHeaderFilter {
        Arc::new(|name| {
            name != header::PROXY_AUTHENTICATE && DEFAULT_FORBIDDEN_HEADERS.contains(name)
        })
    }

    fn send_request(
        &mut self,
        mut request: Request<WasiBody>,
        options: Option<RequestOptions>,
        _finished: Io,
    ) -> Outgoing {
        request.headers_mut().remove(header::PROXY_AUTHENTICATE);
        request.headers_mut().remove(header::PROXY_AUTHORIZATION);
        if let Some(route) = self.next.take() {
            Box::new(
                async move { send_via_proxy(request, options.unwrap_or_default(), route).await },
            )
        } else if request.uri().scheme() == Some(&Scheme::HTTPS) {
            Box::new(async move {
                let (response, driver, _) = http_tls::send(
                    request,
                    options.unwrap_or_default(),
                    &http_tls::ClientTls::default(),
                    false,
                    None,
                    None,
                )
                .await?;
                let driver = async move {
                    if let Some(driver) = driver {
                        driver.await?;
                    }
                    Ok(())
                };
                Ok((response, Box::new(driver) as Io))
            })
        } else {
            Box::new(async move {
                let (response, driver) =
                    http_tls::send_cleartext(request, options.unwrap_or_default()).await?;
                Ok((response, Box::new(driver) as Io))
            })
        }
    }
}

async fn send_via_proxy(
    mut request: Request<WasiBody>,
    options: RequestOptions,
    route: ProxyRoute,
) -> Result<(Response<WasiBody>, Io), Error> {
    let destination = request
        .uri()
        .authority()
        .ok_or(Error::HttpRequestUriInvalid)?;
    if destination.as_str().contains('@') {
        return Err(Error::HttpRequestUriInvalid);
    }
    let connect_timeout = options.connect_timeout.unwrap_or(DEFAULT_TIMEOUT);
    if request.uri().scheme() != Some(&Scheme::HTTPS) {
        request.headers_mut().remove(header::PROXY_AUTHORIZATION);
        if let Some(authorization) = route.authorization {
            request
                .headers_mut()
                .insert(header::PROXY_AUTHORIZATION, authorization);
        }
        let (sender, io) = time::timeout(connect_timeout, async {
            let stream = TcpStream::connect(route.authority.as_str())
                .await
                .map_err(Error::Connect)?;
            open(stream).await
        })
        .await
        .map_err(|_| Error::ConnectionTimeout)??;
        return send(sender, io, request, options).await;
    }

    let host = destination.host();
    let port = destination.port_u16().unwrap_or(443);
    let target = format!("{host}:{port}");
    let target = target
        .parse::<Authority>()
        .map_err(|_| Error::HttpRequestUriInvalid)?;
    let connect = async {
        match tunnel(route, target).await? {
            Tunnel::Established(stream) => {
                let stream = http_tls::ClientTls::default()
                    .connect(TokioIo::new(stream), host, port, false)
                    .await?;
                let (sender, io) = open(stream).await?;
                Ok::<_, Error>(Ok((sender, io)))
            }
            Tunnel::Refused(response, io) => Ok(Err((response, io))),
        }
    };
    let (sender, io) = match time::timeout(connect_timeout, connect)
        .await
        .map_err(|_| Error::ConnectionTimeout)??
    {
        Ok(connection) => connection,
        Err(response) => return Ok(response),
    };
    *request.uri_mut() = Uri::builder()
        .path_and_query(
            request
                .uri()
                .path_and_query()
                .map_or("/", |path| path.as_str()),
        )
        .build()
        .map_err(|_| Error::HttpRequestUriInvalid)?;
    let (mut response, io) = send(sender, io, request, options).await?;
    // The response came from the TLS origin, so it cannot challenge the proxy.
    response.headers_mut().remove(header::PROXY_AUTHENTICATE);
    Ok((response, io))
}

enum Tunnel {
    Established(Upgraded),
    Refused(Response<WasiBody>, Io),
}

async fn tunnel(route: ProxyRoute, target: Authority) -> Result<Tunnel, Error> {
    let stream = TcpStream::connect(route.authority.as_str())
        .await
        .map_err(Error::Connect)?;
    let (mut sender, connection) = http1::handshake(TokioIo::new(stream)).await?;
    let worker = wasmtime_wasi::runtime::spawn(connection.with_upgrades());
    let mut request = Request::builder()
        .method(Method::CONNECT)
        .header(header::HOST, target.as_str())
        .uri(
            Uri::from_parts({
                let mut parts = hyper::http::uri::Parts::default();
                parts.authority = Some(target);
                parts
            })
            .map_err(|_| Error::HttpRequestUriInvalid)?,
        );
    if let Some(authorization) = route.authorization {
        request = request.header(header::PROXY_AUTHORIZATION, authorization);
    }
    let request = request
        .body(Empty::<Bytes>::new())
        .map_err(|_| Error::HttpRequestUriInvalid)?;
    let mut response = sender.send_request(request).await?;
    if !response.status().is_success() {
        if response.status() != StatusCode::PROXY_AUTHENTICATION_REQUIRED {
            return Err(Error::HttpUpgradeFailed);
        }
        return Ok(Tunnel::Refused(
            response.map(|body| body.map_err(Error::from).boxed_unsync()),
            Box::new(async move { worker.await.map_err(Error::from) }),
        ));
    }
    let stream = hyper::upgrade::on(&mut response).await?;
    worker.await?;
    Ok(Tunnel::Established(stream))
}

async fn open(
    stream: impl AsyncRead + AsyncWrite + Unpin + Send + 'static,
) -> Result<(http1::SendRequest<WasiBody>, Io), Error> {
    let (sender, connection) = http1::handshake(TokioIo::new(stream)).await?;
    let worker = wasmtime_wasi::runtime::spawn(connection);
    Ok((
        sender,
        Box::new(async move { worker.await.map_err(Error::from) }),
    ))
}

async fn send(
    mut sender: http1::SendRequest<WasiBody>,
    io: Io,
    request: Request<WasiBody>,
    options: RequestOptions,
) -> Result<(Response<WasiBody>, Io), Error> {
    let response = time::timeout(
        options.first_byte_timeout.unwrap_or(DEFAULT_TIMEOUT),
        sender.send_request(request),
    )
    .await
    .map_err(|_| Error::ConnectionReadTimeout)??;
    Ok((
        response.map(|body| body.map_err(Error::from).boxed_unsync()),
        io,
    ))
}
