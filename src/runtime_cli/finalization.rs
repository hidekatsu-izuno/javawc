//! Delivery of the copying collector's pending Java finalizers.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use std::collections::HashMap;

use unjw::wasm::archive_runtime::{self as abi, Import};
use wasmtime::error::Context;
use wasmtime::{
    AsContextMut, Caller, EqRef, Extern, Global, Linker, OwnedRooted, Result, Rooted, StructRef,
    Val, bail, ensure,
};

use super::archive::Runtime;

pub(super) const MODULE: &str = "unjw.vm.finalization";
const OWNER: &str = "unjw.vm.finalizer-owner";

struct Registration {
    owner: i64,
    wrapper: Option<(OwnedRooted<StructRef>, usize)>,
}

#[derive(Default)]
pub(super) struct Finalizers {
    next_owner: i64,
    next_token: u64,
    registrations: HashMap<u64, Registration>,
    ready: HashMap<i64, Vec<OwnedRooted<StructRef>>>,
    archive_ready: HashMap<i64, Vec<OwnedRooted<EqRef>>>,
}

impl Finalizers {
    fn owner(&mut self) -> Result<i64> {
        self.next_owner = self
            .next_owner
            .checked_add(1)
            .context("too many finalizer owners")?;
        Ok(self.next_owner)
    }

    fn token(&mut self) -> Result<u64> {
        self.next_token = self
            .next_token
            .checked_add(1)
            .context("too many finalization registrations")?;
        Ok(self.next_token)
    }
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    state: fn(&mut T) -> &mut Finalizers,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        "register",
        move |caller: Caller<'_, T>, reference: Option<Rooted<EqRef>>, field: i32| {
            register(caller, state, reference, field)
        },
    )?;
    linker.func_wrap(MODULE, "poll", move |caller: Caller<'_, T>, field: i32| {
        poll(caller, state, field)
    })?;
    Ok(())
}

pub(super) fn link_archive<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::FinalizerOwner.name(),
        move |mut caller: Caller<'_, T>| runtime(caller.data_mut()).finalizers.owner(),
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::FinalizerRegister.name(),
        move |mut caller: Caller<'_, T>, owner: i64, object: Rooted<EqRef>| {
            let token = runtime(caller.data_mut()).finalizers.token()?;
            if caller
                .as_context_mut()
                .gc_register_finalizer(object.to_anyref(), token)?
            {
                runtime(caller.data_mut()).finalizers.registrations.insert(
                    token,
                    Registration {
                        owner,
                        wrapper: None,
                    },
                );
            }
            Ok(())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::FinalizerPoll.name(),
        move |mut caller: Caller<'_, T>, owner: i64| {
            if owner == 0 {
                return Ok(None);
            }
            collect_pending(&mut caller, |state| &mut runtime(state).finalizers)?;
            let ready = &mut runtime(caller.data_mut()).finalizers.archive_ready;
            let Some(batch) = ready.get_mut(&owner) else {
                return Ok(None);
            };
            let next = batch.pop();
            if batch.is_empty() {
                ready.remove(&owner);
            }
            Ok(next.map(|object| object.to_rooted(&mut caller)))
        },
    )?;
    Ok(())
}

pub(super) fn pending_archived<T>(
    caller: &mut Caller<'_, T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<i32> {
    collect_pending(caller, |state| &mut runtime(state).finalizers)?;
    let ready = &runtime(caller.data_mut()).finalizers.archive_ready;
    Ok(i32::try_from(ready.values().map(Vec::len).sum::<usize>()).unwrap_or(i32::MAX))
}

fn owner<T>(caller: &mut Caller<'_, T>) -> Result<(Global, i64)> {
    let global = caller
        .get_export(OWNER)
        .and_then(Extern::into_global)
        .context("missing finalizer owner global")?;
    let Val::I64(owner) = global.get(caller) else {
        bail!("invalid finalizer owner global");
    };
    Ok((global, owner))
}

fn register<T>(
    mut caller: Caller<'_, T>,
    state: fn(&mut T) -> &mut Finalizers,
    reference: Option<Rooted<EqRef>>,
    field: i32,
) -> Result<()> {
    let reference = reference
        .context("null Finalizer")?
        .rooted_struct(&mut caller)?
        .context("Finalizer must be a struct")?;
    let field = usize::try_from(field)?;
    let Val::AnyRef(Some(object)) = reference.field(&mut caller, field)? else {
        bail!("Finalizer must hold a referent");
    };
    let object = object.to_rooted(&mut caller)?;
    let (global, mut owner) = self::owner(&mut caller)?;
    if owner == 0 {
        owner = state(caller.data_mut()).owner()?;
        global.set(&mut caller, Val::I64(owner))?;
    }
    let token = state(caller.data_mut()).token()?;
    let rooted = reference.to_owned_rooted(&mut caller)?;
    // The Java list keeps the Finalizer wrapper alive. Remove its strong
    // referent edge until the collector has discovered the target.
    reference.set_field(&mut caller, field, Val::AnyRef(None))?;
    let registered = caller.as_context_mut().gc_register_finalizer(object, token);
    if !matches!(registered, Ok(true)) {
        reference.set_field(&mut caller, field, Val::AnyRef(Some(object.into())))?;
        ensure!(registered?, "referent already registered for finalization");
    }
    let finalizers = state(caller.data_mut());
    finalizers.registrations.insert(
        token,
        Registration {
            owner,
            wrapper: Some((rooted, field)),
        },
    );
    Ok(())
}

type Batch = (Option<Rooted<EqRef>>, Option<Rooted<EqRef>>);

fn poll<T>(
    mut caller: Caller<'_, T>,
    state: fn(&mut T) -> &mut Finalizers,
    field: i32,
) -> Result<Batch> {
    let field = usize::try_from(field)?;
    let (_, owner) = self::owner(&mut caller)?;
    if owner == 0 {
        return Ok((None, None));
    }
    collect_pending(&mut caller, state)?;
    let Some(ready) = state(caller.data_mut()).ready.remove(&owner) else {
        return Ok((None, None));
    };
    let mut head: Option<Rooted<EqRef>> = None;
    let mut tail = None;
    for reference in ready.into_iter().rev() {
        reference.set_field(
            &mut caller,
            field,
            Val::AnyRef(head.map(|entry| entry.to_anyref()).map(Into::into)),
        )?;
        let reference = reference.to_rooted(&mut caller).to_eqref();
        tail.get_or_insert(reference);
        head = Some(reference);
    }
    Ok((head, tail))
}

fn collect_pending<T>(
    caller: &mut Caller<'_, T>,
    state: impl Fn(&mut T) -> &mut Finalizers,
) -> Result<()> {
    while let Some((object, token)) = caller.as_context_mut().gc_take_pending_finalizer() {
        let record = state(caller.data_mut())
            .registrations
            .remove(&token)
            .context("unknown finalization registration")?;
        if let Some((reference, field)) = record.wrapper {
            reference.set_field(&mut *caller, field, Val::AnyRef(Some(object.into())))?;
            state(caller.data_mut())
                .ready
                .entry(record.owner)
                .or_default()
                .push(reference);
        } else {
            let object = object
                .rooted_eqref(&mut *caller)?
                .context("invalid archive finalizer")?;
            let object = object.to_owned_rooted(&mut *caller)?;
            state(caller.data_mut())
                .archive_ready
                .entry(record.owner)
                .or_default()
                .push(object);
        }
    }
    Ok(())
}
