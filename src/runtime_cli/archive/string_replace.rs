use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, Linker, Result};

use super::http::{GuestArray, char_array, units};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ReplaceSequence.name(),
        |mut caller: Caller<'_, T>,
         input: GuestArray,
         target: GuestArray,
         replacement: GuestArray,
         release: i32|
         -> Result<(Option<GuestArray>, i32)> {
            let source = units(&mut caller, &input)?;
            let needle = units(&mut caller, &target)?;
            let replacement = units(&mut caller, &replacement)?;
            match replace(&source, &needle, &replacement, release == 8) {
                Ok(Some(result)) => Ok((Some(char_array(&mut caller, &input, result)?), 0)),
                Ok(None) => Ok((None, 0)),
                Err(()) => Ok((None, 1)),
            }
        },
    )?;
    Ok(())
}

fn replace(
    source: &[u16],
    target: &[u16],
    replacement: &[u16],
    legacy: bool,
) -> Result<Option<Vec<u16>>, ()> {
    if target.len() > source.len() || (!legacy && target.len() == 1 && target == replacement) {
        return Ok(None);
    }
    let mut prefix = Vec::new();
    prefix.try_reserve_exact(target.len()).map_err(|_| ())?;
    prefix.resize(target.len(), 0);
    let mut length = 0;
    for index in 1..target.len() {
        while length != 0 && target[index] != target[length] {
            length = prefix[length - 1];
        }
        length += usize::from(target[index] == target[length]);
        prefix[index] = length;
    }
    let mut matches = 0;
    scan(source, target, &prefix, legacy, |_| matches += 1);
    if matches == 0 {
        return Ok(None);
    }
    let retained = source.len() - matches * target.len();
    let size = matches
        .checked_mul(replacement.len())
        .and_then(|size| retained.checked_add(size))
        .filter(|&size| i32::try_from(size).is_ok())
        .ok_or(())?;
    let mut result = Vec::new();
    result.try_reserve_exact(size).map_err(|_| ())?;
    let mut position = 0;
    scan(source, target, &prefix, legacy, |start| {
        result.extend_from_slice(&source[position..start]);
        result.extend_from_slice(replacement);
        position = start + target.len();
    });
    result.extend_from_slice(&source[position..]);
    Ok(Some(result))
}

fn scan(
    source: &[u16],
    target: &[u16],
    prefix: &[usize],
    legacy: bool,
    mut matched: impl FnMut(usize),
) {
    if target.is_empty() {
        (0..=source.len()).for_each(matched);
        return;
    }
    let mut length = 0;
    for (index, &unit) in source.iter().enumerate() {
        while length != 0 && unit != target[length] {
            length = prefix[length - 1];
        }
        length += usize::from(unit == target[length]);
        if length == target.len() {
            let end = index + 1;
            let start = end - length;
            if !legacy || !(inside_pair(source, start) || inside_pair(source, end)) {
                matched(start);
                length = 0;
            } else {
                length = prefix[length - 1];
            }
        }
    }
}

fn inside_pair(source: &[u16], index: usize) -> bool {
    index != 0
        && index != source.len()
        && (0xd800..=0xdbff).contains(&source[index - 1])
        && (0xdc00..=0xdfff).contains(&source[index])
}
