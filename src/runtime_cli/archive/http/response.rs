//! A live HTTP response whose subscriber runs on the owning Wasmtime store.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use crate::runtime_cli::MutexExt;
use crate::runtime_cli::archive::object::Payload as _;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use hyper::body::Bytes;
use unjw::wasm::archive_runtime::{self as abi, Import};
use tokio::sync::{Notify, watch};
use wasmtime::{
    ArrayRef, AsContextMut, Caller, EqRef, Extern, ExternRef, Linker, OwnedRooted, Result,
    RootScope, Rooted, StoreContextMut, StructRef, ThrownException, TypedFunc, Val, error::Context,
};
use wasmtime_wasi::runtime::{self, AbortOnDropJoinHandle};

use super::{
    GuestArray,
    asynchronous::BodyRegistration,
    body_eof, bytes_array,
    incoming::{BodyReadError, IncomingTransport},
};
use crate::runtime_cli::archive::Runtime;

type Access<T> = fn(&mut T) -> &mut Runtime;
use crate::runtime_cli::archive::GuestRef as Reference;

pub(in crate::runtime_cli::archive) struct Publisher {
    shared: Arc<Shared>,
    _worker: Option<AbortOnDropJoinHandle<()>>,
}

#[derive(Default)]
struct State {
    listener: Option<Arc<Notify>>,
    demand: u64,
    pending: Option<Bytes>,
    end: Option<End>,
    cancelled: bool,
    framing: body_eof::Framing,
}

struct Shared {
    state: Mutex<State>,
    changed: Notify,
    stop: watch::Sender<bool>,
}

#[derive(Clone, Copy)]
enum End {
    Complete,
    Failure(Option<body_eof::Failure>),
    BadDemand(i64),
}

enum Signal {
    Data(Bytes),
    End(End),
}

#[derive(Default)]
pub(in crate::runtime_cli::archive) struct Responses {
    subscriptions: HashMap<usize, Subscription>,
    exports: Option<Exports>,
}

struct Subscription {
    publisher: Arc<Publisher>,
    subscriber: OwnedRooted<EqRef>,
    bytes: OwnedRooted<ArrayRef>,
    managed: Option<OwnedRooted<StructRef>>,
    delivery: Delivery,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Delivery {
    Subscribing,
    Ready,
    DataCallback,
    CancelledInCallback,
}

#[derive(Clone)]
struct Exports {
    subscribed: TypedFunc<(Reference, Reference), ()>,
    next: TypedFunc<(Reference, Reference), ()>,
    end: TypedFunc<(Reference, i32, Reference), ()>,
    managed: Option<ManagedExports>,
    body_eof: Option<body_eof::Factory>,
    invalid_request: Option<TypedFunc<i64, Reference>>,
}

#[derive(Clone)]
struct ManagedExports {
    error: TypedFunc<i32, Reference>,
    fail: TypedFunc<(Reference, Reference), ()>,
}

impl Exports {
    fn load<T>(caller: &mut Caller<'_, T>) -> Result<Self> {
        fn export<T, P: wasmtime::WasmParams, R: wasmtime::WasmResults>(
            caller: &mut Caller<'_, T>,
            name: &str,
        ) -> Result<TypedFunc<P, R>> {
            caller
                .get_export(name)
                .and_then(Extern::into_func)
                .with_context(|| format!("missing HTTP response callback {name}"))?
                .typed(&*caller)
        }
        Ok(Self {
            subscribed: export(caller, abi::HTTP_RESPONSE_SUBSCRIBED)?,
            next: export(caller, abi::HTTP_RESPONSE_NEXT)?,
            end: export(caller, abi::HTTP_RESPONSE_END)?,
            invalid_request: caller
                .get_export(abi::HTTP_RESPONSE_INVALID_REQUEST)
                .and_then(Extern::into_func)
                .map(|function| function.typed(&*caller))
                .transpose()?,
            body_eof: body_eof::Failure::factory(caller)?,
            managed: if caller.get_export(abi::HTTP_RESPONSE_ERROR).is_some() {
                Some(ManagedExports {
                    error: export(caller, abi::HTTP_RESPONSE_ERROR)?,
                    fail: export(caller, abi::HTTP_RESPONSE_FAIL)?,
                })
            } else {
                None
            },
        })
    }

    fn error(&self, store: impl AsContextMut, event: i32) -> Result<Rooted<EqRef>> {
        self.managed
            .as_ref()
            .context("missing managed HTTP response callbacks")?
            .error
            .call(store, event)?
            .context("missing HTTP response error")
    }

    fn fail(
        &self,
        mut store: impl AsContextMut,
        future: Option<&OwnedRooted<StructRef>>,
        error: Rooted<EqRef>,
    ) -> Result<()> {
        if let Some(future) = future {
            let future = future.to_rooted(store.as_context_mut()).to_eqref();
            self.managed
                .as_ref()
                .context("missing managed HTTP response callbacks")?
                .fail
                .call(store, (Some(future), Some(error)))?;
        }
        Ok(())
    }
}

impl Responses {
    pub(in crate::runtime_cli::archive) fn watched(&self) -> Vec<Arc<Publisher>> {
        self.subscriptions
            .values()
            .filter(|subscription| subscription.delivery == Delivery::Ready)
            .map(|subscription| Arc::clone(&subscription.publisher))
            .collect()
    }
}

impl Publisher {
    pub(super) fn empty() -> Self {
        let state = State {
            end: Some(End::Complete),
            ..State::default()
        };
        Self {
            shared: Arc::new(Shared::new(state)),
            _worker: None,
        }
    }

    pub(super) fn open(transport: IncomingTransport, registration: BodyRegistration) -> Self {
        let shared = Arc::new(Shared::new(State {
            framing: transport.framing(),
            ..State::default()
        }));
        let worker = runtime::spawn(receive(Arc::clone(&shared), transport, registration));
        Self {
            shared,
            _worker: Some(worker),
        }
    }

    fn begin(&self, listener: Arc<Notify>) -> bool {
        let mut state = self.shared.state.lock_unpoisoned();
        if state.listener.is_some() {
            return false;
        }
        state.listener = Some(listener);
        true
    }

    fn request(&self, amount: i64) {
        let mut state = self.shared.state.lock_unpoisoned();
        if state.cancelled {
            return;
        }
        if amount <= 0 {
            if matches!(state.end, Some(End::BadDemand(_))) {
                return;
            }
            // An invalid request made from onSubscribe also takes precedence
            // over an empty body whose completion has yet to be delivered.
            state.pending = None;
            state.end = Some(End::BadDemand(amount));
            state.notify();
            self.shared.stop.send_replace(true);
        } else if state.end.is_none() {
            state.demand = state.demand.saturating_add(amount as u64);
            self.shared.changed.notify_waiters();
        }
    }

    fn cancel(&self) -> bool {
        let mut state = self.shared.state.lock_unpoisoned();
        let was_active = !state.cancelled;
        state.pending = None;
        state.cancelled = true;
        self.shared.stop.send_replace(true);
        was_active
    }

    pub(super) fn cancellation_failure(&self) -> Option<body_eof::Failure> {
        let state = self.shared.state.lock_unpoisoned();
        if state.cancelled && state.end.is_none() {
            state.framing.cancelled()
        } else {
            None
        }
    }

    pub(super) fn abort(&self) {
        let mut state = self.shared.state.lock_unpoisoned();
        if !state.cancelled && !matches!(state.end, Some(End::Failure(_) | End::BadDemand(_))) {
            state.pending = None;
            state.end = Some(End::Failure(None));
            state.notify();
            self.shared.stop.send_replace(true);
        }
    }

    pub(in crate::runtime_cli::archive) fn ready(&self) -> bool {
        let state = self.shared.state.lock_unpoisoned();
        !state.cancelled && (state.pending.is_some() || state.end.is_some())
    }

    fn take(&self) -> Option<Signal> {
        let mut state = self.shared.state.lock_unpoisoned();
        if state.cancelled {
            return None;
        }
        if let Some(bytes) = state.pending.take() {
            self.shared.changed.notify_waiters();
            Some(Signal::Data(bytes))
        } else {
            state.end.take().map(|end| {
                state.cancelled = true;
                Signal::End(end)
            })
        }
    }
}

impl Shared {
    fn new(state: State) -> Self {
        Self {
            state: Mutex::new(state),
            changed: Notify::new(),
            stop: watch::channel(false).0,
        }
    }

    async fn emit(&self, bytes: Bytes) -> bool {
        let mut stop = self.stop.subscribe();
        loop {
            let changed = self.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            {
                let mut state = self.state.lock_unpoisoned();
                if state.cancelled || state.end.is_some() {
                    return false;
                }
                if state.pending.is_none() && state.demand > 0 {
                    state.demand -= 1;
                    // Count bytes admitted under Flow demand. The transport
                    // can already be reading the next frame at cancellation.
                    state.framing.record(bytes.len());
                    state.pending = Some(bytes);
                    state.notify();
                    return true;
                }
            }
            tokio::select! {
                _ = stop.wait_for(|stopped| *stopped) => return false,
                _ = changed => {},
            }
        }
    }

    fn finish(&self, end: End) {
        let mut state = self.state.lock_unpoisoned();
        if state.end.is_none() && !state.cancelled {
            state.end = Some(end);
            state.notify();
        }
    }
}

impl State {
    fn notify(&self) {
        if let Some(listener) = &self.listener {
            listener.notify_waiters();
        }
    }
}

async fn receive(
    shared: Arc<Shared>,
    mut transport: IncomingTransport,
    _registration: BodyRegistration,
) {
    const BATCH: usize = 16 * 1024;
    let mut stop = shared.stop.subscribe();
    loop {
        // Keep one frame of lookahead so EOF and read errors do not require
        // a second request after the last batch has been delivered.
        let first = tokio::select! {
            biased;
            _ = stop.wait_for(|stopped| *stopped) => return,
            frame = transport.next_data() => frame,
        };
        let mut bytes = match first {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return shared.finish(End::Complete),
            Err(BodyReadError::Java(failure)) => return shared.finish(End::Failure(Some(failure))),
            Err(BodyReadError::Transport(_)) => return shared.finish(End::Failure(None)),
        };
        while !bytes.is_empty() {
            let chunk = bytes.split_to(bytes.len().min(BATCH));
            if !shared.emit(chunk).await {
                return;
            }
        }
        if transport.at_end() {
            shared.finish(End::Complete);
            return;
        }
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>, runtime: Access<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::SubscribeHttpResponse.name(),
        move |caller: Caller<'_, T>, handle, subscriber, subscription, bytes| {
            subscribe(
                caller,
                runtime,
                handle,
                subscriber,
                subscription,
                bytes,
                None,
            )
            .map(|_| ())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SubscribeManagedHttpResponse.name(),
        move |caller: Caller<'_, T>, handle, subscriber, subscription, bytes, future| {
            subscribe(
                caller,
                runtime,
                handle,
                subscriber,
                subscription,
                bytes,
                Some(future),
            )
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::AbortHttpResponse.name(),
        |caller: Caller<'_, T>, handle: Option<Rooted<ExternRef>>| -> Result<()> {
            if let Some(publisher) = publisher(&caller, handle)? {
                publisher.abort();
            }
            Ok(())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::RequestHttpResponse.name(),
        |caller: Caller<'_, T>, handle: Option<Rooted<ExternRef>>, amount: i64| -> Result<()> {
            if let Some(publisher) = publisher(&caller, handle)? {
                publisher.request(amount)
            }
            Ok(())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::CancelHttpResponse.name(),
        move |mut caller: Caller<'_, T>, handle: Option<Rooted<ExternRef>>| -> Result<()> {
            if let Some(publisher) = publisher(&caller, handle)? {
                publisher.cancel();
                let responses = &mut runtime(caller.data_mut()).responses;
                let id = key(&publisher);
                if let Some(active) = responses.subscriptions.get_mut(&id)
                    && matches!(
                        active.delivery,
                        Delivery::DataCallback | Delivery::CancelledInCallback
                    )
                {
                    // Give the callback a chance to complete its body stage with
                    // the original failure after cancelling the upstream.
                    active.delivery = Delivery::CancelledInCallback;
                    return Ok(());
                }
                if let Some(active) = responses.subscriptions.remove(&id)
                    && let Some(future) = active.managed.as_ref()
                {
                    let exports = responses
                        .exports
                        .clone()
                        .context("missing HTTP response callbacks")?;
                    let error = exports.error(&mut caller, abi::HTTP_RESPONSE_IO_ERROR)?;
                    exports.fail(&mut caller, Some(future), error)?;
                }
            }
            Ok(())
        },
    )?;
    Ok(())
}

fn key(publisher: &Arc<Publisher>) -> usize {
    Arc::as_ptr(publisher) as usize
}

fn publisher<T>(
    caller: &Caller<'_, T>,
    handle: Option<Rooted<ExternRef>>,
) -> Result<Option<Arc<Publisher>>> {
    handle
        .map(|handle| {
            crate::runtime_cli::archive::host_ref_opt::<Arc<Publisher>, _>(caller, &handle)?
                .cloned()
                .context("invalid HTTP response publisher")
        })
        .transpose()
}

fn subscribe<T: 'static>(
    mut caller: Caller<'_, T>,
    runtime: Access<T>,
    handle: Option<Rooted<ExternRef>>,
    subscriber: Reference,
    subscription: Rooted<StructRef>,
    bytes: GuestArray,
    future: Option<Rooted<StructRef>>,
) -> Result<Reference> {
    let publisher = publisher(&caller, handle)?.context("missing HTTP response publisher")?;
    let subscriber = subscriber.context("missing HTTP response subscriber")?;
    let exports = match runtime(caller.data_mut()).responses.exports.clone() {
        Some(exports) => exports,
        None => {
            let exports = Exports::load(&mut caller)?;
            runtime(caller.data_mut()).responses.exports = Some(exports.clone());
            exports
        }
    };
    let listener = Arc::clone(&runtime(caller.data_mut()).stages.ready);
    let id = key(&publisher);
    let accepted = publisher.begin(Arc::clone(&listener));
    if accepted {
        let active = Subscription {
            publisher: Arc::clone(&publisher),
            subscriber: subscriber.to_owned_rooted(&mut caller)?,
            bytes: bytes.to_owned_rooted(&mut caller)?,
            managed: future
                .map(|future| future.to_owned_rooted(&mut caller))
                .transpose()?,
            delivery: Delivery::Subscribing,
        };
        runtime(caller.data_mut())
            .responses
            .subscriptions
            .insert(id, active);
    } else {
        // A rejected observer receives a no-op subscription before onError.
        subscription.set_payload_field(&mut caller, 0, Val::ExternRef(None))?;
    }
    let delivered = exports.subscribed.call(
        &mut caller,
        (Some(subscriber), Some(subscription.to_eqref())),
    );
    if let Some(failure) = callback_error(&mut caller.as_context_mut(), delivered)? {
        if accepted {
            publisher.cancel();
            runtime(caller.data_mut())
                .responses
                .subscriptions
                .remove(&id);
        }
        if future.is_some() {
            let result = exports.end.call(
                &mut caller,
                (
                    Some(subscriber),
                    abi::HTTP_RESPONSE_CALLBACK_ERROR,
                    Some(failure),
                ),
            );
            callback_error(&mut caller.as_context_mut(), result)?;
            return Ok(Some(failure));
        }
    } else if accepted {
        if let Some(active) = runtime(caller.data_mut())
            .responses
            .subscriptions
            .get_mut(&id)
        {
            active.delivery = Delivery::Ready;
            listener.notify_waiters();
        }
    } else {
        let delivered = exports.end.call(
            &mut caller,
            (Some(subscriber), abi::HTTP_RESPONSE_DUPLICATE, None),
        );
        callback_error(&mut caller.as_context_mut(), delivered)?;
        if future.is_some() {
            return Ok(Some(
                exports.error(&mut caller, abi::HTTP_RESPONSE_DUPLICATE)?,
            ));
        }
    }
    Ok(None)
}

pub(in crate::runtime_cli::archive) fn pump<T: 'static>(
    store: &mut StoreContextMut<'_, T>,
    runtime: Access<T>,
) -> Result<bool> {
    let responses = &mut runtime(store.data_mut()).responses;
    let Some(exports) = responses.exports.clone() else {
        return Ok(false);
    };
    let ready: Vec<_> = responses
        .subscriptions
        .iter()
        .filter(|(_, subscription)| {
            subscription.delivery == Delivery::Ready && subscription.publisher.ready()
        })
        .map(|(&id, _)| id)
        .collect();
    let mut delivered = false;
    for id in ready {
        let active = &mut runtime(store.data_mut()).responses.subscriptions;
        let Some(subscription) = active.get_mut(&id) else {
            continue;
        };
        if subscription.delivery != Delivery::Ready {
            continue;
        }
        let Some(signal) = subscription.publisher.take() else {
            continue;
        };
        delivered = true;
        let subscriber = subscription.subscriber.clone();
        let bytes = subscription.bytes.clone();
        let managed = subscription.managed.clone();
        if matches!(signal, Signal::End(_)) {
            active.remove(&id);
        } else {
            subscription.delivery = Delivery::DataCallback;
        }
        let mut scope = RootScope::new(&mut *store);
        let subscriber = Some(subscriber.to_rooted(&mut scope));
        match signal {
            Signal::Data(chunk) => {
                let bytes = bytes.to_rooted(&mut scope);
                let batch = bytes_array(&mut scope, &bytes, &chunk)?;
                let result = exports
                    .next
                    .call(&mut scope, (subscriber, Some(batch.to_eqref())));
                let failure = callback_error(&mut scope.as_context_mut(), result)?;
                let mut context = scope.as_context_mut();
                let active = &mut runtime(context.data_mut()).responses.subscriptions;
                if let Some(failure) = failure {
                    if let Some(active) = active.remove(&id) {
                        if active.publisher.cancel() {
                            let result = exports.end.call(
                                &mut scope,
                                (subscriber, abi::HTTP_RESPONSE_CALLBACK_ERROR, Some(failure)),
                            );
                            callback_error(&mut scope.as_context_mut(), result)?;
                        }
                        exports.fail(&mut scope, managed.as_ref(), failure)?;
                    }
                } else if let Some(subscription) = active.get_mut(&id) {
                    if subscription.delivery == Delivery::CancelledInCallback {
                        active.remove(&id);
                        if managed.is_some() {
                            let failure = exports.error(&mut scope, abi::HTTP_RESPONSE_IO_ERROR)?;
                            exports.fail(&mut scope, managed.as_ref(), failure)?;
                        }
                    } else {
                        subscription.delivery = Delivery::Ready;
                    }
                }
            }
            Signal::End(end) => {
                let event = match end {
                    End::Complete => abi::HTTP_RESPONSE_COMPLETE,
                    End::Failure(_) => abi::HTTP_RESPONSE_IO_ERROR,
                    End::BadDemand(_) => abi::HTTP_RESPONSE_BAD_DEMAND,
                };
                let failure = if let (End::Failure(Some(failure)), Some(factory)) =
                    (end, &exports.body_eof)
                {
                    failure.java(factory, &mut scope)?
                } else if let (End::BadDemand(amount), Some(invalid_request)) =
                    (end, &exports.invalid_request)
                {
                    invalid_request.call(&mut scope, amount)?
                } else if managed.is_some() && event != abi::HTTP_RESPONSE_COMPLETE {
                    Some(exports.error(&mut scope, event)?)
                } else {
                    None
                };
                let result = if let Some(failure) = failure {
                    let result = exports.end.call(
                        &mut scope,
                        (subscriber, abi::HTTP_RESPONSE_CALLBACK_ERROR, Some(failure)),
                    );
                    callback_error(&mut scope.as_context_mut(), result)?;
                    exports.fail(&mut scope, managed.as_ref(), failure)?;
                    Ok(())
                } else {
                    exports.end.call(&mut scope, (subscriber, event, None))
                };
                if let Some(failure) = callback_error(&mut scope.as_context_mut(), result)?
                    && matches!(end, End::Complete)
                {
                    let result = exports.end.call(
                        &mut scope,
                        (subscriber, abi::HTTP_RESPONSE_CALLBACK_ERROR, Some(failure)),
                    );
                    callback_error(&mut scope.as_context_mut(), result)?;
                    exports.fail(&mut scope, managed.as_ref(), failure)?;
                }
            }
        }
    }
    Ok(delivered)
}

fn callback_error<T>(store: &mut StoreContextMut<'_, T>, result: Result<()>) -> Result<Reference> {
    match result {
        Ok(()) => Ok(None),
        Err(error) if error.is::<ThrownException>() => {
            let thrown = store
                .take_pending_exception()
                .context("missing Java response callback exception")?;
            thrown
                .field(&mut *store, 0)?
                .anyref()
                .flatten()
                .context("missing Java response throwable")?
                .rooted_eqref(store)
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use std::{future::Future, task::Context};

    use super::*;

    #[test]
    fn a_response_requires_demand_for_each_buffer_and_drains_before_completion() {
        let publisher = Publisher {
            shared: Arc::new(Shared::new(State::default())),
            _worker: None,
        };
        let mut context = Context::from_waker(std::task::Waker::noop());
        let mut first = std::pin::pin!(publisher.shared.emit(Bytes::from_static(b"one")));
        assert!(first.as_mut().poll(&mut context).is_pending());
        publisher.request(1);
        assert!(first.poll(&mut context).is_ready());
        let mut second = std::pin::pin!(publisher.shared.emit(Bytes::from_static(b"two")));
        assert!(second.as_mut().poll(&mut context).is_pending());
        assert!(matches!(publisher.take(), Some(Signal::Data(bytes)) if bytes == b"one"[..]));
        assert!(second.as_mut().poll(&mut context).is_pending());
        publisher.request(1);
        assert!(second.poll(&mut context).is_ready());
        publisher.shared.finish(End::Complete);
        assert!(matches!(publisher.take(), Some(Signal::Data(bytes)) if bytes == b"two"[..]));
        assert!(matches!(publisher.take(), Some(Signal::End(End::Complete))));
        assert!(publisher.take().is_none());
    }
}
