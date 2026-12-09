//! Asynchronous HTTP transport for the WASI host and binary archives.

mod pool;

pub(super) use pool::Pool;

use std::{
    future::Future,
    io,
    pin::{Pin, pin},
    sync::{Arc, LazyLock},
    task::{Context, Poll},
    time::Duration,
};

use http_body_util::BodyExt;
use hyper::{
    Request, Response, Uri, Version,
    body::{Body, Bytes, Frame, Incoming, SizeHint},
    client::conn::{http1, http2},
    header,
    http::uri::Authority,
};
use hyper_util::rt::{TokioExecutor, TokioIo};
use javawc::wasm::archive_runtime::crypto as jca;
use openssl::{
    error::ErrorStack,
    ssl::{Ssl, SslContext},
};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
    time::{self, Sleep},
};
use tokio_openssl::SslStream;
use wasmtime_wasi_http::{Error, RequestOptions, WasiBody};

use super::{
    archive::http::handshake::{HttpEngine, Source as HandshakeCallbacks},
    tls,
};

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(600);
const ALPN_HTTP_1_1: &[u8] = b"\x08http/1.1";
const ALPN_HTTP_2_PREFERRED: &[u8] = b"\x02h2\x08http/1.1";
static PLATFORM: LazyLock<Result<SslContext, ErrorStack>> =
    LazyLock::new(|| tls::context(jca::TLS_1_2 | jca::TLS_1_3));

pub(super) type Driver = Pin<Box<dyn Future<Output = Result<(), Error>> + Send>>;

#[derive(Clone, Default)]
pub(super) enum ClientContext {
    #[default]
    Platform,
    Java(Option<(Arc<SslContext>, i32)>),
}

#[derive(Clone, Default)]
pub(super) struct ClientTls {
    pub context: ClientContext,
    pub protocols: Option<i32>,
    pub ciphers: Option<tls::CipherSuites>,
    pub server_names: Option<Arc<[tls::ServerName]>>,
}

pub(super) type Session = Arc<tls::Session>;

impl ClientTls {
    fn matches(&self, other: &Self) -> bool {
        self.protocols == other.protocols
            && self.ciphers == other.ciphers
            && self.server_names == other.server_names
            && match (&self.context, &other.context) {
                (ClientContext::Platform, ClientContext::Platform) => true,
                (ClientContext::Java(Some((left, _))), ClientContext::Java(Some((right, _)))) => {
                    Arc::ptr_eq(left, right)
                }
                _ => false,
            }
    }

    pub(super) async fn connect<S: AsyncRead + AsyncWrite + Unpin>(
        &self,
        stream: S,
        host: &str,
        port: u16,
        prefer_http2: bool,
    ) -> Result<SslStream<S>, Error> {
        self.connect_with_callbacks(stream, host, port, prefer_http2, None)
            .await
            .map(|(stream, _)| stream)
    }

    async fn connect_with_callbacks<S: AsyncRead + AsyncWrite + Unpin>(
        &self,
        stream: S,
        host: &str,
        port: u16,
        prefer_http2: bool,
        callbacks: Option<&HandshakeCallbacks>,
    ) -> Result<(SslStream<S>, Option<Session>), Error> {
        if host.is_empty() || host.contains('\0') {
            return Err(Error::HttpRequestUriInvalid);
        }
        let (context, enabled) = match &self.context {
            ClientContext::Platform => (
                PLATFORM
                    .as_ref()
                    .map_err(|error| tls_error(error.clone()))?,
                jca::TLS_1_2 | jca::TLS_1_3,
            ),
            ClientContext::Java(Some((context, enabled))) => (context.as_ref(), *enabled),
            ClientContext::Java(None) => {
                return Err(tls_error(io::Error::other("uninitialized SSLContext")));
            }
        };
        let mut ssl = Ssl::new(context).map_err(tls_error)?;
        let jsse = matches!(&self.context, ClientContext::Java(_));
        if jsse {
            tls::prepare_metadata(&mut ssl, true).map_err(tls_error)?;
        }
        let mut protocols = self.protocols.unwrap_or(enabled) & enabled;
        if let Some(ciphers) = &self.ciphers {
            protocols &= ciphers.protocols();
        }
        if protocols == 0 {
            return Err(tls_error(io::Error::other(
                "no compatible TLS protocol and cipher suite enabled",
            )));
        }
        tls::protocols(&mut ssl, protocols).map_err(tls_error)?;
        if let Some(ciphers) = &self.ciphers {
            ciphers.apply(&mut ssl, protocols).map_err(tls_error)?;
        }
        let alpn = if prefer_http2 {
            ALPN_HTTP_2_PREFERRED
        } else {
            ALPN_HTTP_1_1
        };
        ssl.set_alpn_protos(alpn).map_err(tls_error)?;
        let sni = if jsse {
            tls::SniMode::HttpClient
        } else {
            tls::SniMode::Platform
        };
        tls::client_name(
            &mut ssl,
            Some(host),
            true,
            sni,
            self.server_names.as_deref(),
        )
        .map_err(tls_error)?;
        if callbacks.is_some() {
            tls::verification::prepare(&mut ssl, Some(host), true).map_err(tls_error)?;
            tls::identity::prepare(&mut ssl).map_err(tls_error)?;
        }
        tls::prepare_client(
            &mut ssl,
            host,
            i32::from(port),
            true,
            protocols,
            self.ciphers.as_ref(),
            alpn,
        );
        let mut stream = SslStream::new(ssl, stream).map_err(tls_error)?;
        let mut engine = None;
        loop {
            match Pin::new(&mut stream).connect().await {
                Ok(()) => break,
                Err(error) => {
                    let Some(callbacks) = callbacks.filter(|_| {
                        tls::verification::paused(error.code())
                            || tls::identity::paused(error.code())
                    }) else {
                        return Err(tls_error(error));
                    };
                    let engine = engine.get_or_insert_with(|| {
                        Arc::new(HttpEngine::new(
                            context.clone(),
                            protocols,
                            self.ciphers.clone(),
                            host,
                            i32::from(port),
                        ))
                    });
                    if !engine
                        .pause(stream.ssl(), error.code())
                        .map_err(tls_error)?
                    {
                        return Err(tls_error(error));
                    }
                    callbacks
                        .dispatch(Arc::clone(engine), host, i32::from(port))
                        .await
                        .map_err(tls_error)?;
                }
            }
        }
        let session = engine
            .map(|engine| engine.complete(stream.ssl()))
            .transpose()
            .map_err(tls_error)?;
        Ok((stream, session))
    }
}

pub(super) async fn send_cleartext(
    mut request: Request<WasiBody>,
    options: RequestOptions,
) -> Result<(Response<WasiBody>, Driver), Error> {
    let authority = request
        .uri()
        .authority()
        .ok_or(Error::HttpRequestUriInvalid)?;
    if authority.as_str().contains('@') {
        return Err(Error::HttpRequestUriInvalid);
    }
    let host = tls::host_name(authority.host());
    let port = authority.port_u16().unwrap_or(80);
    let (mut sender, connection) =
        time::timeout(options.connect_timeout.unwrap_or(DEFAULT_TIMEOUT), async {
            let stream = TcpStream::connect((host, port))
                .await
                .map_err(Error::Connect)?;
            http1::handshake(TokioIo::new(stream))
                .await
                .map_err(Error::from)
        })
        .await
        .map_err(|_| Error::ConnectionTimeout)??;
    prepare_http1(&mut request)?;
    send_request(sender.send_request(request), drive(connection), options).await
}

pub(super) async fn send(
    mut request: Request<WasiBody>,
    options: RequestOptions,
    config: &ClientTls,
    prefer_http2: bool,
    pool: Option<&Pool>,
    callbacks: Option<&HandshakeCallbacks>,
) -> Result<(Response<WasiBody>, Option<Driver>, Session), Error> {
    let authority = request
        .uri()
        .authority()
        .ok_or(Error::HttpRequestUriInvalid)?
        .clone();
    let deadline = time::sleep(options.connect_timeout.unwrap_or(DEFAULT_TIMEOUT)).deadline();
    if prefer_http2 && let Some(pool) = pool {
        let slot = pool.slot(&authority);
        for retry in [true, false] {
            let connection = time::timeout_at(deadline, async {
                let mut cached = Some(slot.lock().await);
                if let Some(connection) = cached
                    .as_deref()
                    .and_then(Option::as_ref)
                    .filter(|connection| connection.matches(config))
                {
                    return Ok::<_, Error>(Dispatch::Shared(Arc::clone(connection)));
                }
                if callbacks.is_some() {
                    // A Java callback can send another request through this client.
                    cached.take();
                }
                let (sender, driver, session) =
                    connect(&authority, config, true, callbacks).await?;
                let mut cached = match cached {
                    Some(cached) => cached,
                    None => slot.lock().await,
                };
                match sender {
                    Sender::Http2(sender) => {
                        if let Some(connection) = cached
                            .as_ref()
                            .filter(|connection| connection.matches(config))
                        {
                            return Ok(Dispatch::Shared(Arc::clone(connection)));
                        }
                        let connection = Arc::new(pool::Connection::new(
                            sender,
                            driver,
                            session,
                            config.clone(),
                        ));
                        *cached = Some(Arc::clone(&connection));
                        Ok(Dispatch::Shared(connection))
                    }
                    Sender::Http1(sender) => {
                        *cached = None;
                        Ok(Dispatch::Exclusive(Sender::Http1(sender), driver, session))
                    }
                }
            })
            .await
            .map_err(|_| Error::ConnectionTimeout)??;
            match connection {
                Dispatch::Shared(connection) => {
                    prepare_http2(&mut request);
                    let mut sender = connection.sender.clone();
                    let head = time::timeout(
                        options.first_byte_timeout.unwrap_or(DEFAULT_TIMEOUT),
                        sender.try_send_request(request),
                    )
                    .await
                    .map_err(|_| Error::ConnectionReadTimeout)?;
                    match head {
                        Ok(head) => {
                            let session = connection.session.clone();
                            return Ok((
                                response_body(head, options, Some(connection)),
                                None,
                                session,
                            ));
                        }
                        Err(mut error) => {
                            // Hyper returns the request only if it was never sent.
                            // Preserving that body allows a stale connection to be retried safely.
                            if retry && let Some(unsent) = error.take_message() {
                                let mut cached = time::timeout_at(deadline, slot.lock())
                                    .await
                                    .map_err(|_| Error::ConnectionTimeout)?;
                                if cached
                                    .as_ref()
                                    .is_some_and(|cached| Arc::ptr_eq(cached, &connection))
                                {
                                    *cached = None;
                                }
                                request = unsent;
                                continue;
                            }
                            return Err(http_error(error.into_error()));
                        }
                    }
                }
                Dispatch::Exclusive(sender, driver, session) => {
                    return send_on(sender, driver, session, request, options).await;
                }
            }
        }
        return Err(Error::HttpProtocolError);
    }

    let (sender, driver, session) = time::timeout_at(
        deadline,
        connect(&authority, config, prefer_http2, callbacks),
    )
    .await
    .map_err(|_| Error::ConnectionTimeout)??;
    send_on(sender, driver, session, request, options).await
}

async fn connect(
    authority: &Authority,
    config: &ClientTls,
    prefer_http2: bool,
    callbacks: Option<&HandshakeCallbacks>,
) -> Result<(Sender, Driver, Session), Error> {
    let host = tls::host_name(authority.host());
    let port = authority.port_u16().unwrap_or(443);
    let tcp = TcpStream::connect((host, port))
        .await
        .map_err(Error::Connect)?;
    let (stream, session) = config
        .connect_with_callbacks(tcp, host, port, prefer_http2, callbacks)
        .await?;
    let session = match session {
        Some(session) => session,
        None => tls::Session::capture(stream.ssl(), Some(host.to_owned()), i32::from(port))
            .map_err(tls_error)?,
    };
    let http2 = stream.ssl().selected_alpn_protocol() == Some(b"h2");
    let io = TokioIo::new(stream);
    let (sender, driver) = if http2 {
        let (sender, connection) = http2::handshake(TokioExecutor::new(), io).await?;
        (Sender::Http2(sender), drive(connection))
    } else {
        let (sender, connection) = http1::handshake(io).await?;
        (Sender::Http1(sender), drive(connection))
    };
    Ok((sender, driver, session))
}

async fn send_on(
    sender: Sender,
    driver: Driver,
    session: Session,
    mut request: Request<WasiBody>,
    options: RequestOptions,
) -> Result<(Response<WasiBody>, Option<Driver>, Session), Error> {
    let (response, driver) = match sender {
        Sender::Http1(mut sender) => {
            prepare_http1(&mut request)?;
            send_request(sender.send_request(request), driver, options).await?
        }
        Sender::Http2(mut sender) => {
            prepare_http2(&mut request);
            send_request(sender.send_request(request), driver, options).await?
        }
    };
    Ok((response, Some(driver), session))
}

fn prepare_http1(request: &mut Request<WasiBody>) -> Result<(), Error> {
    *request.version_mut() = Version::HTTP_11;
    if !request.headers().contains_key(header::HOST) {
        let authority = request
            .uri()
            .authority()
            .ok_or(Error::HttpRequestUriInvalid)?;
        let host = header::HeaderValue::from_str(authority.as_str())
            .map_err(|_| Error::HttpRequestUriInvalid)?;
        request.headers_mut().insert(header::HOST, host);
    }
    *request.uri_mut() = Uri::builder()
        .path_and_query(
            request
                .uri()
                .path_and_query()
                .map_or("/", |path| path.as_str()),
        )
        .build()
        .map_err(|_| Error::HttpRequestUriInvalid)?;
    Ok(())
}

fn prepare_http2(request: &mut Request<WasiBody>) {
    *request.version_mut() = Version::HTTP_2;
    // Hyper encodes the absolute URI as HTTP/2 pseudo-headers.
    request.headers_mut().remove(header::HOST);
}

enum Dispatch {
    Shared(Arc<pool::Connection>),
    Exclusive(Sender, Driver, Session),
}

enum Sender {
    Http1(http1::SendRequest<WasiBody>),
    Http2(http2::SendRequest<WasiBody>),
}

fn drive(connection: impl Future<Output = hyper::Result<()>> + Send + 'static) -> Driver {
    Box::pin(async move { connection.await.map_err(http_error) })
}

async fn send_request(
    request: impl Future<Output = hyper::Result<Response<Incoming>>>,
    mut connection: Driver,
    options: RequestOptions,
) -> Result<(Response<WasiBody>, Driver), Error> {
    let mut head = pin!(time::timeout(
        options.first_byte_timeout.unwrap_or(DEFAULT_TIMEOUT),
        request,
    ));
    // Drive HTTP I/O until the head arrives. Dropping either future cancels its I/O.
    let (head, connection) = tokio::select! {
        head = &mut head => (head, Some(connection)),
        result = &mut connection => {
            result?;
            (head.await, None)
        }
    };
    let head = head.map_err(|_| Error::ConnectionReadTimeout)??;
    let response = response_body(head, options, None);
    let driver = connection.unwrap_or_else(|| Box::pin(async { Ok(()) }));
    Ok((response, driver))
}

fn response_body(
    response: Response<Incoming>,
    options: RequestOptions,
    connection: Option<Arc<pool::Connection>>,
) -> Response<WasiBody> {
    timed_response(
        response.map(|body| body.map_err(http_error)),
        options,
        connection,
    )
}

pub(super) fn timed_response<B, C>(
    response: Response<B>,
    options: RequestOptions,
    connection: C,
) -> Response<WasiBody>
where
    B: Body<Data = Bytes, Error = Error> + Send + Unpin + 'static,
    C: Send + Unpin + 'static,
{
    let delay = options.between_bytes_timeout.unwrap_or(DEFAULT_TIMEOUT);
    response.map(|body| TimedBody::new(body, delay, connection).boxed_unsync())
}

struct TimedBody<B, C> {
    body: B,
    sleep: Pin<Box<Sleep>>,
    delay: Duration,
    expired: bool,
    _connection: C,
}

impl<B, C> TimedBody<B, C> {
    fn new(body: B, delay: Duration, connection: C) -> Self {
        Self {
            body,
            sleep: Box::pin(time::sleep(delay)),
            delay,
            expired: false,
            _connection: connection,
        }
    }
}

impl<B, C> Body for TimedBody<B, C>
where
    B: Body<Data = Bytes, Error = Error> + Unpin,
    C: Unpin,
{
    type Data = Bytes;
    type Error = Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Error>>> {
        if self.expired {
            return Poll::Ready(None);
        }
        match Pin::new(&mut self.body).poll_frame(cx) {
            Poll::Ready(Some(Ok(frame))) => {
                let deadline = time::Instant::now() + self.delay;
                self.sleep.as_mut().reset(deadline);
                Poll::Ready(Some(Ok(frame)))
            }
            Poll::Ready(Some(Err(error))) => Poll::Ready(Some(Err(error))),
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending if self.sleep.as_mut().poll(cx).is_ready() => {
                self.expired = true;
                Poll::Ready(Some(Err(Error::ConnectionReadTimeout)))
            }
            Poll::Pending => Poll::Pending,
        }
    }

    fn is_end_stream(&self) -> bool {
        self.expired || self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        if self.expired {
            SizeHint::with_exact(0)
        } else {
            self.body.size_hint()
        }
    }
}

fn tls_error(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Error {
    Error::Tls(io::Error::other(error))
}

fn http_error(error: hyper::Error) -> Error {
    if error.is_timeout() {
        Error::HttpResponseTimeout
    } else {
        Error::from(error)
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use http_body_util::{Empty, Full};
    use hyper::{header, server::conn::http1 as server_http, service::service_fn};

    use super::*;

    #[tokio::test]
    async fn cleartext_uses_origin_form_and_retains_the_body_timeout() {
        let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let authority = socket.local_addr().unwrap();
        let server = wasmtime_wasi::runtime::spawn(async move {
            let (stream, _) = socket.accept().await.unwrap();
            let service = service_fn(move |request: Request<Incoming>| async move {
                assert_eq!(request.uri(), "/stream?part=1");
                assert_eq!(request.headers()[header::HOST], authority.to_string());
                Ok::<_, Infallible>(Response::new(OneFrameThenPending(false)))
            });
            server_http::Builder::new()
                .serve_connection(TokioIo::new(stream), service)
                .await
                .unwrap();
        });
        let request = Request::get(format!("http://{authority}/stream?part=1"))
            .body(
                Empty::<Bytes>::new()
                    .map_err(|never| match never {})
                    .boxed_unsync(),
            )
            .unwrap();
        let options = RequestOptions {
            between_bytes_timeout: Some(Duration::from_millis(30)),
            ..RequestOptions::default()
        };
        let (response, connection) = send_cleartext(request, options).await.unwrap();
        let driver = wasmtime_wasi::runtime::spawn(connection);
        let mut body = response.into_body();
        assert!(body.frame().await.unwrap().unwrap().is_data());
        assert!(matches!(
            body.frame().await.unwrap(),
            Err(Error::ConnectionReadTimeout)
        ));
        drop((body, driver, server));
    }

    #[tokio::test]
    async fn delivers_the_first_https_frame_before_timing_out_the_body() {
        let (client, server) = tls::test_contexts();
        let (client_io, server_io) = tokio::io::duplex(16 * 1024);
        let server_task = tokio::spawn(async move {
            let ssl = Ssl::new(&server).unwrap();
            let mut stream = SslStream::new(ssl, server_io).unwrap();
            Pin::new(&mut stream).accept().await.unwrap();
            let service = service_fn(|request: Request<Incoming>| async move {
                assert_eq!(request.uri().path(), "/stream");
                Ok::<_, Infallible>(Response::new(OneFrameThenPending(false)))
            });
            server_http::Builder::new()
                .serve_connection(TokioIo::new(stream), service)
                .await
        });
        let config = ClientTls {
            context: ClientContext::Java(Some((Arc::new(client), jca::TLS_1_2 | jca::TLS_1_3))),
            protocols: Some(jca::TLS_1_3),
            ciphers: None,
            server_names: None,
        };
        let stream = config
            .connect(client_io, "test.javawc", 443, false)
            .await
            .unwrap();
        assert_eq!(tls::session_names(stream.ssl()).0, "TLSv1.3");
        let (mut sender, connection) = http1::handshake(TokioIo::new(stream)).await.unwrap();
        let request = Request::builder()
            .uri("/stream")
            .header(header::HOST, "test.javawc")
            .body(
                Empty::<Bytes>::new()
                    .map_err(|never| match never {})
                    .boxed_unsync(),
            )
            .unwrap();
        let (mut response, driver) = send_request(
            sender.send_request(request),
            drive(connection),
            RequestOptions {
                first_byte_timeout: Some(Duration::from_secs(2)),
                between_bytes_timeout: Some(Duration::from_millis(100)),
                ..RequestOptions::default()
            },
        )
        .await
        .unwrap();
        let driver = tokio::spawn(driver);
        let body = response.body_mut();
        let first = body.frame().await.unwrap().unwrap().into_data().unwrap();
        assert_eq!(&first[..], b"first frame");
        assert!(matches!(
            body.frame().await,
            Some(Err(Error::ConnectionReadTimeout))
        ));
        assert!(body.frame().await.is_none());
        driver.abort();
        server_task.abort();
    }

    #[tokio::test]
    async fn closing_one_http2_body_does_not_close_the_shared_connection() {
        let (client, server) = tls::test_contexts_with(|context| {
            context.set_alpn_select_callback(|_, offered| {
                openssl::ssl::select_next_proto(b"\x02h2", offered)
                    .ok_or(openssl::ssl::AlpnError::NOACK)
            });
        });
        let (client_io, server_io) = tokio::io::duplex(16 * 1024);
        let server_task = tokio::spawn(async move {
            let mut stream = SslStream::new(Ssl::new(&server).unwrap(), server_io).unwrap();
            Pin::new(&mut stream).accept().await.unwrap();
            let service = service_fn(|request: Request<Incoming>| async move {
                let body = if request.uri().path() == "/held" {
                    OneFrameThenPending(false).boxed_unsync()
                } else {
                    Full::new(Bytes::from_static(b"second stream")).boxed_unsync()
                };
                Ok::<_, Infallible>(Response::new(body))
            });
            hyper::server::conn::http2::Builder::new(TokioExecutor::new())
                .serve_connection(TokioIo::new(stream), service)
                .await
        });
        let config = ClientTls {
            context: ClientContext::Java(Some((Arc::new(client), jca::TLS_1_2 | jca::TLS_1_3))),
            protocols: None,
            ciphers: None,
            server_names: None,
        };
        let stream = config
            .connect(client_io, "test.javawc", 443, true)
            .await
            .unwrap();
        assert_eq!(stream.ssl().selected_alpn_protocol(), Some(&b"h2"[..]));
        let session = tls::Session::capture(stream.ssl(), Some("test.javawc".into()), 443).unwrap();
        let (sender, connection) = http2::handshake(TokioExecutor::new(), TokioIo::new(stream))
            .await
            .unwrap();
        let shared = Arc::new(pool::Connection::new(
            sender,
            drive(connection),
            session,
            config,
        ));
        let request = |path| {
            Request::builder()
                .uri(format!("https://test.javawc{path}"))
                .version(Version::HTTP_2)
                .body(
                    Empty::<Bytes>::new()
                        .map_err(|never| match never {})
                        .boxed_unsync(),
                )
                .unwrap()
        };
        let mut sender = shared.sender.clone();
        let held = sender.send_request(request("/held")).await.unwrap();
        let mut held = Some(response_body(
            held,
            RequestOptions::default(),
            Some(Arc::clone(&shared)),
        ));
        let first = held
            .as_mut()
            .unwrap()
            .body_mut()
            .frame()
            .await
            .unwrap()
            .unwrap()
            .into_data()
            .unwrap();
        assert_eq!(&first[..], b"first frame");
        for close_held in [false, true] {
            if close_held {
                drop(held.take());
            }
            let other = sender.send_request(request("/fast")).await.unwrap();
            assert_eq!(other.version(), Version::HTTP_2);
            let body = other.into_body().collect().await.unwrap().to_bytes();
            assert_eq!(&body[..], b"second stream");
        }
        server_task.abort();
    }

    struct OneFrameThenPending(bool);

    impl Body for OneFrameThenPending {
        type Data = Bytes;
        type Error = Infallible;

        fn poll_frame(
            mut self: Pin<&mut Self>,
            _cx: &mut Context<'_>,
        ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
            if self.0 {
                Poll::Pending
            } else {
                self.0 = true;
                Poll::Ready(Some(Ok(Frame::data(Bytes::from_static(b"first frame")))))
            }
        }
    }
}
