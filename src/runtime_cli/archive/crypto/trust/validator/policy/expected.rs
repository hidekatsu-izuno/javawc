//! Copy the expected policy identifiers into the guest's Java string array.

use wasmtime::{Rooted, StructRef};

use super::*;

pub(super) fn read<T>(
    mut caller: Caller<'_, T>,
    state: Handle,
    index: i32,
    chars: GuestArray,
    array: GuestArray,
    string: Rooted<StructRef>,
) -> Result<GuestArray> {
    let tree = super::super::super::object::<PolicyTree, _>(&caller, &state)?;
    wasmtime::ensure!(
        (0..tree.0.len() as i32).contains(&index),
        "invalid policy node index"
    );
    let identifiers = tree.0[index as usize]
        .expected
        .iter()
        .map(|identifier| identifier.encode_utf16().collect())
        .collect();
    crate::runtime_cli::archive::command_line::strings(
        &mut caller,
        chars,
        array,
        string,
        identifiers,
    )
}
