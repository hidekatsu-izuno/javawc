//! Transfer certificate verification requests and verdicts across the Java boundary.

use javawc::wasm::archive_runtime::{self as abi, Import, crypto as jca};
use wasmtime::{Caller, ExternRef, Linker, Result, Rooted, StructRef};

use super::{
    GuestArray, Handle,
    session::{self, sni::StringWitness},
    trust,
};
use crate::runtime_cli::tls::verification::{Request, Task, Verdict};

pub(super) fn guest_task<T>(
    caller: &mut Caller<'_, T>,
    task: Option<(Task, Request)>,
    array: GuestArray,
    certificate: Rooted<StructRef>,
    text: Rooted<StructRef>,
) -> Result<(
    Option<Handle>,
    Option<GuestArray>,
    Option<Rooted<StructRef>>,
)> {
    let Some((task, request)) = task else {
        return Ok((None, None, None));
    };
    let Request::Peer {
        chain,
        authentication,
    } = request
    else {
        return Ok((Some(ExternRef::new(caller, task)?), None, None));
    };
    let project = |caller: &mut Caller<'_, T>| -> Result<_> {
        let chain = trust::certificate_array(caller, &array, &certificate, chain)?;
        let authentication = StringWitness::read(caller, &text)?.value(caller, authentication)?;
        Ok((chain, authentication))
    };
    let (chain, authentication) = project(caller).inspect_err(|_| task.decide(false))?;
    Ok((
        Some(ExternRef::new(caller, task)?),
        Some(chain),
        Some(authentication),
    ))
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::TlsTrustDecision.name(),
        |caller: Caller<'_, T>, task: Handle, verdict: i32| {
            let verdict = match verdict {
                jca::TRUST_ACCEPT => Verdict::Accept,
                jca::TRUST_ACCEPT_VERIFIED => Verdict::AcceptVerified,
                _ => Verdict::Reject,
            };
            session::data::<Task, _>(&caller, &task)?.complete(verdict);
            Ok(())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsTrustSetIssuers.name(),
        |mut caller: Caller<'_, T>, task: Handle, certificates: Option<GuestArray>| {
            let certificates = match certificates {
                Some(array) => trust::certificates(&mut caller, &array)?,
                None => None,
            };
            session::data::<Task, _>(&caller, &task)?.submit_authorities(certificates);
            Ok(())
        },
    )?;
    Ok(())
}
