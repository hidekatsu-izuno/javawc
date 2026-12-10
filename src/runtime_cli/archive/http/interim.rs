//! Bound informational response processing before a Java HTTP response head.

use std::future::Future;
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicU32, Ordering},
};

use hyper::Request;
use tokio::sync::Notify;
use wasmtime_wasi_http::{Error, WasiBody};

use super::{super::Runtime, TransferError, proxy};

pub(super) const DEFAULT_LIMIT: u32 = 8;

pub(super) fn limit(runtime: &mut Runtime, release: i32) -> u32 {
    *runtime.http_interim_limit.get_or_insert_with(|| {
        runtime
            .properties
            .get("jdk.httpclient.maxNonFinalResponses")
            .and_then(|text| proxy::decode_number(text, release))
            .map_or(DEFAULT_LIMIT, |limit| {
                u32::try_from(limit).unwrap_or_default()
            })
    })
}

#[derive(Clone)]
pub(super) struct Tracker(Arc<State>);

struct State {
    limit: u32,
    count: AtomicU32,
    over_limit_stream: OnceLock<Option<u32>>,
    over_limit: Notify,
}

impl Tracker {
    pub(super) fn new(limit: u32) -> Self {
        Self(Arc::new(State {
            limit,
            count: AtomicU32::new(0),
            over_limit_stream: OnceLock::new(),
            over_limit: Notify::new(),
        }))
    }

    pub(super) fn install(&self, request: &mut Request<WasiBody>, count_http1: bool) {
        request.extensions_mut().insert(self.clone());
        if count_http1 {
            let tracker = self.clone();
            hyper::ext::on_informational(request, move |_| {
                tracker.record(None);
            });
        }
    }

    pub(super) fn record(&self, stream: Option<u32>) -> bool {
        if self.0.count.fetch_add(1, Ordering::Relaxed) < self.0.limit {
            return true;
        }
        if self.0.over_limit_stream.set(stream).is_ok() {
            self.0.over_limit.notify_one();
        }
        false
    }

    pub(super) async fn await_head<T>(
        &self,
        exchange: impl Future<Output = Result<T, Error>>,
    ) -> Result<T, TransferError> {
        let outcome = tokio::select! {
            biased;
            () = self.0.over_limit.notified() => Err(Error::HttpProtocolError),
            outcome = exchange => outcome,
        };
        if let Some(&stream) = self.0.over_limit_stream.get() {
            let limit = self.0.limit;
            let count = limit + 1;
            let message = if let Some(stream) = stream {
                format!(
                    "Stream {stream} PROTOCOL_ERROR: too many interim responses received: {count} > {limit}"
                )
            } else {
                format!("Too many interim responses received: {count} > {limit}")
            };
            return Err(TransferError::Protocol(message));
        }
        outcome.map_err(TransferError::from)
    }
}
