//! Array names accepted by Class.forName.

use javawc::wasm::archive_runtime::{Import, MODULE, valid_binary_class_name};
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
            let rank = name
                .iter()
                .take_while(|&&unit| unit == u16::from(b'['))
                .count();
            let (rank, primitive, leaf) = match (rank, &name[rank..]) {
                (0, name) if valid_binary_class_name(name) => (0, 0, None),
                (1..=255, [tag, leaf @ .., end])
                    if *tag == u16::from(b'L')
                        && *end == u16::from(b';')
                        && valid_binary_class_name(leaf) =>
                {
                    (
                        rank as i32,
                        0,
                        Some(char_array(&mut caller, &text, leaf.iter().copied())?),
                    )
                }
                (1..=255, [unit])
                    if u8::try_from(*unit).is_ok_and(|tag| b"BCDFIJSZ".contains(&tag)) =>
                {
                    (rank as i32, i32::from(*unit), None)
                }
                _ => (-1, 0, None),
            };
            Ok((rank, primitive, leaf))
        },
    )?;
    Ok(())
}
