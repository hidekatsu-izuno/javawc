//! Invoke Java cookies before a streamed upload and after its single response.

use wasmtime::{EqRef, Rooted, StructRef};

use crate::runtime_cli::archive::Runtime;

use super::{
    super::{cookies, url_input},
    auth::cookie_drive::await_io,
    connection, output, *,
};

pub(super) enum Open {
    Stream(Arc<output::Output>),
    Status(i32),
    Failure(Rooted<StructRef>),
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::OpenHttpUrlCookieOutput.name(),
        move |mut caller: Caller<'_, T>,
              handle: Rooted<ExternRef>,
              handler: Option<Rooted<EqRef>>,
              chars: GuestArray,
              objects: GuestArray,
              string: Rooted<StructRef>,
              list: Rooted<StructRef>| {
            enum Plan {
                CookieHandler(i32, Arc<HashMap<header::HeaderName, String>>),
                Direct(std::result::Result<Arc<output::Output>, i32>),
            }
            let plan = {
                let mut state = connection(&caller, &handle)?
                    .lock()
                    .expect("HTTP URL connection");
                if handler.is_some() && state.framing().is_some() && state.output.is_none() {
                    Plan::CookieHandler(state.release, Arc::new(state.request_header_names.clone()))
                } else {
                    Plan::Direct(state.output())
                }
            };
            let (release, names) = match plan {
                Plan::Direct(result) => return output_result(&mut caller, result),
                Plan::CookieHandler(release, names) => (release, names),
            };
            let sources = cookies::LegacyWitnesses {
                chars: &chars,
                objects: &objects,
                string: &string,
                list: &list,
            };
            let source = cookies::register_legacy(
                &mut caller,
                handler.expect("active HTTP cookie handler"),
                sources,
                release,
                names,
                runtime,
            )?;
            let opened = open(&mut caller, &handle, &source, runtime);
            cookies::release(&mut caller, runtime, &source);
            match opened? {
                Open::Stream(stream) => output_result(&mut caller, Ok(stream)),
                Open::Status(status) => Ok((status, None, None)),
                Open::Failure(failure) => Ok((0, None, Some(failure.to_eqref()))),
            }
        },
    )?;
    Ok(())
}

type OpenResult = (i32, Option<Rooted<ExternRef>>, Option<Rooted<EqRef>>);

fn output_result<T>(
    caller: &mut Caller<'_, T>,
    result: std::result::Result<Arc<output::Output>, i32>,
) -> Result<OpenResult> {
    Ok(match result {
        Ok(stream) => (0, Some(ExternRef::new(caller, stream)?), None),
        Err(status) => (status, None, None),
    })
}

pub(super) fn open<T: 'static>(
    caller: &mut Caller<'_, T>,
    handle: &Rooted<ExternRef>,
    source: &cookies::Source,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<Open> {
    let (address, headers) = {
        let mut state = connection(caller, handle)?
            .lock()
            .expect("HTTP URL connection");
        if let Err(status) = state.prepare_output() {
            return Ok(Open::Status(status));
        }
        if let Some(output) = &state.output {
            return Ok(Open::Stream(Arc::clone(output)));
        }
        let framing = state.framing().expect("streaming URL output");
        let address = match url_input::cookie_address(&state.address, state.release) {
            Ok(address) => address,
            Err(status) => return Ok(Open::Status(status)),
        };
        let mut headers = state.outgoing_headers();
        url_input::prepare_headers(&mut headers, &state.method, true);
        match framing {
            output::Framing::Fixed(length) => {
                headers.insert(header::CONTENT_LENGTH, HeaderValue::from(length));
            }
            output::Framing::Chunked(_) => {
                headers.insert(
                    header::TRANSFER_ENCODING,
                    HeaderValue::from_static("chunked"),
                );
            }
        }
        state.receiving = true;
        (address, headers)
    };
    let result = await_io(
        caller,
        runtime,
        source.dispatch(&address, &headers, None, None),
    );
    let failure = if matches!(result, Ok(Err(cookies::DispatchFailure::Callback { .. }))) {
        cookies::failure(caller, runtime, source)
    } else {
        None
    };
    let mut state = connection(caller, handle)?
        .lock()
        .expect("HTTP URL connection");
    if !state.receiving {
        return Ok(Open::Status(abi::HTTP_IO_ERROR));
    }
    state.receiving = false;
    match result? {
        Ok(prepared) => Ok(Open::Stream(state.start_output(Some((source, &prepared))))),
        Err(_) => {
            // No request bytes have been written. Release the prepared socket
            // so a later open starts its own connection.
            state.prepared = None;
            state.connected = false;
            Ok(failure.map_or(Open::Status(abi::HTTP_IO_ERROR), Open::Failure))
        }
    }
}
