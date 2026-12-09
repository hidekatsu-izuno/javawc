//! Class mirrors for instances that use the runtime-defined WasmGC array type.

use std::{collections::HashMap, hash::DefaultHasher, hash::Hasher, mem};

use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{
    AnyRef, ArrayRef, AsContext, Caller, Linker, OwnedRooted, Result, RootScope, Rooted, StructRef,
    WeakGcRef, error::Context,
};

struct Entry {
    array: WeakGcRef,
    mirror: OwnedRooted<StructRef>,
}

#[derive(Default)]
pub(super) struct ArrayClasses {
    entries: HashMap<u64, Vec<Entry>>,
    epoch: u64,
}

impl ArrayClasses {
    fn refresh<T>(&mut self, caller: &mut Caller<'_, T>) -> Result<()> {
        let epoch = caller.as_context().gc_weak_collection_epoch();
        if epoch == self.epoch {
            return Ok(());
        }
        self.epoch = epoch;
        let old = mem::take(&mut self.entries);
        for entry in old.into_values().flatten() {
            let mut scope = RootScope::new(&mut *caller);
            if let Some(array) = entry.array.upgrade(&mut scope)? {
                let key = key(&scope, &array)?;
                self.entries.entry(key).or_default().push(entry);
            }
        }
        Ok(())
    }
}

fn key(store: impl AsContext, array: &Rooted<AnyRef>) -> Result<u64> {
    let mut hasher = DefaultHasher::new();
    array.ref_hash(store, &mut hasher)?;
    Ok(hasher.finish())
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut super::Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::RegisterArrayClass.name(),
        move |mut caller: Caller<'_, T>,
              array: Rooted<ArrayRef>,
              mirror: Rooted<StructRef>|
              -> Result<()> {
            with_classes(&mut caller, runtime, |classes, caller| {
                let array = array.to_anyref();
                let hash = key(&*caller, &array)?;
                let array = WeakGcRef::new(&mut *caller, array)?;
                let mirror = mirror.to_owned_rooted(&mut *caller)?;
                classes
                    .entries
                    .entry(hash)
                    .or_default()
                    .push(Entry { array, mirror });
                Ok(())
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ReadArrayClass.name(),
        move |mut caller: Caller<'_, T>, array: Rooted<ArrayRef>| {
            with_classes(&mut caller, runtime, |classes, caller| {
                let array = array.to_anyref();
                let hash = key(&*caller, &array)?;
                for entry in classes.entries.get(&hash).into_iter().flatten() {
                    if let Some(candidate) = entry.array.upgrade(&mut *caller)?
                        && Rooted::ref_eq(&*caller, &array, &candidate)?
                    {
                        return Ok(entry.mirror.to_rooted(&mut *caller));
                    }
                }
                None.context("missing runtime-defined array class")
            })
        },
    )?;
    Ok(())
}

fn with_classes<T, R>(
    caller: &mut Caller<'_, T>,
    runtime: fn(&mut T) -> &mut super::Runtime,
    operation: impl FnOnce(&mut ArrayClasses, &mut Caller<'_, T>) -> Result<R>,
) -> Result<R> {
    let mut classes = mem::take(&mut runtime(caller.data_mut()).array_classes);
    let result = classes
        .refresh(caller)
        .and_then(|()| operation(&mut classes, caller));
    runtime(caller.data_mut()).array_classes = classes;
    result
}
