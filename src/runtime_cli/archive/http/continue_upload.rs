//! Delay a request body until the peer accepts its Expect header.

use std::{
    future::Future as _,
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll, Waker},
    time::Duration,
};

use http_body_util::BodyExt as _;
use hyper::{
    Request, StatusCode,
    body::{Body, Bytes, Frame, SizeHint},
    header::{self, HeaderValue},
};
use tokio::{
    sync::oneshot,
    time::{self, Sleep},
};
use wasmtime_wasi_http::{Error, WasiBody};

const CONTINUE_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone)]
pub(in crate::runtime_cli) struct Permit(Arc<Mutex<State>>);

#[derive(Clone)]
pub(in crate::runtime_cli) struct Expectation;

struct State {
    finished: bool,
    response_reader: Option<Waker>,
    decision: Decision,
    wake: Option<oneshot::Sender<()>>,
}

#[derive(Clone, Copy)]
enum Decision {
    Waiting,
    Send,
    Skip,
}

pub(super) fn install(mut request: Request<WasiBody>, fallback: bool) -> Request<WasiBody> {
    request
        .headers_mut()
        .entry(header::EXPECT)
        .or_insert(HeaderValue::from_static("100-Continue"));
    request.extensions_mut().insert(Expectation);
    // Even a zero-length POST can receive a final head before 100 Continue.
    // Track the decision without wrapping its already-complete body.
    let empty = request.body().is_end_stream();
    let (wake, ready) = oneshot::channel();
    let permit = Permit(Arc::new(Mutex::new(State {
        finished: empty,
        response_reader: None,
        decision: Decision::Waiting,
        wake: Some(wake),
    })));
    request.extensions_mut().insert(permit.clone());
    let signal = permit.clone();
    hyper::ext::on_informational(&mut request, move |response| {
        if response.status() == StatusCode::CONTINUE {
            signal.allow();
        }
    });
    if empty {
        return request;
    }
    request.map(|body| {
        GatedBody {
            body,
            permit,
            wait: Some(Wait {
                ready,
                fallback,
                timeout: None,
            }),
        }
        .boxed_unsync()
    })
}

impl Permit {
    pub(super) fn allow(&self) {
        let mut state = self.0.lock().expect("HTTP continue state");
        if matches!(state.decision, Decision::Waiting) {
            state.decision = Decision::Send;
            if let Some(wake) = state.wake.take() {
                let _ = wake.send(());
            }
        }
    }

    pub(super) fn skip_if_waiting(&self) -> bool {
        let mut state = self.0.lock().expect("HTTP continue state");
        if matches!(state.decision, Decision::Send) {
            return false;
        }
        state.decision = Decision::Skip;
        true
    }

    pub(in crate::runtime_cli) fn sent(&self, cx: &Context<'_>) -> bool {
        let mut state = self.0.lock().expect("HTTP continue state");
        if state.finished {
            return true;
        }
        if !state
            .response_reader
            .as_ref()
            .is_some_and(|wake| wake.will_wake(cx.waker()))
        {
            state.response_reader = Some(cx.waker().clone());
        }
        false
    }

    fn finish(&self) {
        let response_reader = {
            let mut state = self.0.lock().expect("HTTP continue state");
            state.finished = true;
            state.response_reader.take()
        };
        if let Some(wake) = response_reader {
            wake.wake();
        }
    }

    fn decision(&self) -> Decision {
        self.0.lock().expect("HTTP continue state").decision
    }
}

struct GatedBody {
    body: WasiBody,
    permit: Permit,
    wait: Option<Wait>,
}

struct Wait {
    ready: oneshot::Receiver<()>,
    fallback: bool,
    timeout: Option<Pin<Box<Sleep>>>,
}

impl Wait {
    fn may_send(&mut self, permit: &Permit, cx: &mut Context<'_>) -> bool {
        match permit.decision() {
            Decision::Send => true,
            Decision::Skip => false,
            Decision::Waiting => {
                let _ = Pin::new(&mut self.ready).poll(cx);
                if self.fallback {
                    let timeout = self
                        .timeout
                        .get_or_insert_with(|| Box::pin(time::sleep(CONTINUE_TIMEOUT)));
                    if timeout.as_mut().poll(cx).is_ready() {
                        permit.allow();
                    }
                }
                matches!(permit.decision(), Decision::Send)
            }
        }
    }
}

impl Body for GatedBody {
    type Data = Bytes;
    type Error = Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Error>>> {
        let this = self.as_mut().get_mut();
        if let Some(wait) = this.wait.as_mut() {
            if !wait.may_send(&this.permit, cx) {
                return Poll::Pending;
            }
            this.wait = None;
        }
        let frame = Pin::new(&mut this.body).poll_frame(cx);
        if matches!(frame, Poll::Ready(None)) || this.body.is_end_stream() {
            this.permit.finish();
        }
        frame
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }
}
