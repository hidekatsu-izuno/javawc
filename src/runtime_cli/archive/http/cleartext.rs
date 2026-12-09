//! An HTTP/1.1 upgrade transports the first request on HTTP/2 stream 1.

use std::{
    collections::HashMap,
    future::poll_fn,
    pin::{Pin, pin},
    sync::{Arc, Mutex},
    task::{Context, Poll, ready},
    time::Duration,
};

use h2::{RecvStream, SendStream, client};
use http_body_util::BodyExt;
use hyper::{
    Request, Response, StatusCode, Uri, Version,
    body::{Body, Bytes, Frame},
    client::conn::http1,
    header::{self, HeaderMap, HeaderValue},
    http::uri::Authority,
};
use hyper_util::rt::TokioIo;
use tokio::{
    net::TcpStream,
    time::{self, Instant},
};
use wasmtime_wasi::runtime::{self, AbortOnDropJoinHandle};
use wasmtime_wasi_http::{Error, RequestOptions, WasiBody};

use crate::runtime_cli::{
    http_tls::{Driver, timed_response},
    tls,
};

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(600);
const SETTINGS: &str = "http2-settings";
// Base64url of SETTINGS_ENABLE_PUSH=0, matching the h2 client's initial SETTINGS.
const NO_PUSH_SETTINGS: &str = "AAIAAAAA";
const CONNECTION_RECEIVE_WINDOW: u32 = 8 * 1024 * 1024;
const UPLOAD_CHUNK: usize = 16 * 1024;

#[derive(Default)]
pub(super) struct Pool {
    origins: Mutex<HashMap<Authority, Arc<Connection>>>,
}

impl Pool {
    fn get(&self, origin: &Authority) -> Option<Arc<Connection>> {
        let mut entries = self.origins.lock().expect("cleartext HTTP/2 connections");
        entries.retain(|_, entry| !entry.driver.is_finished());
        entries.get(origin).cloned()
    }

    fn insert(&self, origin: Authority, connection: Arc<Connection>) {
        // Concurrent first requests can both upgrade. Keep the existing live
        // connection for later requests and let the other response own its I/O.
        let mut entries = self.origins.lock().expect("cleartext HTTP/2 connections");
        let entry = entries
            .entry(origin)
            .or_insert_with(|| Arc::clone(&connection));
        if entry.driver.is_finished() {
            *entry = connection;
        }
    }

    fn remove(&self, origin: &Authority, connection: &Arc<Connection>) {
        let mut entries = self.origins.lock().expect("cleartext HTTP/2 connections");
        if entries
            .get(origin)
            .is_some_and(|entry| Arc::ptr_eq(entry, connection))
        {
            entries.remove(origin);
        }
    }

    pub(super) fn clear(&self) {
        self.origins
            .lock()
            .expect("cleartext HTTP/2 connections")
            .clear();
    }
}

struct Connection {
    sender: client::SendRequest<Bytes>,
    driver: AbortOnDropJoinHandle<Result<(), h2::Error>>,
}

pub(super) async fn send(
    request: Request<WasiBody>,
    options: RequestOptions,
    pool: Option<&Pool>,
) -> Result<(Response<WasiBody>, Option<Driver>), Error> {
    let origin = request
        .uri()
        .authority()
        .ok_or(Error::HttpRequestUriInvalid)?
        .clone();
    let head_deadline = Instant::now() + options.first_byte_timeout.unwrap_or(DEFAULT_TIMEOUT);
    if let Some(pool) = pool
        && let Some(connection) = pool.get(&origin)
    {
        match by_deadline(head_deadline, connection.sender.clone().ready()).await? {
            Ok(sender) => {
                return send_again(request, sender, connection, head_deadline, options).await;
            }
            // The request has not reached the connection and still owns its body.
            Err(_) => pool.remove(&origin, &connection),
        }
    }
    upgrade(request, origin, pool, head_deadline, options).await
}

async fn upgrade(
    mut request: Request<WasiBody>,
    origin: Authority,
    pool: Option<&Pool>,
    head_deadline: Instant,
    options: RequestOptions,
) -> Result<(Response<WasiBody>, Option<Driver>), Error> {
    let host = tls::host_name(origin.host());
    let port = origin.port_u16().unwrap_or(80);
    let (mut sender, connection) =
        time::timeout(options.connect_timeout.unwrap_or(DEFAULT_TIMEOUT), async {
            let tcp = TcpStream::connect((host, port))
                .await
                .map_err(Error::Connect)?;
            http1::handshake(TokioIo::new(tcp))
                .await
                .map_err(Error::from)
        })
        .await
        .map_err(|_| Error::ConnectionTimeout)??;
    let worker = runtime::spawn(connection.with_upgrades());
    let method = request.method().clone();
    let path = request
        .uri()
        .path_and_query()
        .map_or("/", |path| path.as_str());
    *request.uri_mut() = Uri::builder()
        .path_and_query(path)
        .build()
        .map_err(|_| Error::HttpRequestUriInvalid)?;
    request.headers_mut().insert(
        header::CONNECTION,
        HeaderValue::from_static("Upgrade, HTTP2-Settings"),
    );
    request
        .headers_mut()
        .insert(header::UPGRADE, HeaderValue::from_static("h2c"));
    request
        .headers_mut()
        .insert(SETTINGS, HeaderValue::from_static(NO_PUSH_SETTINGS));
    let mut response = by_deadline(head_deadline, sender.send_request(request)).await??;
    if response.status() != StatusCode::SWITCHING_PROTOCOLS {
        let response = response.map(|body| body.map_err(Error::from));
        let driver: Driver = Box::pin(async move { worker.await.map_err(Error::from) });
        return Ok((timed_response(response, options, ()), Some(driver)));
    }
    if !has_token(response.headers(), header::CONNECTION, "upgrade")
        || !has_token(response.headers(), header::UPGRADE, "h2c")
    {
        return Err(Error::HttpUpgradeFailed);
    }
    let socket = by_deadline(head_deadline, hyper::upgrade::on(&mut response)).await??;
    worker.await?;
    let mut builder = client::Builder::new();
    // Keep connection credit available while Java holds an unread stream.
    // Each stream still uses the default receive window.
    builder
        .enable_push(false)
        .initial_connection_window_size(CONNECTION_RECEIVE_WINDOW);
    let (mut sender, h2) = by_deadline(head_deadline, builder.handshake(TokioIo::new(socket)))
        .await?
        .map_err(h2_error)?;
    // The peer already has the request from the HTTP/1.1 exchange.
    let response = sender.adopt_upgrade_stream(&method).map_err(h2_error)?;
    let connection = Arc::new(Connection {
        sender,
        driver: runtime::spawn(h2),
    });
    let response = by_deadline(head_deadline, response)
        .await?
        .map_err(h2_error)?;
    if let Some(pool) = pool {
        pool.insert(origin, Arc::clone(&connection));
    }
    Ok((wrap(response, options, connection), None))
}

fn has_token(headers: &HeaderMap, name: header::HeaderName, token: &str) -> bool {
    headers
        .get_all(name)
        .iter()
        .filter_map(|entry| entry.to_str().ok())
        .flat_map(|entry| entry.split(','))
        .any(|entry| entry.trim().eq_ignore_ascii_case(token))
}

async fn send_again(
    request: Request<WasiBody>,
    mut sender: client::SendRequest<Bytes>,
    connection: Arc<Connection>,
    deadline: Instant,
    options: RequestOptions,
) -> Result<(Response<WasiBody>, Option<Driver>), Error> {
    let (mut head, body) = request.into_parts();
    head.version = Version::HTTP_2;
    head.headers.remove(header::HOST);
    let end_stream = body.is_end_stream();
    let (receive, stream) = sender
        .send_request(Request::from_parts(head, ()), end_stream)
        .map_err(h2_error)?;
    let receive = by_deadline(deadline, receive);
    let (response, driver) = if end_stream {
        (receive.await?, None)
    } else {
        let mut receive = pin!(receive);
        let mut upload: Driver = Box::pin(send_body(body, stream));
        tokio::select! {
            response = &mut receive => (response?, Some(upload)),
            sent = &mut upload => {
                sent?;
                (receive.await?, None)
            }
        }
    };
    Ok((
        wrap(response.map_err(h2_error)?, options, connection),
        driver,
    ))
}

async fn send_body(mut body: WasiBody, mut stream: SendStream<Bytes>) -> Result<(), Error> {
    while let Some(frame) = body.frame().await {
        let frame = frame?;
        match frame.into_data() {
            Ok(mut data) => {
                while !data.is_empty() {
                    stream.reserve_capacity(data.len().min(UPLOAD_CHUNK));
                    let capacity = poll_fn(|cx| stream.poll_capacity(cx))
                        .await
                        .ok_or(Error::ConnectionTerminated)?
                        .map_err(h2_error)?;
                    let bytes = data.split_to(capacity.min(data.len()));
                    stream.send_data(bytes, false).map_err(h2_error)?;
                }
            }
            Err(frame) => {
                if let Ok(trailers) = frame.into_trailers() {
                    return stream.send_trailers(trailers).map_err(h2_error);
                }
            }
        }
    }
    stream.send_data(Bytes::new(), true).map_err(h2_error)
}

fn wrap(
    response: Response<RecvStream>,
    options: RequestOptions,
    connection: Arc<Connection>,
) -> Response<WasiBody> {
    timed_response(
        response.map(|stream| ReceiveBody {
            stream,
            data_ended: false,
        }),
        options,
        connection,
    )
}

async fn by_deadline<T>(deadline: Instant, future: impl Future<Output = T>) -> Result<T, Error> {
    time::timeout_at(deadline, future)
        .await
        .map_err(|_| Error::ConnectionReadTimeout)
}

fn h2_error(error: h2::Error) -> Error {
    if error.is_io() {
        Error::ConnectionTerminated
    } else {
        Error::HttpProtocolError
    }
}

struct ReceiveBody {
    stream: RecvStream,
    data_ended: bool,
}

impl Body for ReceiveBody {
    type Data = Bytes;
    type Error = Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Error>>> {
        if !self.data_ended {
            match ready!(self.stream.poll_data(cx)) {
                Some(Ok(data)) => {
                    self.stream
                        .flow_control()
                        .release_capacity(data.len())
                        .map_err(h2_error)?;
                    return Poll::Ready(Some(Ok(Frame::data(data))));
                }
                Some(Err(error)) => return Poll::Ready(Some(Err(h2_error(error)))),
                None => self.data_ended = true,
            }
        }
        Poll::Ready(match ready!(self.stream.poll_trailers(cx)) {
            Ok(Some(trailers)) => Some(Ok(Frame::trailers(trailers))),
            Ok(None) => None,
            Err(error) => Some(Err(h2_error(error))),
        })
    }

    fn is_end_stream(&self) -> bool {
        self.stream.is_end_stream()
    }
}
