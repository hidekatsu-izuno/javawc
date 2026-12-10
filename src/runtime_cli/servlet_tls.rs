//! TLS transport for the binary Servlet listener.

use std::{path::Path, pin::Pin};

use anyhow::{Context, Result};
use openssl::ssl::{AlpnError, Ssl, SslAcceptor, SslFiletype, SslMethod, select_next_proto};
use tokio::net::TcpStream;
use tokio_openssl::SslStream;

#[derive(Clone)]
pub(super) struct Tls(SslAcceptor);

pub(super) enum Protocol {
    Http1,
    Http2,
}

impl Tls {
    pub(super) fn load(certificate: &Path, key: &Path) -> Result<Self> {
        let mut acceptor = SslAcceptor::mozilla_intermediate_v5(SslMethod::tls_server())?;
        acceptor
            .set_certificate_chain_file(certificate)
            .with_context(|| {
                format!(
                    "loading Servlet TLS certificate chain {}",
                    certificate.display()
                )
            })?;
        acceptor
            .set_private_key_file(key, SslFiletype::PEM)
            .with_context(|| format!("loading Servlet TLS private key {}", key.display()))?;
        acceptor
            .check_private_key()
            .context("checking Servlet TLS certificate and private key match")?;
        acceptor.set_alpn_select_callback(|_, offered| {
            select_next_proto(b"\x02h2\x08http/1.1", offered).ok_or(AlpnError::ALERT_FATAL)
        });
        Ok(Self(acceptor.build()))
    }

    pub(super) async fn accept(
        &self,
        socket: TcpStream,
    ) -> Result<(SslStream<TcpStream>, Protocol)> {
        let ssl = Ssl::new(self.0.context())?;
        let mut stream = SslStream::new(ssl, socket)?;
        Pin::new(&mut stream).accept().await?;
        let protocol = match stream.ssl().selected_alpn_protocol() {
            Some(b"h2") => Protocol::Http2,
            _ => Protocol::Http1,
        };
        Ok((stream, protocol))
    }
}
