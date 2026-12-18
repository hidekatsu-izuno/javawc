//! One browser session owns one JavaWC store. Only the server chooses an entry.
use super::{
    aot_cache::Cache,
    archive::http::{self, GuestArray, websocket::wire},
    core_host,
};
use anyhow::{Context, Result, bail, ensure};
use http_body_util::Full;
use hyper::{
    Request, Response, StatusCode,
    body::{Bytes, Incoming},
    header,
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use javawc::wasm::archive_runtime as abi;
use openssl::{base64, sha};
use std::{
    convert::Infallible,
    ffi::{OsStr, OsString},
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tokio::{
    net::TcpListener,
    sync::{Semaphore, mpsc},
};
use wasmtime::{Caller, Linker};

pub(crate) fn selector(option: &str) -> Option<&'static str> {
    match option.split('=').next()? {
        "--applet-class" => Some("applet"),
        "--main-class" => Some("main"),
        _ => None,
    }
}

pub(crate) fn parse(
    option: &str,
    args: &mut impl Iterator<Item = OsString>,
) -> Result<String, String> {
    let kind = selector(option).unwrap();
    let class = match option.split_once('=') {
        Some((_, s)) => s.to_owned(),
        None => args
            .next()
            .and_then(|s| s.into_string().ok())
            .unwrap_or_default(),
    };
    if class.split('.').any(str::is_empty)
        || class.contains(['/', ':', '-', '=', '\0'])
        || class.contains(char::is_whitespace)
    {
        return Err(format!("--{kind}-class requires a Java binary class name"));
    }
    Ok(format!("{kind}:{class}"))
}

pub(super) fn entry(bytes: &[u8]) -> Result<Option<String>> {
    use wasmparser::{Parser, Payload};
    // Avoid parsing all function bodies in ordinary command and Servlet modules.
    if Parser::is_core_wasm(bytes)
        && memchr::memmem::find(bytes, abi::BROWSER_SECTION.as_bytes()).is_some()
    {
        for payload in Parser::new(0).parse_all(bytes) {
            if let Payload::CustomSection(section) = payload?
                && section.name() == abi::BROWSER_SECTION
            {
                return Ok(Some(std::str::from_utf8(section.data())?.to_owned()));
            }
        }
    }
    Ok(None)
}

pub(super) fn headless(environment: &mut Vec<(String, String)>, enabled: bool) {
    let property = format!(
        "{}java.awt.headless",
        javawc::wasm::SYSTEM_PROPERTY_ENV_PREFIX
    );
    environment.retain(|(k, _)| k != &property);
    environment.push((property, enabled.to_string()));
}

struct Application {
    bytes: Vec<u8>,
    path: PathBuf,
    directories: Vec<(PathBuf, String)>,
    environment: Vec<(String, String)>,
    cache: Option<Cache>,
    available: Arc<Semaphore>,
    local: SocketAddr,
}

pub(super) fn serve(
    bytes: Vec<u8>,
    path: PathBuf,
    entry: String,
    addr: Option<&OsStr>,
    directories: Vec<(PathBuf, String)>,
    mut environment: Vec<(String, String)>,
    cache: Option<Cache>,
) -> Result<()> {
    let addr = addr
        .unwrap_or(OsStr::new("127.0.0.1:8080"))
        .to_str()
        .context("invalid --listen address")?;
    headless(&mut environment, false);
    tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(async {
        let listener = TcpListener::bind(addr).await.context("binding browser listener")?;
        let local = listener.local_addr()?;
        let app = Arc::new(Application {
            bytes, path, directories, environment, cache,
            available: Arc::new(Semaphore::new(1)), local,
        });
        eprintln!("Serving HTTP on http://{local}/ ({})", entry);
        let shutdown = tokio::signal::ctrl_c();
        tokio::pin!(shutdown);
        loop {
            tokio::select! {
                _ = &mut shutdown => return Ok(()),
                connection = listener.accept() => {
                    let (socket, _) = connection?;
                    let app = app.clone();
                    tokio::spawn(async move {
                        let _ = http1::Builder::new().serve_connection(
                            TokioIo::new(socket), service_fn(move |request| respond(request, app.clone()))
                        ).with_upgrades().await;
                    });
                }
            }
        }
    })
}

type Reply = Response<Full<Bytes>>;
fn reply(status: StatusCode, content: &'static str) -> Reply {
    Response::builder().status(status)
        .header(header::CACHE_CONTROL, "no-store")
        .header("X-Content-Type-Options", "nosniff")
        .header("Content-Security-Policy", "default-src 'self'; connect-src 'self'; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'")
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .body(Full::new(Bytes::from_static(content.as_bytes()))).unwrap()
}

async fn respond(
    mut request: Request<Incoming>,
    app: Arc<Application>,
) -> Result<Reply, Infallible> {
    let headers = request.headers();
    let get = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
    };
    let host = get("host");
    let local_host = host == app.local.to_string()
        || host == format!("localhost:{}", app.local.port())
        || (app.local.port() == 80 && (host == "localhost" || host == app.local.ip().to_string()));
    if request.method() != hyper::Method::GET || (app.local.ip().is_loopback() && !local_host) {
        return Ok(reply(StatusCode::FORBIDDEN, "Invalid host or method"));
    }
    match request.uri().path() {
        "/" => return Ok(reply(StatusCode::OK, include_str!("browser/index.html"))),
        "/view.js" => {
            let mut result = reply(StatusCode::OK, include_str!("browser/view.js"));
            result.headers_mut().insert(
                header::CONTENT_TYPE,
                header::HeaderValue::from_static("text/javascript; charset=utf-8"),
            );
            return Ok(result);
        }
        "/ws" => (),
        _ => return Ok(reply(StatusCode::NOT_FOUND, "Not found")),
    }
    if host.is_empty() || get("origin") != format!("http://{host}") {
        return Ok(reply(StatusCode::FORBIDDEN, "Invalid origin"));
    }
    let key = get("sec-websocket-key");
    if request.version() != hyper::Version::HTTP_11
        || !get("connection")
            .split(',')
            .any(|s| s.trim().eq_ignore_ascii_case("upgrade"))
        || !get("upgrade").eq_ignore_ascii_case("websocket")
        || get("sec-websocket-version") != "13"
        || key.len() != 24
        || !base64::decode_block(key).is_ok_and(|b| b.len() == 16)
    {
        return Ok(reply(StatusCode::BAD_REQUEST, "Expected WebSocket upgrade"));
    }
    let Ok(permit) = app.available.clone().try_acquire_owned() else {
        return Ok(reply(StatusCode::CONFLICT, "Display in use"));
    };
    let accept = base64::encode_block(&sha::sha1(
        format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes(),
    ));
    let upgrade = hyper::upgrade::on(&mut request);
    tokio::spawn(async move {
        if let Ok(socket) = upgrade.await {
            let (input, events) = mpsc::channel(32);
            let (output, frames) = mpsc::channel(8);
            let display = Display {
                events: Mutex::new(events),
                output,
            };
            let worker = std::thread::Builder::new()
                .name("javawc-display".into())
                .stack_size(8 * 1024 * 1024)
                .spawn(move || {
                    let _permit = permit;
                    let mut inputs = core_host::Preloads::new(&[]);
                    inputs.display = Some(display);
                    if let Err(error) = core_host::run(
                        &app.bytes,
                        &app.path,
                        None,
                        &[],
                        &app.directories,
                        &app.environment,
                        &Default::default(),
                        inputs,
                        app.cache.as_ref(),
                    ) && !error
                        .downcast_ref::<wasmtime_wasi::I32Exit>()
                        .is_some_and(|code| code.0 == 0)
                    {
                        eprintln!("browser guest failed: {error:#}");
                    }
                });
            if let Err(error) = worker {
                eprintln!("browser thread: {error}");
            } else if let Err(error) = session(TokioIo::new(socket), input, frames).await {
                // A browser closing a tab can drop TCP before the close reply.
                if !error.downcast_ref::<std::io::Error>().is_some_and(|e| matches!(
                    e.kind(), std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset
                )) {
                    eprintln!("browser session: {error:#}");
                }
            }
        }
    });
    Ok(Response::builder()
        .status(StatusCode::SWITCHING_PROTOCOLS)
        .header(header::CONNECTION, "Upgrade")
        .header(header::UPGRADE, "websocket")
        .header("Sec-WebSocket-Accept", accept)
        .body(Full::default())
        .unwrap())
}

type Frame = (u8, Vec<u8>);
pub(super) struct Display {
    events: Mutex<mpsc::Receiver<Vec<u16>>>,
    output: mpsc::Sender<Frame>,
}

impl Display {
    pub(super) fn link(display: Option<Self>, linker: &mut Linker<core_host::Host>) -> Result<()> {
        linker.func_wrap(
            abi::MODULE,
            abi::Import::BrowserExchange.name(),
            move |mut caller: Caller<'_, core_host::Host>,
                  message: Option<GuestArray>,
                  pixels: Option<GuestArray>,
                  input: Option<GuestArray>|
                  -> wasmtime::Result<i32> {
                let Some(display) = &display else {
                    return Ok(-1);
                };
                let frame = if let Some(text) = message {
                    wasmtime::ensure!(
                        text.len(&mut caller)? <= 1024 * 1024,
                        "browser message too large"
                    );
                    (wire::TEXT, http::string(&mut caller, &text)?.into_bytes())
                } else if let Some(image) = pixels {
                    let len = image.len(&mut caller)? as usize;
                    wasmtime::ensure!(len <= 80 * 1024 * 1024, "browser image too large");
                    let mut data = vec![0; len];
                    image.copy_i8_range_to_slice(&mut caller, 0, &mut data)?;
                    (wire::BINARY, data)
                } else {
                    let Some(buffer) = input else {
                        wasmtime::bail!("missing browser event buffer")
                    };
                    let Some(event) = display.events.lock().unwrap().blocking_recv() else {
                        return Ok(-1);
                    };
                    wasmtime::ensure!(
                        event.len() <= buffer.len(&mut caller)? as usize,
                        "browser event too large"
                    );
                    buffer.copy_i16_range_from_slice(&mut caller, 0, &event)?;
                    return Ok(event.len() as i32);
                };
                Ok(if display.output.blocking_send(frame).is_ok() {
                    0
                } else {
                    -1
                })
            },
        )?;
        Ok(())
    }
}

async fn session(
    socket: TokioIo<hyper::upgrade::Upgraded>,
    input: mpsc::Sender<Vec<u16>>,
    mut frames: mpsc::Receiver<Frame>,
) -> Result<()> {
    use wire::Incoming::*;
    let (mut reader, mut writer) = tokio::io::split(socket);
    let mut decoder = wire::Decoder::server();
    let mut text = String::new();
    loop {
        // Preserve partial frame reads across concurrent display updates.
        let next = decoder.next(&mut reader);
        tokio::pin!(next);
        let message = loop {
            tokio::select! {
                incoming = &mut next => break incoming?,
                frame = frames.recv() => {
                    let Some((kind,mut payload)) = frame else {
                        wire::write_frame(&mut writer,wire::CLOSE,true,&mut 1000u16.to_be_bytes(),false).await?;
                        return Ok(());
                    };
                    wire::write_frame(&mut writer,kind,true,&mut payload,false).await?;
                }
            }
        };
        match message {
            None => break,
            Some(Close(code, reason)) => {
                wire::write_frame(
                    &mut writer,
                    wire::CLOSE,
                    true,
                    &mut wire::close_payload(code, reason.as_bytes()),
                    false,
                )
                .await?;
                break;
            }
            Some(Ping(mut data)) => {
                wire::write_frame(&mut writer, wire::PONG, true, &mut data, false).await?
            }
            Some(Pong(_)) => (),
            Some(Binary(..)) => bail!("expected text input"),
            Some(Text(chunk, last)) => {
                text.push_str(&chunk);
                ensure!(text.len() <= 32768, "browser event exceeds limit");
                if !last {
                    continue;
                }
                let (id, op, value): (u16, u16, String) = serde_json::from_str(&text)?;
                text.clear();
                ensure!((1..=10).contains(&op), "invalid event");
                let mut event = vec![id, op];
                event.extend(value.encode_utf16());
                ensure!(event.len() <= 8194, "text exceeds limit");
                input
                    .try_send(event)
                    .context("browser event queue full or closed")?;
            }
        }
    }
    Ok(())
}
