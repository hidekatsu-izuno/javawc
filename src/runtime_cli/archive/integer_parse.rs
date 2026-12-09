//! Parsing of Java signed integers with release-specific Character.digit rules.

use javawc::{
    java::identifier::digit_value,
    wasm::archive_runtime::{Import, MODULE},
};
use wasmtime::{Caller, Linker, Result};

use super::http::{GuestArray, char_array, units};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ParseSignedInteger.name(),
        |mut caller: Caller<'_, T>, input: GuestArray, radix: i32, release: i32, wide: i32| {
            let text = units(&mut caller, &input)?;
            let error = if radix < 2 {
                format!("radix {radix} less than Character.MIN_RADIX")
                    .encode_utf16()
                    .collect()
            } else if radix > 36 {
                format!("radix {radix} greater than Character.MAX_RADIX")
                    .encode_utf16()
                    .collect()
            } else if let Some(value) = parse(&text, radix, release, wide != 0) {
                return Ok((value, None));
            } else {
                invalid_input(&text, radix, release)
            };
            Ok((0, Some(char_array(&mut caller, &input, error)?)))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::PackageVersionCompatible.name(),
        |mut caller: Caller<'_, T>,
         current: GuestArray,
         desired: Option<GuestArray>,
         release: i32| {
            let version = units(&mut caller, &current)?;
            let desired = desired
                .as_ref()
                .map(|input| units(&mut caller, input))
                .transpose()?;
            match compare_versions(&version, desired.as_deref(), release) {
                Ok(Some(compatible)) => Ok((i32::from(compatible), None)),
                Ok(None) => Ok((2, None)),
                Err(error) => Ok((0, Some(char_array(&mut caller, &current, error)?))),
            }
        },
    )?;
    Ok(())
}

fn compare_versions(
    current: &[u16],
    desired: Option<&[u16]>,
    release: i32,
) -> std::result::Result<Option<bool>, Vec<u16>> {
    if current.is_empty() {
        return Err("Empty version string".encode_utf16().collect());
    }
    let current = version_components(current, release)?;
    let Some(desired) = desired else {
        return Ok(None);
    };
    let desired = version_components(desired, release)?;
    Ok(Some(current >= desired))
}

fn version_components(input: &[u16], release: i32) -> std::result::Result<Vec<i64>, Vec<u16>> {
    let mut components = Vec::new();
    for text in input.split(|&unit| unit == u16::from(b'.')) {
        let value =
            parse(text, 10, release, false).ok_or_else(|| invalid_input(text, 10, release))?;
        if value < 0 {
            let normalized: Vec<_> = value.to_string().encode_utf16().collect();
            return Err(invalid_input(&normalized, 10, release));
        }
        components.push(value);
    }
    components.truncate(
        components
            .iter()
            .rposition(|&value| value != 0)
            .map_or(0, |index| index + 1),
    );
    Ok(components)
}

fn parse(input: &[u16], radix: i32, release: i32, wide: bool) -> Option<i64> {
    let (digits, negative) = match input {
        [45, rest @ ..] => (rest, true),
        [43, rest @ ..] => (rest, false),
        _ => (input, false),
    };
    if digits.is_empty() {
        return None;
    }
    // Accumulate the negative magnitude so the minimum signed value fits.
    let value = digits.iter().try_fold(0i64, |value, &unit| {
        let digit = if unit <= 0x7f {
            char::from(unit as u8).to_digit(radix as u32)
        } else {
            digit_value(i32::from(unit), release, radix)
        }?;
        value
            .checked_mul(i64::from(radix))?
            .checked_sub(i64::from(digit))
    })?;
    let value = if negative {
        value
    } else {
        value.checked_neg()?
    };
    (wide || i32::try_from(value).is_ok()).then_some(value)
}

fn invalid_input(text: &[u16], radix: i32, release: i32) -> Vec<u16> {
    let mut message: Vec<_> = "For input string: \"".encode_utf16().collect();
    message.extend_from_slice(text);
    message.push(u16::from(b'"'));
    if radix != 10 && release >= 17 {
        message.extend(format!(" under radix {radix}").encode_utf16());
    }
    message
}
