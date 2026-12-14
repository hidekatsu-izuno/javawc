//! Keep request context references with their exchange across async suspension.
use super::{Deployment, Host, sessions};
use javawc::wasm::archive_runtime::{Import, MODULE, SERVLET_RELEASE_REQUEST_BEAN};
use std::collections::HashMap;
use wasmtime::{Caller, EqRef, Extern, Linker, OwnedRooted, Result, RootScope, Rooted, TypedFunc};

type Guest = Option<Rooted<EqRef>>;
pub(super) type Release = TypedFunc<(Guest, i32), ()>;
pub(super) type State = Vec<(i32, OwnedRooted<EqRef>)>;

// Ordinary slots are nonnegative. A complemented slot transfers its root
// to the caller, removing it from subsequent lookup and shutdown processing.
pub(super) fn lookup(beans: &mut State, slot: i32) -> Option<OwnedRooted<EqRef>> {
    let key = if slot < 0 { !slot } else { slot };
    let index = beans.iter().position(|(id, _)| *id == key)?;
    Some(if slot < 0 {
        beans.remove(index).1
    } else {
        beans[index].1.clone()
    })
}

pub(super) type ManualRequests = HashMap<i64, ManualRequest>;

pub(super) struct ManualRequest {
    owner: OwnedRooted<EqRef>,
    beans: State,
    releasing: bool,
}

pub(super) fn link(linker: &mut Linker<Host>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ServletRequestActive.name(),
        |caller: Caller<'_, Host>| i32::from(caller.data().exchange.is_some()),
    )?;
    // Keep the old ABI for archives compiled before manual activation.
    linker.func_wrap(
        MODULE,
        Import::ServletRequestBean.name(),
        |caller: Caller<'_, Host>, slot: i32, instance: Guest| bean(caller, None, slot, instance),
    )?;
    linker.func_wrap(
        MODULE,
        Import::ServletContextualRequestBean.name(),
        |caller: Caller<'_, Host>, thread: i64, slot: i32, instance: Guest| {
            bean(caller, Some(thread), slot, instance)
        },
    )?;
    linker.func_wrap(MODULE, Import::ServletRequestControl.name(), control)?;
    Ok(())
}

fn bean(
    mut caller: Caller<'_, Host>,
    thread: Option<i64>,
    slot: i32,
    instance: Guest,
) -> Result<Guest> {
    let root = instance
        .map(|v| v.to_owned_rooted(&mut caller))
        .transpose()?;
    let host = caller.data_mut();
    let beans = if let Some(exchange) = &mut host.exchange {
        &mut exchange.request_beans
    } else if let Some(active) = thread.and_then(|id| host.manual_requests.get_mut(&id)) {
        &mut active.beans
    } else {
        return Ok(None);
    };
    if let Some(root) = root {
        beans.push((slot, root));
        return Ok(None);
    }
    let found = lookup(beans, slot);
    Ok(found.map(|root| root.to_rooted(&mut caller)))
}

// A null controller queries the scope. An exchange belongs to the container,
// so an injected controller cannot replace it or end it.
fn control(
    mut caller: Caller<'_, Host>,
    thread: i64,
    controller: Guest,
    activate: i32,
) -> Result<i32> {
    if caller.data().exchange.is_some() {
        return Ok(i32::from(activate == 0));
    }
    let context = caller.data().manual_requests.get(&thread);
    let Some(controller) = controller else {
        return Ok(i32::from(context.is_some()));
    };
    if activate != 0 {
        if context.is_some() {
            return Ok(0);
        }
        let owner = controller.to_owned_rooted(&mut caller)?;
        caller.data_mut().manual_requests.insert(
            thread,
            ManualRequest {
                owner,
                beans: Vec::new(),
                releasing: false,
            },
        );
        return Ok(1);
    }
    let Some(active) = context else {
        return Ok(0);
    };
    if active.releasing {
        return Ok(1);
    }
    let owner = active.owner.clone().to_rooted(&mut caller);
    if !Rooted::ref_eq(&caller, &owner.to_anyref(), &controller.to_anyref())? {
        return Ok(1);
    }
    let release = caller
        .get_export(SERVLET_RELEASE_REQUEST_BEAN)
        .and_then(Extern::into_func)
        .ok_or_else(|| wasmtime::Error::msg("missing contextual bean release callback"))?
        .typed::<(Guest, i32), ()>(&caller)?;
    caller
        .data_mut()
        .manual_requests
        .get_mut(&thread)
        .unwrap()
        .releasing = true;
    // Keep the context active while invoking callbacks. A callback may ask for
    // its own bean, create a dependent or call deactivate() again.
    while let Some((slot, root)) = caller.data().manual_requests[&thread].beans.last().cloned() {
        let mut scope = RootScope::new(&mut caller);
        let value = root.to_rooted(&mut scope);
        if let Err(error) = release.call(&mut scope, (Some(value), slot)) {
            sessions::discard_exception(&mut scope, &error);
            eprintln!("error destroying manually scoped request bean: {error:#}");
        }
        drop(scope);
        caller
            .data_mut()
            .manual_requests
            .get_mut(&thread)
            .unwrap()
            .beans
            .retain(|(key, _)| *key != slot);
    }
    caller.data_mut().manual_requests.remove(&thread);
    Ok(1)
}

impl Deployment {
    pub(super) fn release_request_beans(&mut self) {
        self.finish_conversation();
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
