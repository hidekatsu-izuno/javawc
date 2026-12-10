//! An HTTP/1.1 upgrade transports the first request on HTTP/2 stream 1.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use h2::client;
use http_body_util::BodyExt;
use hyper::{
    Request, Response, StatusCode, Uri,
    body::Bytes,
    client::conn::http1,
    header::{self, HeaderMap, HeaderValue},
    http::uri::Authority,
};
use hyper_util::rt::TokioIo;
use tokio::time::{self, Instant};
use wasmtime_wasi::runtime::{self, AbortOnDropJoinHandle};
use wasmtime_wasi_http::{Error, RequestOptions, WasiBody};

use crate::runtime_cli::{
    http_tls::{ConnectionLabel, Driver, expect, timed_response},
    tls,
};

use super::h2_exchange::{self, by_deadline, h2_error, wrap};
use super::interim::Tracker;
use super::local_address::{self, LocalAddress};
use super::request_headers;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(600);
const SETTINGS: &str = "http2-settings";
// Base64url of SETTINGS_ENABLE_PUSH=0, matching the h2 client's initial SETTINGS.
const NO_PUSH_SETTINGS: &str = "AAIAAAAA";
const CONNECTION_RECEIVE_WINDOW: u32 = 8 * 1024 * 1024;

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
    label: ConnectionLabel,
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
    let local = LocalAddress::for_request(&request);
    let expect = expect::Settings::for_request(&request);
    let (mut sender, connection) =
        time::timeout(options.connect_timeout.unwrap_or(DEFAULT_TIMEOUT), async {
            let tcp = local_address::connect(host, port, local).await?;
            http1::handshake(TokioIo::new(expect::Io::new(tcp, expect.clone())))
                .await
                .map_err(Error::from)
        })
        .await
        .map_err(|_| Error::ConnectionTimeout)??;
    let worker = runtime::spawn(connection.with_upgrades());
    let method = request.method().clone();
    request_headers::prepare_http1(&mut request)?;
    let path = request
        .uri()
        .path_and_query()
        .map_or("/", |path| path.as_str());
    *request.uri_mut() = Uri::builder()
        .path_and_query(path)
        .build()
        .map_err(|_| Error::HttpRequestUriInvalid)?;
    request
        .headers_mut()
        .entry(header::CONNECTION)
        .or_insert(HeaderValue::from_static("Upgrade, HTTP2-Settings"));
    request
        .headers_mut()
        .entry(header::UPGRADE)
        .or_insert(HeaderValue::from_static("h2c"));
    request
        .headers_mut()
        .entry(SETTINGS)
        .or_insert(HeaderValue::from_static(NO_PUSH_SETTINGS));
    let tracker = request.extensions().get::<Tracker>().cloned();
    let mut response = by_deadline(head_deadline, sender.send_request(request)).await??;
    expect.restore(&mut response);
    let label = ConnectionLabel::new();
    if response.status() != StatusCode::SWITCHING_PROTOCOLS {
        let response = label.attach(response).map(|body| body.map_err(Error::from));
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
        label,
    });
    let response = by_deadline(
        head_deadline,
        h2_exchange::final_response(response, None, tracker.as_ref()),
    )
    .await??;
    if let Some(pool) = pool {
        pool.insert(origin, Arc::clone(&connection));
    }
    Ok((label.attach(wrap(response, options, connection)), None))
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
    sender: client::SendRequest<Bytes>,
    connection: Arc<Connection>,
    deadline: Instant,
    options: RequestOptions,
) -> Result<(Response<WasiBody>, Option<Driver>), Error> {
    let (response, driver) = h2_exchange::send(request, sender, deadline).await?;
    Ok((
        connection.label.attach(wrap(response, options, connection)),
        driver,
    ))
}
