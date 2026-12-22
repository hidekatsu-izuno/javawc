//! Send and receive bodies during an HTTP/2 exchange.

use crate::runtime_cli::MutexExt;
use std::{
    future::{Future as _, poll_fn},
    pin::{Pin, pin},
    sync::{Arc, Mutex},
    task::{Context, Poll, ready},
};

use h2::{RecvStream, SendStream, client};
use http_body_util::BodyExt;
use hyper::{
    Request, Response, StatusCode, Version,
    body::{Body, Bytes, Frame},
};
use tokio::time::Instant;
use wasmtime_wasi_http::{Error, RequestOptions, WasiBody};

use super::continue_upload::Permit;
use super::interim::Tracker;
use super::request_headers;
use crate::runtime_cli::http_tls::header_size::Limit;
use crate::runtime_cli::http_tls::{
    ConnectionLabel, Driver, Session, deadline_after, timed_response, until,
};

const UPLOAD_CHUNK: usize = 16 * 1024;

/// A promise belongs to the initiating stream, even on a pooled connection.
/// The receiver can reject it by dropping the future without polling it.
pub(in crate::runtime_cli) type PushResponse =
    Pin<Box<dyn Future<Output = Result<Response<WasiBody>, Error>> + Send>>;
pub(in crate::runtime_cli) type PushHandler = Arc<dyn Fn(Request<()>, PushResponse) + Send + Sync>;

pub(in crate::runtime_cli) fn wants_push(request: &Request<WasiBody>) -> bool {
    request
        .extensions()
        .get::<crate::runtime_cli::http_tls::h2_settings::ReceiveSettings>()
        .map_or_else(
            || request.extensions().get::<PushHandler>().is_some(),
            |settings| settings.enable_push,
        )
}

pub(super) struct PushContext {
    handler: PushHandler,
    options: RequestOptions,
    connection: Arc<dyn Send + Sync>,
    label: ConnectionLabel,
    session: Option<Session>,
}

pub(super) fn push_context(
    handler: Option<PushHandler>,
    options: RequestOptions,
    connection: Arc<dyn Send + Sync>,
    label: ConnectionLabel,
    session: Option<&Session>,
) -> Option<PushContext> {
    handler.map(|handler| PushContext {
        handler,
        options,
        connection,
        label,
        session: session.cloned(),
    })
}

struct Promises {
    incoming: client::PushPromises,
    context: PushContext,
}

impl Promises {
    fn drain(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        loop {
            let Some(Ok(promise)) = ready!(self.incoming.poll_push_promise(cx)) else {
                return Poll::Ready(());
            };
            let (request, response) = promise.into_parts();
            let options = self.context.options;
            let label = self.context.label;
            let session = self.context.session.clone();
            let connection = self.context.connection.clone();
            let deadline = deadline_after(options.first_byte_timeout);
            let pushed = Box::pin(async move {
                let response = by_deadline(deadline, response).await?.map_err(h2_error)?;
                let mut response = label.attach(response);
                if let Some(session) = session {
                    response.extensions_mut().insert(session);
                }
                Ok(wrap(response.map(ReceiveBody::new), options, connection))
            });
            (self.context.handler)(request, pushed);
        }
    }
}

// A streaming parent can sit unread while Java waits for a promised resource.
// Keep a separate waker registered with h2 until END_STREAM or body cancellation.
struct PromiseWatch {
    promises: Arc<Mutex<Promises>>,
    _worker: wasmtime_wasi::runtime::AbortOnDropJoinHandle<()>,
}

impl PromiseWatch {
    fn start(promises: Promises) -> Self {
        let promises = Arc::new(Mutex::new(promises));
        let pending = promises.clone();
        let worker = wasmtime_wasi::runtime::spawn(poll_fn(move |cx| {
            pending.lock_unpoisoned().drain(cx)
        }));
        Self {
            promises,
            _worker: worker,
        }
    }

    fn finish(&self) {
        // The consumer may win the race to observe END_STREAM. Drain any
        // promises ahead of that frame before the body drops its worker.
        let _ = self
            .promises
            .lock_unpoisoned()
            .drain(&mut Context::from_waker(std::task::Waker::noop()));
    }
}

pub(in crate::runtime_cli) async fn send(
    request: Request<WasiBody>,
    mut sender: client::SendRequest<Bytes>,
    deadline: Option<Instant>,
    options: RequestOptions,
    connection: Arc<dyn Send + Sync>,
    label: ConnectionLabel,
    session: Option<&Session>,
) -> Result<(Response<ReceiveBody>, Option<Driver>), Error> {
    crate::runtime_cli::http_tls::expect::Attempt::connected(&request);
    let (mut head, body) = request.into_parts();
    let push = push_context(
        head.extensions.remove::<PushHandler>(),
        options,
        connection.clone(),
        label,
        session,
    );
    let permit = head.extensions.remove::<Permit>();
    let tracker = head.extensions.remove::<Tracker>();
    let limit = head.extensions.remove::<Limit>();
    head.version = Version::HTTP_2;
    request_headers::prepare_http2(&mut head)?;
    let end_stream = body.is_end_stream();
    let (receive, stream) = sender
        .send_request(Request::from_parts(head, ()), end_stream)
        .map_err(h2_error)?;
    let response = final_response(
        receive,
        permit.as_ref(),
        tracker.as_ref(),
        limit.as_ref(),
        push,
    );
    let receive = by_deadline(deadline, response);
    let (response, driver) = if end_stream {
        (receive.await?, None)
    } else {
        let mut receive = pin!(receive);
        let mut upload: Driver = Box::pin(async move {
            let _lease = connection;
            send_body(body, stream).await
        });
        tokio::select! {
            biased;
            response = &mut receive => {
                let keep_upload = !permit.as_ref().is_some_and(Permit::skip_if_waiting);
                (response?, keep_upload.then_some(upload))
            }
            sent = &mut upload => {
                sent?;
                (receive.await?, None)
            }
        }
    };
    Ok((response?, driver))
}

pub(super) async fn final_response(
    mut receive: client::ResponseFuture,
    permit: Option<&Permit>,
    tracker: Option<&Tracker>,
    limit: Option<&Limit>,
    push: Option<PushContext>,
) -> Result<Response<ReceiveBody>, Error> {
    let mut promises = push.map(|context| Promises {
        incoming: receive.push_promises(),
        context,
    });
    let stream = receive.stream_id().as_u32();
    let result = poll_fn(|cx| {
        if permit.is_some() || tracker.is_some() {
            while let Poll::Ready(Some(info)) = receive.poll_informational(cx) {
                let info = info.map_err(h2_error)?;
                if tracker.is_some_and(|tracker| !tracker.record(Some(stream))) {
                    return Poll::Ready(Err(Error::HttpProtocolError));
                }
                if let Some(permit) = permit
                    && info.status() == StatusCode::CONTINUE
                {
                    permit.allow();
                }
            }
        }
        // Poll the stream first so a promise queued just before END_STREAM
        // is visible before we hand the completed response to the caller.
        let response = Pin::new(&mut receive).poll(cx);
        if let Some(active) = &mut promises
            && active.drain(cx).is_ready()
        {
            promises = None;
        }
        response
            .map_ok(|response| {
                response.map(|stream| ReceiveBody {
                    promises: promises.take().map(PromiseWatch::start),
                    ..ReceiveBody::new(stream)
                })
            })
            .map_err(h2_error)
    })
    .await;
    if result.is_err()
        && let Some(limit) = limit
        && let Some(size) = receive.oversized_header_list_size()
    {
        limit.http2_exceeded(size);
    }
    result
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

pub(in crate::runtime_cli) fn wrap(
    response: Response<ReceiveBody>,
    options: RequestOptions,
    connection: impl Send + Unpin + 'static,
) -> Response<WasiBody> {
    let id = response.body().stream.stream_id();
    let mut response = timed_response(response, options, connection);
    response.extensions_mut().insert(id);
    response
}

pub(super) async fn by_deadline<T>(
    deadline: Option<Instant>,
    future: impl Future<Output = T>,
) -> Result<T, Error> {
    until(deadline, future)
        .await
        .map_err(|_| Error::ConnectionReadTimeout)
}

pub(in crate::runtime_cli) fn h2_error(error: h2::Error) -> Error {
    if error.is_io() {
        Error::ConnectionTerminated
    } else if error.is_remote()
        && (error.is_go_away() || error.reason() == Some(h2::Reason::REFUSED_STREAM))
    {
        // h2 delivers a peer's GOAWAY to streams above its last processed ID.
        Error::HttpResponseIncomplete
    } else {
        Error::HttpProtocolError
    }
}

pub(in crate::runtime_cli) struct ReceiveBody {
    promises: Option<PromiseWatch>,
    stream: RecvStream,
    data_ended: bool,
}

impl ReceiveBody {
    fn new(stream: RecvStream) -> Self {
        Self {
            stream,
            promises: None,
            data_ended: false,
        }
    }
}

impl Body for ReceiveBody {
    type Data = Bytes;
    type Error = Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Error>>> {
        if !self.data_ended {
            let frame = self.stream.poll_data(cx);
            if self.stream.is_end_stream()
                && let Some(watch) = self.promises.take()
            {
                watch.finish();
            }
            match ready!(frame) {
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
        let ended = self.stream.is_end_stream();
        if ended && let Some(watch) = &self.promises {
            watch.finish();
        }
        ended
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::Empty;
    use std::time::Duration;
    use tokio::sync::{mpsc, oneshot};
    use tokio::time;
    use wasmtime_wasi::runtime;

    #[tokio::test]
    async fn push_promises_before_and_after_headers_survive_parent_completion() {
        time::timeout(Duration::from_secs(5), async {
            let (client_io, server_io) = tokio::io::duplex(16384);
            let (resume, resumed) = oneshot::channel();
            let server = tokio::spawn(async move {
                let mut connection = h2::server::handshake(server_io).await.unwrap();
                let (_, mut parent) = connection.accept().await.unwrap().unwrap();
                let driver =
                    tokio::spawn(async move { while connection.accept().await.is_some() {} });
                let push = |parent: &mut h2::server::SendResponse<Bytes>, uri: &'static str| {
                    let request = Request::builder().uri(uri).body(()).unwrap();
                    let mut child = parent.push_request(request).unwrap();
                    let mut body = child.send_response(Response::new(()), false).unwrap();
                    body.send_data(Bytes::from_static(uri.as_bytes()), true)
                        .unwrap();
                };
                push(&mut parent, "https://test.javawc/early");
                let mut body = parent.send_response(Response::new(()), false).unwrap();
                resumed.await.unwrap();
                push(&mut parent, "https://test.javawc/late");
                body.send_data(Bytes::from_static(b"main"), true).unwrap();
                driver.await.unwrap();
            });
            let (events, mut incoming) = mpsc::unbounded_channel();
            let handler: PushHandler = Arc::new(move |request, response| {
                events.send((request, response)).unwrap();
            });
            let mut request = Request::builder()
                .uri("https://test.javawc/main")
                .body(
                    Empty::<Bytes>::new()
                        .map_err(|never| match never {})
                        .boxed_unsync(),
                )
                .unwrap();
            assert!(!wants_push(&request));
            request.extensions_mut().insert(handler);
            let (sender, driver) = client::Builder::new()
                .enable_push(wants_push(&request))
                .handshake(client_io)
                .await
                .unwrap();
            let connection = Arc::new(runtime::spawn(driver));
            let (parent, upload) = send(
                request,
                sender.ready().await.unwrap(),
                Some(Instant::now() + Duration::from_secs(3)),
                RequestOptions::default(),
                connection.clone(),
                ConnectionLabel::new(),
                None,
            )
            .await
            .unwrap();
            assert!(upload.is_none());
            let early = incoming.recv().await.unwrap();
            resume.send(()).unwrap();
            // No reads from the parent stream can drive this promise.
            let late = incoming.recv().await.unwrap();
            let parent = wrap(parent, RequestOptions::default(), connection);
            assert_eq!(
                parent.into_body().collect().await.unwrap().to_bytes(),
                "main"
            );
            for ((request, response), path) in [(early, "/early"), (late, "/late")] {
                assert_eq!(request.uri().path(), path);
                let child = response.await.unwrap();
                assert_eq!(child.version(), Version::HTTP_2);
                assert_eq!(
                    child.into_body().collect().await.unwrap().to_bytes(),
                    request.uri().to_string()
                );
            }
            assert!(incoming.recv().await.is_none());
            server.abort();
        })
        .await
        .unwrap();
    }
}
