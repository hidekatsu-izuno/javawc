//! String operations on UTF-16 units, including unpaired surrogates.
use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, Linker, Result};

use super::http::{GuestArray, char_array, units};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::StringOffset.name(),
        |mut caller: Caller<'_, T>, input: GuestArray, index: i32, count: i32| -> Result<i32> {
            Ok(offset(&units(&mut caller, &input)?, index, count).unwrap_or(-1))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::StringIndent.name(),
        |mut caller: Caller<'_, T>, input: GuestArray, n: i32, strip: i32| {
            let max_units = (super::super::heap::max_memory(&caller) / 2).min(i64::from(i32::MAX));
            indent(
                &units(&mut caller, &input)?,
                n,
                strip != 0,
                max_units as usize,
            )
            .map(|out| char_array(&mut caller, &input, out))
            .transpose()
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::StringEscapes.name(),
        |mut caller: Caller<'_, T>, input: GuestArray| {
            escapes(&units(&mut caller, &input)?)
                .map(|out| char_array(&mut caller, &input, out))
                .transpose()
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::StringLines.name(),
        |mut caller: Caller<'_, T>,
         input: GuestArray,
         array: GuestArray,
         string: wasmtime::Rooted<wasmtime::StructRef>| {
            let text = units(&mut caller, &input)?;
            let tokens = lines(&text).map(<[u16]>::to_vec).collect();
            super::command_line::strings(&mut caller, input, array, string, tokens)
        },
    )?;
    Ok(())
}

fn offset(input: &[u16], index: i32, count: i32) -> Option<i32> {
    let mut i = usize::try_from(index).ok()?;
    if i > input.len() {
        return None;
    }
    for _ in 0..count.unsigned_abs() {
        if count < 0 {
            i = i.checked_sub(1)?;
            if matches!(input[i], 0xdc00..=0xdfff)
                && i > 0
                && matches!(input[i - 1], 0xd800..=0xdbff)
            {
                i -= 1;
            }
        } else {
            let first = *input.get(i)?;
            i += 1;
            if matches!(first, 0xd800..=0xdbff) && matches!(input.get(i), Some(0xdc00..=0xdfff)) {
                i += 1;
            }
        }
    }
    i32::try_from(i).ok()
}

// Character.isWhitespace excludes non-breaking spaces and includes file separators.
fn whitespace(c: u16) -> bool {
    matches!(c,9..=13|28..=32|0x1680|0x2000..=0x2006|0x2008..=0x200a|0x2028|0x2029|0x205f|0x3000)
}

fn lines(mut input: &[u16]) -> impl Iterator<Item = &[u16]> {
    std::iter::from_fn(move || {
        if input.is_empty() {
            return None;
        }
        let end = input
            .iter()
            .position(|c| matches!(c, 10 | 13))
            .unwrap_or(input.len());
        let (line, rest) = input.split_at(end);
        input = match rest {
            [13, 10, tail @ ..] | [_, tail @ ..] => tail,
            [] => &[],
        };
        Some(line)
    })
}

fn leading(line: &[u16]) -> usize {
    line.iter().take_while(|&&c| whitespace(c)).count()
}

fn indent(input: &[u16], n: i32, strip: bool, max_units: usize) -> Option<Vec<u16>> {
    let terminated = matches!(input.last(), Some(10 | 13));
    let remove = if !strip {
        n.min(0).unsigned_abs() as usize
    } else if terminated {
        0
    } else {
        // A final blank line also limits incidental indentation.
        let mut min = usize::MAX;
        let mut last = 0;
        for line in lines(input) {
            last = leading(line);
            if last < line.len() {
                min = min.min(last);
            }
        }
        min.min(last)
    };
    let padding = n.max(0) as usize;
    let mut out = Vec::new();
    if padding > 0 {
        // Reject an oversized result before expanding even the first line.
        let total = lines(input).try_fold(0usize, |sum, line| {
            sum.checked_add(padding + line.len() + 1)
        })?;
        if total > max_units {
            return None;
        }
        out.try_reserve_exact(total).ok()?;
    }
    for line in lines(input) {
        let start = remove.min(leading(line));
        let mut end = line.len();
        if strip {
            while end > start && whitespace(line[end - 1]) {
                end -= 1;
            }
        }
        let size = out.len().checked_add(padding + end - start + 1)?;
        if size > max_units {
            return None;
        }
        out.try_reserve(size - out.len()).ok()?;
        out.resize(out.len() + padding, 32);
        out.extend_from_slice(&line[start..end]);
        out.push(10);
    }
    if strip && !terminated {
        out.pop();
    }
    Some(out)
}

fn escapes(input: &[u16]) -> Option<Vec<u16>> {
    let mut it = input.iter().copied().peekable();
    let mut out = Vec::with_capacity(input.len());
    while let Some(c) = it.next() {
        if c != 92 {
            out.push(c);
            continue;
        }
        let escaped = u8::try_from(it.next()?).ok()?;
        out.push(match escaped {
            b'b' => 8,
            b't' => 9,
            b'n' => 10,
            b'f' => 12,
            b'r' => 13,
            b's' => 32,
            34 | 39 | 92 => u16::from(escaped),
            10 => continue,
            13 => {
                it.next_if_eq(&10);
                continue;
            }
            b'0'..=b'7' => {
                let mut value = u16::from(escaped - b'0');
                for _ in 0..if value <= 3 { 2 } else { 1 } {
                    let Some(digit) = it.next_if(|d| (48..=55).contains(d)) else {
                        break;
                    };
                    value = value * 8 + digit - 48;
                }
                value
            }
            _ => return None,
        });
    }
    Some(out)
}
