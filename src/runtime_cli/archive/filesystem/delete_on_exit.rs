//! Deferred pathname deletion during orderly Java command shutdown.

use indexmap::IndexSet;
use javawc::wasm::archive_runtime::{Import, MODULE, filesystem::mutation};
use wasmtime::{Caller, Linker, Result};

use super::{GuestArray, Location, Runtime, units};

pub(in crate::runtime_cli::archive) struct PendingDeletions(Option<IndexSet<Vec<u16>>>);

impl Default for PendingDeletions {
    fn default() -> Self {
        Self(Some(IndexSet::new()))
    }
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::RegisterFileDeletion.name(),
        move |mut caller: Caller<'_, T>, path: GuestArray, release: i32| -> Result<i32> {
            let path = units(&mut caller, &path)?;
            if path.contains(&0) {
                return Ok(0);
            }
            let state = runtime(caller.data_mut());
            let Some(paths) = &mut state.delete_on_exit.0 else {
                return Ok(1);
            };
            if release >= 25 || !path.is_empty() {
                paths.insert(path);
            }
            Ok(0)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DeleteFilesOnExit.name(),
        move |mut caller: Caller<'_, T>| {
            let state = runtime(caller.data_mut());
            super::preferences::flush_pending(state);
            if let Some(paths) = state.delete_on_exit.0.take() {
                for path in paths.into_iter().rev() {
                    if let Some(location) = Location::resolve(state, &path, 25) {
                        location.mutate(None, 0, mutation::DELETE);
                    }
                }
            }
        },
    )?;
    Ok(())
}
