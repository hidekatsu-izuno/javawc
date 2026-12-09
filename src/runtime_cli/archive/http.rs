//! Core Wasm bindings to the transport used by Wasmtime's WASI HTTP host.

use crate::runtime_cli::archive::object::{Payload as _, PayloadAllocator, PayloadType as _};

pub(super) mod asynchronous;
mod cleartext;
mod download;
pub(in crate::runtime_cli) mod handshake;
mod headers;
mod incoming;
mod redirect;
pub(super) mod response;
pub(super) mod upload;

use std::{borrow::Cow, sync::Arc, time::Duration};

use asynchronous::ClientTasks;
use http_body_util::{BodyExt, Full};
use hyper::{
    Method, Request, Uri, Version,
    body::Bytes,
    header::{self, HeaderMap, HeaderName, HeaderValue},
};
use incoming::{IncomingBody, IncomingTransport};
use javawc::wasm::archive_runtime::{self as abi, Import, crypto as jca, http_layout as layout};
use wasmtime::{
    AnyRef, ArrayRef, ArrayRefPre, AsContextMut, Caller, ExternRef, Linker, Result, Rooted,
    StorageType, StructRef, Val, ValType, ensure, error::Context,
};
use wasmtime_wasi::runtime;
use wasmtime_wasi_http::{Error, RequestOptions, WasiBody};

use super::structured::Encoding;
use crate::runtime_cli::{
    http_io::{BodyFrames, GuestBytes, bytes_array},
    http_tls::{self, ClientContext, ClientTls, Driver, Session},
};

pub(in crate::runtime_cli) type GuestArray = Rooted<ArrayRef>;
type Exchange = (i32, Option<GuestArray>, Option<GuestArray>);

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut super::Runtime,
) -> Result<()> {
    asynchronous::link(linker, runtime)?;
    incoming::link(linker, runtime)?;
    response::link(linker, runtime)?;
    download::link(linker, runtime)?;
    headers::link(linker)?;
    upload::flow::link(linker, runtime)?;
    linker.func_wrap(
        abi::MODULE,
        Import::ValidateHttpUri.name(),
        |mut caller: Caller<'_, T>, text: GuestArray| -> Result<i32> {
            Ok(i32::from(uri(&string(&mut caller, &text)?).is_some()))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ValidateHttpMethod.name(),
        |mut caller: Caller<'_, T>, text: GuestArray| -> Result<i32> {
            let text = string(&mut caller, &text)?;
            Ok(i32::from(
                !text.eq_ignore_ascii_case("CONNECT") && text.parse::<Method>().is_ok(),
            ))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::AddHttpHeader.name(),
        |mut caller: Caller<'_, T>,
         fields: GuestArray,
         name: GuestArray,
         value: GuestArray,
         replace: i32|
         -> Result<Option<GuestArray>> {
            let Some((key, _)) = header(&mut caller, &name, &value)? else {
                return Ok(None);
            };
            let mut entries = Vec::new();
            for (existing, existing_value) in pair_arrays(&mut caller, &fields)? {
                if replace == 0
                    || !string(&mut caller, &existing)?.eq_ignore_ascii_case(key.as_str())
                {
                    entries.extend([entry(existing), entry(existing_value)]);
                }
            }
            entries.extend([entry(name), entry(value)]);
            Ok(Some(array(&mut caller, &fields, &entries)?))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::EncodeUtf8.name(),
        |mut caller: Caller<'_, T>, text: GuestArray, template: GuestArray| -> Result<GuestArray> {
            // Java's UTF-8 encoder replaces unpaired surrogates with '?'.
            let text: String = char::decode_utf16(units(&mut caller, &text)?)
                .map(|unit| unit.unwrap_or('?'))
                .collect();
            bytes_array(&mut caller, &template, text.as_bytes())
        },
    )?;
    linker.func_wrap(abi::MODULE, Import::SendHttp.name(), send::<T>)?;
    linker.func_wrap(
        abi::MODULE,
        Import::SendHttpWithPolicy.name(),
        |caller: Caller<'_, T>,
         original,
         response,
         mode,
         request_timeout,
         connect_timeout,
         policy,
         bytes| {
            send_with_policy(
                caller,
                original,
                response,
                mode,
                request_timeout,
                connect_timeout,
                policy,
                bytes,
                None,
                None,
            )
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SendHttpWithClient.name(),
        move |caller: Caller<'_, T>,
              original,
              response,
              mode,
              request_timeout,
              connect_timeout,
              policy,
              bytes,
              client| {
            send_with_policy(
                caller,
                original,
                response,
                mode,
                request_timeout,
                connect_timeout,
                policy,
                bytes,
                Some(client),
                Some(runtime),
            )
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::FirstHttpHeader.name(),
        |mut caller: Caller<'_, T>,
         pairs: GuestArray,
         name: GuestArray|
         -> Result<Option<GuestArray>> {
            let wanted = string(&mut caller, &name)?;
            first_header(&mut caller, &pairs, &wanted)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::HttpResponseCharset.name(),
        |mut caller: Caller<'_, T>, content_type: Option<GuestArray>, template: GuestArray| {
            let content_type = content_type
                .map(|header| string(&mut caller, &header))
                .transpose()?;
            let charset = content_charset(content_type.as_deref().unwrap_or_default());
            char_array(&mut caller, &template, charset.name().encode_utf16())
        },
    )?;
    Ok(())
}

fn send<T>(
    mut caller: Caller<'_, T>,
    address: GuestArray,
    method: GuestArray,
    fields: GuestArray,
    body: Option<GuestArray>,
    offset: i32,
    length: i32,
    mode: i32,
    request_timeout: i64,
    connect_timeout: i64,
    byte_template: GuestArray,
) -> Result<Exchange> {
    check_mode(mode, false)?;
    let address_text = string(&mut caller, &address)?;
    let method = string(&mut caller, &method)?;
    let Some(headers) = request_headers(&mut caller, &fields)? else {
        return Ok((abi::HTTP_IO_ERROR, None, None));
    };
    let body = body
        .map(|body| payload(&mut caller, &body, offset, length))
        .transpose()?;
    let Some(request) =
        RequestData::new(address_text, &method, headers, body.map(RequestBody::Bytes))
    else {
        return Ok((abi::HTTP_IO_ERROR, None, None));
    };
    let result = runtime::in_tokio(transfer(
        request,
        TransferOptions {
            mode,
            request_timeout,
            connect_timeout,
            redirect: abi::HTTP_REDIRECT_NEVER,
            version: abi::HTTP_VERSION_1_1,
            tls: ClientTls::default(),
            tls_callbacks: None,
        },
        None,
    ));
    let Transfer { mut hops, body } = match result {
        Ok(result) => result,
        Err(error) => return Ok((error_status(error, false), None, None)),
    };
    let TransferBody::Buffered(body) = body else {
        unreachable!("buffered HTTP response")
    };
    let hop = hops.pop().expect("HTTP response");
    let result = match mode {
        abi::HTTP_TEXT => Some(char_array(
            &mut caller,
            &address,
            decode(&hop.headers, &body),
        )?),
        abi::HTTP_BYTES => Some(bytes_array(&mut caller, &byte_template, &body)?),
        _ => None,
    };
    let fields = header_arrays(&mut caller, &fields, &address, &hop.headers)?;
    Ok((i32::from(hop.status), result, Some(fields)))
}

fn send_with_policy<T: 'static>(
    mut caller: Caller<'_, T>,
    original: Rooted<StructRef>,
    response: Rooted<StructRef>,
    mode: i32,
    request_timeout: i64,
    connect_timeout: i64,
    policy: i32,
    byte_template: GuestArray,
    client: Option<Rooted<StructRef>>,
    runtime_state: Option<fn(&mut T) -> &mut super::Runtime>,
) -> Result<(i32, Option<Rooted<StructRef>>)> {
    check_mode(mode, client.is_some())?;
    check_policy(policy)?;
    let layout = RequestLayout::read(&mut caller, original)?;
    let Some(request) = layout.decode(&mut caller, runtime_state)? else {
        return Ok((abi::HTTP_IO_ERROR, None));
    };
    let options = TransferOptions {
        mode,
        request_timeout,
        connect_timeout,
        redirect: policy,
        version: client_version(&mut caller, client.as_ref())?,
        tls: tls_settings(&mut caller, client.as_ref())?,
        tls_callbacks: if let (Some(client), Some(runtime)) = (client, runtime_state) {
            handshake::register(&mut caller, client, &layout.address_chars, runtime)?
        } else {
            None
        },
    };
    // A synchronous exchange can overlap earlier asynchronous Java callbacks.
    if let Some(runtime_state) = runtime_state.filter(|state| {
        let host = state(caller.data_mut());
        options.tls_callbacks.is_some()
            || host.stages.active()
            || host.uploads.queue().is_some()
            || host.responses.active()
    }) {
        let source = request.upload();
        let wake = Arc::clone(&runtime_state(caller.data_mut()).stages.ready);
        let tasks = asynchronous::get_or_create(
            &mut caller,
            &client.context("missing HTTP upload client")?,
        )?;
        let job = asynchronous::spawn(tasks, wake, Some(request), options)?;
        let result = job.drive_transfer(&mut caller, runtime_state)?;
        if matches!(result, Err(Error::Tls(_)))
            && let Some(failure) = job.tls_failure(&mut caller, runtime_state)
        {
            return Ok((abi::HTTP_TLS_CALLBACK_FAILURE, Some(failure)));
        }
        if result.is_err()
            && let Some(source) = source
            && let Some(failure) = upload::failure(&mut caller, runtime_state, &source)
        {
            return Ok((abi::HTTP_UPLOAD_FAILURE, Some(failure)));
        }
        return finish_transfer(
            &mut caller,
            layout,
            response,
            byte_template,
            mode,
            result,
            Some(runtime_state),
        );
    }
    let owner = if matches!(mode, abi::HTTP_STREAM | abi::HTTP_PUBLISH)
        || request.prefers_http2(options.version)
    {
        client
            .as_ref()
            .map(|client| asynchronous::get_or_create(&mut caller, client))
            .transpose()?
    } else {
        None
    };
    let result = runtime::in_tokio(transfer(request, options, owner.as_ref()));
    finish_transfer(
        &mut caller,
        layout,
        response,
        byte_template,
        mode,
        result,
        runtime_state,
    )
}

struct RequestLayout {
    original: Rooted<StructRef>,
    uri_object: Rooted<StructRef>,
    uri_text: Rooted<StructRef>,
    address_chars: GuestArray,
    method_text: Rooted<StructRef>,
    fields: GuestArray,
    publisher: Option<Rooted<AnyRef>>,
}

impl RequestLayout {
    fn read<T>(caller: &mut Caller<'_, T>, original: Rooted<StructRef>) -> Result<Self> {
        let uri_object = struct_field(caller, &original, layout::REQUEST_URI)?;
        let uri_text = struct_field(caller, &uri_object, 0)?;
        let address_chars = array_field(&mut *caller, &uri_text, 0)?;
        Ok(Self {
            original,
            uri_object,
            uri_text,
            address_chars,
            method_text: struct_field(caller, &original, layout::REQUEST_METHOD)?,
            fields: array_field(&mut *caller, &original, layout::REQUEST_HEADERS)?,
            publisher: reference_field(caller, &original, layout::REQUEST_PUBLISHER)?,
        })
    }

    fn decode<T>(
        &self,
        caller: &mut Caller<'_, T>,
        runtime: Option<fn(&mut T) -> &mut super::Runtime>,
    ) -> Result<Option<RequestData>> {
        let Some(headers) = request_headers(caller, &self.fields)? else {
            return Ok(None);
        };
        let body = if let Some(publisher) = self.publisher {
            let publisher = publisher
                .as_struct(&*caller)?
                .context("invalid HTTP body publisher layout")?;
            let kind = upload::kind(caller, publisher)?;
            if matches!(kind, abi::HTTP_UPLOAD_STREAM | abi::HTTP_UPLOAD_FLOW) {
                let runtime = runtime.context("missing HTTP streaming runtime")?;
                Some(RequestBody::Stream(upload::register(
                    caller,
                    runtime,
                    publisher,
                    kind == abi::HTTP_UPLOAD_FLOW,
                )?))
            } else {
                let array = array_field(&mut *caller, &publisher, 0)?;
                let offset = publisher
                    .payload_field(&mut *caller, 1)?
                    .i32()
                    .context("invalid HTTP body offset")?;
                let length = publisher
                    .payload_field(&mut *caller, 2)?
                    .i32()
                    .context("invalid HTTP body length")?;
                Some(RequestBody::Bytes(payload(
                    &mut *caller,
                    &array,
                    offset,
                    length,
                )?))
            }
        } else {
            None
        };
        let address = string(caller, &self.address_chars)?;
        let method_chars = array_field(&mut *caller, &self.method_text, 0)?;
        let method = string(caller, &method_chars)?;
        let version = version_field(
            caller,
            &self.original,
            layout::REQUEST_VERSION,
            abi::HTTP_VERSION_UNSPECIFIED,
        )?;
        Ok(
            RequestData::new(address, &method, headers, body).map(|mut request| {
                request.version = version;
                request
            }),
        )
    }
}

fn finish_transfer<T>(
    caller: &mut Caller<'_, T>,
    request: RequestLayout,
    response: Rooted<StructRef>,
    byte_template: GuestArray,
    mode: i32,
    result: std::result::Result<Transfer, Error>,
    runtime: Option<fn(&mut T) -> &mut super::Runtime>,
) -> Result<(i32, Option<Rooted<StructRef>>)> {
    let response_type = response.ty(&*caller)?;
    let has_session = response_type
        .payload_field(layout::RESPONSE_SSL_SESSION as usize)
        .is_some();
    let has_version = response_type
        .payload_field(layout::RESPONSE_VERSION as usize)
        .is_some();
    let response_fields =
        layout::RESPONSE_SSL_SESSION as usize + usize::from(has_session) + usize::from(has_version);
    let Transfer { hops, body } = match result {
        Ok(result) => result,
        Err(error) => return Ok((error_status(error, has_session), None)),
    };
    let RequestLayout {
        original,
        uri_object,
        uri_text,
        address_chars,
        method_text,
        fields,
        publisher,
    } = request;
    let headers_template = struct_field(caller, &response, layout::RESPONSE_HEADERS)?;
    let ssl_session = if has_session {
        Some(struct_field(
            caller,
            &response,
            layout::RESPONSE_SSL_SESSION,
        )?)
    } else {
        None
    };
    let timeout = reference_field(&mut *caller, &original, layout::REQUEST_TIMEOUT)?;
    let request_fields = layout::REQUEST_VERSION as usize
        + usize::from(
            original
                .ty(&*caller)?
                .payload_field(layout::REQUEST_VERSION as usize)
                .is_some(),
        );
    let last = hops.len() - 1;
    let mut body = Some(body);
    let mut previous = None;
    for (index, hop) in hops.into_iter().enumerate() {
        let request = if index == 0 {
            original
        } else {
            let chars = char_array(caller, &address_chars, hop.request.address.encode_utf16())?;
            let address = struct_like(caller, &uri_text, &[entry(chars)])?;
            // A redirect URI has no cached URL. Older artifacts only store the text.
            let uri_fields = 1 + usize::from(uri_object.ty(&*caller)?.payload_field(1).is_some());
            let uri_payload = [structure(address), Val::AnyRef(None)];
            let uri = struct_like(caller, &uri_object, &uri_payload[..uri_fields])?;
            let chars = char_array(
                caller,
                &address_chars,
                hop.request.method.as_str().encode_utf16(),
            )?;
            let method = struct_like(caller, &method_text, &[entry(chars)])?;
            let sent = header_arrays(caller, &fields, &address_chars, &hop.request.headers)?;
            let publisher = publisher.filter(|_| hop.request.body.is_some());
            let fields = [
                structure(uri),
                structure(method),
                Val::AnyRef(publisher),
                entry(sent),
                Val::AnyRef(timeout),
                Val::I32(hop.request.version),
            ];
            struct_like(caller, &original, &fields[..request_fields])?
        };
        let response_body = if index == last {
            let body = body.take().expect("final response body");
            match (mode, body) {
                (abi::HTTP_STREAM, TransferBody::Stream(body)) => {
                    let template = struct_field(caller, &response, layout::RESPONSE_BODY)?;
                    let reference = ExternRef::new(&mut *caller, body)?;
                    structure(struct_like(
                        caller,
                        &template,
                        &[Val::ExternRef(Some(reference))],
                    )?)
                }
                (abi::HTTP_PUBLISH, TransferBody::Publisher(body)) => {
                    let template = struct_field(caller, &response, layout::RESPONSE_BODY)?;
                    let reference = ExternRef::new(&mut *caller, body)?;
                    structure(struct_like(
                        caller,
                        &template,
                        &[Val::ExternRef(Some(reference))],
                    )?)
                }
                (abi::HTTP_TEXT, TransferBody::Buffered(body)) => {
                    let chars = char_array(caller, &address_chars, decode(&hop.headers, &body))?;
                    structure(struct_like(caller, &uri_text, &[entry(chars)])?)
                }
                (abi::HTTP_BYTES, TransferBody::Buffered(body)) => {
                    entry(bytes_array(&mut *caller, &byte_template, &body)?)
                }
                _ => Val::AnyRef(None),
            }
        } else {
            Val::AnyRef(None)
        };
        let received = header_arrays(caller, &fields, &address_chars, &hop.headers)?;
        let header_fields = [entry(received), Val::AnyRef(None)];
        let count = headers_template.ty(&*caller)?.payload_fields().len();
        ensure!((1..=2).contains(&count), "invalid HTTP header layout");
        let headers = struct_like(caller, &headers_template, &header_fields[..count])?;
        let session = match (ssl_session.as_ref(), hop.session) {
            (Some(template), Some(session)) => structure(super::crypto::session::guest(
                caller,
                session,
                template,
                &uri_text,
                &address_chars,
                runtime,
                false,
            )?),
            _ => Val::AnyRef(None),
        };
        let fields = [
            Val::I32(i32::from(hop.status)),
            response_body,
            structure(request),
            structure(headers),
            Val::AnyRef(previous.map(|response: Rooted<StructRef>| response.to_anyref())),
            session,
            Val::I32(hop.version),
        ];
        previous = Some(struct_like(caller, &response, &fields[..response_fields])?);
    }
    Ok((0, previous))
}

fn check_mode(mode: i32, stream: bool) -> Result<()> {
    ensure!(
        matches!(mode, abi::HTTP_TEXT | abi::HTTP_BYTES | abi::HTTP_DISCARD)
            || stream && matches!(mode, abi::HTTP_STREAM | abi::HTTP_PUBLISH),
        "invalid HTTP body mode"
    );
    Ok(())
}

fn check_policy(policy: i32) -> Result<()> {
    ensure!(
        matches!(
            policy,
            abi::HTTP_REDIRECT_NEVER | abi::HTTP_REDIRECT_ALWAYS | abi::HTTP_REDIRECT_NORMAL
        ),
        "invalid HTTP redirect policy"
    );
    Ok(())
}

struct RequestData {
    address: String,
    uri: Uri,
    method: Method,
    headers: HeaderMap,
    body: Option<RequestBody>,
    version: i32,
}

#[derive(Clone)]
enum RequestBody {
    Bytes(Bytes),
    Stream(Arc<upload::Source>),
}

impl RequestData {
    fn new(
        address: String,
        method: &str,
        headers: HeaderMap,
        body: Option<RequestBody>,
    ) -> Option<Self> {
        let uri = uri(&address)?;
        let method = method.parse::<Method>().ok()?;
        (method != Method::CONNECT).then_some(Self {
            address,
            uri,
            method,
            headers,
            body,
            version: abi::HTTP_VERSION_UNSPECIFIED,
        })
    }

    fn upload(&self) -> Option<Arc<upload::Source>> {
        match &self.body {
            Some(RequestBody::Stream(source)) => Some(Arc::clone(source)),
            _ => None,
        }
    }

    fn prefers_http2(&self, fallback: i32) -> bool {
        let version = if self.version == abi::HTTP_VERSION_UNSPECIFIED {
            fallback
        } else {
            self.version
        };
        version == abi::HTTP_VERSION_2
    }

    async fn outgoing(
        &self,
    ) -> std::result::Result<(Request<WasiBody>, Option<upload::Lease>), Error> {
        let full = |bytes| {
            Full::new(bytes)
                .map_err(|never| -> Error { match never {} })
                .boxed_unsync()
        };
        let (body, upload, length) = match &self.body {
            Some(RequestBody::Stream(source)) => {
                let (body, lease, length) = source.body().await?;
                (body, Some(lease), length)
            }
            Some(RequestBody::Bytes(bytes)) => {
                (full(bytes.clone()), None, Some(bytes.len() as u64))
            }
            None => (full(Bytes::new()), None, None),
        };
        let mut request = Request::new(body);
        *request.method_mut() = self.method.clone();
        *request.uri_mut() = self.uri.clone();
        *request.headers_mut() = self.headers.clone();
        let authority = self.uri.authority().ok_or(Error::HttpRequestUriInvalid)?;
        let host =
            HeaderValue::from_str(authority.as_str()).map_err(|_| Error::HttpRequestUriInvalid)?;
        request.headers_mut().insert(header::HOST, host);
        if let Some(length) = length {
            request
                .headers_mut()
                .insert(header::CONTENT_LENGTH, HeaderValue::from(length));
        }
        Ok((request, upload))
    }
}

struct Transfer {
    hops: Vec<Hop>,
    body: TransferBody,
}

enum TransferBody {
    Buffered(Vec<u8>),
    Stream(Arc<IncomingBody>),
    Publisher(Arc<response::Publisher>),
}

struct Hop {
    request: RequestData,
    status: u16,
    headers: HeaderMap,
    session: Option<Session>,
    version: i32,
}

struct TransferOptions {
    mode: i32,
    request_timeout: i64,
    connect_timeout: i64,
    redirect: i32,
    version: i32,
    tls: ClientTls,
    tls_callbacks: Option<Arc<handshake::Source>>,
}

async fn transfer(
    mut request: RequestData,
    settings: TransferOptions,
    owner: Option<&Arc<ClientTasks>>,
) -> std::result::Result<Transfer, Error> {
    let TransferOptions {
        mode,
        request_timeout,
        connect_timeout,
        redirect,
        version,
        tls,
        tls_callbacks,
    } = settings;
    let deadline = (request_timeout > 0).then(|| Duration::from_nanos(request_timeout as u64));
    let options = RequestOptions {
        connect_timeout: (connect_timeout > 0)
            .then(|| Duration::from_nanos(connect_timeout as u64)),
        ..RequestOptions::default()
    };
    let mut hops = Vec::new();
    loop {
        let attempt = hops.len() + 1;
        let exchange = async {
            let (outgoing, mut upload) = request.outgoing().await?;
            let prefer_http2 = request.prefers_http2(version);
            let (response, connection, session) = if outgoing.uri().scheme_str() == Some("https") {
                let (response, connection, session) = http_tls::send(
                    outgoing,
                    options,
                    &tls,
                    prefer_http2,
                    owner.map(|client| &client.https),
                    tls_callbacks.as_deref(),
                )
                .await?;
                (response, connection, Some(session))
            } else if prefer_http2 {
                let (response, connection) =
                    cleartext::send(outgoing, options, owner.map(|client| &client.cleartext))
                        .await?;
                let connection = connection.map(|driver| {
                    let lease = upload.take();
                    let driver: Driver = Box::pin(async move {
                        let _lease = lease;
                        driver.await
                    });
                    driver
                });
                (response, connection, None)
            } else {
                let (response, connection) = http_tls::send_cleartext(outgoing, options).await?;
                (response, Some(connection), None)
            };
            drop(upload);
            let connection = connection.map(runtime::spawn);
            let (parts, stream) = response.into_parts();
            let status = parts.status.as_u16();
            let negotiated_version = match parts.version {
                Version::HTTP_2 => abi::HTTP_VERSION_2,
                _ => abi::HTTP_VERSION_1_1,
            };
            let next = redirect::next(&request, status, &parts.headers, redirect, attempt)?;
            let hop = Hop {
                request,
                status,
                headers: parts.headers,
                session,
                version: negotiated_version,
            };
            if next.is_none() && matches!(mode, abi::HTTP_STREAM | abi::HTTP_PUBLISH) {
                let transport = IncomingTransport::new(stream, connection);
                let owner = owner.ok_or(Error::HttpProtocolError)?;
                let body = if mode == abi::HTTP_PUBLISH {
                    TransferBody::Publisher(owner.publisher(transport)?)
                } else {
                    TransferBody::Stream(owner.stream(transport)?)
                };
                return Ok((hop, next, body));
            }
            let mut body = Vec::new();
            if next.is_none() {
                let mut frames = BodyFrames::new(stream);
                loop {
                    let chunk = frames.read(usize::MAX).await?;
                    if chunk.is_empty() {
                        break;
                    }
                    if mode != abi::HTTP_DISCARD {
                        if chunk.len() > i32::MAX as usize - body.len()
                            || body.try_reserve(chunk.len()).is_err()
                        {
                            return Err(Error::HttpResponseBodySize(Some(
                                (body.len() + chunk.len()) as u64,
                            )));
                        }
                        body.extend_from_slice(&chunk);
                    }
                }
            }
            Ok((hop, next, TransferBody::Buffered(body)))
        };
        let (hop, next, body) = if let Some(deadline) = deadline {
            tokio::time::timeout(deadline, exchange)
                .await
                .map_err(|_| Error::HttpResponseTimeout)??
        } else {
            exchange.await?
        };
        hops.push(hop);
        match next {
            Some(next) => request = next,
            None => return Ok(Transfer { hops, body }),
        }
    }
}

fn error_status(error: Error, ssl_exception: bool) -> i32 {
    match error {
        Error::Tls(_) if ssl_exception => abi::HTTP_TLS_FAILURE,
        Error::ConnectionTimeout => abi::HTTP_CONNECT_TIMEOUT,
        Error::ConnectionReadTimeout | Error::HttpResponseTimeout => abi::HTTP_TIMEOUT,
        _ => abi::HTTP_IO_ERROR,
    }
}

fn client_version<T>(
    caller: &mut Caller<'_, T>,
    client: Option<&Rooted<StructRef>>,
) -> Result<i32> {
    match client {
        Some(client) => version_field(
            caller,
            client,
            layout::CLIENT_VERSION,
            abi::HTTP_VERSION_1_1,
        ),
        None => Ok(abi::HTTP_VERSION_1_1),
    }
}

fn version_field<T>(
    caller: &mut Caller<'_, T>,
    object: &Rooted<StructRef>,
    field: u32,
    default: i32,
) -> Result<i32> {
    if object.ty(&*caller)?.payload_field(field as usize).is_none() {
        return Ok(default);
    }
    object
        .payload_field(caller, field as usize)?
        .i32()
        .context("invalid HTTP version field")
}

fn tls_settings<T>(
    caller: &mut Caller<'_, T>,
    client: Option<&Rooted<StructRef>>,
) -> Result<ClientTls> {
    let Some(client) = client else {
        return Ok(ClientTls::default());
    };
    if client
        .ty(&*caller)?
        .payload_field(layout::CLIENT_SSL_CONTEXT as usize)
        .is_none()
    {
        // Earlier artifacts used the platform default without carrying a Java SSLContext.
        return Ok(ClientTls::default());
    }
    let context = struct_field(caller, client, layout::CLIENT_SSL_CONTEXT)?;
    let handle = context.payload_field(&mut *caller, 0)?;
    let handle = handle
        .externref()
        .flatten()
        .context("missing SSLContext state")?;
    let context = super::crypto::ssl_context(caller, handle)?;

    let parameters = struct_field(caller, client, layout::CLIENT_SSL_PARAMETERS)?;
    let protocols = reference_field(&mut *caller, &parameters, 0)?
        .map(|array| {
            array
                .as_array(&*caller)?
                .context("invalid TLS protocol array")
        })
        .transpose()?;
    let protocols = protocols
        .map(|array| protocol_mask(caller, &array))
        .transpose()?;
    let ciphers = if parameters
        .ty(&*caller)?
        .payload_field(jca::PARAMETERS_CIPHERS)
        .is_some()
    {
        let ciphers = reference_field(&mut *caller, &parameters, jca::PARAMETERS_CIPHERS as u32)?;
        if let Some(ciphers) = ciphers {
            let ciphers = ciphers
                .as_array(&*caller)?
                .context("invalid TLS cipher suite array")?;
            let names = super::crypto::strings(caller, &ciphers)?;
            Some(
                context
                    .as_ref()
                    .and_then(|(native, _)| {
                        crate::runtime_cli::tls::CipherSuites::available(
                            native,
                            jca::TLS_1_2 | jca::TLS_1_3,
                            true,
                        )
                        .ok()
                        .and_then(|available| available.select(&names))
                    })
                    .unwrap_or_default(),
            )
        } else {
            None
        }
    } else {
        None
    };
    let server_names = super::crypto::server_names(caller, &parameters)?;
    Ok(ClientTls {
        context: ClientContext::Java(context),
        protocols,
        ciphers,
        server_names,
    })
}

fn protocol_mask<T>(caller: &mut Caller<'_, T>, protocols: &GuestArray) -> Result<i32> {
    let mut enabled = 0;
    for index in 0..protocols.len(&*caller)? {
        let value = protocols.get(&mut *caller, index)?;
        let Some(value) = value.anyref().flatten() else {
            return Ok(0);
        };
        let value = value
            .as_struct(&*caller)?
            .context("invalid TLS protocol string")?;
        let chars = array_field(&mut *caller, &value, 0)?;
        enabled |= match string(caller, &chars)?.as_str() {
            "TLSv1.2" => jca::TLS_1_2,
            "TLSv1.3" => jca::TLS_1_3,
            _ => return Ok(0),
        };
    }
    Ok(enabled)
}

fn request_headers<T>(
    caller: &mut Caller<'_, T>,
    fields: &GuestArray,
) -> Result<Option<HeaderMap>> {
    let mut headers = HeaderMap::new();
    for (name, value) in pair_arrays(caller, fields)? {
        let Some((name, value)) = header(caller, &name, &value)? else {
            return Ok(None);
        };
        headers.append(name, value);
    }
    Ok(Some(headers))
}

fn payload(
    mut caller: impl AsContextMut,
    body: &GuestArray,
    offset: i32,
    length: i32,
) -> Result<Bytes> {
    let bytes = GuestBytes::new(caller.as_context(), body, offset, length)?;
    let mut data = vec![0; bytes.len()];
    bytes.copy_to(caller.as_context_mut(), 0, &mut data)?;
    Ok(Bytes::from(data))
}

fn header_arrays<T>(
    caller: &mut Caller<'_, T>,
    fields: &GuestArray,
    chars: &GuestArray,
    headers: &HeaderMap,
) -> Result<GuestArray> {
    let mut pairs = Vec::with_capacity(headers.len() * 2);
    for (name, value) in headers {
        for text in [name.as_str().as_bytes(), value.as_bytes()] {
            let chars = char_array(caller, chars, text.iter().map(|&byte| u16::from(byte)))?;
            pairs.push(entry(chars));
        }
    }
    array(caller, fields, &pairs)
}

fn reference_field(
    caller: impl AsContextMut,
    object: &Rooted<StructRef>,
    index: u32,
) -> Result<Option<Rooted<AnyRef>>> {
    let value = object.payload_field(caller, index as usize)?;
    Ok(value
        .anyref()
        .context("invalid HTTP object field")?
        .copied())
}

fn struct_field<T>(
    caller: &mut Caller<'_, T>,
    object: &Rooted<StructRef>,
    index: u32,
) -> Result<Rooted<StructRef>> {
    reference_field(&mut *caller, object, index)?
        .context("missing HTTP object field")?
        .as_struct(caller)?
        .context("invalid HTTP object layout")
}

fn array_field(
    mut caller: impl AsContextMut,
    object: &Rooted<StructRef>,
    index: u32,
) -> Result<GuestArray> {
    reference_field(caller.as_context_mut(), object, index)?
        .context("missing HTTP array field")?
        .as_array(caller.as_context())?
        .context("invalid HTTP array field")
}

fn struct_like<T>(
    caller: &mut Caller<'_, T>,
    template: &Rooted<StructRef>,
    fields: &[Val],
) -> Result<Rooted<StructRef>> {
    let ty = template.ty(&*caller)?;
    let allocator = PayloadAllocator::new(&mut *caller, ty);
    PayloadAllocator::allocate(caller, &allocator, fields)
}

fn structure(reference: Rooted<StructRef>) -> Val {
    Val::AnyRef(Some(reference.to_anyref()))
}

fn uri(text: &str) -> Option<Uri> {
    let bytes = text.as_bytes();
    use std::fmt::Write;
    let mut ascii = String::with_capacity(bytes.len());
    for (index, &byte) in bytes.iter().enumerate() {
        match byte {
            0..=32 | 127 | b'\\' => return None,
            b'%' if !bytes
                .get(index + 1..index + 3)?
                .iter()
                .all(u8::is_ascii_hexdigit) =>
            {
                return None;
            }
            128..=255 => write!(&mut ascii, "%{byte:02X}").ok()?,
            _ => ascii.push(char::from(byte)),
        }
    }
    http_uri(ascii.split_once('#').map_or(ascii.as_str(), |(uri, _)| uri))
}

fn http_uri(ascii: &str) -> Option<Uri> {
    let uri = ascii.parse::<Uri>().ok()?;
    let authority = uri.authority()?;
    (matches!(uri.scheme_str(), Some("http" | "https"))
        && !authority.as_str().contains('@')
        && !authority.host().is_empty()
        && !authority.host().contains('%'))
    .then_some(uri)
}

fn header<T>(
    caller: &mut Caller<'_, T>,
    name: &GuestArray,
    value: &GuestArray,
) -> Result<Option<(HeaderName, HeaderValue)>> {
    let name = string(caller, name)?;
    let Ok(name) = name.parse::<HeaderName>() else {
        return Ok(None);
    };
    if matches!(
        name.as_str(),
        "connection" | "content-length" | "expect" | "host" | "upgrade"
    ) {
        return Ok(None);
    }
    let bytes: std::result::Result<Vec<_>, _> = units(caller, value)?
        .into_iter()
        .map(u8::try_from)
        .collect();
    Ok(bytes
        .ok()
        .and_then(|value| HeaderValue::from_bytes(&value).ok())
        .map(|value| (name, value)))
}

fn decode(headers: &HeaderMap, body: &[u8]) -> Vec<u16> {
    let content_type = headers.get(header::CONTENT_TYPE).map(|value| {
        value.to_str().map(Cow::Borrowed).unwrap_or_else(|_| {
            Cow::Owned(value.as_bytes().iter().copied().map(char::from).collect())
        })
    });
    content_charset(content_type.as_deref().unwrap_or_default())
        .decode(body)
        .encode_utf16()
        .collect()
}

fn content_charset(content_type: &str) -> Encoding {
    charset_parameter(content_type)
        .and_then(Encoding::open)
        .unwrap_or(Encoding::Utf8)
}

pub(in crate::runtime_cli) fn charset_parameter(content_type: &str) -> Option<&str> {
    let fields = content_type
        .split_once(';')
        .map_or(content_type, |(_, fields)| fields);
    let (mut quoted, mut escaped) = (false, false);
    fields
        .split(|ch| {
            if escaped {
                escaped = false;
            } else if ch == '"' {
                quoted = !quoted;
            } else if quoted && ch == '\\' {
                escaped = true;
            } else if !quoted && ch == ';' {
                return true;
            }
            false
        })
        .find_map(|field| {
            let (key, value) = field.split_once('=')?;
            key.trim()
                .eq_ignore_ascii_case("charset")
                .then(|| value.trim().trim_matches('"'))
        })
}

fn first_header<T>(
    caller: &mut Caller<'_, T>,
    pairs: &GuestArray,
    wanted: &str,
) -> Result<Option<GuestArray>> {
    for (name, value) in pair_arrays(caller, pairs)? {
        if string(caller, &name)?.eq_ignore_ascii_case(wanted) {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

fn pair_arrays<T>(
    caller: &mut Caller<'_, T>,
    pairs: &GuestArray,
) -> Result<Vec<(GuestArray, GuestArray)>> {
    ensure!(
        matches!(
            pairs.ty(&*caller)?.element_type(),
            StorageType::ValType(ValType::Ref(_))
        ),
        "HTTP headers must be a reference array"
    );
    let entries: Vec<_> = pairs.elems(&mut *caller)?.collect();
    ensure!(
        entries.len() % 2 == 0,
        "HTTP header pairs must contain names and values"
    );
    let as_array = |entry: &Val| -> Result<GuestArray> {
        entry
            .anyref()
            .flatten()
            .context("HTTP header must be a non-null character array")?
            .as_array(&*caller)?
            .context("HTTP header must be a character array")
    };
    entries
        .chunks_exact(2)
        .map(|pair| Ok((as_array(&pair[0])?, as_array(&pair[1])?)))
        .collect()
}

fn entry(array: GuestArray) -> Val {
    Val::AnyRef(Some(array.into()))
}

pub(super) fn units<T>(caller: &mut Caller<'_, T>, text: &GuestArray) -> Result<Vec<u16>> {
    ensure!(
        matches!(text.ty(&*caller)?.element_type(), StorageType::I16),
        "HTTP text must be a character array"
    );
    Ok(text
        .elems(caller)?
        .map(|unit| unit.unwrap_i32() as u16)
        .collect())
}

pub(in crate::runtime_cli) fn string<T>(
    caller: &mut Caller<'_, T>,
    text: &GuestArray,
) -> Result<String> {
    Ok(String::from_utf16_lossy(&units(caller, text)?))
}

pub(super) fn array(
    mut caller: impl AsContextMut,
    template: &GuestArray,
    values: &[Val],
) -> Result<GuestArray> {
    let ty = template.ty(caller.as_context())?;
    let allocator = ArrayRefPre::new(caller.as_context_mut(), ty);
    ArrayRef::new_fixed(caller, &allocator, values)
}

pub(in crate::runtime_cli) fn char_array(
    caller: &mut impl AsContextMut,
    template: &GuestArray,
    units: impl IntoIterator<Item = u16>,
) -> Result<GuestArray> {
    let values: Vec<_> = units
        .into_iter()
        .map(|unit| Val::I32(i32::from(unit)))
        .collect();
    array(caller, template, &values)
}
