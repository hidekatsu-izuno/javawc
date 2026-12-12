//! Drive legacy cookie callbacks while the URLConnection lock is released.

use std::{future::Future, pin::pin, sync::Arc};

use wasmtime::Rooted;

use crate::runtime_cli::archive::stages::{self, IoEvents};

use super::{
    super::{
        Receive, cookie_stream, cookies, output_response_status,
        url_input::{COOKIE_CALLBACK_FAILED, cookie_address},
    },
    Cache, Caller, ExternRef, IpAddr, Runtime, StructRef, abi, connection, step,
};

pub(super) enum Result {
    Challenge(Option<(String, Option<IpAddr>)>),
    Failure(Rooted<StructRef>),
}

pub(in crate::runtime_cli::archive::http::url_connection) fn await_io<T: 'static, F: Future>(
    caller: &mut Caller<'_, T>,
    runtime: fn(&mut T) -> &mut Runtime,
    future: F,
) -> wasmtime::Result<F::Output> {
    let mut future = pin!(future);
    loop {
        let events = IoEvents::new(runtime(caller.data_mut()));
        if let Some(result) = events.wait(future.as_mut()) {
            return Ok(result);
        }
        stages::poll_ready(caller, runtime)?;
    }
}

pub(super) fn drive<T: 'static>(
    caller: &mut Caller<'_, T>,
    handle: &Rooted<ExternRef>,
    cache: &Cache,
    source: &Arc<cookies::Source>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> wasmtime::Result<Result> {
    loop {
        let open_stream = {
            let state = connection(caller, handle)?
                .lock()
                .expect("HTTP URL connection");
            if state.response.is_some() || state.receiving {
                return Ok(Result::Challenge(None));
            }
            state.framing().is_some() && state.output.is_none()
        };
        if open_stream {
            let (status, failure) = match cookie_stream::open(caller, handle, source, runtime)? {
                cookie_stream::Open::Stream(_) => (None, None),
                cookie_stream::Open::Status(status) => (Some(output_response_status(status)), None),
                cookie_stream::Open::Failure(failure) => (Some(abi::HTTP_IO_ERROR), Some(failure)),
            };
            if let Some(status) = status {
                let mut state = connection(caller, handle)?
                    .lock()
                    .expect("HTTP URL connection");
                state.save_response(Err(status));
                return Ok(failure.map_or(Result::Challenge(None), Result::Failure));
            }
        }
        let work = {
            let mut state = connection(caller, handle)?
                .lock()
                .expect("HTTP URL connection");
            match state.receive_plan() {
                Ok(plan) => {
                    state.receiving = true;
                    Some(plan)
                }
                Err(error) => {
                    state.save_response(Err(error));
                    None
                }
            }
        };
        if let Some(plan) = work {
            let received = match plan {
                Receive::Request(plan) => {
                    await_io(caller, runtime, plan.run(Some(Arc::clone(source))))
                }
                Receive::Streaming(job, address, release) => await_io(caller, runtime, async {
                    let response = job.await?;
                    let address = cookie_address(&address, release).ok_or(abi::HTTP_IO_ERROR)?;
                    source
                        .dispatch(
                            &address,
                            &response.headers,
                            Some(Default::default()),
                            response.response_head.as_ref(),
                        )
                        .await
                        .map_err(|error| match error {
                            cookies::DispatchFailure::Callback { .. } => COOKIE_CALLBACK_FAILED,
                            cookies::DispatchFailure::Closed => abi::HTTP_IO_ERROR,
                        })?;
                    Ok(response)
                }),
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
                        state.save_response(Err(abi::HTTP_IO_ERROR));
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
