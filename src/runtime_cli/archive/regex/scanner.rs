//! Find Java Scanner lines and tokens in a finite UTF-16 input.

use javawc::wasm::archive_runtime::{Import, MODULE, regex as abi};
use wasmtime::{Caller, ExternRef, Linker, Result, ensure, error::Context};

use super::{GuestArray, Handle, Matcher, Program, program, units};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ScannerSource.name(),
        |mut caller: Caller<'_, T>, input: GuestArray| {
            let text = units(&mut caller, &input)?;
            ExternRef::new(&mut caller, text)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ScannerScan.name(),
        |caller: Caller<'_, T>,
         input: Handle,
         delimiter: Option<Handle>,
         position: i32,
         legacy: i32| {
            let text = input
                .data(&caller)?
                .and_then(|input| input.downcast_ref::<Vec<u16>>())
                .context("invalid scanner source")?;
            let position = usize::try_from(position)?;
            ensure!(position <= text.len(), "invalid scanner position");
            let (start, end, after) = if let Some(delimiter) = delimiter {
                let delimiter = program(&caller, &delimiter)?;
                token(&delimiter, text, position)
            } else {
                line(text, position)
            };
            if legacy != 0 && end.is_some_and(|end| splits_surrogate(text, start, end)) {
                return Ok((start as i32, -2, start as i32));
            }
            Ok((start as i32, end.map_or(-1, |end| end as i32), after as i32))
        },
    )?;
    Ok(())
}

fn splits_surrogate(text: &[u16], start: usize, end: usize) -> bool {
    end > start
        && end < text.len()
        && matches!(
            (text[end - 1], text[end]),
            (0xd800..=0xdbff, 0xdc00..=0xdfff)
        )
}

fn line(text: &[u16], start: usize) -> (usize, Option<usize>, usize) {
    if start == text.len() {
        return (start, None, start);
    }
    let separator = text[start..]
        .iter()
        .position(|&unit| matches!(unit, 0x0a | 0x0d | 0x85 | 0x2028 | 0x2029))
        .map(|offset| start + offset);
    let Some(end) = separator else {
        return (start, Some(text.len()), text.len());
    };
    let width = if text[end..].starts_with(&[0x0d, 0x0a]) {
        2
    } else {
        1
    };
    (start, Some(end), end + width)
}

fn token(delimiter: &Program, text: &[u16], mut start: usize) -> (usize, Option<usize>, usize) {
    let mut matcher = Matcher::new(text.len());
    matcher.anchoring = false;
    matcher.transparent = true;
    matcher.from = start;
    if matcher.search(delimiter, text, abi::LOOKING_AT, 0) == 1 {
        start = matcher.last;
    }
    if start == text.len() {
        return (start, None, start);
    }
    matcher.reset(text.len());
    matcher.from = start;
    let mut found = matcher.search(delimiter, text, abi::FIND, 0) == 1;
    if found && matcher.last == start {
        // An empty separator at the current cursor does not make an empty token.
        found = matcher.search(delimiter, text, abi::FIND, 0) == 1;
    }
    let end = if found {
        matcher.first as usize
    } else {
        text.len()
    };
    (start, Some(end), end)
}
