//! Java floating-point strings, with direct rounding to the requested format.

use javawc::{
    java::floating::parse,
    wasm::archive_runtime::{Import, MODULE},
};
use wasmtime::{Caller, Linker, Result};

use super::http::{GuestArray, char_array, units};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ParseFloating.name(),
        |mut caller: Caller<'_, T>, input: GuestArray, wide: i32, release: i32| {
            let text = units(&mut caller, &input)?;
            let start = text
                .iter()
                .position(|&unit| unit > 32)
                .unwrap_or(text.len());
            let end = text
                .iter()
                .rposition(|&unit| unit > 32)
                .map_or(start, |index| index + 1);
            let trimmed = &text[start..end];
            let parsed = String::from_utf16(trimmed)
                .ok()
                .and_then(|text| parse(&text, wide != 0));
            if let Some(bits) = parsed {
                return Ok((bits as i64, None));
            }
            let message = error_message(&text, trimmed, release);
            Ok((0, Some(char_array(&mut caller, &input, message)?)))
        },
    )?;
    Ok(())
}

fn error_message(original: &[u16], trimmed: &[u16], release: i32) -> Vec<u16> {
    if trimmed.is_empty() {
        return "empty String".encode_utf16().collect();
    }
    let magnitude = match trimmed {
        [43 | 45, rest @ ..] => rest,
        _ => trimmed,
    };
    let (significand, radix) = match magnitude {
        [48, 88 | 120, rest @ ..] => (rest, 16),
        _ => (magnitude, 10),
    };
    if (radix == 10 || release >= 25)
        && significand
            .iter()
            .map_while(|&unit| char::from_u32(u32::from(unit)))
            .take_while(|&ch| ch == '.' || ch.is_digit(radix))
            .filter(|&ch| ch == '.')
            .nth(1)
            .is_some()
    {
        return "multiple points".encode_utf16().collect();
    }
    let mut message: Vec<_> = "For input string: \"".encode_utf16().collect();
    if release < 25 {
        message.extend_from_slice(trimmed);
    } else if original.len() > 1_000 {
        message.extend_from_slice(&original[..497]);
        message.extend(" ... ".encode_utf16());
        message.extend_from_slice(&original[original.len() - 498..]);
    } else {
        message.extend_from_slice(original);
    }
    message.push(u16::from(b'"'));
    message
}
