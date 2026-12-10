//! Send and receive bodies during an HTTP/2 exchange.

use std::{
    future::{Future as _, poll_fn},
    pin::{Pin, pin},
    task::{Context, Poll, ready},
};

use h2::{RecvStream, SendStream, client};
use http_body_util::BodyExt;
use hyper::{
    Request, Response, StatusCode, Version,
    body::{Body, Bytes, Frame},
};
use tokio::time::{self, Instant};
use wasmtime_wasi_http::{Error, RequestOptions, WasiBody};

use super::continue_upload::Permit;
use super::interim::Tracker;
use super::request_headers::{self, ArchiveRequest};
use crate::runtime_cli::http_tls::{Driver, timed_response};

const UPLOAD_CHUNK: usize = 16 * 1024;

pub(in crate::runtime_cli) async fn send(
    request: Request<WasiBody>,
    mut sender: client::SendRequest<Bytes>,
    deadline: Instant,
) -> Result<(Response<RecvStream>, Option<Driver>), Error> {
    let (mut head, body) = request.into_parts();
    let permit = head.extensions.remove::<Permit>();
    let tracker = head.extensions.remove::<Tracker>();
    head.version = Version::HTTP_2;
    request_headers::prepare_http2(
        &mut head.headers,
        head.extensions.get::<ArchiveRequest>().is_some(),
    );
    let end_stream = body.is_end_stream();
    let (receive, stream) = sender
        .send_request(Request::from_parts(head, ()), end_stream)
        .map_err(h2_error)?;
    let response = final_response(receive, permit.as_ref(), tracker.as_ref());
    let receive = by_deadline(deadline, response);
    let (response, driver) = if end_stream {
        (receive.await?, None)
    } else {
        let mut receive = pin!(receive);
        let mut upload: Driver = Box::pin(send_body(body, stream));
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
) -> Result<Response<RecvStream>, Error> {
    let stream = receive.stream_id().as_u32();
    poll_fn(|cx| {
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
        Pin::new(&mut receive).poll(cx).map_err(h2_error)
    })
    .await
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
    response: Response<RecvStream>,
    options: RequestOptions,
    connection: impl Send + Unpin + 'static,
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

pub(super) async fn by_deadline<T>(
    deadline: Instant,
    future: impl Future<Output = T>,
) -> Result<T, Error> {
    time::timeout_at(deadline, future)
        .await
        .map_err(|_| Error::ConnectionReadTimeout)
}

pub(in crate::runtime_cli) fn h2_error(error: h2::Error) -> Error {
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
