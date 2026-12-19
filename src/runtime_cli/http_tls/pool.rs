//! Connections shared by requests from the same Java HTTP client.

use crate::runtime_cli::MutexExt;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use h2::client::SendRequest;
use hyper::{body::Bytes, http::uri::Authority};
use tokio::sync::Mutex as AsyncMutex;
use wasmtime_wasi::runtime::{self, AbortOnDropJoinHandle};
use wasmtime_wasi_http::Error;

use super::{ClientTls, ConnectionLabel, Driver, Session};

type Slot = Arc<AsyncMutex<Option<super::idle::Entry<Connection>>>>;

#[derive(Default)]
pub(in crate::runtime_cli) struct Pool {
    origins: Mutex<HashMap<(Authority, bool), Slot>>,
}

impl Pool {
    pub(super) fn slot(&self, authority: &Authority, push: bool) -> Slot {
        let key = (authority.clone(), push);
        let mut origins = self.origins.lock_unpoisoned();
        if let Some(slot) = origins.get(&key) {
            return Arc::clone(slot);
        }

        // Empty and closed entries do not keep origins or TLS contexts alive.
        origins.retain(|_, slot| {
            Arc::strong_count(slot) > 1
                || slot.try_lock().ok().is_none_or(|entry| {
                    entry
                        .as_ref()
                        .is_some_and(|cached| cached.matches(Connection::is_open))
                })
        });
        Arc::clone(origins.entry(key).or_default())
    }

    pub(in crate::runtime_cli) fn clear(&self) {
        self.origins.lock_unpoisoned().clear();
    }
}

pub(super) struct Connection {
    pub sender: SendRequest<Bytes>,
    pub session: Session,
    pub label: ConnectionLabel,
    config: ClientTls,
    driver: AbortOnDropJoinHandle<Result<(), Error>>,
}

impl Connection {
    pub(super) fn new(
        sender: SendRequest<Bytes>,
        driver: Driver,
        session: Session,
        config: ClientTls,
    ) -> Self {
        Self {
            sender,
            session,
            label: ConnectionLabel::new(),
            config,
            driver: runtime::spawn(driver),
        }
    }

    pub(super) fn matches(&self, config: &ClientTls) -> bool {
        self.is_open() && self.config.matches(config)
    }

    fn is_open(&self) -> bool {
        !self.driver.is_finished()
    }
}
