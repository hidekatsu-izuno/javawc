//! Transfer the peer's ALPN list and selector result across the Java boundary.

use javawc::wasm::archive_runtime::{self as abi, Import};
use wasmtime::{Caller, ExternRef, Linker, Result, Rooted, StructRef};

use super::{GuestArray, Handle, engine};
use crate::runtime_cli::{archive::http::string, tls::alpn::Task};

pub(super) fn guest_task<T>(
    caller: &mut Caller<'_, T>,
    task: Option<(Task, Vec<String>)>,
    array: GuestArray,
    text: Rooted<StructRef>,
) -> Result<(Option<Handle>, Option<GuestArray>)> {
    let Some((task, protocols)) = task else {
        return Ok((None, None));
    };
    let values = engine::java_names(caller, &array, &text, protocols.iter().map(String::as_str))
        .inspect_err(|_| task.complete(None, true))?;
    Ok((Some(ExternRef::new(caller, task)?), Some(values)))
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::AlpnDecision.name(),
        |mut caller: Caller<'_, T>, handle: Handle, selected: Option<GuestArray>, failed: i32| {
            let selected = selected
                .map(|text| string(&mut caller, &text))
                .transpose()?;
            super::session::data::<Task, _>(&caller, &handle)?
                .complete(selected.as_deref(), failed != 0);
            Ok(())
        },
    )?;
    Ok(())
}
