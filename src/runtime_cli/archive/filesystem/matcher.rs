use javawc::wasm::archive_runtime::{self as abi, Import, filesystem::matcher as status};
use wasmtime::{Caller, ExternRef, Linker, Result, Rooted, error::Context};

use super::{GuestArray, char_array, units};
use crate::runtime_cli::archive::regex::CompleteMatch;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::NioSchemeLowercase.name(),
        |mut caller: Caller<'_, T>, input: GuestArray| {
            let text = units(&mut caller, &input)?;
            if text
                .iter()
                .all(|&ch| !(u16::from(b'A')..=u16::from(b'Z')).contains(&ch))
            {
                return Ok(input);
            }
            let lowercase = text.into_iter().map(|ch| {
                if (u16::from(b'A')..=u16::from(b'Z')).contains(&ch) {
                    ch + 32
                } else {
                    ch
                }
            });
            char_array(&mut caller, &input, lowercase)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::NioMatcherCreate.name(),
        |mut caller: Caller<'_, T>, input: GuestArray, release: i32| {
            let input_units = units(&mut caller, &input)?;
            let Some(separator) = input_units
                .iter()
                .position(|&unit| unit == u16::from(b':'))
                .filter(|&index| index > 0)
            else {
                return Ok((status::MISSING_SYNTAX, None, None, None, -1));
            };
            let syntax = String::from_utf16_lossy(&input_units[..separator]);
            let pattern = &input_units[separator + 1..];
            let is_syntax =
                |name: &str| syntax == name || release >= 11 && syntax.eq_ignore_ascii_case(name);
            let result = if is_syntax("glob") {
                glob(&String::from_utf16_lossy(pattern))
                    .and_then(|regex| compile(&regex.encode_utf16().collect::<Vec<_>>(), release))
            } else if is_syntax("regex") {
                compile(pattern, release)
            } else {
                let reason = array(
                    &mut caller,
                    &input,
                    &format!("Syntax '{syntax}' not recognized"),
                )?;
                return Ok((status::UNKNOWN_SYNTAX, None, Some(reason), None, -1));
            };
            match result {
                Ok(regex) => {
                    let regex = ExternRef::new(&mut caller, regex)?;
                    Ok((status::OK, Some(regex), None, None, -1))
                }
                Err((reason, index)) => {
                    let reason = array(&mut caller, &input, &reason)?;
                    let pattern = char_array(&mut caller, &input, pattern.iter().copied())?;
                    Ok((
                        status::INVALID_PATTERN,
                        None,
                        Some(reason),
                        Some(pattern),
                        index,
                    ))
                }
            }
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::NioMatcherMatches.name(),
        |mut caller: Caller<'_, T>, regex: Rooted<ExternRef>, path: GuestArray| -> Result<i32> {
            let path = units(&mut caller, &path)?;
            let regex = regex
                .data(&caller)?
                .and_then(|data| data.downcast_ref::<CompleteMatch>())
                .context("invalid path matcher")?;
            Ok(i32::from(regex.matches(&path)))
        },
    )?;
    Ok(())
}

fn array<T>(caller: &mut Caller<'_, T>, template: &GuestArray, text: &str) -> Result<GuestArray> {
    char_array(caller, template, text.encode_utf16())
}

type PatternError = (String, i32);

fn compile(pattern: &[u16], release: i32) -> Result<CompleteMatch, PatternError> {
    CompleteMatch::new(pattern, 0, release).map_err(|(reason, index)| (reason.to_owned(), index))
}

fn glob(pattern: &str) -> Result<String, PatternError> {
    let mut regex = String::new();
    let mut chars = pattern.char_indices().peekable();
    let mut group = false;
    while let Some((offset, ch)) = chars.next() {
        match ch {
            '\\' => {
                let (_, escaped) = chars
                    .next()
                    .ok_or_else(|| error(pattern, "No character to escape", offset))?;
                regex.push_str(&regex::escape(&escaped.to_string()));
            }
            '*' if chars.next_if(|&(_, next)| next == '*').is_some() => regex.push_str(".*"),
            '*' => regex.push_str("[^/]*"),
            '?' => regex.push_str("[^/]"),
            '[' => {
                regex.push_str("[[^/]&&[");
                if chars.next_if(|&(_, next)| next == '!').is_some() {
                    regex.push('^');
                }
                let mut range_start = None;
                if chars.next_if(|&(_, next)| next == '-').is_some() {
                    regex.push_str(r"\-");
                }
                loop {
                    let (index, next) = chars.next().ok_or_else(|| {
                        error(pattern, "Missing ']", pattern.len().saturating_sub(1))
                    })?;
                    match next {
                        ']' => break,
                        '/' => {
                            return Err(error(
                                pattern,
                                "Explicit 'name separator' in class",
                                index,
                            ));
                        }
                        '-' => {
                            let Some(start) = range_start.take() else {
                                return Err(error(pattern, "Invalid range", index));
                            };
                            match chars.next() {
                                Some((_, ']')) => {
                                    regex.push_str(r"\-");
                                    break;
                                }
                                Some((_, end)) if end >= start && end != '/' => {
                                    regex.push('-');
                                    regex.push_str(&regex::escape(&end.to_string()));
                                }
                                _ => {
                                    return Err(error(
                                        pattern,
                                        "Invalid range",
                                        index.saturating_sub(1),
                                    ));
                                }
                            }
                        }
                        literal => {
                            regex.push_str(&regex::escape(&literal.to_string()));
                            range_start = Some(literal);
                        }
                    }
                }
                regex.push_str("]]");
            }
            '{' if group => return Err(error(pattern, "Cannot nest groups", offset)),
            '{' => {
                group = true;
                regex.push_str("(?:");
            }
            '}' if group => {
                group = false;
                regex.push(')');
            }
            ',' if group => regex.push('|'),
            literal => regex.push_str(&regex::escape(&literal.to_string())),
        }
    }
    if group {
        return Err(error(
            pattern,
            "Missing '}",
            pattern.len().saturating_sub(1),
        ));
    }
    Ok(regex)
}

fn error(pattern: &str, description: &str, mut offset: usize) -> PatternError {
    while !pattern.is_char_boundary(offset) {
        offset -= 1;
    }
    (
        description.into(),
        pattern[..offset].encode_utf16().count() as i32,
    )
}
