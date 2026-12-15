//! Array names accepted by Class.forName.

use javawc::wasm::archive_runtime::{Import, MODULE, class_name_parts};
use wasmtime::{Caller, Linker, Result};

use super::http::{GuestArray, char_array, units};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::JakartaAlias.name(),
        |mut caller: Caller<'_, T>, text: GuestArray, resource: i32| {
            let name = units(&mut caller, &text)?;
            String::from_utf16(&name)
                .ok()
                .and_then(|s| javawc::wasm::archive_runtime::jakarta_alias(&s, resource != 0))
                .map(|s| char_array(&mut caller, &text, s.encode_utf16()))
                .transpose()
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ClassNameParts.name(),
        |mut caller: Caller<'_, T>, text: GuestArray| -> Result<(i32, i32, Option<GuestArray>)> {
            let name = units(&mut caller, &text)?;
            let Some((rank, primitive, leaf)) = class_name_parts(&name) else {
                return Ok((-1, 0, None));
            };
            let leaf = if rank > 0 && primitive == 0 {
                Some(char_array(&mut caller, &text, leaf.iter().copied())?)
            } else {
                None
            };
            Ok((i32::from(rank), i32::from(primitive), leaf))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::PlatformClassExists.name(),
        |mut caller: Caller<'_, T>, text: GuestArray, release: i32| -> Result<i32> {
            let name = units(&mut caller, &text)?;
            Ok(i32::from(
                javawc::wasm::archive_runtime::platform_class_exists(&name, release as u16),
            ))
        },
    )?;
    Ok(())
}
