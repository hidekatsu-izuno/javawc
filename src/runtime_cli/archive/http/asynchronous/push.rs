//! Keep only HTTP data on the transport worker. The polling Wasmtime store
//! constructs the request and invokes the Java handler.
use super::super::{
    Hop, IncomingTransport, RequestData, Transfer, array, array_field, char_array, check_mode,
    entry, finish_body,
    h2_exchange::{PushHandler, PushResponse},
    struct_field, struct_like, structure,
};
use super::{ClientTasks, Runtime, abi, host_data};
use crate::runtime_cli::archive::object::{Payload as _, PayloadType as _};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::sync::Notify;
use wasmtime::{
    AsContextMut, Caller, EqRef, Extern, ExternRef, OwnedRooted, Result, RootScope, Rooted,
    StoreContextMut, StructRef, TypedFunc, Val, error::Context,
};

type Ref = Option<Rooted<EqRef>>;
type Callback = TypedFunc<(Ref, Ref, Ref, Ref), ()>;
struct Offer {
    release: i32,
    request: RequestData,
    response: PushResponse,
}
struct Token {
    executor: bool,
    client: Arc<ClientTasks>,
    offer: Arc<Mutex<Option<Offer>>>,
}
#[derive(Default)]
pub(in crate::runtime_cli::archive) struct Queue(Mutex<VecDeque<Arc<Dispatch>>>);

impl Queue {
    pub(in crate::runtime_cli::archive) fn pending(&self) -> bool {
        !self.0.lock().expect("HTTP push callbacks").is_empty()
    }
}

pub(in crate::runtime_cli::archive) fn pump<T>(
    store: &mut StoreContextMut<'_, T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<bool> {
    let queue = &runtime(store.data_mut()).stages.pushes;
    let ready = std::mem::take(&mut *queue.0.lock().expect("HTTP push callbacks"));
    let delivered = !ready.is_empty();
    for dispatch in ready {
        let mut scope = RootScope::new(&mut *store);
        dispatch.deliver(&mut scope.as_context_mut())?;
    }
    Ok(delivered)
}

pub(super) struct Dispatch {
    queue: Weak<Queue>,
    original: OwnedRooted<StructRef>,
    client: Arc<ClientTasks>,
    callback: Callback,
    handler: OwnedRooted<EqRef>,
    template: OwnedRooted<StructRef>,
    pending: Mutex<VecDeque<Offer>>,
    stages: Arc<Notify>,
    pub(super) ready: Notify,
    pub(super) delivering: AtomicBool,
}

impl Dispatch {
    pub(super) fn new<T>(
        caller: &mut Caller<'_, T>,
        handler: Rooted<EqRef>,
        template: Rooted<StructRef>,
        original: Rooted<StructRef>,
        client: Arc<ClientTasks>,
        runtime: fn(&mut T) -> &mut Runtime,
    ) -> Result<Arc<Self>> {
        let callback = caller
            .get_export(abi::HTTP_PUSH_CALLBACK)
            .and_then(Extern::into_func)
            .context("missing HTTP push callback")?
            .typed(&*caller)?;
        Ok(Arc::new(Self {
            queue: Arc::downgrade(&runtime(caller.data_mut()).stages.pushes),
            original: original.to_owned_rooted(&mut *caller)?,
            client,
            callback,
            handler: handler.to_owned_rooted(&mut *caller)?,
            template: template.to_owned_rooted(&mut *caller)?,
            pending: Mutex::default(),
            stages: runtime(caller.data_mut()).stages.ready.clone(),
            ready: Notify::new(),
            delivering: AtomicBool::new(false),
        }))
    }

    pub(super) fn handler(self: &Arc<Self>, release: i32) -> PushHandler {
        let dispatch = self.clone();
        Arc::new(move |request, response| {
            let Some(queue) = dispatch.queue.upgrade() else {
                return;
            };
            let (parts, ()) = request.into_parts();
            let Some(request) = RequestData::new(
                parts.uri.to_string(),
                parts.method.as_str(),
                parts.headers,
                None,
            ) else {
                return;
            };
            let mut pending = dispatch.pending.lock().expect("HTTP push queue");
            if pending.len() >= 100 {
                return;
            }
            if pending.is_empty() {
                queue
                    .0
                    .lock()
                    .expect("HTTP push callbacks")
                    .push_back(dispatch.clone());
            }
            pending.push_back(Offer {
                release,
                request,
                response,
            });
            drop(pending);
            dispatch.ready.notify_one();
            dispatch.stages.notify_waiters();
        })
    }

    fn deliver<T>(&self, caller: &mut StoreContextMut<'_, T>) -> Result<()> {
        let offers = std::mem::take(&mut *self.pending.lock().expect("HTTP push queue"));
        let original = self.original.to_rooted(&mut *caller);
        let uri_object = struct_field(caller, &original, abi::http_layout::REQUEST_URI)?;
        let uri_text = struct_field(caller, &uri_object, 0)?;
        let address_chars = array_field(&mut *caller, &uri_text, 0)?;
        let fields = array_field(&mut *caller, &original, abi::http_layout::REQUEST_HEADERS)?;
        let method_text = struct_field(caller, &original, abi::http_layout::REQUEST_METHOD)?;
        let handler = self.handler.to_rooted(&mut *caller);
        let template = self.template.to_rooted(&mut *caller);
        // Older compiled acceptors have only the token and request fields.
        let executor = if template.ty(&*caller)?.payload_field(2).is_some() {
            Some(template.payload_field(&mut *caller, 2)?)
        } else {
            None
        };
        let request_fields = super::super::request_field_count(&original.ty(&*caller)?)?;
        for offer in offers {
            let req = &offer.request;
            let chars = char_array(caller, &address_chars, req.address.encode_utf16())?;
            let text = struct_like(caller, &uri_text, &[entry(chars)])?;
            let uri = struct_like(caller, &uri_object, &[structure(text), Val::AnyRef(None)])?;
            let chars = char_array(caller, &address_chars, req.method.as_str().encode_utf16())?;
            let method = struct_like(caller, &method_text, &[entry(chars)])?;
            // h2 separates pseudo-headers from HeaderMap. OpenJDK exposes
            // them in the promised request, with no requested version set.
            let mut pairs = Vec::with_capacity(8 + req.headers.len() * 2);
            let pseudo = [
                (":authority", req.uri.authority().map_or("", |a| a.as_str())),
                (":method", req.method.as_str()),
                (
                    ":path",
                    req.uri.path_and_query().map_or("/", |p| p.as_str()),
                ),
                (":scheme", req.uri.scheme_str().unwrap_or("")),
            ];
            let headers = pseudo
                .into_iter()
                .map(|(name, value)| (name, value.as_bytes()))
                .chain(
                    req.headers
                        .iter()
                        .map(|(name, value)| (name.as_str(), value.as_bytes())),
                );
            for (name, value) in headers {
                for data in [name.as_bytes(), value] {
                    pairs.push(entry(char_array(
                        caller,
                        &address_chars,
                        data.iter().copied().map(u16::from),
                    )?));
                }
            }
            let headers = array(&mut *caller, &fields, &pairs)?;
            let promised = struct_like(
                caller,
                &original,
                &[
                    structure(uri),
                    structure(method),
                    Val::AnyRef(None),
                    entry(headers),
                    Val::AnyRef(None),
                    Val::I32(req.version),
                    Val::I32(req.expect_continue),
                    Val::AnyRef(None),
                ][..request_fields],
            )?;
            let pending = Arc::new(Mutex::new(Some(offer)));
            let token = ExternRef::new(
                &mut *caller,
                Token {
                    executor: executor
                        .as_ref()
                        .is_some_and(|v| v.anyref().flatten().is_some()),
                    client: self.client.clone(),
                    offer: pending.clone(),
                },
            )?;
            let fields = [
                Val::ExternRef(Some(token)),
                structure(promised),
                executor.unwrap_or(Val::AnyRef(None)),
            ];
            let acceptor = struct_like(
                caller,
                &template,
                &fields[..2 + usize::from(executor.is_some())],
            )?;
            self.delivering.store(true, Ordering::Release);
            let result = self.callback.call(
                &mut *caller,
                (
                    Some(handler),
                    Some(original.to_eqref()),
                    Some(promised.to_eqref()),
                    Some(acceptor.to_eqref()),
                ),
            );
            self.delivering.store(false, Ordering::Release);
            // Reject unclaimed streams immediately and make the acceptor one-shot.
            pending.lock().expect("HTTP push token").take();
            if let Err(error) = result {
                if !error.is::<wasmtime::ThrownException>() {
                    return Err(error);
                }
                caller.as_context_mut().take_pending_exception();
            }
        }
        Ok(())
    }
}

pub(super) fn accept<T>(
    mut caller: Caller<'_, T>,
    token: Rooted<ExternRef>,
    mode: i32,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<Option<Rooted<ExternRef>>> {
    check_mode(mode, true)?;
    let token = host_data::<Token, T>(&caller, &token)?;
    let Some(offer) = token.offer.lock().expect("HTTP push token").take() else {
        return Ok(None);
    };
    let executor = token.executor;
    let client = token.client.clone();
    let owner = client.clone();
    let wake = runtime(caller.data_mut()).stages.ready.clone();
    let job = client.schedule(mode, wake, executor, async move {
        let (mut parts, stream) = offer.response.await?.into_parts();
        let hop = Hop {
            release: offer.release,
            header_text: super::super::HeaderText::Latin1,
            request: offer.request,
            status: parts.status.as_u16(),
            headers: parts.headers,
            session: parts.extensions.remove(),
            version: abi::HTTP_VERSION_2,
            label: parts.extensions.remove(),
            response_head: None,
            peer: None,
        };
        let body = finish_body(
            mode,
            Some(IncomingTransport::new(stream, None)),
            Some(&owner),
        )
        .await?;
        Ok(Transfer {
            hops: vec![hop],
            body,
        })
    })?;
    Ok(Some(ExternRef::new(&mut caller, job)?))
}
