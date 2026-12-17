//! A WASI HTTP host that preserves one Java deployment across requests.

#[cfg(feature = "compiler")]
mod binary_component;

use std::{path::PathBuf, sync::Arc, time::Duration};

use super::{
    binary_servlet,
    http_host::HostState,
    servlet_connection::{self, CloseConnection, SocketConnection},
    servlet_realm::Realm,
    servlet_routing,
    servlet_tls::{Connection as TlsConnection, Protocol, Tls},
    servlet_transport::HttpsRedirect,
};
use anyhow::{Context, Result};
use http_body_util::{BodyExt, Empty};
use hyper::{
    Request, Response, StatusCode,
    body::{Body, Bytes},
    server::conn::{http1, http2},
    service::service_fn,
};
use hyper_util::{
    rt::{TokioExecutor, TokioIo},
    server::conn::auto::Builder,
};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpListener,
    sync::{Mutex, mpsc, oneshot, watch},
    task::JoinSet,
    time::{self, MissedTickBehavior},
};
use wasmtime::{
    Store,
    component::{Instance, Linker, TypedFunc},
};
use wasmtime_wasi::{
    FsPerms, WasiCtx, WasiView,
    clocks::WasiClocksView,
    p2::bindings::{
        clocks::{monotonic_clock, wall_clock},
        random::random::Host as RandomHost,
    },
};
use wasmtime_wasi_http::{
    Error as HttpError, ErrorResponse, WasiBody, WasiHttpView,
    p2::bindings::{Proxy, http::types::Scheme},
};

pub(super) fn serve(
    bytes: &[u8],
    libraries: super::split::Libraries,
    addr: &str,
    context_path: &str,
    max_locales: Option<i32>,
    directories: &[(PathBuf, String)],
    environment: &[(String, String)],
    realm: Realm,
    https_redirect: Option<HttpsRedirect>,
    tls: Option<Tls>,
    cache: Option<&super::aot_cache::Cache>,
) -> Result<()> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let listener = TcpListener::bind(addr)
                .await
                .context("binding HTTP listener")?;
            let deployment = if let Some(routes) = binary_servlet::routes(bytes) {
                let instance = tokio::task::block_in_place(|| {
                    binary_servlet::Deployment::instantiate(bytes, libraries, routes, context_path, max_locales, environment, directories, realm, https_redirect, cache)
                })?;
                Serving::Binary(Arc::new(Mutex::new(instance)))
            } else {
                #[cfg(not(feature = "compiler"))]
                anyhow::bail!("missing native Servlet routes");
                #[cfg(feature = "compiler")]
                if let Some(core) = javawc::wasm::binary_servlet_component_core(bytes) {
                    let instance = binary_component::Deployment::instantiate(
                        bytes, core, context_path, max_locales, directories, environment, realm, https_redirect, cache,
                    ).await?;
                    Serving::BinaryComponent(Arc::new(Mutex::new(instance)))
                } else {
                    let instance = Deployment::instantiate_with_realm(bytes, directories, environment, realm, cache).await?;
                    Serving::Component(Arc::new(Mutex::new(instance)))
                }
            };
            let (shutdown, _) = watch::channel(false);
            let mut connections = JoinSet::new();
            let mut maintenance = time::interval(Duration::from_secs(1));
            maintenance.set_missed_tick_behavior(MissedTickBehavior::Skip);
            let signal = shutdown_signal();
            tokio::pin!(signal);
            let scheme = if tls.is_some() { "https" } else { "http" };
            eprintln!("Serving HTTP on {scheme}://{}/", listener.local_addr()?);
            let result = loop {
                tokio::select! {
                    biased;
                    result = &mut signal => break result.context("waiting for shutdown signal"),
                    Some(result) = connections.join_next(), if !connections.is_empty() => {
                        if let Err(error) = result {
                            eprintln!("HTTP client task failed: {error}");
                        }
                    }
                    _ = maintenance.tick() => {
                        if let Err(error) = deployment.expire_sessions().await {
                            eprintln!("error expiring HTTP sessions: {error:#}");
                        }
                    }
                    accepted = listener.accept() => {
                        let (stream, peer) = match accepted {
                            Ok(connection) => connection,
                            Err(error) => break Err(error).context("accepting HTTP connection"),
                        };
                        let local = stream.local_addr().ok();
                        let deployment = deployment.clone();
                        let tls = tls.clone();
                        let mut stopping = shutdown.subscribe();
                        connections.spawn(async move {
                            if let Some(tls) = tls {
                                let accepted = tokio::select! {
                                    _ = stopping.changed() => return,
                                    accepted = time::timeout(Duration::from_secs(10), tls.accept(stream)) => accepted,
                                };
                                match accepted {
                                    Ok(Ok((stream, tls))) => {
                                        let sockets = SocketConnection::new(peer, local, true);
                                        serve_client(stream, Some(tls), sockets, deployment, stopping).await;
                                    }
                                    Ok(Err(error)) => eprintln!("TLS handshake failed for {peer}: {error}"),
                                    Err(_) => eprintln!("TLS handshake timed out for {peer}"),
                                }
                            } else {
                                let sockets = SocketConnection::new(peer, local, false);
                                serve_client(stream, None, sockets, deployment, stopping).await;
                            }
                        });
                    }
                }
            };
            drop(listener);
            let _ = shutdown.send(true);
            while let Some(connection) = connections.join_next().await {
                if let Err(error) = connection {
                    eprintln!("HTTP client task failed: {error}");
                }
            }
            let stopped = match deployment {
                #[cfg(feature = "compiler")]
                Serving::Component(instance) => instance.lock().await.stop().await,
                #[cfg(feature = "compiler")]
                Serving::BinaryComponent(instance) => instance.lock().await.stop().await,
                Serving::Binary(instance) => {
                    let mut instance = instance.lock().await;
                    tokio::task::block_in_place(|| instance.stop())
                }
            };
            result.and(stopped)
        })
}

async fn serve_client<S>(
    stream: S,
    tls: Option<TlsConnection>,
    sockets: SocketConnection,
    deployment: Serving,
    mut stopping: watch::Receiver<bool>,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (upgrade, mut upgraded) = mpsc::unbounded_channel();
    let (close, mut close_requested) = CloseConnection::channel();
    let result = {
        let deployment = deployment.clone();
        let connection_object = match &deployment {
            #[cfg(feature = "compiler")]
            Serving::Component(_) => None,
            _ => Some(binary_servlet::ConnectionObject::default()),
        };
        let tls_attributes = tls.as_ref().and_then(|tls| tls.attributes.clone());
        let service = service_fn(move |mut request: Request<_>| {
            let deployment = deployment.clone();
            let upgrade = upgrade.clone();
            request.extensions_mut().insert(sockets);
            request.extensions_mut().insert(close.clone());
            if let Some(attributes) = &tls_attributes {
                request.extensions_mut().insert(attributes.clone());
            }
            if let Some(object) = &connection_object {
                request.extensions_mut().insert(object.clone());
            }
            let http1 = matches!(
                request.version(),
                hyper::Version::HTTP_10 | hyper::Version::HTTP_11
            );
            let response = http1.then(|| close.clone());
            async move {
                if let Some(close) = &response {
                    close.begin_response();
                }
                let result = deployment.handle(request, upgrade).await;
                if let Some(close) = response {
                    close.headers_ready();
                }
                result
            }
        });
        macro_rules! drive {
            ($connection:expr) => {{
                let connection = $connection;
                tokio::pin!(connection);
                tokio::select! {
                    result = &mut connection => result,
                    _ = async {
                        tokio::select! {
                            _ = stopping.changed() => {}
                            _ = close_requested.changed() => {}
                        }
                    } => {
                        connection.as_mut().graceful_shutdown();
                        connection.await
                    }
                }
            }};
        }
        let io = TokioIo::new(stream);
        match tls.map(|tls| tls.protocol) {
            Some(Protocol::Http1) => {
                let builder = http1::Builder::new();
                drive!(builder.serve_connection(io, service).with_upgrades()).map_err(Into::into)
            }
            Some(Protocol::Http2) => {
                let builder = http2::Builder::new(TokioExecutor::new());
                drive!(builder.serve_connection(io, service)).map_err(Into::into)
            }
            None => {
                let builder = Builder::new(TokioExecutor::new());
                drive!(builder.serve_connection_with_upgrades(io, service))
            }
        }
    };
    if let Err(error) = result {
        eprintln!("error serving HTTP client {}: {error}", sockets.remote());
    }
    if let Some(upgrade) = upgraded.recv().await {
        match deployment {
            Serving::Binary(instance) => upgrade.run(instance, stopping).await,
            #[cfg(feature = "compiler")]
            _ => {}
        }
    }
}

#[derive(Clone)]
enum Serving {
    #[cfg(feature = "compiler")]
    Component(Arc<Mutex<Deployment>>),
    Binary(Arc<Mutex<binary_servlet::Deployment>>),
    #[cfg(feature = "compiler")]
    BinaryComponent(Arc<Mutex<binary_component::Deployment>>),
}

impl Serving {
    async fn expire_sessions(&self) -> anyhow::Result<()> {
        match self {
            #[cfg(feature = "compiler")]
            Self::Component(instance) => {
                if let Ok(mut instance) = instance.try_lock() {
                    instance.expire_sessions().await?;
                }
            }
            #[cfg(feature = "compiler")]
            Self::BinaryComponent(instance) => {
                if let Ok(mut instance) = instance.try_lock() {
                    instance.expire_sessions().await?;
                }
            }
            Self::Binary(instance) => {
                if let Ok(mut instance) = instance.try_lock() {
                    // The expiration callback can block in the embedded Java runtime.
                    tokio::task::block_in_place(|| instance.expire_sessions())?;
                }
            }
        }
        Ok(())
    }

    async fn handle(
        self,
        request: Request<hyper::body::Incoming>,
        upgrade: mpsc::UnboundedSender<binary_servlet::Handshake>,
    ) -> std::io::Result<Response<WasiBody>> {
        match self {
            #[cfg(feature = "compiler")]
            Self::Component(instance) => Ok(handle(instance, request).await),
            #[cfg(feature = "compiler")]
            Self::BinaryComponent(instance) => Ok(binary_component::Deployment::handle(
                instance.lock_owned().await,
                request,
            )
            .await),
            Self::Binary(instance) => serve_binary(instance, request, Some(upgrade)).await,
        }
    }
}

async fn serve_binary<B>(
    instance: Arc<Mutex<binary_servlet::Deployment>>,
    request: Request<B>,
    upgrade: Option<mpsc::UnboundedSender<binary_servlet::Handshake>>,
) -> std::io::Result<Response<WasiBody>>
where
    B: Body<Data = Bytes> + Send + 'static,
    B::Error: Into<HttpError>,
{
    let (send, receive) = oneshot::channel();
    // Hyper must poll the connection while Java reads or writes the body.
    tokio::spawn(async move {
        let work = {
            let mut instance = instance.lock().await;
            tokio::task::block_in_place(|| instance.handle(request, send))
        };
        let mut pending = match work {
            Some(binary_servlet::Work::Upgrade(handshake)) => {
                if let Some(upgrade) = upgrade {
                    let _ = upgrade.send(handshake);
                }
                return;
            }
            Some(binary_servlet::Work::Async(exchange)) => Some(exchange),
            None => None,
        };
        drop(upgrade);
        while let Some(mut exchange) = pending {
            let event = exchange.wait().await;
            let mut instance = instance.lock().await;
            pending = tokio::task::block_in_place(|| instance.resume(exchange, event));
        }
    });
    receive
        .await
        .unwrap_or_else(|_| Ok(empty_response(StatusCode::INTERNAL_SERVER_ERROR)))
}

async fn shutdown_signal() -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut terminate = signal(SignalKind::terminate())?;
        tokio::select! {
            interrupt = tokio::signal::ctrl_c() => interrupt,
            _ = terminate.recv() => Ok(()),
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c().await
}

struct Deployment {
    store: Store<HostState>,
    proxy: Proxy,
    close: Option<TypedFunc<(), ()>>,
    expire: Option<TypedFunc<(), ()>>,
    _temporary: ServletDirectory,
}

fn link_session_services(linker: &mut Linker<HostState>) -> Result<()> {
    let mut root = linker.root();
    root.func_wrap("javawc-servlet-wall-millis", |mut store, ()| {
        let now = wall_clock::Host::now(&mut WasiClocksView::clocks(store.data_mut()))?;
        let millis = now
            .seconds
            .wrapping_mul(1_000)
            .wrapping_add(u64::from(now.nanoseconds / 1_000_000));
        Ok((millis as i64,))
    })?;
    root.func_wrap("javawc-servlet-monotonic-nanos", |mut store, ()| {
        let now = monotonic_clock::Host::now(&mut WasiClocksView::clocks(store.data_mut()))?;
        Ok((now as i64,))
    })?;
    root.func_wrap("javawc-servlet-random", |mut store, ()| {
        let random = RandomHost::get_random_u64(store.data_mut().ctx().ctx.random())?;
        Ok((random as i64,))
    })?;
    Ok(())
}

pub(super) struct ServletDirectory(PathBuf);

impl ServletDirectory {
    pub(super) fn mount(wasi: &mut wasmtime_wasi::WasiCtxBuilder) -> Result<Self> {
        let temporary = Self::create().context("creating the Servlet temporary directory")?;
        wasi.preopened_dir(
            &temporary.0,
            javawc::wasm::archive_runtime::SERVLET_TEMP_MOUNT,
            FsPerms::ReadWrite,
        )
        .map_err(|error| error.context("preopening the Servlet temporary directory"))?;
        Ok(temporary)
    }

    fn create() -> std::io::Result<Self> {
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        for attempt in 0.. {
            let path = std::env::temp_dir()
                .join(format!("javawc-upload-{}-{attempt}", std::process::id()));
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        unreachable!()
    }
}

impl Drop for ServletDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Deployment {
    async fn instantiate_with_realm(
        bytes: &[u8],
        directories: &[(PathBuf, String)],
        environment: &[(String, String)],
        realm: Realm,
        cache: Option<&super::aot_cache::Cache>,
    ) -> Result<Self> {
        let mut wasi = WasiCtx::builder();
        wasi.inherit_stdio().envs(environment);
        Self::instantiate_with_wasi(bytes, directories, realm, wasi, cache).await
    }

    async fn instantiate_with_wasi(
        bytes: &[u8],
        directories: &[(PathBuf, String)],
        realm: Realm,
        mut wasi: wasmtime_wasi::WasiCtxBuilder,
        cache: Option<&super::aot_cache::Cache>,
    ) -> Result<Self> {
        let bytes =
            javawc::wasm::link_servlet_runtime(bytes).context("linking the Servlet runtime")?;
        let engine = super::engine(javawc::wasm::uses_thread_scheduler(&bytes))?;
        let component = super::aot_cache::component(&engine, &bytes, cache)?;
        let mut linker = Linker::new(&engine);
        HostState::link(&mut linker)?;
        link_session_services(&mut linker)?;
        servlet_connection::link(&mut linker)?;
        servlet_routing::link(&mut linker)?;
        let temporary = ServletDirectory::mount(&mut wasi)?;
        for (host, guest) in directories {
            wasi.preopened_dir(host, guest, FsPerms::ReadWrite)
                .map_err(|error| {
                    error.context(format!("preopening {} for {guest}", host.display()))
                })?;
        }
        let mut host = HostState::new(wasi.build());
        host.realm = realm;
        let mut store = Store::new(&engine, host);
        let instance = linker.instantiate_async(&mut store, &component).await?;
        let proxy = Proxy::new(&mut store, &instance)?;
        let start = lifecycle_hook(&instance, &mut store, "javawc-servlet-start")?;
        let close = lifecycle_hook(&instance, &mut store, "javawc-servlet-stop")?;
        let expire = lifecycle_hook(&instance, &mut store, "javawc-servlet-expire")?;
        if let Some(start) = start {
            start
                .call_async(&mut store, ())
                .await
                .map_err(|error| error.context("starting Servlet deployment"))?;
        }
        Ok(Self {
            store,
            proxy,
            close,
            expire,
            _temporary: temporary,
        })
    }

    async fn expire_sessions(&mut self) -> Result<()> {
        if let Some(expire) = self.expire {
            expire.call_async(&mut self.store, ()).await?;
        }
        Ok(())
    }

    async fn stop(&mut self) -> Result<()> {
        if let Some(close) = self.close.take() {
            close
                .call_async(&mut self.store, ())
                .await
                .map_err(|error| error.context("stopping Servlet deployment"))?;
        }
        Ok(())
    }
}

fn lifecycle_hook(
    instance: &Instance,
    store: &mut Store<HostState>,
    name: &str,
) -> Result<Option<TypedFunc<(), ()>>> {
    Ok(instance
        .get_func(&mut *store, name)
        .map(|hook| hook.typed(&mut *store))
        .transpose()
        .map_err(|error| error.context(format!("loading Servlet lifecycle export {name}")))?)
}

async fn handle<B>(deployment: Arc<Mutex<Deployment>>, request: Request<B>) -> Response<WasiBody>
where
    B: Body<Data = Bytes> + Send + 'static,
    B::Error: Into<HttpError>,
{
    let (send, receive) = oneshot::channel();
    tokio::spawn(async move {
        // Keep the store until the guest returns, including when the client can
        // already read headers or is still reading the response body.
        let mut deployment = deployment.lock().await;
        let Deployment { store, proxy, .. } = &mut *deployment;
        store.data_mut().servlet_connection.begin(
            request.version(),
            request.extensions().get::<SocketConnection>().copied(),
            request.uri().path_and_query().cloned(),
        );
        let result: Result<()> = async {
            let mut http = store.data_mut().http();
            let request = match http.new_incoming_request(Scheme::Http, request) {
                Ok(request) => request,
                Err(error) => {
                    let status = error
                        .downcast_ref::<ErrorResponse>()
                        .map_or(StatusCode::INTERNAL_SERVER_ERROR, ErrorResponse::status);
                    let _ = send.send(Ok(empty_response(status)));
                    return Err(error.into());
                }
            };
            let response = http.new_response_outparam(send)?;
            proxy
                .wasi_http_incoming_handler()
                .call_handle(&mut *store, request, response)
                .await?;
            Ok(())
        }
        .await;
        store.data_mut().servlet_connection.end();
        if let Err(error) = result {
            eprintln!("error calling Servlet deployment: {error:#}");
        }
    });

    match receive.await {
        Ok(Ok(response)) => response,
        Ok(Err(error)) => {
            eprintln!("Servlet returned a WASI HTTP error: {error:?}");
            empty_response(StatusCode::INTERNAL_SERVER_ERROR)
        }
        Err(_) => empty_response(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub(super) fn empty_response(status: StatusCode) -> Response<WasiBody> {
    let mut response = Response::new(Empty::new().map_err(|never| match never {}).boxed_unsync());
    *response.status_mut() = status;
    response
}

#[cfg(test)]
mod tests {}
