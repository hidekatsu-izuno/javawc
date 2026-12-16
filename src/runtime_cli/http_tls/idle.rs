//! HTTP/2 idle time runs only while the pool owns the connection alone.
//! Each exchange shares its lease with the upload, response and any pushes.
use std::{
    ops::Deref,
    sync::{Arc, Mutex, Weak},
    time::Duration,
};
use tokio::time::{self, Instant};
use wasmtime_wasi::runtime::{self, AbortOnDropJoinHandle};

pub(in crate::runtime_cli) struct Entry<T>(Arc<Mutex<State<T>>>);

struct State<T> {
    connection: Option<Arc<T>>,
    timeout: Option<Duration>,
    active: usize,
    timer: Option<(Instant, AbortOnDropJoinHandle<()>)>,
}

pub(in crate::runtime_cli) struct Lease<T: Send + Sync + 'static> {
    connection: Arc<T>,
    entry: Weak<Mutex<State<T>>>,
}

impl<T: Send + Sync + 'static> Entry<T> {
    pub(in crate::runtime_cli) fn new(
        connection: T,
        timeout: Option<Duration>,
    ) -> (Self, Arc<Lease<T>>) {
        let connection = Arc::new(connection);
        let entry = Self(Arc::new(Mutex::new(State {
            connection: Some(connection.clone()),
            timeout,
            active: 1,
            timer: None,
        })));
        let lease = Arc::new(Lease {
            connection,
            entry: Arc::downgrade(&entry.0),
        });
        (entry, lease)
    }

    pub(in crate::runtime_cli) fn matches(&self, check: impl FnOnce(&T) -> bool) -> bool {
        let state = self.0.lock().expect("HTTP/2 idle state");
        state.connection.as_deref().is_some_and(check)
            && state
                .timer
                .as_ref()
                .is_none_or(|(when, _)| *when > Instant::now())
    }

    pub(in crate::runtime_cli) fn acquire(
        &self,
        check: impl FnOnce(&T) -> bool,
    ) -> Option<Arc<Lease<T>>> {
        let mut state = self.0.lock().expect("HTTP/2 idle state");
        let connection = state.connection.as_ref()?.clone();
        if !check(&connection) {
            return None;
        }
        // A busy executor may not yet have polled the timer.
        if let Some((when, _)) = state.timer.take()
            && when <= Instant::now()
        {
            state.connection.take();
            return None;
        }
        state.active += 1;
        Some(Arc::new(Lease {
            connection,
            entry: Arc::downgrade(&self.0),
        }))
    }

    pub(in crate::runtime_cli) fn owns(&self, lease: &Lease<T>) -> bool {
        Weak::ptr_eq(&Arc::downgrade(&self.0), &lease.entry)
    }
}

impl<T: Send + Sync + 'static> Deref for Lease<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.connection
    }
}

impl<T: Send + Sync + 'static> Drop for Lease<T> {
    fn drop(&mut self) {
        let Some(entry) = self.entry.upgrade() else {
            return;
        };
        let mut state = entry.lock().expect("HTTP/2 idle state");
        state.active -= 1;
        if state.active != 0 {
            return;
        }
        let Some(timeout) = state.timeout else { return };
        if timeout.is_zero() {
            state.connection.take();
            return;
        }
        let Some(when) = Instant::now().checked_add(timeout) else {
            return;
        };
        let weak = self.entry.clone();
        let timer = runtime::spawn(async move {
            time::sleep_until(when).await;
            if let Some(entry) = weak.upgrade() {
                let mut state = entry.lock().expect("HTTP/2 idle state");
                if state
                    .timer
                    .as_ref()
                    .is_some_and(|(deadline, _)| *deadline == when)
                {
                    state.connection.take();
                }
            }
        });
        state.timer = Some((when, timer));
    }
}
