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
        |mut caller: Caller<'_, T>, text: GuestArray| parts(&mut caller, text, 0),
    )?;
    linker.func_wrap(
        MODULE,
        Import::ClassLookupParts.name(),
        |mut caller: Caller<'_, T>, text: GuestArray, release: i32| {
            parts(&mut caller, text, release)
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

fn parts<T: 'static>(
    caller: &mut Caller<'_, T>,
    text: GuestArray,
    release: i32,
) -> Result<(i32, i32, Option<GuestArray>)> {
    let name = units(&mut *caller, &text)?;
    let Some((rank, primitive, leaf)) = class_name_parts(&name) else {
        return Ok((-1, 0, None));
    };
    // VM symbols are limited by encoded bytes, including array descriptors.
    // An ordinary short name cannot overflow even at three bytes per unit.
    if name.len() > u16::MAX as usize / 3 {
        let size: usize = name
            .iter()
            .map(|unit| match unit {
                1..=127 => 1,
                0..=2047 => 2,
                _ => 3,
            })
            .sum();
        if size > u16::MAX as usize {
            let detail = if release >= 17 {
                Some(char_array(
                    caller,
                    &text,
                    overflow_message(&name, size, release),
                )?)
            } else {
                None
            };
            return Ok((-1, 0, detail));
        }
    }
    let leaf = if rank > 0 && primitive == 0 {
        Some(char_array(caller, &text, leaf.iter().copied())?)
    } else {
        None
    };
    Ok((i32::from(rank), i32::from(primitive), leaf))
}

fn overflow_message(name: &[u16], size: usize, release: i32) -> Vec<u16> {
    use javawc::java::append_modified_utf8;
    let internal = |&unit: &u16| if unit == 46 { 47 } else { unit };
    let mut bytes = b"Class name exceeds maximum length of 65535: ".to_vec();
    if release >= 25 {
        const EDGE: usize = 128;
        let head = bytes.len();
        append_modified_utf8(&mut bytes, name[..EDGE].iter().map(internal));
        bytes.truncate(head + EDGE);
        bytes.extend_from_slice(
            format!(" ... ({} characters omitted) ... ", size - 2 * EDGE).as_bytes(),
        );
        let mut tail = Vec::new();
        append_modified_utf8(&mut tail, name[name.len() - EDGE..].iter().map(internal));
        bytes.extend_from_slice(&tail[tail.len() - EDGE..]);
    } else {
        // The older diagnostic uses a 1024-byte buffer including its terminator.
        append_modified_utf8(&mut bytes, name[..1023].iter().map(internal));
        bytes.truncate(1023);
    }

    // HotSpot counts leading bytes to size the Java string. If a byte cut
    // splits a sequence, it consumes a malformed byte as a single code unit.
    let length = bytes.iter().filter(|&&b| b & 0xc0 != 0x80).count();
    let mut result = Vec::with_capacity(length);
    let mut rest = bytes.as_slice();
    while result.len() < length && !rest.is_empty() {
        let width = match rest[0] {
            0xc0..=0xdf => 2,
            0xe0..=0xef => 3,
            _ => 1,
        };
        if width > 1 && rest.len() >= width && rest[1..width].iter().all(|b| b & 0xc0 == 0x80) {
            let mut unit = u16::from(rest[0] & (0x7f >> width));
            for b in &rest[1..width] {
                unit = (unit << 6) | u16::from(b & 0x3f);
            }
            result.push(unit);
            rest = &rest[width..];
        } else {
            result.push(u16::from(rest[0]));
            rest = &rest[1..];
        }
    }
    result
}
