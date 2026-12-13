use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, Linker, Result};

use super::http::{GuestArray, char_array_from_slice, units};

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
            match replace(source, &needle, &replacement, release == 8) {
                Ok(Some(result)) => Ok((
                    Some(char_array_from_slice(&mut caller, &input, &result)?),
                    0,
                )),
                Ok(None) => Ok((None, 0)),
                Err(()) => Ok((None, 1)),
            }
        },
    )?;
    Ok(())
}

fn replace(
    source: Vec<u16>,
    target: &[u16],
    replacement: &[u16],
    legacy: bool,
) -> Result<Option<Vec<u16>>, ()> {
    if target.len() > source.len() || (!legacy && target.len() == 1 && target == replacement) {
        return Ok(None);
    }
    // Keep exact sizing for large expansions and KMP for longer patterns.
    if replacement.len() <= 16 && (replacement.len() <= target.len() || source.len() <= 65_536) {
        match target {
            [a] => return replace_short(source, [*a], replacement, legacy),
            [a, b] => return replace_short(source, [*a, *b], replacement, legacy),
            [a, b, c] => return replace_short(source, [*a, *b, *c], replacement, legacy),
            [a, b, c, d] => return replace_short(source, [*a, *b, *c, *d], replacement, legacy),
            _ => {}
        }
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
    scan(&source, target, &prefix, legacy, |_| matches += 1);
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
    scan(&source, target, &prefix, legacy, |start| {
        result.extend_from_slice(&source[position..start]);
        result.extend_from_slice(replacement);
        position = start + target.len();
    });
    result.extend_from_slice(&source[position..]);
    Ok(Some(result))
}

fn replace_short<const N: usize>(
    mut source: Vec<u16>,
    target: [u16; N],
    replacement: &[u16],
    legacy: bool,
) -> Result<Option<Vec<u16>>, ()> {
    let mut result = Vec::new();
    let mut written = 0;
    let mut copied = 0;
    let mut start = 0;
    while start <= source.len() - N {
        let end = start + N;
        if source[start..end] != target
            // The previous match ended on a valid boundary. Its replacement
            // may have changed the preceding unit of an adjacent match.
            || (legacy && ((start != copied && inside_pair(&source, start)) || inside_pair(&source, end)))
        {
            start += 1;
            continue;
        }
        if replacement.len() <= N {
            // This is a private host copy. The write cursor never reaches
            // past the matched range, so the unscanned suffix is intact.
            if written != copied && copied != start {
                source.copy_within(copied..start, written);
            }
            written += start - copied;
            source[written..written + replacement.len()].copy_from_slice(replacement);
            written += replacement.len();
        } else {
            if copied == 0 {
                result
                    .try_reserve_exact(source.len() + source.len() / 8)
                    .map_err(|_| ())?;
            }
            result
                .try_reserve(start - copied + replacement.len())
                .map_err(|_| ())?;
            result.extend_from_slice(&source[copied..start]);
            result.extend_from_slice(replacement);
        }
        copied = end;
        start = end;
    }
    if copied == 0 {
        return Ok(None);
    }
    if replacement.len() <= N {
        if written != copied {
            source.copy_within(copied.., written);
            source.truncate(written + source.len() - copied);
        }
        return Ok(Some(source));
    }
    let tail = &source[copied..];
    result.try_reserve(tail.len()).map_err(|_| ())?;
    result.extend_from_slice(tail);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_replacements_reuse_the_private_copy() {
        for (target, replacement, expected) in [
            ("aba", "x", "xxab"),
            ("aba", "", "ab"),
            ("ab", "12", "12a12a12"),
        ] {
            let source: Vec<_> = "abaabaab".encode_utf16().collect();
            let ptr = source.as_ptr();
            let actual = replace(
                source,
                &target.encode_utf16().collect::<Vec<_>>(),
                &replacement.encode_utf16().collect::<Vec<_>>(),
                false,
            )
            .unwrap()
            .unwrap();
            assert_eq!(actual.as_ptr(), ptr);
            assert_eq!(actual, expected.encode_utf16().collect::<Vec<_>>());
        }
        // An inserted high surrogate must not hide the next low surrogate.
        assert_eq!(
            replace(vec![0xdc00; 2], &[0xdc00], &[0xd800], true).unwrap(),
            Some(vec![0xd800; 2])
        );
    }
}
