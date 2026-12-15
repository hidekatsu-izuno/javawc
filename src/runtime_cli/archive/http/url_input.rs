//! Read ordinary URL bodies through the existing streaming HTTP transport.

use super::*;
use http_tls::legacy;

pub(super) const COOKIE_CALLBACK_FAILED: i32 = i32::MIN;

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut super::super::Runtime,
) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::OpenHttpUrl.name(),
        move |mut caller: Caller<'_, T>, source: GuestArray, release: i32| {
            let text = string(&mut caller, &source)?;
            let agent = request_headers::url_user_agent(runtime(caller.data_mut()), release);
            match runtime::in_tokio(fetch_async(
                &text,
                release,
                &Method::GET,
                HeaderMap::new(),
                true,
                agent,
                None,
                None,
            )) {
                Ok(response) if response.status < 400 => Ok((
                    response.status,
                    Some(ExternRef::new(&mut caller, response.body)?),
                )),
                Ok(response) => Ok((response.status, None)),
                Err(status) => Ok((status, None)),
            }
        },
    )?;
    Ok(())
}

pub(super) struct Received {
    pub(super) status: i32,
    pub(super) headers: HeaderMap,
    pub(super) body: Arc<IncomingBody>,
    pub(super) method: Method,
    pub(super) redirect_location: Option<String>,
    pub(super) response_head: Option<http_tls::ResponseHead>,
    pub(super) retry: i32,
    pub(super) peer: Option<std::net::IpAddr>,
    pub(super) request_headers: HeaderMap,
}

pub(super) struct Legacy {
    pub(super) strict_post: Arc<std::sync::atomic::AtomicBool>,
    pub(super) timeouts: legacy::Timeouts,
    pub(super) prepared: Option<legacy::Connection>,
    pub(super) body: Option<RequestBody>,
    pub(super) read_gate: Option<legacy::ReadGate>,
}

pub(super) fn connect(
    source: &str,
    release: i32,
    timeouts: legacy::Timeouts,
) -> std::result::Result<legacy::Connection, i32> {
    let address = super::super::url::network_address(source, release).ok_or(abi::HTTP_IO_ERROR)?;
    let uri = url_uri(&address).ok_or(abi::HTTP_IO_ERROR)?;
    runtime::in_tokio(legacy::Connection::connect(&uri, timeouts))
        .map_err(|error| legacy_status(error, release))
}

fn legacy_status(error: Error, release: i32) -> i32 {
    if matches!(&error, Error::Tls(error) if error.kind() == std::io::ErrorKind::TimedOut) {
        if release == 8 {
            abi::url_connection::TLS_HANDSHAKE_TIMEOUT
        } else {
            abi::HTTP_TIMEOUT
        }
    } else {
        error_status(error.into(), false)
    }
}

pub(super) fn cookie_address(source: &str, release: i32) -> Option<String> {
    let mut address = super::super::url::network_address(source, release)?;
    if let Some((_, fragment)) = source.split_once('#') {
        address.push('#');
        address.push_str(fragment);
    }
    Some(address)
}

pub(super) fn prepare_headers(headers: &mut HeaderMap, method: &Method, has_body: bool) {
    headers
        .entry(header::ACCEPT)
        .or_insert(HeaderValue::from_static(
            "text/html, image/gif, image/jpeg, */*; q=0.2",
        ));
    if has_body {
        headers.remove(header::TRANSFER_ENCODING);
        headers.remove(header::CONTENT_LENGTH);
        if method != Method::PUT {
            headers
                .entry(header::CONTENT_TYPE)
                .or_insert(HeaderValue::from_static(
                    "application/x-www-form-urlencoded",
                ));
        }
    }
}

pub(super) async fn fetch_async(
    source: &str,
    release: i32,
    method: &Method,
    mut headers: HeaderMap,
    follow: bool,
    user_agent: HeaderValue,
    mut legacy: Option<Legacy>,
    cookie_source: Option<Arc<cookies::Source>>,
) -> std::result::Result<Received, i32> {
    let address = if cookie_source.is_some() {
        cookie_address(source, release)
    } else {
        super::super::url::network_address(source, release)
    }
    .ok_or(abi::HTTP_IO_ERROR)?;
    let body = legacy.as_mut().and_then(|legacy| legacy.body.take());
    let streaming = legacy
        .as_ref()
        .is_some_and(|legacy| legacy.read_gate.is_some());
    prepare_headers(&mut headers, method, body.is_some());
    let target = url_uri(&address).ok_or(abi::HTTP_IO_ERROR)?;
    let request = RequestData::from_transport(
        address,
        (target, TargetForm::default()),
        method.as_str(),
        headers,
        body,
    )
    .ok_or(abi::HTTP_IO_ERROR)?;
    let client = Arc::new(ClientTasks::default());
    let Transfer { mut hops, body } = transfer(
        request,
        TransferOptions {
            push: None,
            mode: abi::HTTP_STREAM,
            release: 0,
            request_timeout: 0,
            connect_timeout: 0,
            redirect: if follow && !streaming {
                abi::HTTP_REDIRECT_URL
            } else {
                abi::HTTP_REDIRECT_NEVER
            },
            version: abi::HTTP_VERSION_1_1,
            retry_limit: None,
            replay: super::Replay::Disabled,
            retry_connect: None,
            retry_unprocessed: false,
            observe_chunk_control: false,
            interim_limit: 0,
            header_limit: 0,
            receive_settings: None,
            tls: ClientTls::default(),
            local_address: None,
            user_agent: Some(user_agent),
            tls_callbacks: None,
            cookies: cookie_source,
            legacy,
        },
        Some(&client),
        None,
    )
    .await
    .map_err(|error| match error {
        super::TransferError::Transport(error) => legacy_status(error, release),
        super::TransferError::CookieCallback { .. } => COOKIE_CALLBACK_FAILED,
        super::TransferError::MalformedLocation(_)
        | super::TransferError::MissingAuthority
        | super::TransferError::InvalidEndpoint(_)
        | super::TransferError::MissingLocation
        | super::TransferError::RetryLimit
        | super::TransferError::BodyEof(_)
        | super::TransferError::RetryLimitAfterConnect
        | super::TransferError::Unprocessed { .. }
        | super::TransferError::Refused { .. }
        | super::TransferError::RetryLimitAfterNoHead
        | super::TransferError::NoResponseHead(_)
        | super::TransferError::Protocol(_) => abi::HTTP_IO_ERROR,
    })?;
    let hop = hops.pop().expect("URL response");
    let TransferBody::Stream(body) = body else {
        return Err(abi::HTTP_IO_ERROR);
    };
    let retry = if streaming {
        match hop.status {
            401 => abi::url_output::RETRY_ORIGIN,
            407 => abi::url_output::RETRY_PROXY,
            status
                if follow
                    && redirect::next(
                        &hop.request,
                        status,
                        &hop.headers,
                        hop.header_text,
                        abi::HTTP_REDIRECT_URL,
                        false,
                        1,
                        redirect::DEFAULT_ATTEMPTS,
                    )
                    .is_ok_and(|next| next.is_some()) =>
            {
                abi::url_output::RETRY_REDIRECT
            }
            _ => 0,
        }
    } else {
        0
    };
    Ok(Received {
        status: i32::from(hop.status),
        headers: hop.headers,
        body,
        method: hop.request.method,
        redirect_location: (!hops.is_empty()).then_some(hop.request.address),
        response_head: hop.response_head,
        retry,
        peer: hop.peer,
        request_headers: hop.request.headers,
    })
}
