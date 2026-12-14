//! RenderingHints.Key ids are unique among live keys of the same concrete class.
use super::super::Runtime;
use super::{Caller, Import, Linker, Result, Rooted, abi};
use std::collections::HashMap;
use wasmtime::{AsContext, EqRef, WeakGcRef, error::Context};

#[derive(Default)]
pub(in crate::runtime_cli::archive) struct HintKeys {
    by_id: HashMap<i32, Vec<(WeakGcRef, WeakGcRef)>>,
    epoch: u64,
}

pub(in crate::runtime_cli::archive) fn link_hints<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::FontRegisterHint.name(),
        move |mut caller: Caller<'_, T>,
              class: Option<Rooted<EqRef>>,
              key: Option<Rooted<EqRef>>,
              id: i32|
              -> Result<i32> {
            let class = class.context("missing hint key class")?.to_anyref();
            let key = key.context("missing hint key")?.to_anyref();
            let epoch = caller.as_context().gc_weak_collection_epoch();
            let table = &mut runtime(caller.data_mut()).hint_keys;
            if table.epoch != epoch {
                table.by_id.retain(|_, bucket| {
                    bucket.retain(|(owner, value)| !owner.is_cleared() && !value.is_cleared());
                    !bucket.is_empty()
                });
                table.epoch = epoch;
            }
            // Compare actual Class mirrors. Two loaders may define the same name.
            if let Some(bucket) = table.by_id.get(&id).cloned() {
                for (owner, value) in bucket {
                    if let Some(mirror) = owner.upgrade(&mut caller)?
                        && Rooted::ref_eq(&caller, &mirror, &class)?
                        && value.upgrade(&mut caller)?.is_some()
                    {
                        return Ok(0);
                    }
                }
            }
            let registration = (
                WeakGcRef::new(&mut caller, class)?,
                WeakGcRef::new(&mut caller, key)?,
            );
            runtime(caller.data_mut())
                .hint_keys
                .by_id
                .entry(id)
                .or_default()
                .push(registration);
            Ok(1)
        },
    )?;
    Ok(())
}
