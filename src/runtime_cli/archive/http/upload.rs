//! The transport requests one chunk at a time from the owning Wasmtime store.

use crate::runtime_cli::archive::object::PayloadType as _;

pub(super) mod flow;

use std::{
    collections::{HashMap, VecDeque},
    future::Future,
    pin::Pin,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    task::{Context, Poll},
};

use http_body_util::BodyExt;
use hyper::body::{Body, Bytes, Frame, SizeHint};
use javawc::wasm::archive_runtime as abi;
use tokio::sync::{Notify, oneshot};
use wasmtime::{
    AsContextMut, Caller, EqRef, Extern, OwnedRooted, Result, RootScope, Rooted, StoreContextMut,
    StructRef, ThrownException, TypedFunc, ensure, error::Context as _,
};
#[cfg(test)]
use wasmtime_wasi::runtime;
use wasmtime_wasi_http::{Error, WasiBody};

use super::{super::Runtime, array_field, payload};

type Access<T> = fn(&mut T) -> &mut Runtime;
type Object = Rooted<StructRef>;
type Reference = Option<Rooted<EqRef>>;
type Chunk = std::result::Result<Option<Bytes>, Error>;

#[derive(Default)]
pub(in crate::runtime_cli::archive) struct Uploads {
    queue: Option<Arc<Queue>>,
    exports: Option<Exports>,
    next: u64,
    publishers: HashMap<u64, Publisher>,
}

struct Publisher {
    object: OwnedRooted<StructRef>,
    streams: HashMap<u64, OwnedRooted<StructRef>>,
    failure: Option<OwnedRooted<StructRef>>,
    flows: HashMap<u64, flow::Upload>,
}

#[derive(Clone)]
struct Exports {
    open: TypedFunc<Reference, Reference>,
    read: TypedFunc<Reference, i32>,
    close: TypedFunc<Reference, ()>,
    wrap: TypedFunc<Reference, Reference>,
    flow: Option<flow::Exports>,
}

pub(in crate::runtime_cli::archive) struct Queue {
    actions: Mutex<VecDeque<Action>>,
    ready: Arc<Notify>,
}

enum Action {
    Length(
        Arc<Attempt>,
        oneshot::Sender<std::result::Result<i64, Error>>,
    ),
    Read(Arc<Attempt>, oneshot::Sender<Chunk>),
    Request(Arc<Attempt>),
    Close(Arc<Attempt>),
    Release(u64),
}

enum Callback {
    Open,
    Read,
    Close,
}

pub(super) struct Source {
    id: u64,
    queue: Weak<Queue>,
    next_attempt: AtomicU64,
    flow: bool,
}

struct Attempt {
    source: Arc<Source>,
    id: u64,
    stopped: AtomicBool,
}

pub(super) struct Lease(Arc<Attempt>);

struct NetworkBody {
    lease: Lease,
    reply: Option<oneshot::Receiver<Chunk>>,
    eof: bool,
    remaining: Option<u64>,
    last: Option<Bytes>,
}

impl Uploads {
    pub(in crate::runtime_cli::archive) fn queue(&self) -> Option<Arc<Queue>> {
        self.queue.clone()
    }
}

impl Queue {
    pub(in crate::runtime_cli::archive) fn pending(&self) -> bool {
        !self.actions.lock().expect("HTTP upload queue").is_empty()
    }

    fn push(&self, action: Action) {
        self.actions
            .lock()
            .expect("HTTP upload queue")
            .push_back(action);
        self.ready.notify_waiters();
    }

    fn pop(&self) -> Option<Action> {
        self.actions.lock().expect("HTTP upload queue").pop_front()
    }
}

impl Source {
    pub(super) async fn body(
        self: &Arc<Self>,
    ) -> std::result::Result<(WasiBody, Lease, Option<u64>), Error> {
        let attempt = Arc::new(Attempt {
            source: Arc::clone(self),
            id: self.next_attempt.fetch_add(1, Ordering::Relaxed),
            stopped: AtomicBool::new(false),
        });
        let lease = Lease(Arc::clone(&attempt));
        let length = if self.flow {
            let queue = self.queue.upgrade().ok_or(Error::HttpProtocolError)?;
            let (send, receive) = oneshot::channel();
            queue.push(Action::Length(Arc::clone(&attempt), send));
            let length = receive.await.map_err(|_| Error::HttpProtocolError)??;
            u64::try_from(length).ok()
        } else {
            None
        };
        let body = NetworkBody {
            lease: Lease(attempt),
            reply: None,
            eof: length == Some(0),
            remaining: length,
            last: None,
        };
        Ok((body.boxed_unsync(), lease, length))
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        if let Some(queue) = self.queue.upgrade() {
            queue.push(Action::Release(self.id));
        }
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        if !self.0.stopped.swap(true, Ordering::AcqRel)
            && let Some(queue) = self.0.source.queue.upgrade()
        {
            queue.push(Action::Close(Arc::clone(&self.0)));
        }
    }
}

impl Body for NetworkBody {
    type Data = Bytes;
    type Error = Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<std::result::Result<Frame<Bytes>, Error>>> {
        loop {
            if self.is_end_stream() {
                self.reply.take();
                return Poll::Ready(None);
            }
            if self.reply.is_none() {
                let Some(queue) = self.lease.0.source.queue.upgrade() else {
                    self.eof = true;
                    return Poll::Ready(Some(Err(Error::HttpProtocolError)));
                };
                let (send, receive) = oneshot::channel();
                queue.push(Action::Read(Arc::clone(&self.lease.0), send));
                self.reply = Some(receive);
            }
            let reply = self.reply.as_mut().expect("pending HTTP upload read");
            let result = std::task::ready!(Pin::new(reply).poll(cx));
            self.reply.take();
            match result.unwrap_or(Err(Error::HttpProtocolError)) {
                Ok(Some(bytes)) => {
                    if let Some(remaining) = &mut self.remaining {
                        let Some(left) = remaining.checked_sub(bytes.len() as u64) else {
                            self.eof = true;
                            return Poll::Ready(Some(Err(Error::HttpRequestBodySize(None))));
                        };
                        *remaining = left;
                        if left == 0 {
                            // Hyper stops polling when it writes the declared length. Wait
                            // for onComplete (or excess data) before releasing the last frame.
                            self.last = Some(bytes);
                            continue;
                        }
                    }
                    return Poll::Ready(Some(Ok(Frame::data(bytes))));
                }
                Ok(None) => {
                    self.eof = true;
                    if self.remaining.is_some_and(|left| left != 0) {
                        return Poll::Ready(Some(Err(Error::HttpRequestBodySize(None))));
                    }
                    return Poll::Ready(self.last.take().map(|bytes| Ok(Frame::data(bytes))));
                }
                Err(error) => {
                    self.eof = true;
                    return Poll::Ready(Some(Err(error)));
                }
            }
        }
    }

    fn is_end_stream(&self) -> bool {
        self.eof || self.lease.0.stopped.load(Ordering::Acquire)
    }

    fn size_hint(&self) -> SizeHint {
        match self.remaining {
            Some(remaining) => SizeHint::with_exact(
                remaining + self.last.as_ref().map_or(0, |last| last.len() as u64),
            ),
            None => SizeHint::default(),
        }
    }
}

pub(super) fn kind<T>(caller: &mut Caller<'_, T>, publisher: Object) -> Result<i32> {
    if let Some(export) = caller
        .get_export(abi::HTTP_UPLOAD_KIND)
        .and_then(Extern::into_func)
    {
        return export
            .typed::<Reference, i32>(&*caller)?
            .call(caller, Some(publisher.to_eqref()));
    }
    // Artifacts compiled before the Flow ABI contain only these two layouts.
    Ok(if publisher.ty(&*caller)?.payload_fields().len() == 1 {
        abi::HTTP_UPLOAD_STREAM
    } else {
        abi::HTTP_UPLOAD_BYTES
    })
}

fn export<T, P: wasmtime::WasmParams, R: wasmtime::WasmResults>(
    caller: &mut Caller<'_, T>,
    name: &str,
) -> Result<TypedFunc<P, R>> {
    caller
        .get_export(name)
        .and_then(Extern::into_func)
        .with_context(|| format!("missing HTTP upload callback {name}"))?
        .typed(&*caller)
}

pub(super) fn register<T>(
    caller: &mut Caller<'_, T>,
    runtime: Access<T>,
    publisher: Object,
    flow: bool,
) -> Result<Arc<Source>> {
    if runtime(caller.data_mut()).uploads.exports.is_none() {
        let exports = Exports {
            open: export(caller, abi::HTTP_UPLOAD_OPEN)?,
            read: export(caller, abi::HTTP_UPLOAD_READ)?,
            close: export(caller, abi::HTTP_UPLOAD_CLOSE)?,
            wrap: export(caller, abi::HTTP_UPLOAD_WRAP)?,
            flow: None,
        };
        runtime(caller.data_mut()).uploads.exports = Some(exports);
    }
    if flow
        && runtime(caller.data_mut())
            .uploads
            .exports
            .as_ref()
            .is_some_and(|exports| exports.flow.is_none())
    {
        let callbacks = flow::Exports::load(caller)?;
        runtime(caller.data_mut())
            .uploads
            .exports
            .as_mut()
            .expect("HTTP exports")
            .flow = Some(callbacks);
    }
    let object = publisher.to_owned_rooted(&mut *caller)?;
    let runtime = runtime(caller.data_mut());
    let uploads = &mut runtime.uploads;
    let queue = uploads.queue.get_or_insert_with(|| {
        Arc::new(Queue {
            actions: Mutex::default(),
            ready: Arc::clone(&runtime.stages.ready),
        })
    });
    let id = uploads.next;
    uploads.next = id.checked_add(1).context("too many HTTP uploads")?;
    uploads.publishers.insert(
        id,
        Publisher {
            object,
            streams: HashMap::new(),
            failure: None,
            flows: HashMap::new(),
        },
    );
    Ok(Arc::new(Source {
        id,
        queue: Arc::downgrade(queue),
        next_attempt: AtomicU64::new(0),
        flow,
    }))
}

pub(super) fn failure<T>(
    caller: &mut Caller<'_, T>,
    runtime: Access<T>,
    source: &Source,
) -> Option<Object> {
    let failure = runtime(caller.data_mut())
        .uploads
        .publishers
        .get_mut(&source.id)?
        .failure
        .take()?;
    Some(failure.to_rooted(caller))
}

pub(in crate::runtime_cli::archive) fn pump<T: 'static>(
    store: &mut StoreContextMut<'_, T>,
    runtime: Access<T>,
) -> Result<bool> {
    let uploads = &mut runtime(store.data_mut()).uploads;
    let (Some(queue), Some(exports)) = (uploads.queue(), uploads.exports.clone()) else {
        return Ok(false);
    };
    // Process a snapshot so polling a Future or running a loop tick stays bounded
    // when the transport asks immediately for the next chunk.
    let count = queue.actions.lock().expect("HTTP upload queue").len();
    let mut processed = false;
    for _ in 0..count {
        let Some(action) = queue.pop() else { break };
        processed = true;
        let mut scope = RootScope::new(&mut *store);
        let mut execution = Driver {
            store: scope.as_context_mut(),
            runtime,
            exports: &exports,
        };
        match action {
            Action::Length(attempt, reply) => {
                if !reply.is_closed() && !attempt.stopped.load(Ordering::Acquire) {
                    let length = execution.flow_length(&attempt)?;
                    let _ = reply.send(length);
                }
            }
            Action::Read(attempt, reply) => {
                if !reply.is_closed() && !attempt.stopped.load(Ordering::Acquire) {
                    if attempt.source.flow {
                        execution.flow_read(&attempt, reply)?;
                    } else {
                        let chunk = execution.read(&attempt)?;
                        let _ = reply.send(chunk);
                    }
                }
            }
            Action::Request(attempt) => {
                if !attempt.stopped.load(Ordering::Acquire) {
                    execution.flow_request(&attempt)?;
                }
            }
            Action::Close(attempt) => {
                if attempt.source.flow {
                    execution.flow_close(&attempt)?;
                } else {
                    execution.close(&attempt)?;
                }
            }
            Action::Release(source) => {
                execution.uploads().publishers.remove(&source);
            }
        }
    }
    Ok(processed)
}

struct Driver<'a, 'b, T: 'static> {
    store: StoreContextMut<'a, T>,
    runtime: Access<T>,
    exports: &'b Exports,
}

impl<T: 'static> Driver<'_, '_, T> {
    fn uploads(&mut self) -> &mut Uploads {
        &mut (self.runtime)(self.store.data_mut()).uploads
    }

    fn publisher(&mut self, attempt: &Attempt) -> Result<&mut Publisher> {
        self.uploads()
            .publishers
            .get_mut(&attempt.source.id)
            .context("missing HTTP upload publisher")
    }

    fn read(&mut self, attempt: &Attempt) -> Result<Chunk> {
        let stream = match self.publisher(attempt)?.streams.remove(&attempt.id) {
            Some(stream) => stream,
            None => {
                let publisher = self.publisher(attempt)?.object.clone();
                let publisher = publisher.to_rooted(&mut self.store);
                let open = self
                    .exports
                    .open
                    .call(&mut self.store, Some(publisher.to_eqref()));
                let Some(stream) = self.capture(attempt, Callback::Open, open)?.flatten() else {
                    return Ok(Err(Error::HttpProtocolError));
                };
                stream
                    .to_anyref()
                    .as_struct(&self.store)?
                    .context("invalid HTTP upload stream")?
                    .to_owned_rooted(&mut self.store)?
            }
        };
        let input = stream.to_rooted(&mut self.store);
        if attempt.stopped.load(Ordering::Acquire) {
            self.finish(attempt, input)?;
            return Ok(Ok(None));
        }
        let read = self
            .exports
            .read
            .call(&mut self.store, Some(input.to_eqref()));
        match self.capture(attempt, Callback::Read, read)? {
            Some(count) if count > 0 && !attempt.stopped.load(Ordering::Acquire) => {
                let bytes = array_field(&mut self.store, &input, 1)?;
                ensure!(
                    count as u32 <= bytes.len(&self.store)?,
                    "invalid HTTP upload read count"
                );
                let chunk = payload(&mut self.store, &bytes, 0, count)?;
                self.publisher(attempt)?.streams.insert(attempt.id, stream);
                Ok(Ok(Some(chunk)))
            }
            count => {
                let closed = self.finish(attempt, input)?;
                Ok(if count.is_some() && closed {
                    Ok(None)
                } else {
                    Err(Error::HttpProtocolError)
                })
            }
        }
    }

    fn close(&mut self, attempt: &Attempt) -> Result<()> {
        if let Some(input) = self.publisher(attempt)?.streams.remove(&attempt.id) {
            let input = input.to_rooted(&mut self.store);
            self.finish(attempt, input)?;
        }
        Ok(())
    }

    fn finish(&mut self, attempt: &Attempt, input: Object) -> Result<bool> {
        let close = self
            .exports
            .close
            .call(&mut self.store, Some(input.to_eqref()));
        Ok(self.capture(attempt, Callback::Close, close)?.is_some())
    }

    fn capture<V>(
        &mut self,
        attempt: &Attempt,
        callback: Callback,
        result: Result<V>,
    ) -> Result<Option<V>> {
        match result {
            Ok(value) => Ok(Some(value)),
            Err(error) if error.is::<ThrownException>() => {
                let thrown = self
                    .store
                    .take_pending_exception()
                    .context("missing Java upload exception")?;
                let value = thrown.field(&mut self.store, 0)?;
                let cause = value
                    .anyref()
                    .flatten()
                    .context("missing upload failure")?
                    .as_eqref(&mut self.store)?
                    .context("invalid upload failure")?;
                let cause = if matches!(callback, Callback::Open) {
                    cause
                } else {
                    self.exports
                        .wrap
                        .call(&mut self.store, Some(cause))?
                        .context("missing wrapped upload failure")?
                };
                let cause = cause
                    .to_anyref()
                    .as_struct(&self.store)?
                    .context("invalid upload throwable")?
                    .to_owned_rooted(&mut self.store)?;
                let failure = &mut self.publisher(attempt)?.failure;
                if matches!(callback, Callback::Close) || failure.is_none() {
                    *failure = Some(cause);
                }
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_upload_requires_completion_before_releasing_its_last_frame() {
        let queue = Arc::new(Queue {
            actions: Mutex::default(),
            ready: Arc::new(Notify::new()),
        });
        let source = Arc::new(Source {
            id: 1,
            queue: Arc::downgrade(&queue),
            next_attempt: AtomicU64::new(0),
            flow: true,
        });
        let mut context = Context::from_waker(std::task::Waker::noop());
        let mut initialize = std::pin::pin!(source.body());
        assert!(initialize.as_mut().poll(&mut context).is_pending());
        let Some(Action::Length(_, reply)) = queue.pop() else {
            panic!("missing length request")
        };
        reply.send(Ok(3)).unwrap();
        let Poll::Ready(Ok((mut body, _lease, Some(3)))) = initialize.poll(&mut context) else {
            panic!("missing fixed upload")
        };
        assert_eq!(body.size_hint().exact(), Some(3));
        assert!(Pin::new(&mut body).poll_frame(&mut context).is_pending());
        let Some(Action::Read(_, reply)) = queue.pop() else {
            panic!("missing upload demand")
        };
        reply.send(Ok(Some(Bytes::from_static(b"abc")))).unwrap();
        assert!(Pin::new(&mut body).poll_frame(&mut context).is_pending());
        let Some(Action::Read(_, reply)) = queue.pop() else {
            panic!("missing demand for completion")
        };
        reply.send(Ok(None)).unwrap();
        let Poll::Ready(Some(Ok(frame))) = Pin::new(&mut body).poll_frame(&mut context) else {
            panic!("missing last upload frame")
        };
        assert_eq!(frame.into_data().unwrap(), &b"abc"[..]);
        assert!(body.is_end_stream());
    }

    #[test]
    fn transport_pulls_one_chunk_at_a_time_and_queues_one_close() {
        let queue = Arc::new(Queue {
            actions: Mutex::default(),
            ready: Arc::new(Notify::new()),
        });
        let source = Arc::new(Source {
            id: 1,
            queue: Arc::downgrade(&queue),
            next_attempt: AtomicU64::new(0),
            flow: false,
        });
        let (mut body, lease, _) = runtime::in_tokio(source.body()).unwrap();
        let mut context = Context::from_waker(std::task::Waker::noop());
        assert!(Pin::new(&mut body).poll_frame(&mut context).is_pending());
        let Some(Action::Read(first, reply)) = queue.pop() else {
            panic!("missing first demand")
        };
        assert!(Pin::new(&mut body).poll_frame(&mut context).is_pending());
        assert!(!queue.pending());
        reply.send(Ok(Some(Bytes::from_static(b"chunk")))).unwrap();
        let Poll::Ready(Some(Ok(frame))) = Pin::new(&mut body).poll_frame(&mut context) else {
            panic!("missing first frame")
        };
        assert_eq!(frame.into_data().unwrap(), &b"chunk"[..]);
        assert!(!queue.pending());
        assert!(Pin::new(&mut body).poll_frame(&mut context).is_pending());
        let Some(Action::Read(next, reply)) = queue.pop() else {
            panic!("missing next demand")
        };
        assert!(Arc::ptr_eq(&first, &next));
        drop(lease);
        drop(body);
        assert!(reply.is_closed());
        assert!(matches!(queue.pop(), Some(Action::Close(closed)) if Arc::ptr_eq(&first, &closed)));
        assert!(!queue.pending());
    }
}
