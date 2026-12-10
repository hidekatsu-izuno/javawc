//! Operator-configured HTTPS redirect target for a cleartext Servlet listener.

use anyhow::{Context, Result, ensure};
use hyper::{Uri, http::uri::PathAndQuery};

pub(super) struct HttpsRedirect {
    origin: String,
}

impl HttpsRedirect {
    pub(super) fn parse(value: &str) -> Result<Self> {
        let uri: Uri = value.parse().context("invalid HTTPS redirect origin")?;
        ensure!(
            uri.scheme_str() == Some("https")
                && uri.path() == "/"
                && uri.query().is_none()
                && !value.contains('#'),
            "the HTTPS redirect origin must be https://HOST[:PORT]"
        );
        let authority = uri
            .authority()
            .context("the HTTPS redirect origin requires a host")?;
        let host = authority.host();
        ensure!(
            !host.is_empty()
                && !authority.as_str().contains('@')
                && (authority.as_str() == host
                    || authority.port_u16().is_some_and(|port| port != 0)),
            "invalid HTTPS redirect authority"
        );
        Ok(Self {
            origin: format!("https://{authority}"),
        })
    }

    pub(super) fn location(&self, target: Option<&PathAndQuery>) -> Option<String> {
        let path = target?.as_str();
        if !path.starts_with('/') {
            return None;
        }
        let mut location = self.origin.clone();
        location.push_str(path);
        Some(location)
    }
}
