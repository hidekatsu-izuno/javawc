//! The archive runtime's weak table of canonical Java strings.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use std::collections::HashMap;

use unjw::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{AsContext, Caller, Linker, Result, Rooted, StructRef, WeakGcRef, error::Context};

use super::{
    Runtime,
    http::{GuestArray, units},
    object::StructKey,
};

#[derive(Default)]
pub(super) struct InternedStrings {
    values: HashMap<(StructKey, Vec<u16>), WeakGcRef>,
    epoch: u64,
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    state: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::StringIntern.name(),
        move |mut caller: Caller<'_, T>, string: Rooted<StructRef>, contents: GuestArray| {
            // Modules with distinct GC types cannot exchange their String objects.
            let class = StructKey(string.ty(&caller)?);
            let key = (class, units(&mut caller, &contents)?);
            let epoch = caller.as_context().gc_weak_collection_epoch();
            let table = &mut state(caller.data_mut()).interned_strings;
            if table.epoch != epoch {
                table.values.retain(|_, entry| !entry.is_cleared());
                table.epoch = epoch;
            }
            let known = table.values.get(&key).cloned();
            if let Some(known) = known
                && let Some(object) = known.upgrade(&mut caller)?
            {
                return object
                    .rooted_struct(&mut caller)?
                    .context("invalid interned Java string");
            }
            let weak = WeakGcRef::new(&mut caller, string.to_anyref())?;
            state(caller.data_mut())
                .interned_strings
                .values
                .insert(key, weak);
            Ok(string)
        },
    )?;
    Ok(())
}
