//! CDI manual request scopes belong to a Java thread in an archive runtime.
//! HTTP hosts supply the current exchange, which takes priority over manual scopes.
use super::Runtime;
use javawc::wasm::archive_runtime::{Import, MODULE, SERVLET_RELEASE_REQUEST_BEAN};
use std::collections::HashMap;
use wasmtime::AsContextMut;
use wasmtime::{Caller, EqRef, Extern, Linker, OwnedRooted, Result, RootScope, Rooted, TypedFunc};

use crate::runtime_cli::archive::GuestRef as Guest;
pub(in crate::runtime_cli) type Release = TypedFunc<(Guest, i32), ()>;
pub(in crate::runtime_cli) type State = Vec<(i32, OwnedRooted<EqRef>)>;

// Ordinary slots are nonnegative. A complemented slot transfers its root
// to the caller, removing it from subsequent lookup and shutdown processing.
pub(in crate::runtime_cli) fn lookup(beans: &mut State, slot: i32) -> Option<OwnedRooted<EqRef>> {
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

pub(in crate::runtime_cli) type Exchange<T> = fn(&mut T) -> Option<&mut State>;
type Archive<T> = fn(&mut T) -> &mut Runtime;

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: Archive<T>,
    exchange: Exchange<T>,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ServletRequestActive.name(),
        move |mut caller: Caller<'_, T>| i32::from(exchange(caller.data_mut()).is_some()),
    )?;
    // Keep the old ABI for archives compiled before manual activation.
    linker.func_wrap(
        MODULE,
        Import::ServletRequestBean.name(),
        move |caller: Caller<'_, T>, slot: i32, instance: Guest| {
            bean(caller, runtime, exchange, None, slot, instance)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ServletContextualRequestBean.name(),
        move |caller: Caller<'_, T>, thread: i64, slot: i32, instance: Guest| {
            bean(caller, runtime, exchange, Some(thread), slot, instance)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ServletRequestControl.name(),
        move |caller: Caller<'_, T>, thread: i64, controller: Guest, activate: i32| {
            control(caller, runtime, exchange, thread, controller, activate)
        },
    )?;
    Ok(())
}

fn bean<T: 'static>(
    mut caller: Caller<'_, T>,
    runtime: Archive<T>,
    exchange: Exchange<T>,
    thread: Option<i64>,
    slot: i32,
    instance: Guest,
) -> Result<Guest> {
    let root = instance
        .map(|v| v.to_owned_rooted(&mut caller))
        .transpose()?;
    let host = caller.data_mut();
    let beans = if let Some(beans) = exchange(host) {
        beans
    } else if let Some(active) = thread.and_then(|id| runtime(host).manual_requests.get_mut(&id)) {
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
fn control<T: 'static>(
    mut caller: Caller<'_, T>,
    runtime: Archive<T>,
    exchange: Exchange<T>,
    thread: i64,
    controller: Guest,
    activate: i32,
) -> Result<i32> {
    if exchange(caller.data_mut()).is_some() {
        return Ok(i32::from(activate == 0));
    }
    let context = runtime(caller.data_mut()).manual_requests.get(&thread);
    let Some(controller) = controller else {
        return Ok(i32::from(context.is_some()));
    };
    if activate != 0 {
        if context.is_some() {
            return Ok(0);
        }
        let owner = controller.to_owned_rooted(&mut caller)?;
        runtime(caller.data_mut()).manual_requests.insert(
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
    // A command can activate a scope without allocating any request beans.
    // Only a deployment with beans to destroy needs the release export.
    if runtime(caller.data_mut()).manual_requests[&thread]
        .beans
        .is_empty()
    {
        runtime(caller.data_mut()).manual_requests.remove(&thread);
        return Ok(1);
    }
    let release = caller
        .get_export(SERVLET_RELEASE_REQUEST_BEAN)
        .and_then(Extern::into_func)
        .ok_or_else(|| wasmtime::Error::msg("missing contextual bean release callback"))?
        .typed::<(Guest, i32), ()>(&caller)?;
    runtime(caller.data_mut())
        .manual_requests
        .get_mut(&thread)
        .unwrap()
        .releasing = true;
    // Keep the context active while invoking callbacks. A callback may ask for
    // its own bean, create a dependent or call deactivate() again.
    while let Some((slot, root)) = runtime(caller.data_mut()).manual_requests[&thread]
        .beans
        .last()
        .cloned()
    {
        let mut scope = RootScope::new(&mut caller);
        let value = root.to_rooted(&mut scope);
        if let Err(error) = release.call(&mut scope, (Some(value), slot)) {
            if error.is::<wasmtime::ThrownException>() {
                scope.as_context_mut().take_pending_exception();
            }
            eprintln!("error destroying manually scoped request bean: {error:#}");
        }
        drop(scope);
        runtime(caller.data_mut())
            .manual_requests
            .get_mut(&thread)
            .unwrap()
            .beans
            .retain(|(key, _)| *key != slot);
    }
    runtime(caller.data_mut()).manual_requests.remove(&thread);
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wasmtime::{Module, Store};

    #[test]
    fn archive_request_scopes_follow_threads_and_container_ownership() {
        #[derive(Default)]
        struct Host {
            runtime: Runtime,
            exchange: Option<State>,
        }
        let engine = crate::runtime_cli::archive_engine(false, false).unwrap();
        let bytes = wat::parse_str(
            r#"
            (module
                (import "javawc:archive-runtime" "servlet-request-active"
                    (func $active (result i32)))
                (import "javawc:archive-runtime" "servlet-request-control"
                    (func $control (param i64 eqref i32) (result i32)))
                (import "javawc:archive-runtime" "servlet-contextual-request-bean"
                    (func $bean (param i64 i32 eqref) (result eqref)))
                (func (export "active") (result i32) call $active)
                (func (export "scope") (param i64 i32 i32) (result i32)
                    local.get 0 local.get 1
                    if (result eqref) local.get 1 ref.i31 else ref.null eq end
                    local.get 2 call $control)
                (func (export "put") (param i64)
                    local.get 0 i32.const 7 i32.const 42 ref.i31 call $bean drop)
                (func (export "take") (param i64) (result i32)
                    local.get 0 i32.const -8 ref.null eq call $bean
                    i32.const 42 ref.i31 ref.eq))
        "#,
        )
        .unwrap();
        let module = Module::new(&engine, bytes).unwrap();
        let mut store = Store::new(&engine, Host::default());
        let mut linker = Linker::new(&engine);
        link(
            &mut linker,
            |host: &mut Host| &mut host.runtime,
            |host| host.exchange.as_mut(),
        )
        .unwrap();
        let instance = linker.instantiate(&mut store, &module).unwrap();
        let scope = instance
            .get_typed_func::<(i64, i32, i32), i32>(&mut store, "scope")
            .unwrap();
        let active = instance
            .get_typed_func::<(), i32>(&mut store, "active")
            .unwrap();
        let put = instance
            .get_typed_func::<i64, ()>(&mut store, "put")
            .unwrap();
        let take = instance
            .get_typed_func::<i64, i32>(&mut store, "take")
            .unwrap();
        assert_eq!(active.call(&mut store, ()).unwrap(), 0);
        assert_eq!(scope.call(&mut store, (1, 5, 1)).unwrap(), 1);
        assert_eq!(scope.call(&mut store, (1, 6, 1)).unwrap(), 0);
        assert_eq!(scope.call(&mut store, (2, 0, 0)).unwrap(), 0);
        put.call(&mut store, 1).unwrap();
        assert_eq!(take.call(&mut store, 2).unwrap(), 0);
        assert_eq!(scope.call(&mut store, (1, 6, 0)).unwrap(), 1);
        assert_eq!(scope.call(&mut store, (1, 0, 0)).unwrap(), 1);
        store.data_mut().exchange = Some(Vec::new());
        assert_eq!(active.call(&mut store, ()).unwrap(), 1);
        assert_eq!(scope.call(&mut store, (2, 6, 1)).unwrap(), 0);
        assert_eq!(take.call(&mut store, 1).unwrap(), 0);
        put.call(&mut store, 1).unwrap();
        assert_eq!(take.call(&mut store, 2).unwrap(), 1);
        store.data_mut().exchange = None;
        assert_eq!(take.call(&mut store, 1).unwrap(), 1);
        assert_eq!(scope.call(&mut store, (1, 5, 0)).unwrap(), 1);
        assert_eq!(scope.call(&mut store, (1, 0, 0)).unwrap(), 0);
    }
}
