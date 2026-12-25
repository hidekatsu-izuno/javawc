//! Host handles used by Java references and reference queues.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use std::sync::{
    Arc, Mutex, Weak,
    atomic::{AtomicBool, Ordering},
};

use unjw::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{
    AsContext, Caller, EqRef, ExternRef, Linker, Result, Rooted, WeakGcRef, error::Context,
};

use super::{Runtime, report_gc};

#[derive(Default)]
struct Queue(Mutex<QueueState>);

#[derive(Default)]
struct QueueState {
    entries: Vec<Weak<Registration>>,
    cursor: usize,
    remaining: usize,
    epoch: u64,
}

struct Registration {
    referent: WeakGcRef,
    owner: Option<WeakGcRef>,
    cleared_by_user: AtomicBool,
}

use crate::runtime_cli::archive::Handle;
type Object = Rooted<EqRef>;

fn data<'a, T: 'static, U: 'static>(
    caller: &'a Caller<'_, T>,
    handle: &'a Handle,
) -> Result<&'a U> {
    crate::runtime_cli::archive::host_ref(caller, &handle, "invalid Java reference handle")
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::WeakQueue.name(),
        |mut caller: Caller<'_, T>| ExternRef::new(&mut caller, Arc::new(Queue::default())),
    )?;
    for import in [
        Import::WeakReference,
        Import::SoftReference,
        Import::PhantomReference,
    ] {
        let soft = import == Import::SoftReference;
        let phantom = import == Import::PhantomReference;
        linker.func_wrap(
            MODULE,
            import.name(),
            move |mut caller: Caller<'_, T>,
                  referent: Option<Object>,
                  owner: Option<Object>,
                  queue: Option<Handle>|
                  -> Result<Option<Handle>> {
                let Some(referent) = referent else {
                    return Ok(None);
                };
                let owner = if soft || queue.is_some() {
                    let owner = owner.context("missing Java reference object")?;
                    Some(if phantom {
                        WeakGcRef::new_phantom(&mut caller, owner.to_anyref())?
                    } else {
                        WeakGcRef::new(&mut caller, owner.to_anyref())?
                    })
                } else {
                    None
                };
                let referent = if phantom {
                    WeakGcRef::new_phantom(&mut caller, referent.to_anyref())?
                } else if soft {
                    WeakGcRef::new_soft(
                        &mut caller,
                        referent.to_anyref(),
                        owner.as_ref().expect("soft references have an owner"),
                    )?
                } else {
                    WeakGcRef::new(&mut caller, referent.to_anyref())?
                };
                let registration = Arc::new(Registration {
                    referent,
                    owner,
                    cleared_by_user: AtomicBool::new(false),
                });
                if let Some(queue) = queue {
                    let queue: &Arc<Queue> = data(&caller, &queue)?;
                    let mut entries = queue.0.lock().map_err(|_| {
                        wasmtime::format_err!("Java reference queue lock was poisoned")
                    })?;
                    if entries.entries.len() == entries.entries.capacity() {
                        entries.entries.retain(|entry| {
                            entry
                                .upgrade()
                                .is_some_and(|entry| !entry.cleared_by_user.load(Ordering::Relaxed))
                        });
                        if entries.remaining != 0 {
                            entries.cursor = 0;
                        }
                    }
                    entries.entries.push(Arc::downgrade(&registration));
                    if entries.remaining != 0 {
                        entries.remaining = entries.entries.len() - entries.cursor;
                    }
                }
                ExternRef::new(&mut caller, registration).map(Some)
            },
        )?;
    }
    linker.func_wrap(
        MODULE,
        Import::WeakGet.name(),
        |mut caller: Caller<'_, T>, handle: Option<Handle>| -> Result<Option<Object>> {
            let Some(handle) = handle else {
                return Ok(None);
            };
            let registration: &Arc<Registration> = data(&caller, &handle)?;
            let referent = registration.referent.clone();
            let Some(reference) = referent.upgrade(&mut caller)? else {
                return Ok(None);
            };
            reference.rooted_eqref(&mut caller)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::WeakClear.name(),
        |caller: Caller<'_, T>, handle: Option<Handle>| -> Result<()> {
            if let Some(handle) = handle {
                let registration: &Arc<Registration> = data(&caller, &handle)?;
                if registration.referent.clear() {
                    registration.cleared_by_user.store(true, Ordering::Relaxed);
                }
            }
            Ok(())
        },
    )?;
    linker.func_wrap(MODULE, Import::WeakTake.name(), take::<T>)?;
    linker.func_wrap(
        MODULE,
        Import::ReachabilityFence.name(),
        |_: Option<Object>| {},
    )?;
    linker.func_wrap(
        MODULE,
        Import::CollectGarbage.name(),
        move |mut caller: Caller<'_, T>| {
            caller.gc(None)?;
            report_gc(&mut caller, runtime);
            Ok(())
        },
    )?;
    Ok(())
}

fn take<T: 'static>(mut caller: Caller<'_, T>, handle: Handle) -> Result<Option<Object>> {
    let queue: Arc<Queue> = data::<T, Arc<Queue>>(&caller, &handle)?.clone();
    let mut entries = queue
        .0
        .lock()
        .map_err(|_| wasmtime::format_err!("Java reference queue lock was poisoned"))?;
    let epoch = caller.as_context().gc_weak_collection_epoch();
    if epoch != entries.epoch {
        entries.epoch = epoch;
        entries.cursor = 0;
        entries.remaining = entries.entries.len();
    }
    while entries.remaining != 0 {
        entries.remaining -= 1;
        let index = entries.cursor;
        let Some(entry) = entries.entries[index].upgrade() else {
            entries.entries.swap_remove(index);
            continue;
        };
        if entry.cleared_by_user.load(Ordering::Relaxed)
            || entry.owner.as_ref().is_none_or(WeakGcRef::is_cleared)
        {
            entries.entries.swap_remove(index);
        } else if entry.referent.is_cleared() {
            entries.entries.swap_remove(index);
            if let Some(owner) = entry
                .owner
                .as_ref()
                .expect("registered references have an owner")
                .upgrade(&mut caller)?
            {
                return owner.rooted_eqref(&mut caller);
            }
        } else {
            entries.cursor += 1;
        }
    }
    Ok(None)
}
