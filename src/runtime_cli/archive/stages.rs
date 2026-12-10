//! Completion-stage execution on the owning Wasmtime store.

use crate::runtime_cli::archive::object::Payload as _;

use std::{
    collections::HashMap,
    future::Future,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use javawc::wasm::archive_runtime::{self as abi, Import, future::*, http_layout};
use tokio::sync::Notify;
use wasmtime::{
    AsContextMut, Caller, EqRef, Extern, ExternRef, Linker, OwnedRooted, Result, RootScope, Rooted,
    StoreContextMut, StructRef, ThrownException, TypedFunc, Val, error::Context,
};
use wasmtime_wasi::runtime;

use super::{
    Runtime,
    http::{asynchronous, cookies, handshake, response, upload, websocket},
};

type Object = Rooted<StructRef>;
type Ref = Option<Rooted<EqRef>>;
type Access<T> = fn(&mut T) -> &mut Runtime;

#[derive(Default)]
pub(super) struct Stages {
    pub(super) ready: Arc<Notify>,
    pub(super) websockets: websocket::frames::Subscriptions,
    watched: HashMap<usize, Watch>,
    completed: Vec<Watch>,
    work: Vec<OwnedRooted<StructRef>>,
}

pub(in crate::runtime_cli) struct IoEvents {
    ready: Arc<Notify>,
    flags: Vec<Arc<AtomicBool>>,
    uploads: Option<Arc<upload::Queue>>,
    handshakes: Option<Arc<handshake::Queue>>,
    cookies: Option<Arc<cookies::Queue>>,
    responses: Vec<Arc<response::Publisher>>,
    websockets: Vec<Arc<websocket::frames::Socket>>,
}

struct Watch {
    source: OwnedRooted<StructRef>,
    completed: Arc<AtomicBool>,
}

struct Exports {
    poll: Option<TypedFunc<(Ref, i64), ()>>,
    executor: Option<TypedFunc<Ref, Ref>>,
    watch: Option<TypedFunc<(Ref, i32), i32>>,
    action: Option<TypedFunc<(i32, Ref, Ref, Ref), Ref>>,
    wrap: Option<TypedFunc<Ref, Ref>>,
    cancel: Option<TypedFunc<Ref, ()>>,
}

impl IoEvents {
    pub(in crate::runtime_cli) fn new(runtime: &Runtime) -> Self {
        Self {
            ready: Arc::clone(&runtime.stages.ready),
            flags: runtime
                .stages
                .watched
                .values()
                .map(|watch| Arc::clone(&watch.completed))
                .collect(),
            uploads: runtime.uploads.queue(),
            handshakes: runtime.handshakes.queue(),
            cookies: runtime.cookies.queue(),
            responses: runtime.responses.watched(),
            websockets: runtime.stages.websockets.watched(),
        }
    }

    pub(in crate::runtime_cli) async fn ready(&self) {
        loop {
            let signal = self.ready.notified();
            tokio::pin!(signal);
            signal.as_mut().enable();
            if self.flags.iter().any(|flag| flag.load(Ordering::Acquire))
                || self.uploads.as_ref().is_some_and(|queue| queue.pending())
                || self
                    .handshakes
                    .as_ref()
                    .is_some_and(|queue| queue.pending())
                || self.responses.iter().any(|publisher| publisher.ready())
                || self.websockets.iter().any(|socket| socket.ready())
                || self.cookies.as_ref().is_some_and(|queue| queue.pending())
            {
                return;
            }
            signal.await;
        }
    }

    pub(in crate::runtime_cli) fn wait<F: Future>(&self, io: F) -> Option<F::Output> {
        runtime::in_tokio(async {
            tokio::select! {
                biased;
                data = io => Some(data),
                _ = self.ready() => None,
            }
        })
    }
}

impl Exports {
    fn new<T>(caller: &mut Caller<'_, T>) -> Result<Self> {
        macro_rules! function {
            ($name:expr) => {
                caller
                    .get_export($name)
                    .and_then(Extern::into_func)
                    .map(|function| function.typed(&*caller))
                    .transpose()?
            };
        }
        Ok(Self {
            poll: function!(abi::FUTURE_POLL),
            executor: function!(abi::FUTURE_HTTP_EXECUTOR),
            watch: function!(abi::FUTURE_WATCH),
            action: function!(abi::FUTURE_ACTION),
            wrap: function!(abi::FUTURE_WRAP),
            cancel: function!(abi::FUTURE_CANCEL),
        })
    }
}

pub(in crate::runtime_cli) fn poll_ready<T: 'static>(
    caller: &mut Caller<'_, T>,
    runtime: Access<T>,
) -> Result<bool> {
    let exports = Exports::new(caller)?;
    Machine {
        store: caller.as_context_mut(),
        exports: &exports,
        runtime,
    }
    .events(0)
}

pub(super) fn pump_until<T: 'static>(
    caller: &mut Caller<'_, T>,
    runtime: Access<T>,
    wait: i64,
    completion: &Notify,
    finished: impl Fn() -> bool,
) -> Result<bool> {
    let start = Instant::now();
    let limit = (wait >= 0).then(|| Duration::from_nanos(wait as u64));
    loop {
        poll_ready(caller, runtime)?;
        if finished() {
            // A completed worker can have queued the final close during the pump.
            poll_ready(caller, runtime)?;
            return Ok(true);
        }
        let events = IoEvents::new(runtime(caller.data_mut()));
        let ready = async {
            let complete = completion.notified();
            tokio::pin!(complete);
            complete.as_mut().enable();
            if !finished() {
                tokio::select! { _ = events.ready() => {}, _ = complete => {} }
            }
        };
        let woke = match limit {
            Some(limit) => {
                let Some(remaining) = limit.checked_sub(start.elapsed()) else {
                    return Ok(false);
                };
                runtime::in_tokio(async { tokio::time::timeout(remaining, ready).await }).is_ok()
            }
            None => {
                runtime::in_tokio(ready);
                true
            }
        };
        if !woke {
            return Ok(false);
        }
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>, runtime: Access<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::FutureHttpExecutor.name(),
        move |mut caller: Caller<'_, T>, target: Object| {
            let exports = Exports::new(&mut caller)?;
            if exports.executor.is_none() {
                return Ok(None);
            }
            let mut machine = Machine {
                store: caller.as_context_mut(),
                exports: &exports,
                runtime,
            };
            match machine.producer(target)? {
                Some(source) => machine.http_executor(source),
                None => Ok(None),
            }
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::FutureDrive.name(),
        move |mut caller: Caller<'_, T>, target: Object, wait: i64| {
            let exports = Exports::new(&mut caller)?;
            Machine {
                store: caller.as_context_mut(),
                exports: &exports,
                runtime,
            }
            .drive(target, wait)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::FutureAttach.name(),
        move |mut caller: Caller<'_, T>, node: Object| {
            let exports = Exports::new(&mut caller)?;
            let mut machine = Machine {
                store: caller.as_context_mut(),
                exports: &exports,
                runtime,
            };
            let source = machine
                .object(node, SOURCE)?
                .context("missing stage source")?;
            machine.attach(node, source, true)?;
            machine.events(0)?;
            Ok(())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::FutureNotify.name(),
        move |mut caller: Caller<'_, T>, source: Object| {
            let exports = Exports::new(&mut caller)?;
            let mut machine = Machine {
                store: caller.as_context_mut(),
                exports: &exports,
                runtime,
            };
            machine.publish(source)?;
            machine.drain()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::FutureWatch.name(),
        move |mut caller: Caller<'_, T>,
              source: Object,
              task: Option<Rooted<ExternRef>>,
              add: i32|
              -> Result<()> {
            if let Some(task) = task {
                let data = task.data(&caller)?;
                let completed = if let Some(opening) =
                    data.and_then(|value| value.downcast_ref::<websocket::Task>())
                {
                    opening.completed()
                } else if let Some(write) =
                    data.and_then(|value| value.downcast_ref::<Arc<websocket::frames::SendTask>>())
                {
                    write.completed()
                } else {
                    asynchronous::completion(&caller, &task)?
                };
                let key = Arc::as_ptr(&completed) as usize;
                if add != 0 {
                    let source = source.to_owned_rooted(&mut caller)?;
                    runtime(caller.data_mut())
                        .stages
                        .watched
                        .entry(key)
                        .or_insert(Watch { source, completed });
                } else {
                    runtime(caller.data_mut()).stages.watched.remove(&key);
                }
            }
            Ok(())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::FutureEvents.name(),
        move |mut caller: Caller<'_, T>, wait: i64| {
            let exports = Exports::new(&mut caller)?;
            let mut machine = Machine {
                store: caller.as_context_mut(),
                exports: &exports,
                runtime,
            };
            Ok(i32::from(machine.events(wait)?))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::FutureCancelSource.name(),
        move |mut caller: Caller<'_, T>, target: Object| {
            let exports = Exports::new(&mut caller)?;
            let mut machine = Machine {
                store: caller.as_context_mut(),
                exports: &exports,
                runtime,
            };
            if let Some(source) = machine.object(target, CANCEL_ORIGIN)? {
                exports
                    .cancel
                    .as_ref()
                    .context("missing future cancellation callback")?
                    .call(&mut machine.store, Some(source.to_eqref()))?;
            }
            Ok(())
        },
    )?;
    Ok(())
}

struct Machine<'a, 'b, T: 'static> {
    store: StoreContextMut<'a, T>,
    exports: &'b Exports,
    runtime: Access<T>,
}

impl<T: 'static> Machine<'_, '_, T> {
    fn stages(&mut self) -> &mut Stages {
        &mut (self.runtime)(self.store.data_mut()).stages
    }

    fn state(&mut self, future: Object) -> Result<i32> {
        future
            .payload_field(&mut self.store, STATE as usize)?
            .i32()
            .context("invalid future state")
    }

    fn reference(&mut self, object: Object, field: u32) -> Result<Ref> {
        let field = object.payload_field(&mut self.store, field as usize)?;
        field
            .anyref()
            .context("invalid future reference")?
            .map(|reference| {
                reference
                    .as_eqref(&mut self.store)
                    .and_then(|r| r.context("invalid future reference"))
            })
            .transpose()
    }

    fn object(&mut self, object: Object, field: u32) -> Result<Option<Object>> {
        self.reference(object, field)?
            .map(|reference| {
                reference
                    .to_anyref()
                    .as_struct(&self.store)?
                    .context("invalid future link")
            })
            .transpose()
    }

    fn put(&mut self, object: Object, field: u32, value: Ref) -> Result<()> {
        object.set_payload_field(
            &mut self.store,
            field as usize,
            Val::AnyRef(value.map(|reference| reference.to_anyref())),
        )
    }

    fn link(&mut self, object: Object, field: u32, value: Option<Object>) -> Result<()> {
        self.put(object, field, value.map(|reference| reference.to_eqref()))
    }

    fn poll(&mut self, future: Object, wait: i64) -> Result<()> {
        self.exports
            .poll
            .as_ref()
            .context("missing future poll callback")?
            .call(&mut self.store, (Some(future.to_eqref()), wait))
    }

    fn http_executor(&mut self, future: Object) -> Result<Option<Rooted<EqRef>>> {
        match &self.exports.executor {
            Some(executor) => executor.call(&mut self.store, Some(future.to_eqref())),
            None => Ok(None),
        }
    }

    fn watch(&mut self, future: Object, add: bool) -> Result<bool> {
        let Some(watch) = &self.exports.watch else {
            return Ok(false);
        };
        Ok(watch.call(&mut self.store, (Some(future.to_eqref()), i32::from(add)))? != 0)
    }

    fn producer(&mut self, target: Object) -> Result<Option<Object>> {
        // A thenCompose callback can return the very stage being completed.
        let mut slow = target;
        let mut fast = Some(target);
        while let Some(parent) = self.object(slow, PRODUCER)? {
            slow = parent;
            if let Some(check) = fast {
                fast = match self.object(check, PRODUCER)? {
                    Some(parent) => self.object(parent, PRODUCER)?,
                    None => None,
                };
                if let Some(check) = fast
                    && Rooted::ref_eq(&self.store, &slow, &check)?
                {
                    return Ok(None);
                }
            }
        }
        Ok(Some(slow))
    }

    fn drive(&mut self, target: Object, wait: i64) -> Result<()> {
        if self.state(target)? != PENDING {
            return Ok(());
        }
        if wait == 0 {
            self.poll(target, 0)?;
            if self.exports.executor.is_some()
                && self.object(target, PRODUCER)?.is_some()
                && let Some(root) = self.producer(target)?
                && self.http_executor(root)?.is_some()
            {
                self.poll(root, 0)?;
            }
            self.events(0)?;
            return Ok(());
        }
        let start = Instant::now();
        let mut temporary_watch = None;
        while self.state(target)? == PENDING {
            self.drain()?;
            if self.state(target)? != PENDING {
                break;
            }
            if let Some(root) = self.producer(target)? {
                self.poll(root, 0)?;
                if self.state(target)? != PENDING {
                    break;
                }
                if self.state(root)? == PENDING
                    && self.watch(root, true)?
                    && self.object(root, LISTENERS)?.is_none()
                {
                    temporary_watch = Some(root);
                }
            }
            let remaining = if wait > 0 {
                wait.saturating_sub(i64::try_from(start.elapsed().as_nanos()).unwrap_or(i64::MAX))
                    .max(0)
            } else {
                wait
            };
            let progressed = self.events(remaining)?;
            if remaining == 0 || !progressed {
                break;
            }
        }
        if let Some(root) = temporary_watch
            && self.state(root)? == PENDING
            && self.object(root, LISTENERS)?.is_none()
        {
            self.watch(root, false)?;
        }
        Ok(())
    }

    fn events(&mut self, wait: i64) -> Result<bool> {
        self.drain()?;
        let mut delivered = upload::pump(&mut self.store, self.runtime)?;
        delivered |= handshake::pump(&mut self.store, self.runtime)?;
        delivered |= cookies::pump(&mut self.store, self.runtime)?;
        delivered |= response::pump(&mut self.store, self.runtime)?;
        delivered |= websocket::frames::pump(&mut self.store, self.runtime)?;
        if !delivered
            && wait != 0
            && self.stages().completed.is_empty()
            && !self.stages().watched.values().any(Watch::ready)
        {
            let events = IoEvents::new((self.runtime)(self.store.data_mut()));
            runtime::in_tokio(async {
                if wait < 0 {
                    events.ready().await;
                } else {
                    let _ = tokio::time::timeout(Duration::from_nanos(wait as u64), events.ready())
                        .await;
                }
            });
            delivered = upload::pump(&mut self.store, self.runtime)?;
            delivered |= handshake::pump(&mut self.store, self.runtime)?;
            delivered |= cookies::pump(&mut self.store, self.runtime)?;
            delivered |= response::pump(&mut self.store, self.runtime)?;
            delivered |= websocket::frames::pump(&mut self.store, self.runtime)?;
        }
        loop {
            let stages = self.stages();
            if stages.completed.is_empty() {
                stages.completed.extend(
                    stages
                        .watched
                        .extract_if(|_, watch| watch.ready())
                        .map(|(_, watch)| watch),
                );
            }
            let Some(ready) = stages.completed.pop() else {
                return Ok(delivered);
            };
            delivered = true;
            let mut scope = RootScope::new(&mut self.store);
            let source = ready.source.to_rooted(&mut scope);
            let mut execution = Machine {
                store: scope.as_context_mut(),
                exports: self.exports,
                runtime: self.runtime,
            };
            // The worker has exited its network future. Joining here only collects its result.
            execution.poll(source, -1)?;
        }
    }

    fn attach(&mut self, node: Object, source: Object, inherit_cancel: bool) -> Result<()> {
        let target = self
            .object(node, TARGET)?
            .context("missing dependent stage")?;
        if self.state(target)? != PENDING {
            return Ok(());
        }
        self.link(node, SOURCE, Some(source))?;
        if self.state(source)? != PENDING {
            return self.enqueue(node);
        }
        self.link(target, PRODUCER, Some(source))?;
        let previous = self.object(source, LISTENERS)?;
        self.link(node, NEXT, previous)?;
        self.link(source, LISTENERS, Some(node))?;
        let http = self.watch(source, true)?;
        if inherit_cancel {
            let origin = if http {
                Some(source)
            } else {
                self.object(source, CANCEL_ORIGIN)?
            };
            self.link(target, CANCEL_ORIGIN, origin)?;
        }
        Ok(())
    }

    fn enqueue(&mut self, node: Object) -> Result<()> {
        let node = node.to_owned_rooted(&mut self.store)?;
        self.stages().work.push(node);
        Ok(())
    }

    fn publish(&mut self, source: Object) -> Result<()> {
        let parent = self.object(source, PRODUCER)?;
        self.link(source, PRODUCER, None)?;
        self.link(source, CANCEL_ORIGIN, None)?;
        if let Some(parent) = parent
            && self.state(parent)? == PENDING
        {
            self.unlink(parent, source)?;
        }
        let first = self.object(source, LISTENERS)?;
        self.link(source, LISTENERS, None)?;
        let start = self.stages().work.len();
        let mut node = first;
        while let Some(current) = node {
            node = self.object(current, NEXT)?;
            self.link(current, NEXT, None)?;
            self.enqueue(current)?;
        }
        self.stages().work[start..].reverse();
        Ok(())
    }

    fn unlink(&mut self, parent: Object, target: Object) -> Result<()> {
        let mut previous = (parent, LISTENERS);
        while let Some(node) = self.object(previous.0, previous.1)? {
            if let Some(child) = self.object(node, TARGET)?
                && Rooted::ref_eq(&self.store, &child, &target)?
            {
                let next = self.object(node, NEXT)?;
                self.link(previous.0, previous.1, next)?;
                if previous.1 == LISTENERS && next.is_none() {
                    self.watch(parent, false)?;
                }
                break;
            }
            previous = (node, NEXT);
        }
        Ok(())
    }

    fn drain(&mut self) -> Result<()> {
        while let Some(node) = self.stages().work.pop() {
            let mut scope = RootScope::new(&mut self.store);
            let node = node.to_rooted(&mut scope);
            let mut execution = Machine {
                store: scope.as_context_mut(),
                exports: self.exports,
                runtime: self.runtime,
            };
            execution.step(node)?;
        }
        Ok(())
    }

    fn step(&mut self, node: Object) -> Result<()> {
        let target = self
            .object(node, TARGET)?
            .context("missing dependent stage")?;
        if self.state(target)? != PENDING {
            return Ok(());
        }
        let source = self.object(node, SOURCE)?.context("missing stage source")?;
        let kind = node
            .payload_field(&mut self.store, KIND as usize)?
            .i32()
            .context("invalid stage action")?;
        let succeeded = self.state(source)? == SUCCESS;
        let outcome = self.reference(source, OUTCOME)?;
        let value = if succeeded { outcome } else { None };
        let failure = if succeeded { None } else { outcome };
        if kind == HTTP_HANDLER && succeeded {
            return self.start_handled(
                node,
                target,
                value.context("missing HTTP exchange response")?,
            );
        }
        if kind == HTTP_BODY {
            let publisher = self.reference(target, http_layout::HANDLED_PUBLISHER)?;
            self.put(target, http_layout::HANDLED_PUBLISHER, None)?;
            if failure.is_some() {
                self.finish(target, None, failure)?;
                return self.abort_response(publisher);
            }
        }
        let run = match kind {
            RELAY => false,
            HANDLE | OBSERVE => true,
            RECOVER | RECOVER_COMPOSE => !succeeded,
            _ => succeeded,
        };
        if !run {
            return self.finish(target, value, failure);
        }
        let action = self.reference(node, ACTION)?;
        match self.invoke(kind, action, value, failure)? {
            Ok(result) if matches!(kind, COMPOSE | RECOVER_COMPOSE) => {
                let returned = result
                    .context("missing composed stage")?
                    .to_anyref()
                    .as_struct(&self.store)?
                    .context("invalid composed stage")?;
                node.set_payload_field(&mut self.store, KIND as usize, Val::I32(RELAY))?;
                self.put(node, ACTION, None)?;
                self.attach(node, returned, false)
            }
            Ok(_) if kind == OBSERVE => self.finish(target, value, failure),
            Ok(result) => self.finish(target, result, None),
            Err(error) => {
                if kind == OBSERVE
                    && let Some(original) = failure
                {
                    if !Rooted::ref_eq(&self.store, &original, &error)? {
                        let _ = self.invoke(SUPPRESS, Some(original), None, Some(error))?;
                    }
                    self.finish(target, None, Some(original))
                } else {
                    self.finish(target, None, Some(error))
                }
            }
        }
    }

    fn start_handled(
        &mut self,
        node: Object,
        target: Object,
        response: Rooted<EqRef>,
    ) -> Result<()> {
        let raw = response
            .to_anyref()
            .as_struct(&self.store)?
            .context("invalid HTTP exchange response")?;
        let Some(publisher) = self.reference(raw, http_layout::RESPONSE_BODY)? else {
            // A failed HTTPS CONNECT returns a synthetic 407 without a body.
            wasmtime::ensure!(
                raw.payload_field(&mut self.store, 0)?.unwrap_i32() == 407,
                "missing response publisher"
            );
            return self.finish(target, Some(response), None);
        };
        self.put(target, http_layout::HANDLED_PUBLISHER, Some(publisher))?;
        let handler = self.reference(node, ACTION)?;
        let subscriber = match self.invoke(HTTP_HANDLER, handler, Some(response), None)? {
            Ok(subscriber) => subscriber,
            Err(error) => return self.fail_handled(target, publisher, error),
        };
        if self.state(target)? != PENDING {
            return self.abort_response(Some(publisher));
        }
        match self.invoke(
            HTTP_SUBSCRIBE,
            Some(publisher),
            subscriber,
            Some(target.to_eqref()),
        )? {
            Ok(None) => {}
            Ok(Some(error)) | Err(error) => return self.fail_handled(target, publisher, error),
        }
        if self.state(target)? != PENDING {
            return Ok(());
        }
        let body = match self.invoke(HTTP_BODY_STAGE, subscriber, None, None)? {
            Ok(stage) => stage.context("missing HTTP body stage")?,
            Err(error) => return self.fail_handled(target, publisher, error),
        };
        let body = body
            .to_anyref()
            .as_struct(&self.store)?
            .context("invalid HTTP body stage")?;
        node.set_payload_field(&mut self.store, KIND as usize, Val::I32(HTTP_BODY))?;
        self.put(node, ACTION, Some(response))?;
        self.attach(node, body, false)
    }

    fn fail_handled(
        &mut self,
        target: Object,
        publisher: Rooted<EqRef>,
        error: Rooted<EqRef>,
    ) -> Result<()> {
        self.put(target, http_layout::HANDLED_PUBLISHER, None)?;
        self.finish(target, None, Some(error))?;
        self.abort_response(Some(publisher))
    }

    fn abort_response(&mut self, publisher: Ref) -> Result<()> {
        if publisher.is_some() {
            let _ = self.invoke(HTTP_ABORT, publisher, None, None)?;
        }
        Ok(())
    }

    fn invoke(
        &mut self,
        kind: i32,
        action: Ref,
        value: Ref,
        failure: Ref,
    ) -> Result<std::result::Result<Ref, Rooted<EqRef>>> {
        let dispatch = self
            .exports
            .action
            .as_ref()
            .context("missing stage action callback")?;
        match dispatch.call(&mut self.store, (kind, action, value, failure)) {
            Ok(value) => Ok(Ok(value)),
            Err(error) if error.is::<ThrownException>() => {
                let thrown = self
                    .store
                    .take_pending_exception()
                    .context("missing Java stage exception")?;
                let value = thrown.field(&mut self.store, 0)?;
                let value = value.anyref().flatten().context("missing Java throwable")?;
                Ok(Err(value
                    .as_eqref(&mut self.store)?
                    .context("invalid Java throwable")?))
            }
            Err(error) => Err(error),
        }
    }

    fn finish(&mut self, target: Object, value: Ref, failure: Ref) -> Result<()> {
        // A callback can complete or cancel its own dependent before returning.
        if self.state(target)? != PENDING {
            return Ok(());
        }
        let (state, outcome) = if failure.is_some() {
            let wrap = self
                .exports
                .wrap
                .as_ref()
                .context("missing completion exception callback")?;
            (FAILURE, wrap.call(&mut self.store, failure)?)
        } else {
            (SUCCESS, value)
        };
        self.put(target, OUTCOME, outcome)?;
        target.set_payload_field(&mut self.store, STATE as usize, Val::I32(state))?;
        self.publish(target)
    }
}

impl Watch {
    fn ready(&self) -> bool {
        self.completed.load(Ordering::Acquire)
    }
}
