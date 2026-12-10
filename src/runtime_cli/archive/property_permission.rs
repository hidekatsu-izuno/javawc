//! Parse the action tokens of java.util.PropertyPermission.

use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, Linker, Result};

use super::http::{GuestArray, units};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::PropertyPermissionActions.name(),
        |mut caller: Caller<'_, T>, value: GuestArray| {
            let value = units(&mut caller, &value)?;
            Ok(action_mask(&value, &[(b"read", 1), (b"write", 2)], true))
        },
    )?;
    Ok(())
}

pub(super) fn action_mask(mut value: &[u16], tokens: &[(&[u8], i32)], leading_comma: bool) -> i32 {
    let mut mask = 0;
    while !value.is_empty() {
        value = trim_end(value);
        let Some((token, bit)) = tokens.iter().find(|(token, _)| ends_with(value, token)) else {
            return -1;
        };
        mask |= bit;
        value = &value[..value.len() - token.len()];
        value = trim_end(value);
        if !value.is_empty() {
            let Some(prefix) = value.strip_suffix(&[u16::from(b',')]) else {
                return -1;
            };
            if prefix.is_empty() && !leading_comma {
                return -1;
            }
            value = prefix;
        }
    }
    mask
}

fn ends_with(value: &[u16], token: &[u8]) -> bool {
    value.len() >= token.len()
        && value[value.len() - token.len()..]
            .iter()
            .zip(token)
            .all(|(&unit, &ascii)| (unit | 0x20) == u16::from(ascii))
}

fn trim_end(value: &[u16]) -> &[u16] {
    let end = value
        .iter()
        .rposition(|&unit| !matches!(unit, 9 | 10 | 12 | 13 | 32))
        .map_or(0, |index| index + 1);
    &value[..end]
}
