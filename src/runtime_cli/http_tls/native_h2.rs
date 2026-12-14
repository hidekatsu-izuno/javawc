//! HTTP/2 over TLS with access to the native stream's informational heads.

use h2::client::{self, SendRequest};
use hyper::{Method, Request, Response, body::Bytes, header};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    time::Instant,
};
use wasmtime_wasi_http::{Error, RequestOptions, WasiBody};

use crate::runtime_cli::archive::http::h2_exchange;

use super::{ConnectionLabel, Driver, h2_settings::ReceiveSettings};

pub(super) async fn handshake<S>(
    stream: S,
    push: bool,
    header_limit: Option<u32>,
    receive: Option<ReceiveSettings>,
) -> Result<(SendRequest<Bytes>, Driver), Error>
where
    S: AsyncRead + AsyncWrite + Send + Unpin + 'static,
{
    let mut builder = client::Builder::new();
    if let Some(max) = header_limit {
        builder.inclusive_max_header_list_size(max);
    } else {
        builder.max_header_list_size(16 * 1024);
    }
    if let Some(receive) = receive {
        receive.apply(&mut builder);
    } else {
        builder
            .initial_window_size(2 * 1024 * 1024)
            .initial_connection_window_size(5 * 1024 * 1024)
            .max_frame_size(16 * 1024);
    }
    let (sender, connection) = builder
        .initial_max_send_streams(100)
        .max_send_buffer_size(1024 * 1024)
        .max_local_error_reset_streams(Some(1024))
        .enable_push(push)
        .handshake(stream)
        .await
        .map_err(h2_exchange::h2_error)?;
    let driver: Driver = Box::pin(async move { connection.await.map_err(h2_exchange::h2_error) });
    Ok((sender, driver))
}

pub(super) async fn response<C>(
    mut request: Request<WasiBody>,
    sender: SendRequest<Bytes>,
    deadline: Option<Instant>,
    options: RequestOptions,
    label: ConnectionLabel,
    session: &super::Session,
    connection: std::sync::Arc<C>,
) -> Result<(Response<WasiBody>, Option<Driver>), Error>
where
    C: Send + Sync + Unpin + 'static,
{
    prepare_headers(&mut request);
    let (response, upload) = h2_exchange::send(
        request,
        sender,
        deadline,
        options,
        connection.clone(),
        label,
        Some(session),
    )
    .await?;
    let response = label.attach(h2_exchange::wrap(response, options, connection));
    Ok((response, upload))
}

fn prepare_headers(request: &mut Request<WasiBody>) {
    use hyper::body::Body as _;

    let length = request.body().size_hint().exact();
    let has_payload_semantics = !matches!(
        *request.method(),
        Method::GET | Method::HEAD | Method::DELETE | Method::CONNECT
    );
    let fields = request.headers_mut();
    let nominated: Vec<_> = fields
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .filter_map(|name| header::HeaderName::from_bytes(name.trim().as_bytes()).ok())
        .collect();
    for header in [
        header::CONNECTION,
        header::HeaderName::from_static("keep-alive"),
        header::HeaderName::from_static("proxy-connection"),
        header::TRANSFER_ENCODING,
        header::UPGRADE,
    ]
    .into_iter()
    .chain(nominated)
    {
        fields.remove(header);
    }
    if fields
        .get(header::TE)
        .is_some_and(|value| value != "trailers")
    {
        fields.remove(header::TE);
    }
    if let Some(length) = length.filter(|&length| length != 0 || has_payload_semantics) {
        fields
            .entry(header::CONTENT_LENGTH)
            .or_insert_with(|| header::HeaderValue::from(length));
    }
}
