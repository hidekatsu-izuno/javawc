//! Nonblocking HTTP transfers that keep WasmGC values on the calling store.

use crate::runtime_cli::archive::object::Payload as _;

use std::{
    collections::HashMap,
    future::pending,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use javawc::wasm::archive_runtime::{self as abi, Import, http_layout};
use tokio::{
    sync::Notify,
    task::{AbortHandle, JoinHandle},
};
use wasmtime::{Caller, ExternRef, Linker, Result, Rooted, StructRef, Val, bail, error::Context};
use wasmtime_wasi::runtime;
use wasmtime_wasi_http::Error;

use crate::runtime_cli::http_tls::Pool;

use super::super::{Runtime, stages};
use super::{
    GuestArray, RequestData, RequestLayout, Transfer, TransferOptions, check_policy,
    client_version, finish_transfer, handshake,
    incoming::{IncomingBody, IncomingTransport},
    response::Publisher,
    tls_settings, transfer, upload,
};

type Outcome = std::result::Result<Transfer, Error>;

#[derive(Default)]
pub(super) struct ClientTasks {
    jobs: Mutex<Jobs>,
    idle: Notify,
    pub(super) https: Pool,
    pub(super) cleartext: super::cleartext::Pool,
}

#[derive(Default)]
struct Jobs {
    next: u64,
    active: HashMap<u64, Work>,
    cancelled: bool,
    shutdown: bool,
}

#[derive(Clone)]
enum Work {
    Task(AbortHandle),
    Body(Weak<IncomingBody>),
    Publisher(Weak<Publisher>),
}

pub(super) struct BodyRegistration {
    client: Arc<ClientTasks>,
    id: u64,
}

struct Active {
    client: Weak<ClientTasks>,
    id: u64,
    completed: Arc<AtomicBool>,
    wake_stages: Arc<Notify>,
}

pub(super) struct HttpTask {
    job: Mutex<Option<JoinHandle<Outcome>>>,
    mode: i32,
    _client: Arc<ClientTasks>,
    completed: Arc<AtomicBool>,
    upload: Option<Arc<upload::Source>>,
    tls_callbacks: Option<Arc<handshake::Source>>,
}

impl ClientTasks {
    fn schedule(
        self: &Arc<Self>,
        mode: i32,
        wake_stages: Arc<Notify>,
        work: impl Future<Output = Outcome> + Send + 'static,
    ) -> Result<HttpTask> {
        let mut jobs = self.jobs.lock().expect("HTTP client tasks");
        let id = jobs.reserve().context("too many HTTP client tasks")?;
        let active = Active {
            client: Arc::downgrade(self),
            id,
            completed: Arc::new(AtomicBool::new(false)),
            wake_stages,
        };
        let completed = Arc::clone(&active.completed);
        // The active record is installed before the worker can remove it. Its
        // guard is moved into the future so aborting before the first poll also removes it.
        let job = runtime::with_ambient_tokio_runtime(|| {
            tokio::spawn(async move {
                let _active = active;
                work.await
            })
        });
        jobs.active.insert(id, Work::Task(job.abort_handle()));
        Ok(HttpTask {
            job: Mutex::new(Some(job)),
            mode,
            _client: Arc::clone(self),
            completed,
            upload: None,
            tls_callbacks: None,
        })
    }

    pub(super) fn stream(
        self: &Arc<Self>,
        transport: IncomingTransport,
    ) -> std::result::Result<Arc<IncomingBody>, Error> {
        let mut jobs = self.jobs.lock().expect("HTTP client tasks");
        if jobs.cancelled {
            return Err(Error::HttpProtocolError);
        }
        if transport.at_end() {
            return Ok(Arc::new(IncomingBody::empty()));
        }
        let id = jobs.reserve().ok_or(Error::HttpProtocolError)?;
        let registration = BodyRegistration {
            client: Arc::clone(self),
            id,
        };
        let body = Arc::new(IncomingBody::open(transport, registration));
        jobs.active.insert(id, Work::Body(Arc::downgrade(&body)));
        Ok(body)
    }

    pub(super) fn publisher(
        self: &Arc<Self>,
        transport: IncomingTransport,
    ) -> std::result::Result<Arc<Publisher>, Error> {
        let mut jobs = self.jobs.lock().expect("HTTP client tasks");
        if jobs.cancelled {
            return Err(Error::HttpProtocolError);
        }
        if transport.at_end() {
            return Ok(Arc::new(Publisher::empty()));
        }
        let id = jobs.reserve().ok_or(Error::HttpProtocolError)?;
        let registration = BodyRegistration {
            client: Arc::clone(self),
            id,
        };
        let body = Arc::new(Publisher::open(transport, registration));
        jobs.active
            .insert(id, Work::Publisher(Arc::downgrade(&body)));
        Ok(body)
    }

    fn cancel(&self) {
        let active: Vec<_> = {
            let mut jobs = self.jobs.lock().expect("HTTP client tasks");
            jobs.cancelled = true;
            jobs.active.values().cloned().collect()
        };
        for work in active {
            match work {
                Work::Task(job) => job.abort(),
                Work::Body(body) => {
                    if let Some(body) = body.upgrade() {
                        body.close();
                    }
                }
                Work::Publisher(body) => {
                    if let Some(body) = body.upgrade() {
                        body.abort();
                    }
                }
            }
        }
        self.clear_connections();
    }

    fn shutdown(&self) {
        let mut jobs = self.jobs.lock().expect("HTTP client tasks");
        jobs.shutdown = true;
        if jobs.active.is_empty() {
            self.clear_connections();
        }
    }

    fn finished(&self, id: u64) {
        let mut jobs = self.jobs.lock().expect("HTTP client tasks");
        jobs.active.remove(&id);
        if jobs.active.is_empty() {
            if jobs.shutdown {
                self.clear_connections();
            }
            self.idle.notify_waiters();
        }
    }

    fn idle(&self) -> bool {
        self.jobs
            .lock()
            .expect("HTTP client tasks")
            .active
            .is_empty()
    }

    fn clear_connections(&self) {
        self.https.clear();
        self.cleartext.clear();
    }

    #[cfg(test)]
    async fn await_idle(&self) {
        loop {
            let notified = self.idle.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.idle() {
                return;
            }
            notified.await;
        }
    }
}

impl Jobs {
    fn reserve(&mut self) -> Option<u64> {
        let id = self.next;
        self.next = id.checked_add(1)?;
        Some(id)
    }
}

impl Drop for BodyRegistration {
    fn drop(&mut self) {
        self.client.finished(self.id);
    }
}

impl Drop for Active {
    fn drop(&mut self) {
        if let Some(client) = self.client.upgrade() {
            client.finished(self.id);
        }
        self.completed.store(true, Ordering::Release);
        self.wake_stages.notify_waiters();
    }
}

impl Drop for ClientTasks {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl HttpTask {
    pub(super) fn drive_transfer<T: 'static>(
        &self,
        caller: &mut Caller<'_, T>,
        runtime: fn(&mut T) -> &mut Runtime,
    ) -> Result<Outcome> {
        let signal = Arc::clone(&runtime(caller.data_mut()).stages.ready);
        stages::pump_until(caller, runtime, -1, &signal, || {
            self.completed.load(Ordering::Acquire)
        })?;
        self.poll(-1)?.context("missing HTTP upload result")
    }

    pub(super) fn tls_failure<T>(
        &self,
        caller: &mut Caller<'_, T>,
        runtime: fn(&mut T) -> &mut Runtime,
    ) -> Option<Rooted<StructRef>> {
        handshake::failure(caller, runtime, self.tls_callbacks.as_deref()?)
    }

    fn poll(&self, wait: i64) -> Result<Option<Outcome>> {
        let mut task = self.job.lock().expect("HTTP task");
        let job = task.as_mut().context("HTTP task result already consumed")?;
        if wait == 0 && !job.is_finished() {
            return Ok(None);
        }
        let result = runtime::in_tokio(wait_for(job, wait));
        Ok(result.map(|result| {
            task.take();
            result.unwrap_or(Err(Error::HttpProtocolError))
        }))
    }

    fn release(&self, interrupt: bool) {
        if let Some(job) = self.job.lock().expect("HTTP task").take()
            && interrupt
        {
            job.abort();
        }
    }
}

impl Drop for HttpTask {
    fn drop(&mut self) {
        self.release(true);
    }
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::StartHttp.name(),
        move |caller: Caller<'_, T>,
              client: Rooted<StructRef>,
              original: Rooted<StructRef>,
              mode: i32,
              request_timeout: i64,
              connect_timeout: i64,
              policy: i32| {
            start(
                caller,
                client,
                original,
                mode,
                request_timeout,
                connect_timeout,
                policy,
                runtime,
            )
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::PollHttp.name(),
        move |caller: Caller<'_, T>, task, original, response, bytes, wait| {
            poll(caller, task, original, response, bytes, wait, runtime)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ReleaseHttp.name(),
        |caller: Caller<'_, T>, task: Option<Rooted<ExternRef>>, interrupt: i32| -> Result<()> {
            if let Some(task) = task {
                host_data::<HttpTask, T>(&caller, &task)?.release(interrupt != 0);
            }
            Ok(())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::HttpClientTasks.name(),
        move |caller: Caller<'_, T>, client, operation, wait| {
            client_tasks(caller, client, operation, wait, runtime)
        },
    )?;
    Ok(())
}

fn start<T>(
    mut caller: Caller<'_, T>,
    client: Rooted<StructRef>,
    original: Rooted<StructRef>,
    mode: i32,
    request_timeout: i64,
    connect_timeout: i64,
    policy: i32,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<Rooted<ExternRef>> {
    super::check_mode(mode, true)?;
    check_policy(policy)?;
    let layout = RequestLayout::read(&mut caller, original)?;
    let request = layout.decode(&mut caller, Some(runtime))?;
    let tasks = get_or_create(&mut caller, &client)?;
    let wake_stages = Arc::clone(&runtime(caller.data_mut()).stages.ready);
    let options = TransferOptions {
        mode,
        request_timeout,
        connect_timeout,
        redirect: policy,
        version: client_version(&mut caller, Some(&client))?,
        tls: tls_settings(&mut caller, Some(&client))?,
        tls_callbacks: handshake::register(&mut caller, client, &layout.address_chars, runtime)?,
    };
    let job = spawn(tasks, wake_stages, request, options)?;
    ExternRef::new(&mut caller, job)
}

pub(super) fn spawn(
    tasks: Arc<ClientTasks>,
    wake_stages: Arc<Notify>,
    request: Option<RequestData>,
    options: TransferOptions,
) -> Result<HttpTask> {
    let upload = request.as_ref().and_then(RequestData::upload);
    let tls_callbacks = options.tls_callbacks.clone();
    let owner = Arc::clone(&tasks);
    let mut job = tasks.schedule(options.mode, wake_stages, async move {
        let request = request.ok_or(Error::HttpRequestUriInvalid)?;
        transfer(request, options, Some(&owner)).await
    })?;
    job.upload = upload;
    job.tls_callbacks = tls_callbacks;
    Ok(job)
}

pub(in crate::runtime_cli::archive) fn completion<T>(
    caller: &Caller<'_, T>,
    reference: &Rooted<ExternRef>,
) -> Result<Arc<AtomicBool>> {
    Ok(Arc::clone(
        &host_data::<HttpTask, T>(caller, reference)?.completed,
    ))
}

fn poll<T>(
    mut caller: Caller<'_, T>,
    task: Option<Rooted<ExternRef>>,
    original: Option<Rooted<StructRef>>,
    response: Option<Rooted<StructRef>>,
    bytes: Option<GuestArray>,
    wait: i64,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<(i32, Option<Rooted<StructRef>>)> {
    let Some(task) = task else {
        // An incomplete, manually constructed Java Future has no producer.
        if wait != 0 {
            runtime::in_tokio(wait_for(pending::<()>(), wait));
        }
        return Ok((abi::HTTP_PENDING, None));
    };
    let job = host_data::<HttpTask, T>(&caller, &task)?;
    let mode = job.mode;
    let Some(result) = job.poll(wait)? else {
        return Ok((abi::HTTP_PENDING, None));
    };
    if result.is_err() {
        let callbacks = job.tls_callbacks.clone();
        let upload = job.upload.clone();
        if matches!(result, Err(Error::Tls(_)))
            && let Some(callbacks) = callbacks
            && let Some(failure) = handshake::failure(&mut caller, runtime, &callbacks)
        {
            return Ok((abi::HTTP_TLS_CALLBACK_FAILURE, Some(failure)));
        }
        if let Some(upload) = upload
            && let Some(failure) = upload::failure(&mut caller, runtime, &upload)
        {
            return Ok((abi::HTTP_UPLOAD_FAILURE, Some(failure)));
        }
    }
    let layout = RequestLayout::read(
        &mut caller,
        original.context("missing HTTP request layout")?,
    )?;
    finish_transfer(
        &mut caller,
        layout,
        response.context("missing HTTP response layout")?,
        bytes.context("missing HTTP byte array layout")?,
        mode,
        result,
        Some(runtime),
    )
}

fn client_tasks<T: 'static>(
    mut caller: Caller<'_, T>,
    client: Rooted<StructRef>,
    operation: i32,
    wait: i64,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<i32> {
    if operation == abi::HTTP_TASKS_AWAIT_TERMINATION
        && client
            .payload_field(&mut caller, http_layout::CLIENT_SHUTDOWN as usize)?
            .unwrap_i32()
            == 0
    {
        if wait > 0 {
            runtime::in_tokio(wait_for(pending::<()>(), wait));
        }
        return Ok(0);
    }
    let Some(tasks) = tasks(&mut caller, &client)? else {
        return Ok(1);
    };
    match operation {
        abi::HTTP_TASKS_SHUTDOWN => {
            tasks.shutdown();
            Ok(1)
        }
        abi::HTTP_TASKS_WAIT | abi::HTTP_TASKS_AWAIT_TERMINATION if wait == 0 => {
            Ok(i32::from(tasks.idle()))
        }
        abi::HTTP_TASKS_WAIT | abi::HTTP_TASKS_AWAIT_TERMINATION => Ok(i32::from(
            stages::pump_until(&mut caller, runtime, wait, &tasks.idle, || tasks.idle())?,
        )),
        abi::HTTP_TASKS_CANCEL => {
            tasks.cancel();
            stages::poll_ready(&mut caller, runtime)?;
            Ok(1)
        }
        _ => bail!("invalid HTTP client task operation"),
    }
}

pub(super) fn get_or_create<T>(
    caller: &mut Caller<'_, T>,
    client: &Rooted<StructRef>,
) -> Result<Arc<ClientTasks>> {
    if let Some(tasks) = tasks(caller, client)? {
        return Ok(tasks);
    }
    let tasks = Arc::new(ClientTasks::default());
    let reference = ExternRef::new(&mut *caller, Arc::clone(&tasks))?;
    client.set_payload_field(
        caller,
        http_layout::CLIENT_TASKS as usize,
        Val::ExternRef(Some(reference)),
    )?;
    Ok(tasks)
}

fn tasks<T>(
    caller: &mut Caller<'_, T>,
    client: &Rooted<StructRef>,
) -> Result<Option<Arc<ClientTasks>>> {
    let value = client.payload_field(&mut *caller, http_layout::CLIENT_TASKS as usize)?;
    value
        .externref()
        .context("invalid HTTP client tasks field")?
        .map(|reference| host_data::<Arc<ClientTasks>, T>(caller, reference).cloned())
        .transpose()
}

fn host_data<'a, D: 'static, T>(
    caller: &'a Caller<'_, T>,
    reference: &Rooted<ExternRef>,
) -> Result<&'a D> {
    reference
        .data(caller)?
        .and_then(|data| data.downcast_ref::<D>())
        .context("invalid HTTP task reference")
}

async fn wait_for<F: Future>(future: F, nanos: i64) -> Option<F::Output> {
    if nanos <= 0 {
        Some(future.await)
    } else {
        tokio::time::timeout(Duration::from_nanos(nanos as u64), future)
            .await
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::{BodyExt, Full};
    use hyper::body::Bytes;

    #[test]
    fn shutdown_now_releases_an_unread_response_body() {
        let transport = || {
            IncomingTransport::new(
                Full::new(Bytes::from_static(b"unread"))
                    .map_err(|never| match never {})
                    .boxed_unsync(),
                Some(runtime::spawn(pending())),
            )
        };
        let tasks = Arc::new(ClientTasks::default());
        let body = tasks.stream(transport()).unwrap();
        assert!(!tasks.idle());
        tasks.cancel();
        assert!(tasks.idle());
        body.close();
        assert!(tasks.stream(transport()).is_err());
    }

    #[test]
    fn timeout_preserves_the_result_and_cancellation_releases_the_client() {
        const WAIT: i64 = 2_000_000_000;
        let tasks = Arc::new(ClientTasks::default());
        let (send, receive) = tokio::sync::oneshot::channel();
        let response = tasks
            .schedule(abi::HTTP_DISCARD, Arc::new(Notify::new()), async move {
                receive.await.expect("complete test response");
                Err(Error::HttpProtocolError)
            })
            .unwrap();
        assert!(response.poll(1_000_000).unwrap().is_none());
        assert!(!response.completed.load(Ordering::Acquire));
        assert!(!tasks.idle());
        send.send(()).unwrap();
        assert!(matches!(
            response.poll(WAIT).unwrap(),
            Some(Err(Error::HttpProtocolError))
        ));
        assert!(tasks.idle());
        assert!(response.completed.load(Ordering::Acquire));

        let cancelled = tasks
            .schedule(abi::HTTP_DISCARD, Arc::new(Notify::new()), pending())
            .unwrap();
        assert!(!tasks.idle());
        cancelled.release(true);
        assert!(runtime::in_tokio(wait_for(tasks.await_idle(), WAIT)).is_some());
    }
}
