//! Drive legacy cookie callbacks while the URLConnection lock is released.

use std::{pin::pin, sync::Arc};

use wasmtime::Rooted;

use crate::runtime_cli::archive::stages::{self, IoEvents};

use super::{
    super::{Receive, cookies, url_input::COOKIE_CALLBACK_FAILED},
    Cache, Caller, ExternRef, IpAddr, Runtime, StructRef, connection, step,
};

pub(super) enum Result {
    Challenge(Option<(String, Option<IpAddr>)>),
    Failure(Rooted<StructRef>),
}

pub(super) fn drive<T: 'static>(
    caller: &mut Caller<'_, T>,
    handle: &Rooted<ExternRef>,
    cache: &Cache,
    source: &Arc<cookies::Source>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> wasmtime::Result<Result> {
    loop {
        let work = {
            let mut state = connection(caller, handle)?
                .lock()
                .expect("HTTP URL connection");
            if state.response.is_some() || state.receiving {
                return Ok(Result::Challenge(None));
            }
            match state.receive_plan() {
                Ok(Receive::Request(plan)) => {
                    state.receiving = true;
                    Some(plan)
                }
                Ok(Receive::Complete(response)) => {
                    state.save_response(Ok(response));
                    None
                }
                Err(error) => {
                    state.save_response(Err(error));
                    None
                }
            }
        };
        if let Some(plan) = work {
            let received = {
                let mut transfer = pin!(plan.run(Some(Arc::clone(source))));
                loop {
                    let events = IoEvents::new(runtime(caller.data_mut()));
                    if let Some(result) = events.wait(transfer.as_mut()) {
                        break Ok(result);
                    }
                    if let Err(error) = stages::poll_ready(caller, runtime) {
                        break Err(error);
                    }
                }
            };
            let failure = if matches!(received, Ok(Err(COOKIE_CALLBACK_FAILED))) {
                cookies::failure(caller, runtime, source)
            } else {
                None
            };
            {
                let mut state = connection(caller, handle)?
                    .lock()
                    .expect("HTTP URL connection");
                if !state.receiving {
                    return Ok(Result::Challenge(None));
                }
                match received {
                    Ok(Err(COOKIE_CALLBACK_FAILED)) => {
                        state.save_response(Err(javawc::wasm::archive_runtime::HTTP_IO_ERROR));
                    }
                    Ok(response) => state.save_response(response),
                    Err(error) => {
                        state.receiving = false;
                        return Err(error);
                    }
                }
            }
            if let Some(failure) = failure {
                return Ok(Result::Failure(failure));
            }
        }
        let mut state = connection(caller, handle)?
            .lock()
            .expect("HTTP URL connection");
        let pending = step(&mut state, cache, true);
        if pending.is_some() || state.response.is_some() {
            return Ok(Result::Challenge(pending));
        }
    }
}
