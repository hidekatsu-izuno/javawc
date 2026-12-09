//! Connections shared by requests from the same Java HTTP client.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use hyper::{client::conn::http2, http::uri::Authority};
use tokio::sync::Mutex as AsyncMutex;
use wasmtime_wasi::runtime::{self, AbortOnDropJoinHandle};
use wasmtime_wasi_http::{Error, WasiBody};

use super::{ClientTls, Driver, Session};

type Slot = Arc<AsyncMutex<Option<Arc<Connection>>>>;

#[derive(Default)]
pub(in crate::runtime_cli) struct Pool {
    origins: Mutex<HashMap<Authority, Slot>>,
}

impl Pool {
    pub(super) fn slot(&self, authority: &Authority) -> Slot {
        let mut origins = self.origins.lock().expect("HTTP/2 origins");
        if let Some(slot) = origins.get(authority) {
            return Arc::clone(slot);
        }

        // Empty and closed entries do not keep origins or TLS contexts alive.
        origins.retain(|_, slot| {
            Arc::strong_count(slot) > 1
                || slot.try_lock().ok().is_none_or(|entry| {
                    entry
                        .as_ref()
                        .is_some_and(|connection| !connection.sender.is_closed())
                })
        });
        Arc::clone(origins.entry(authority.clone()).or_default())
    }

    pub(in crate::runtime_cli) fn clear(&self) {
        self.origins.lock().expect("HTTP/2 origins").clear();
    }
}

pub(super) struct Connection {
    pub sender: http2::SendRequest<WasiBody>,
    pub session: Session,
    config: ClientTls,
    _driver: AbortOnDropJoinHandle<Result<(), Error>>,
}

impl Connection {
    pub(super) fn new(
        sender: http2::SendRequest<WasiBody>,
        driver: Driver,
        session: Session,
        config: ClientTls,
    ) -> Self {
        Self {
            sender,
            session,
            config,
            _driver: runtime::spawn(driver),
        }
    }

    pub(super) fn matches(&self, config: &ClientTls) -> bool {
        !self.sender.is_closed() && self.config.matches(config)
    }
}
