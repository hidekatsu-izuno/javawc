//! Parse fixed-width lowercase hexadecimal identifiers without copying an
//! unbounded header into host memory. The guest retains the original String.
use crate::runtime_cli::archive::http::{GuestArray, char_array, string};
use javawc::wasm::archive_runtime::trace_state as state;
use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, Linker, Result};

fn digit(unit: u16) -> Option<u8> {
    match u8::try_from(unit).ok()? {
        b @ b'0'..=b'9' => Some(b - b'0'),
        b @ b'a'..=b'f' => Some(b - b'a' + 10),
        _ => None,
    }
}

fn id(units: &[u16]) -> bool {
    units.iter().any(|&u| u != 48) && units.iter().all(|&u| digit(u).is_some())
}

fn flags(text: &[u16]) -> Option<u8> {
    let byte = |i| Some(digit(text[i])? * 16 + digit(text[i + 1])?);
    let version = byte(0)?;
    if version == 255 || (text.len() > 55 && (version == 0 || text[55] != 45)) {
        return None;
    }
    if [2, 35, 52].iter().any(|&i| text[i] != 45) || !id(&text[3..35]) || !id(&text[36..52]) {
        return None;
    }
    byte(53)
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::TraceHeader.name(),
        |mut caller: Caller<'_, T>, input: GuestArray, width: i32| -> Result<i32> {
            let n = input.len(&caller)? as usize;
            let mut buf = [0; 56];
            match width {
                16 | 32 if n == width as usize => {
                    input.copy_i16_range_to_slice(&mut caller, 0, &mut buf[..n])?;
                    Ok(i32::from(id(&buf[..n])))
                }
                0 if n >= 55 => {
                    let text = &mut buf[..n.min(56)];
                    input.copy_i16_range_to_slice(&mut caller, 0, text)?;
                    Ok(flags(text).map_or(-1, i32::from))
                }
                0 => Ok(-1),
                _ => Ok(0),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::TraceState.name(),
        |mut caller: Caller<'_, T>,
         input: Option<GuestArray>,
         key: Option<GuestArray>,
         value: Option<GuestArray>,
         op: i32|
         -> Result<(Option<GuestArray>, i32)> {
            let Some(template) = input.as_ref().or(key.as_ref()) else {
                return Ok((None, 0));
            };
            let mut read = |array: &Option<GuestArray>, limit| -> Result<String> {
                match array {
                    Some(a) if a.len(&caller)? <= limit => string(&mut caller, a),
                    _ => Ok(String::new()),
                }
            };
            // 32 members of at most 256 + 1 + 256 characters, plus separators.
            let header = read(&input, 32768)?;
            let key = read(&key, 256)?;
            let value = read(&value, 256)?;
            let mut entries = members(&header).unwrap_or_default();
            if op == state::GET {
                return match entries.iter().find(|(k, _)| *k == key) {
                    Some((_, value)) => Ok((
                        Some(char_array(&mut caller, template, value.encode_utf16())?),
                        1,
                    )),
                    None => Ok((None, 0)),
                };
            }
            if op == state::REMOVE {
                entries.retain(|(k, _)| *k != key);
            } else if op == state::PUT
                && entries.len() < 32
                && valid_key(&key)
                && valid_value(&value)
            {
                entries.retain(|(k, _)| *k != key);
                entries.insert(0, (&key, &value));
            }
            if entries.is_empty() {
                return Ok((None, 0));
            }
            let mut text = String::new();
            for (k, v) in &entries {
                if !text.is_empty() {
                    text.push(',');
                }
                text.push_str(k);
                text.push('=');
                text.push_str(v);
            }
            Ok((
                Some(char_array(&mut caller, template, text.encode_utf16())?),
                entries.len() as i32,
            ))
        },
    )?;
    Ok(())
}

fn valid_key(key: &str) -> bool {
    let legal = |b: u8| {
        b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'*' | b'/')
    };
    let Some(first) = key.as_bytes().first() else {
        return false;
    };
    match key.split_once('@') {
        Some((tenant, system)) => {
            (first.is_ascii_lowercase() || first.is_ascii_digit())
                && tenant.len() <= 241
                && (1..=14).contains(&system.len())
                && tenant.bytes().all(legal)
                && system.bytes().all(legal)
        }
        None => first.is_ascii_lowercase() && key.len() <= 256 && key.bytes().all(legal),
    }
}

fn valid_value(value: &str) -> bool {
    (1..=256).contains(&value.len())
        && !value.ends_with(' ')
        && value
            .bytes()
            .all(|b| matches!(b, 32..=126) && !matches!(b, b',' | b'='))
}

fn members(header: &str) -> Option<Vec<(&str, &str)>> {
    let mut out = Vec::new();
    for item in header.split(',') {
        let item = item.trim_matches([' ', '\t']);
        if item.is_empty() {
            continue;
        }
        let (key, value) = item.split_once('=')?;
        if out.len() == 32
            || !valid_key(key)
            || !valid_value(value)
            || out.iter().any(|&(k, _)| k == key)
        {
            return None;
        }
        out.push((key, value));
    }
    Some(out)
}
