//! Keep request context references with their exchange across async suspension.
use super::{Deployment, Host, sessions};
use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, EqRef, Linker, OwnedRooted, Result, RootScope, Rooted, TypedFunc};

type Guest = Option<Rooted<EqRef>>;
pub(super) type Release = TypedFunc<(Guest, i32), ()>;
pub(super) type State = Vec<(i32, OwnedRooted<EqRef>)>;

pub(super) fn link(linker: &mut Linker<Host>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ServletRequestActive.name(),
        |caller: Caller<'_, Host>| i32::from(caller.data().exchange.is_some()),
    )?;
    linker.func_wrap(
        MODULE,
        Import::ServletRequestBean.name(),
        |mut caller: Caller<'_, Host>, slot: i32, instance: Guest| -> Result<Guest> {
            if let Some(value) = instance {
                let root = value.to_owned_rooted(&mut caller)?;
                if let Some(exchange) = caller.data_mut().exchange.as_mut() {
                    exchange.request_beans.push((slot, root));
                }
                return Ok(None);
            }
            let root = caller
                .data()
                .exchange
                .as_ref()
                .and_then(|exchange| exchange.request_beans.iter().find(|(key, _)| *key == slot))
                .map(|(_, value)| value.clone());
            Ok(root.map(|value| value.to_rooted(&mut caller)))
        },
    )?;
    Ok(())
}

impl Deployment {
    pub(super) fn release_request_beans(&mut self) {
        let Some(release) = self.release_request_bean.clone() else {
            return;
        };
        // Release consumers before their dependencies. Keep the current bean
        // accessible during its own callback, even when another bean is created.
        while let Some((slot, root)) = self.active_exchange().request_beans.last().cloned() {
            let mut scope = RootScope::new(&mut self.store);
            let value = root.to_rooted(&mut scope);
            if let Err(error) = release.call(&mut scope, (Some(value), slot)) {
                sessions::discard_exception(&mut scope, &error);
                eprintln!("error destroying request bean: {error:#}");
            }
            drop(scope);
            self.active_exchange()
                .request_beans
                .retain(|(key, _)| *key != slot);
        }
    }
}
