//! TLS callbacks dispatched on the Wasmtime store that owns the Java managers.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use crate::runtime_cli::MutexExt;
use crate::runtime_cli::archive::object::Payload as _;

use std::{
    collections::{HashMap, VecDeque},
    io,
    sync::{Arc, Mutex, Weak},
};

use unjw::wasm::archive_runtime::{self as abi, crypto as jca, http_layout};
use tokio::sync::{Notify, oneshot};
use wasmtime::{
    AsContextMut, Caller, Extern, OwnedRooted, Result, RootScope, StoreContextMut,
    StructRef, ThrownException, TypedFunc, Val, error::Context,
};

use super::{GuestArray, array, reference_field, struct_field};
use crate::runtime_cli::archive::Runtime;
pub(in crate::runtime_cli) use crate::runtime_cli::archive::crypto::engine::HttpEngine;

type Access<T> = fn(&mut T) -> &mut Runtime;
use crate::runtime_cli::archive::Object;
use crate::runtime_cli::archive::GuestRef as Reference;

#[derive(Default)]
pub(in crate::runtime_cli::archive) struct Handshakes {
    queue: Option<Arc<Queue>>,
    next: u64,
    requests: HashMap<u64, Request>,
}

struct Request {
    client: OwnedRooted<StructRef>,
    chars: OwnedRooted<wasmtime::ArrayRef>,
    callbacks: Callbacks,
    engine: Option<(usize, OwnedRooted<StructRef>)>,
    failure: Option<OwnedRooted<StructRef>>,
}

#[derive(Clone)]
struct Callbacks {
    engine: TypedFunc<(Reference, Reference, i32), Reference>,
    run: TypedFunc<Reference, ()>,
    constraints: Option<TypedFunc<(Reference, Reference), ()>>,
}

pub(in crate::runtime_cli::archive) struct Queue {
    actions: Mutex<VecDeque<Action>>,
    ready: Arc<Notify>,
}

enum Action {
    Run {
        id: u64,
        engine: Arc<HttpEngine>,
        host: String,
        port: i32,
        done: oneshot::Sender<()>,
    },
    Release(u64),
}

pub(in crate::runtime_cli) struct Source {
    id: u64,
    queue: Weak<Queue>,
    pub(in crate::runtime_cli) constrained: bool,
}

impl Handshakes {
    pub(in crate::runtime_cli::archive) fn queue(&self) -> Option<Arc<Queue>> {
        self.queue.clone()
    }
}

impl Queue {
    pub(in crate::runtime_cli::archive) fn pending(&self) -> bool {
        !self.actions.lock_unpoisoned().is_empty()
    }

    fn push(&self, action: Action) {
        self.actions
            .lock_unpoisoned()
            .push_back(action);
        self.ready.notify_waiters();
    }
}

impl Source {
    pub(in crate::runtime_cli) async fn dispatch(
        &self,
        engine: Arc<HttpEngine>,
        host: &str,
        port: i32,
    ) -> io::Result<()> {
        let queue = self
            .queue
            .upgrade()
            .context("HTTP TLS callback store was closed")
            .map_err(io::Error::other)?;
        let (done, wait) = oneshot::channel();
        queue.push(Action::Run {
            id: self.id,
            engine,
            host: host.to_owned(),
            port,
            done,
        });
        drop(queue);
        wait.await.map_err(io::Error::other)
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        if let Some(queue) = self.queue.upgrade() {
            queue.push(Action::Release(self.id));
        }
    }
}

pub(super) fn register<T>(
    caller: &mut Caller<'_, T>,
    client: Object,
    chars: &GuestArray,
    runtime: Access<T>,
) -> Result<Option<Arc<Source>>> {
    let Some(engine) = caller
        .get_export(abi::HTTP_TLS_ENGINE)
        .and_then(Extern::into_func)
    else {
        return Ok(None);
    };
    let context = struct_field(caller, &client, http_layout::CLIENT_SSL_CONTEXT)?;
    let constraints = if let Some(callback) = caller
        .get_export(abi::HTTP_TLS_CONSTRAINTS)
        .and_then(Extern::into_func)
    {
        let params = struct_field(caller, &client, http_layout::CLIENT_SSL_PARAMETERS)?;
        reference_field(&mut *caller, &params, jca::PARAMETERS_CONSTRAINTS as u32)?
            .map(|_| callback.typed(&*caller))
            .transpose()?
    } else {
        None
    };
    let constrained = constraints.is_some();
    if !constrained
        && reference_field(&mut *caller, &context, jca::SSL_CONTEXT_KEYS)?.is_none()
        && reference_field(&mut *caller, &context, jca::SSL_CONTEXT_TRUST)?.is_none()
    {
        return Ok(None);
    }
    let run = caller
        .get_export(abi::HTTP_TLS_TASK)
        .and_then(Extern::into_func)
        .context("missing HTTP TLS callback export")?;
    let callbacks = Callbacks {
        engine: engine.typed(&*caller)?,
        run: run.typed(&*caller)?,
        constraints,
    };
    let client = client.to_owned_rooted(&mut *caller)?;
    let chars = chars.to_owned_rooted(&mut *caller)?;
    let runtime = runtime(caller.data_mut());
    let handshakes = &mut runtime.handshakes;
    let queue = handshakes.queue.get_or_insert_with(|| {
        Arc::new(Queue {
            actions: Mutex::default(),
            ready: Arc::clone(&runtime.stages.ready),
        })
    });
    let id = handshakes.next;
    handshakes.next = id.checked_add(1).context("too many HTTP TLS requests")?;
    handshakes.requests.insert(
        id,
        Request {
            client,
            chars,
            callbacks,
            engine: None,
            failure: None,
        },
    );
    Ok(Some(Arc::new(Source {
        id,
        queue: Arc::downgrade(queue),
        constrained,
    })))
}

pub(super) fn failure<T>(
    caller: &mut Caller<'_, T>,
    runtime: Access<T>,
    source: &Source,
) -> Option<Object> {
    let failure = runtime(caller.data_mut())
        .handshakes
        .requests
        .get_mut(&source.id)?
        .failure
        .take()?;
    Some(failure.to_rooted(caller))
}

pub(in crate::runtime_cli::archive) fn pump<T: 'static>(
    store: &mut StoreContextMut<'_, T>,
    runtime: Access<T>,
) -> Result<bool> {
    let Some(queue) = runtime(store.data_mut()).handshakes.queue() else {
        return Ok(false);
    };
    let count = queue.actions.lock_unpoisoned().len();
    let mut delivered = false;
    for _ in 0..count {
        let action = queue
            .actions
            .lock_unpoisoned()
            .pop_front();
        match action {
            Some(Action::Run {
                id,
                engine,
                host,
                port,
                done,
            }) => {
                delivered = true;
                if !done.is_closed() {
                    let mut scope = RootScope::new(&mut *store);
                    run(
                        &mut scope.as_context_mut(),
                        runtime,
                        id,
                        &engine,
                        &host,
                        port,
                    )?;
                    let _ = done.send(());
                }
            }
            Some(Action::Release(id)) => {
                delivered = true;
                runtime(store.data_mut()).handshakes.requests.remove(&id);
            }
            None => break,
        }
    }
    Ok(delivered)
}

fn run<T: 'static>(
    store: &mut StoreContextMut<'_, T>,
    runtime: Access<T>,
    id: u64,
    engine: &HttpEngine,
    host: &str,
    port: i32,
) -> Result<()> {
    let request = runtime(store.data_mut())
        .handshakes
        .requests
        .get(&id)
        .context("missing request for HTTP TLS callback")?;
    let callbacks = request.callbacks.clone();
    let client = request.client.clone();
    let existing = request
        .engine
        .as_ref()
        .filter(|(identity, _)| *identity == engine.identity())
        .map(|(_, object)| object.clone());
    let object = if let Some(existing) = existing {
        existing.to_rooted(&mut *store)
    } else {
        let template = request.chars.clone();
        let client = client.to_rooted(&mut *store);
        let template = template.to_rooted(&mut *store);
        let chars: Vec<_> = host
            .encode_utf16()
            .map(|value| Val::I32(i32::from(value)))
            .collect();
        let chars = array(&mut *store, &template, &chars)?;
        let object = callbacks
            .engine
            .call(
                &mut *store,
                (Some(client.to_eqref()), Some(chars.to_eqref()), port),
            )?
            .context("missing HTTP TLS engine")?
            .rooted_struct(&mut *store)?
            .context("invalid HTTP TLS engine")?;
        let handle = engine.reference(&mut *store)?;
        object.set_payload_field(&mut *store, 0, Val::ExternRef(Some(handle.into())))?;
        let root = object.to_owned_rooted(&mut *store)?;
        if let Some(request) = runtime(store.data_mut()).handshakes.requests.get_mut(&id) {
            request.engine = Some((engine.identity(), root));
        }
        object
    };
    let result = if let Some(check) = callbacks.constraints
        && engine.constraints().is_none()
    {
        let client = client.to_rooted(&mut *store);
        check.call(
            &mut *store,
            (Some(object.to_eqref()), Some(client.to_eqref())),
        )
    } else {
        callbacks.run.call(&mut *store, Some(object.to_eqref()))
    };
    match result {
        Ok(()) => Ok(()),
        Err(error) if error.is::<ThrownException>() => {
            let thrown = store
                .take_pending_exception()
                .context("missing HTTP TLS exception")?;
            let failure = thrown
                .field(&mut *store, 0)?
                .anyref()
                .flatten()
                .context("missing HTTP TLS throwable")?
                .rooted_struct(&mut *store)?
                .context("invalid HTTP TLS throwable")?
                .to_owned_rooted(&mut *store)?;
            if let Some(request) = runtime(store.data_mut()).handshakes.requests.get_mut(&id) {
                request.failure = Some(failure);
            }
            Ok(())
        }
        Err(error) => Err(error),
    }
}
