use crate::runtime_cli::archive::object::{Payload as _, PayloadType as _};

use std::{io, sync::Arc};

use javawc::wasm::archive_runtime::crypto as jca;
use openssl::{
    error::ErrorStack,
    ssl::{Ssl, SslContext, SslOptions, SslVerifyMode},
};
use wasmtime::{ArrayRef, Caller, Result, Rooted, StructRef, error::Context};

use super::{GuestArray, session::sni, string, strings};
use crate::runtime_cli::tls::{self, ApplicationProtocols, CipherSuites, ServerName};

#[derive(Clone)]
pub(super) struct Settings {
    context: SslContext,
    default_protocols: i32,
    pub(super) protocols: i32,
    pub(super) ciphers: Option<CipherSuites>,
    pub(super) application_protocols: ApplicationProtocols,
    pub(super) alpn_selector: bool,
    verify_endpoint: bool,
    pub(super) client_auth: i32,
    pub(super) prefer_local_cipher_order: bool,
    server_names: Option<Arc<[ServerName]>>,
    sni_matchers: bool,
    pub(super) packet_size: usize,
}

impl Settings {
    pub(super) fn new(context: SslContext, protocols: i32) -> Self {
        Self {
            context,
            default_protocols: protocols,
            protocols,
            ciphers: None,
            application_protocols: ApplicationProtocols::default(),
            alpn_selector: false,
            verify_endpoint: false,
            client_auth: jca::CLIENT_AUTH_NONE,
            prefer_local_cipher_order: false,
            server_names: None,
            sni_matchers: false,
            packet_size: 0,
        }
    }

    pub(super) fn ssl(&self, peer: Option<&str>, port: i32, client: bool) -> io::Result<Ssl> {
        let invalid_peer = peer.is_some_and(|host| host.contains('\0'));
        let protocols = self
            .ciphers
            .as_ref()
            .map_or(self.protocols, |suites| self.protocols & suites.protocols());
        if protocols == 0 || client && invalid_peer {
            return Err(io::Error::other("invalid TLS configuration"));
        }
        let selector = !client && self.alpn_selector;
        let alpn = if selector {
            Vec::new()
        } else {
            self.application_protocols
                .encode()
                .ok_or_else(|| io::Error::other("invalid TLS application protocols"))?
        };
        let mut ssl = Ssl::new(&self.context)?;
        tls::prepare_metadata(&mut ssl, client)?;
        tls::identity::prepare(&mut ssl)?;
        tls::protocols(&mut ssl, protocols)?;
        tls::configure_packet_size(&mut ssl, self.packet_size)?;
        if let Some(ciphers) = &self.ciphers {
            ciphers.apply(&mut ssl, protocols)?;
        }
        ApplicationProtocols::configure(&mut ssl, client, alpn.clone())?;
        if client {
            ssl.set_connect_state();
            tls::client_name(
                &mut ssl,
                peer,
                self.verify_endpoint,
                tls::SniMode::Jsse,
                self.server_names.as_deref(),
            )?;
            tls::verification::prepare(&mut ssl, peer, self.verify_endpoint)?;
            if let Some(peer) = peer.filter(|host| !host.is_empty()) {
                tls::prepare_client(
                    &mut ssl,
                    peer,
                    port,
                    self.verify_endpoint,
                    protocols,
                    self.ciphers.as_ref(),
                    &alpn,
                );
            }
        } else {
            ssl.set_accept_state();
            tls::set_option(
                &mut ssl,
                SslOptions::CIPHER_SERVER_PREFERENCE,
                self.prefer_local_cipher_order,
            );
            if self.sni_matchers {
                tls::matcher::prepare(&mut ssl)?;
            }
            if selector {
                tls::alpn::prepare(&mut ssl)?;
            }
            ssl.set_verify(match self.client_auth {
                jca::CLIENT_AUTH_WANT => SslVerifyMode::PEER,
                jca::CLIENT_AUTH_NEED => SslVerifyMode::PEER | SslVerifyMode::FAIL_IF_NO_PEER_CERT,
                _ => SslVerifyMode::NONE,
            });
            if self.client_auth != jca::CLIENT_AUTH_NONE {
                tls::verification::prepare_server(&mut ssl, peer, port)?;
            }
            tls::prepare_server(
                &mut ssl,
                self.client_auth,
                protocols,
                self.ciphers.as_ref(),
                &alpn,
            );
        }
        Ok(ssl)
    }

    pub(super) fn update(&mut self, protocols: i32, endpoint: Option<&str>) -> i32 {
        let verify = match endpoint {
            None => self.verify_endpoint,
            Some("") => false,
            Some(name) if name.eq_ignore_ascii_case("HTTPS") => true,
            Some(_) => return jca::TLS_STATE_ERROR,
        };
        if protocols >= 0 {
            self.protocols = protocols;
        }
        self.verify_endpoint = verify;
        jca::ENGINE_OK
    }

    pub(super) fn set_options(
        &mut self,
        protocols: i32,
        endpoint: Option<&str>,
        ciphers: Option<Vec<Option<String>>>,
        alpn: Option<Vec<String>>,
    ) -> i32 {
        let selection = if let Some(names) = ciphers {
            let selected = self
                .suites(true)
                .ok()
                .and_then(|available| available.select(&names));
            let Some(selected) = selected else {
                return jca::TLS_STATE_ERROR;
            };
            Some(selected)
        } else {
            None
        };
        let status = self.update(protocols, endpoint);
        if status == jca::ENGINE_OK {
            if let Some(suites) = selection {
                self.ciphers = Some(suites);
            }
            if let Some(alpn) = alpn {
                self.application_protocols = ApplicationProtocols::new(alpn);
            }
        }
        status
    }

    pub(super) fn suites(&self, supported: bool) -> Result<CipherSuites, ErrorStack> {
        if supported {
            return CipherSuites::available(&self.context, jca::TLS_1_2 | jca::TLS_1_3, true);
        }
        match &self.ciphers {
            Some(ciphers) => Ok(ciphers.clone()),
            None => CipherSuites::available(&self.context, self.default_protocols, false),
        }
    }
}

pub(super) struct Update {
    endpoint: Option<String>,
    ciphers: Option<Vec<Option<String>>>,
    alpn: Option<Vec<String>>,
    server_names: Option<Arc<[ServerName]>>,
    client_auth: Option<i32>,
    sni_matchers: Option<bool>,
    packet_size: Option<usize>,
    prefer_local_cipher_order: Option<bool>,
}

impl Update {
    pub(super) fn decode<T>(
        caller: &mut Caller<'_, T>,
        parameters: bool,
        endpoint: Option<GuestArray>,
        ciphers: Option<GuestArray>,
        alpn: Option<GuestArray>,
    ) -> Result<Option<Self>> {
        let endpoint = endpoint
            .filter(|_| parameters)
            .map(|units| string(caller, &units))
            .transpose()?;
        let ciphers = ciphers
            .as_ref()
            .map(|array| strings(caller, array))
            .transpose()?;
        let alpn = if parameters {
            let names = alpn
                .as_ref()
                .map(|array| strings(caller, array))
                .transpose()?
                .unwrap_or_default();
            let Some(names) = names.into_iter().collect() else {
                return Ok(None);
            };
            Some(names)
        } else {
            None
        };
        Ok(Some(Self {
            endpoint,
            ciphers,
            alpn,
            server_names: None,
            client_auth: None,
            sni_matchers: None,
            packet_size: None,
            prefer_local_cipher_order: None,
        }))
    }

    pub(super) fn from_parameters<T>(
        caller: &mut Caller<'_, T>,
        parameters: &Rooted<StructRef>,
    ) -> Result<Option<Self>> {
        let endpoint = parameters
            .payload_field(&mut *caller, jca::PARAMETERS_ENDPOINT)?
            .anyref()
            .flatten()
            .map(|value| {
                value
                    .as_struct(&*caller)?
                    .context("invalid TLS endpoint setting")
            })
            .transpose()?;
        let endpoint = endpoint
            .as_ref()
            .map(|text| array_field(caller, text, 0))
            .transpose()?
            .flatten();
        let ciphers = array_field(caller, parameters, jca::PARAMETERS_CIPHERS)?;
        let alpn = array_field(caller, parameters, jca::PARAMETERS_APPLICATION_PROTOCOLS)?;
        let Some(mut update) = Self::decode(caller, true, endpoint, ciphers, alpn)? else {
            return Ok(None);
        };
        update.server_names = server_names(caller, parameters)?;
        update.packet_size = packet_size(caller, parameters)?;
        if parameters
            .ty(&*caller)?
            .payload_field(jca::PARAMETERS_SNI_MATCHERS)
            .is_some()
        {
            let value = parameters.payload_field(&mut *caller, jca::PARAMETERS_SNI_MATCHERS)?;
            if let Some(value) = value.anyref().flatten() {
                let list = value
                    .as_struct(&*caller)?
                    .context("invalid SNI matchers collection")?;
                let elements =
                    array_field(caller, &list, 1)?.context("missing SNI matchers snapshot")?;
                update.sni_matchers = Some(elements.len(&*caller)? != 0);
            }
        }
        update.client_auth = parameters
            .payload_field(&mut *caller, jca::PARAMETERS_CLIENT_AUTH)?
            .i32();
        if parameters
            .ty(&*caller)?
            .payload_field(jca::PARAMETERS_CIPHER_ORDER)
            .is_some()
        {
            update.prefer_local_cipher_order = parameters
                .payload_field(&mut *caller, jca::PARAMETERS_CIPHER_ORDER)?
                .i32()
                .map(|value| value != 0);
        }
        Ok(Some(update))
    }

    pub(super) fn apply(self, settings: &mut Settings, protocols: i32) -> i32 {
        let status =
            settings.set_options(protocols, self.endpoint.as_deref(), self.ciphers, self.alpn);
        if status == jca::ENGINE_OK {
            if let Some(size) = self.packet_size {
                settings.packet_size = size;
            }
            if let Some(names) = self.server_names {
                settings.server_names = Some(names);
            }
            if let Some(auth) = self.client_auth {
                settings.client_auth = auth;
            }
            if let Some(enabled) = self.sni_matchers {
                settings.sni_matchers = enabled;
            }
            if let Some(enabled) = self.prefer_local_cipher_order {
                settings.prefer_local_cipher_order = enabled;
            }
        }
        status
    }
}

pub(in crate::runtime_cli::archive) fn packet_size<T>(
    caller: &mut Caller<'_, T>,
    parameters: &Rooted<StructRef>,
) -> Result<Option<usize>> {
    if parameters
        .ty(&*caller)?
        .payload_field(jca::PARAMETERS_PACKET_SIZE)
        .is_none()
    {
        return Ok(None);
    }
    Ok(parameters
        .payload_field(&mut *caller, jca::PARAMETERS_PACKET_SIZE)?
        .i32()
        .and_then(|value| usize::try_from(value).ok()))
}

pub(in crate::runtime_cli::archive) fn server_names<T>(
    caller: &mut Caller<'_, T>,
    parameters: &Rooted<StructRef>,
) -> Result<Option<Arc<[ServerName]>>> {
    if parameters
        .ty(&*caller)?
        .payload_field(jca::PARAMETERS_SERVER_NAMES)
        .is_none()
    {
        return Ok(None);
    }
    let value = parameters.payload_field(&mut *caller, jca::PARAMETERS_SERVER_NAMES)?;
    let Some(list) = value.anyref().flatten() else {
        return Ok(None);
    };
    let list = list
        .as_struct(&*caller)?
        .context("invalid server names list")?;
    let elements = array_field(caller, &list, 1)?.context("missing server names snapshot")?;
    let count = elements.len(&*caller)?;
    let mut names = Vec::with_capacity(count as usize);
    for index in 0..count {
        let entry = elements.get(&mut *caller, index)?;
        let name = entry
            .anyref()
            .flatten()
            .context("missing SNI name")?
            .as_struct(&*caller)?
            .context("invalid SNI name")?;
        let kind = name
            .payload_field(&mut *caller, 0)?
            .i32()
            .context("invalid SNI name type")?;
        let encoded = array_field(caller, &name, 1)?.context("missing SNI name bytes")?;
        names.push(ServerName {
            kind: u8::try_from(kind)?,
            wire: sni::byte_values(caller, &encoded)?,
        });
    }
    Ok(Some(names.into()))
}

fn array_field<T>(
    caller: &mut Caller<'_, T>,
    value: &Rooted<StructRef>,
    index: usize,
) -> Result<Option<Rooted<ArrayRef>>> {
    value
        .payload_field(&mut *caller, index)?
        .anyref()
        .flatten()
        .map(|value| {
            value
                .as_array(&*caller)?
                .context("invalid TLS parameter array")
        })
        .transpose()
}
