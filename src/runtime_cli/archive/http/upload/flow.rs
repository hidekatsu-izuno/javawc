//! The HTTP subscriber's demand lives on the Wasmtime store with its Java producer.

use crate::runtime_cli::archive::{
    filesystem::{BufferBacking, BufferEndpoint},
    object::PayloadAllocator,
};

use std::sync::{Arc, Weak, atomic::Ordering};

use javawc::wasm::archive_runtime::{self as abi, Import};
use tokio::sync::oneshot;
use wasmtime::{
    Caller, ExternRef, Linker, OwnedRooted, Result, Rooted, StructRef, TypedFunc, Val, bail,
    ensure, error::Context,
};
use wasmtime_wasi_http::Error;

use super::{Access, Action, Attempt, Callback, Chunk, Driver, Reference, export};
use crate::runtime_cli::archive::http::GuestArray;

#[derive(Clone)]
pub(super) struct Exports {
    template: TypedFunc<(), Reference>,
    length: TypedFunc<Reference, i64>,
    subscribe: TypedFunc<(Reference, Reference), ()>,
    request: TypedFunc<Reference, ()>,
    cancel: TypedFunc<Reference, ()>,
}

impl Exports {
    pub(super) fn load<T>(caller: &mut Caller<'_, T>) -> Result<Self> {
        Ok(Self {
            template: export(caller, abi::HTTP_FLOW_TEMPLATE)?,
            length: export(caller, abi::HTTP_FLOW_LENGTH)?,
            subscribe: export(caller, abi::HTTP_FLOW_SUBSCRIBE)?,
            request: export(caller, abi::HTTP_FLOW_REQUEST)?,
            cancel: export(caller, abi::HTTP_FLOW_CANCEL)?,
        })
    }
}

pub(super) struct Upload {
    subscriber: OwnedRooted<StructRef>,
    phase: Phase,
    demand: Option<oneshot::Sender<Chunk>>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Phase {
    Subscribing,
    Idle,
    Queued,
    Requested,
    Complete,
    Failed,
}

impl Upload {
    fn schedule(&mut self, attempt: &Arc<Attempt>) {
        if self.phase == Phase::Idle
            && self.demand.is_some()
            && let Some(queue) = attempt.source.queue.upgrade()
        {
            self.phase = Phase::Queued;
            queue.push(Action::Request(Arc::clone(attempt)));
        }
    }

    fn demand(&mut self, attempt: &Arc<Attempt>, reply: oneshot::Sender<Chunk>) -> Result<()> {
        match self.phase {
            Phase::Complete => {
                let _ = reply.send(Ok(None));
            }
            Phase::Failed => {
                let _ = reply.send(Err(Error::HttpProtocolError));
            }
            _ => {
                ensure!(self.demand.is_none(), "overlapping HTTP body demand");
                self.demand = Some(reply);
                self.schedule(attempt);
            }
        }
        Ok(())
    }

    fn end(&mut self, failed: bool) {
        if matches!(self.phase, Phase::Complete | Phase::Failed) {
            return;
        }
        self.phase = if failed {
            Phase::Failed
        } else {
            Phase::Complete
        };
        if let Some(reply) = self.demand.take() {
            let _ = reply.send(if failed {
                Err(Error::HttpProtocolError)
            } else {
                Ok(None)
            });
        }
    }
}

impl<T: 'static> Driver<'_, '_, T> {
    fn flow_exports(&mut self) -> Result<Exports> {
        self.uploads()
            .exports
            .as_ref()
            .and_then(|exports| exports.flow.clone())
            .context("missing Java Flow publisher callbacks")
    }

    pub(super) fn flow_length(
        &mut self,
        attempt: &Attempt,
    ) -> Result<std::result::Result<i64, Error>> {
        let publisher = self
            .publisher(attempt)?
            .object
            .clone()
            .to_rooted(&mut self.store);
        let length = self
            .flow_exports()?
            .length
            .call(&mut self.store, Some(publisher.to_eqref()));
        Ok(self
            .capture(attempt, Callback::Open, length)?
            .ok_or(Error::HttpProtocolError))
    }

    pub(super) fn flow_read(
        &mut self,
        attempt: &Arc<Attempt>,
        reply: oneshot::Sender<Chunk>,
    ) -> Result<()> {
        if let Some(upload) = self.publisher(attempt)?.flows.get_mut(&attempt.id) {
            return upload.demand(attempt, reply);
        }
        let exports = self.flow_exports()?;
        let template = exports
            .template
            .call(&mut self.store, ())?
            .context("missing Flow subscriber template")?;
        let template = template
            .to_anyref()
            .as_struct(&self.store)?
            .context("invalid Flow subscriber template")?;
        let ty = template.ty(&self.store)?;
        let allocator = PayloadAllocator::new(&mut self.store, ty);
        // The subscriber can outlive the exchange if user code retains it.
        let token = ExternRef::new(&mut self.store, Arc::downgrade(attempt))?;
        let subscriber = PayloadAllocator::allocate(
            &mut self.store,
            &allocator,
            &[Val::ExternRef(Some(token)), Val::AnyRef(None), Val::I32(0)],
        )?;
        let root = subscriber.to_owned_rooted(&mut self.store)?;
        let state = Upload {
            subscriber: root,
            phase: Phase::Subscribing,
            demand: Some(reply),
        };
        self.publisher(attempt)?.flows.insert(attempt.id, state);
        let publisher = self
            .publisher(attempt)?
            .object
            .clone()
            .to_rooted(&mut self.store);
        let subscribe = exports.subscribe.call(
            &mut self.store,
            (Some(publisher.to_eqref()), Some(subscriber.to_eqref())),
        );
        if self.capture(attempt, Callback::Open, subscribe)?.is_none()
            && let Some(upload) = self.publisher(attempt)?.flows.get_mut(&attempt.id)
        {
            upload.end(true);
        }
        Ok(())
    }

    pub(super) fn flow_request(&mut self, attempt: &Attempt) -> Result<()> {
        let Some(upload) = self.publisher(attempt)?.flows.get_mut(&attempt.id) else {
            return Ok(());
        };
        if upload.phase != Phase::Queued {
            return Ok(());
        }
        upload.phase = Phase::Requested;
        let subscriber = upload.subscriber.clone().to_rooted(&mut self.store);
        let request = self
            .flow_exports()?
            .request
            .call(&mut self.store, Some(subscriber.to_eqref()));
        if self.capture(attempt, Callback::Open, request)?.is_none()
            && let Some(upload) = self.publisher(attempt)?.flows.get_mut(&attempt.id)
        {
            upload.end(true);
        }
        Ok(())
    }

    pub(super) fn flow_close(&mut self, attempt: &Attempt) -> Result<()> {
        if let Some(upload) = self.publisher(attempt)?.flows.remove(&attempt.id)
            && upload.phase != Phase::Complete
        {
            let subscriber = upload.subscriber.to_rooted(&mut self.store);
            let cancel = self
                .flow_exports()?
                .cancel
                .call(&mut self.store, Some(subscriber.to_eqref()));
            self.capture(attempt, Callback::Open, cancel)?;
        }
        Ok(())
    }
}

pub(in crate::runtime_cli::archive::http) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: Access<T>,
) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::HttpFlowSignal.name(),
        move |mut caller: Caller<'_, T>,
              token: Option<Rooted<ExternRef>>,
              event: i32,
              value: Reference| {
            let Some(attempt) = attempt(&caller, token)? else {
                return Ok(());
            };
            let failure = if event == abi::HTTP_FLOW_FAILED {
                let throwable = value
                    .context("missing Java Flow failure")?
                    .to_anyref()
                    .as_struct(&caller)?
                    .context("invalid Java Flow failure")?;
                Some(throwable.to_owned_rooted(&mut caller)?)
            } else {
                None
            };
            let uploads = &mut runtime(caller.data_mut()).uploads;
            let Some(publisher) = uploads.publishers.get_mut(&attempt.source.id) else {
                return Ok(());
            };
            let Some(upload) = publisher.flows.get_mut(&attempt.id) else {
                return Ok(());
            };
            match event {
                abi::HTTP_FLOW_SUBSCRIBED => {
                    if upload.phase == Phase::Subscribing {
                        upload.phase = Phase::Idle;
                        upload.schedule(&attempt);
                    }
                }
                abi::HTTP_FLOW_COMPLETED => upload.end(false),
                abi::HTTP_FLOW_FAILED => {
                    if !matches!(upload.phase, Phase::Complete | Phase::Failed) {
                        publisher.failure = failure;
                        upload.end(true);
                    }
                }
                _ => bail!("unknown Java Flow signal {event}"),
            }
            Ok::<(), wasmtime::Error>(())
        },
    )?;
    // Keep the array-only import for archives compiled before mapped uploads.
    linker.func_wrap(
        abi::MODULE,
        Import::HttpFlowBytes.name(),
        move |mut caller: Caller<'_, T>,
              token: Option<Rooted<ExternRef>>,
              array: GuestArray,
              offset: i32,
              length: i32| {
            submit(
                &mut caller,
                runtime,
                token,
                Some(array.to_eqref()),
                offset,
                length,
            )
            .map(|_| ())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::HttpFlowBuffer.name(),
        move |mut caller: Caller<'_, T>,
              token: Option<Rooted<ExternRef>>,
              backing: BufferBacking,
              offset: i32,
              length: i32| { submit(&mut caller, runtime, token, backing, offset, length) },
    )?;
    Ok(())
}

fn submit<T>(
    caller: &mut Caller<'_, T>,
    runtime: Access<T>,
    token: Option<Rooted<ExternRef>>,
    backing: BufferBacking,
    offset: i32,
    length: i32,
) -> Result<i32> {
    let Some(attempt) = attempt(caller, token)? else {
        return Ok(0);
    };
    let Some(upload) = active(caller, runtime, &attempt) else {
        return Ok(0);
    };
    if upload.phase != Phase::Requested {
        upload.end(true);
        return Ok(0);
    }
    if length == 0 {
        upload.phase = Phase::Idle;
        upload.schedule(&attempt);
        return Ok(0);
    }

    // Snapshot before onNext returns. NetworkBody may consume the chunk after
    // its publisher has modified the backing or closed the file channel.
    let source = BufferEndpoint::new(caller, backing)?;
    let Some(bytes) = source.snapshot(caller, offset, length)? else {
        // Keep demand pending while the guest propagates the mapped read error.
        return Ok(1);
    };
    if let Some(upload) = active(caller, runtime, &attempt) {
        upload.phase = Phase::Idle;
        let reply = upload.demand.take().context("missing Flow upload demand")?;
        let _ = reply.send(Ok(Some(bytes.into())));
    }
    Ok(0)
}

fn attempt<T>(
    caller: &Caller<'_, T>,
    token: Option<Rooted<ExternRef>>,
) -> Result<Option<Arc<Attempt>>> {
    let Some(token) = token else { return Ok(None) };
    let attempt = token
        .data(caller)?
        .and_then(|data| data.downcast_ref::<Weak<Attempt>>())
        .context("invalid HTTP Flow subscriber")?
        .upgrade();
    Ok(attempt.filter(|attempt| !attempt.stopped.load(Ordering::Acquire)))
}

fn active<'a, T>(
    caller: &'a mut Caller<'_, T>,
    runtime: Access<T>,
    attempt: &Attempt,
) -> Option<&'a mut Upload> {
    runtime(caller.data_mut())
        .uploads
        .publishers
        .get_mut(&attempt.source.id)?
        .flows
        .get_mut(&attempt.id)
}
