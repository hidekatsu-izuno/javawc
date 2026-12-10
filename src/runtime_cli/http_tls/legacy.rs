//! A URLConnection separates establishment, HTTP request and blocking reads.

pub(in crate::runtime_cli) use super::response_head::ReadGate;
use super::{
    response_head::{Capture, ReadTimeout, RecordIo},
    *,
};

#[derive(Clone, Copy, Default)]
pub(in crate::runtime_cli) struct Timeouts {
    connect: Option<Duration>,
    read: Option<Duration>,
}

impl Timeouts {
    pub(in crate::runtime_cli) fn new(connect: i32, read: i32) -> Self {
        Self {
            connect: (connect > 0).then(|| Duration::from_millis(connect as u64)),
            read: (read > 0).then(|| Duration::from_millis(read as u64)),
        }
    }
}

pub(in crate::runtime_cli) struct Connection {
    transport: Transport,
    read_timeout: Option<Duration>,
    peer: Option<std::net::IpAddr>,
}

enum Transport {
    Plain(TcpStream),
    Tls(SslStream<RecordIo<TcpStream>>, Session),
}

impl Connection {
    pub(in crate::runtime_cli) async fn connect(
        uri: &Uri,
        timeouts: Timeouts,
    ) -> Result<Self, Error> {
        let authority = uri.authority().ok_or(Error::HttpRequestUriInvalid)?;
        let tls = uri.scheme_str() == Some("https");
        let host = tls::host_name(authority.host());
        let port = authority.port_u16().unwrap_or(if tls { 443 } else { 80 });
        let connect = local_address::connect(host, port, None);
        let socket = if let Some(delay) = timeouts.connect {
            time::timeout(delay, connect)
                .await
                .map_err(|_| Error::ConnectionTimeout)??
        } else {
            connect.await?
        };
        let peer = socket.peer_addr().ok().map(|address| address.ip());
        let transport = if tls {
            let timeout = ReadTimeout::new(timeouts.read);
            let config = ClientTls::default();
            let (mut socket, session) = secure_stream(
                RecordIo::new(socket, None, timeout.clone()),
                host,
                port,
                &config,
                false,
                None,
            )
            .await
            .map_err(|error| {
                if timeout.as_ref().is_some_and(ReadTimeout::expired) {
                    Error::Tls(io::Error::from(io::ErrorKind::TimedOut))
                } else {
                    error
                }
            })?;
            socket.get_mut().finish_timeout();
            Transport::Tls(socket, session)
        } else {
            Transport::Plain(socket)
        };
        Ok(Self {
            transport,
            read_timeout: timeouts.read,
            peer,
        })
    }

    pub(in crate::runtime_cli) fn peer(&self) -> Option<std::net::IpAddr> {
        self.peer
    }

    pub(in crate::runtime_cli) fn read_timeout(&self) -> Option<Duration> {
        self.read_timeout
    }

    pub(in crate::runtime_cli) async fn send(
        self,
        mut request: Request<WasiBody>,
        gate: Option<ReadGate>,
    ) -> Result<(Response<WasiBody>, Driver, Option<Session>), Error> {
        prepare_http1(&mut request, false)?;
        match self.transport {
            Transport::Plain(socket) => {
                let (response, driver) = send(socket, request, self.read_timeout, gate).await?;
                Ok((response, driver, None))
            }
            Transport::Tls(socket, session) => {
                let (response, driver) = send(socket, request, self.read_timeout, gate).await?;
                Ok((response, driver, Some(session)))
            }
        }
    }
}

async fn send<S: AsyncRead + AsyncWrite + Send + Unpin + 'static>(
    socket: S,
    request: Request<WasiBody>,
    read_timeout: Option<Duration>,
    gate: Option<ReadGate>,
) -> Result<(Response<WasiBody>, Driver), Error> {
    let capture = Capture::new();
    let timeout = ReadTimeout::new(read_timeout).map(|timeout| timeout.with_gate(gate));
    let io = TokioIo::new(RecordIo::new(
        socket,
        Some(capture.clone()),
        timeout.clone(),
    ));
    let (mut sender, connection) = http1::handshake(io).await.map_err(http_error)?;
    let mut driver = drive(connection);
    let head = async {
        let mut request = pin!(sender.send_request(request));
        tokio::select! {
            head = &mut request => Ok((head.map_err(http_error)?, Some(driver))),
            result = &mut driver => {
                result?;
                Ok((request.await.map_err(http_error)?, None))
            }
        }
    };
    let (mut response, driver) = head
        .await
        .map_err(|error| read_error(error, timeout.as_ref()))?;
    capture.attach(&mut response);
    let response =
        ConnectionLabel::new().attach(response.map(|body| body.map_err(http_error).boxed_unsync()));
    Ok((
        response,
        driver.unwrap_or_else(|| Box::pin(async { Ok(()) })),
    ))
}

fn read_error(error: Error, timeout: Option<&ReadTimeout>) -> Error {
    if timeout.is_some_and(ReadTimeout::expired) {
        Error::ConnectionReadTimeout
    } else {
        error
    }
}
