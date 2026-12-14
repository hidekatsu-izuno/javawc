//! Lazy captures for Scanner's validated numeric tokens. The public group
//! numbers include inactive locale alternatives. Repeated digit groups expose
//! the last iteration, including captures left by an earlier alternative.
use super::*;
use std::sync::Arc;

pub(super) fn snapshot<T: 'static>(
    mut caller: Caller<'_, T>,
    input: Handle,
    start: i32,
    end: i32,
    descriptor: i32,
    release: i32,
) -> Result<(Handle, Handle)> {
    let source = input
        .data(&caller)?
        .and_then(|v| v.downcast_ref::<Vec<u16>>())
        .context("invalid scanner source")?;
    let text = source
        .get(start as usize..end as usize)
        .context("invalid scanner bounds")?;
    let kind = descriptor & 255;
    let count = match kind {
        abi::SCANNER_INTEGER => 35,
        abi::SCANNER_DECIMAL => 124,
        abi::SCANNER_FLOAT => 132,
        _ => return Err(wasmtime::format_err!("invalid scanner number kind")),
    };
    let mut state = Matcher::new(source.len());
    state.first = start;
    state.last = end as usize;
    state.groups.resize(2 * (count + 1), -1);
    fill(text, kind, (descriptor >> 8) as u16, |group, lo, hi| {
        state.groups[2 * group] = start + lo as i32;
        state.groups[2 * group + 1] = start + hi as i32;
    })?;
    // ImmutableMatchResult only consults the pattern for group count and
    // names. It cannot run a new search or expose a Pattern.
    let mut metadata = Program::compile(&[], 0, release)
        .map_err(|_| wasmtime::format_err!("invalid scanner release"))?;
    metadata.groups = count;
    Ok((
        ExternRef::new(&mut caller, Arc::new(metadata))?,
        ExternRef::new(&mut caller, state)?,
    ))
}

fn fill(
    text: &[u16],
    kind: i32,
    decimal: u16,
    mut set: impl FnMut(usize, usize, usize),
) -> Result<()> {
    use crate::runtime_cli::archive::big_integer::digit;
    let n = text.len();
    let sign = matches!(text.first(), Some(43 | 45)) as usize;
    ensure!(n > sign, "empty numeric match");
    let body = &text[sign..];
    set(0, 0, n);
    if kind == abi::SCANNER_FLOAT {
        if matches!(body.first(), Some(73 | 78)) {
            set(126, 0, n);
            set(127, 0, n);
            set(128, sign, n);
            return Ok(());
        }
        if matches!(body.get(1), Some(88 | 120)) {
            let p = text
                .iter()
                .position(|ch| matches!(ch, 80 | 112))
                .context("missing hexadecimal exponent")?;
            for i in [6, 7, 22, 23] {
                set(i, sign, sign + 1);
            }
            let alt = match text[0] {
                45 => 88,
                43 => 0,
                _ => 47,
            };
            if alt != 0 {
                for i in [alt, alt + 1, alt + 16, alt + 17] {
                    set(i, sign, sign + 1);
                }
            }
            set(125, p, n);
            return Ok(());
        }
    }
    set(1, 0, n);
    set(2, 0, n);
    let integer = kind == abi::SCANNER_INTEGER;
    let mut end = n;
    if !integer && let Some(i) = text.iter().position(|ch| matches!(ch, 69 | 101)) {
        set(40, i, n);
        set(41, n - 1, n);
        set(42, n - 1, n);
        end = i;
    }
    set(3, sign, end);
    let whole = if integer {
        end
    } else {
        text[..end]
            .iter()
            .position(|&ch| ch == decimal)
            .unwrap_or(end)
    };
    let point = whole < end;
    if point && whole + 1 < end {
        let last = if whole == sign { 38 } else { 36 };
        set(last, end - 1, end);
        set(last + 1, end - 1, end);
    }
    if whole == sign {
        return Ok(());
    }
    let first = text[sign..whole]
        .iter()
        .position(|&ch| digit(ch, 36).is_none())
        .map_or(whole, |i| i + sign);
    ensure!(first > sign, "invalid numeric prefix");
    let grouped = first != whole;
    ensure!(
        !grouped || (first - sign <= 3 && whole - first >= 4),
        "invalid grouped number"
    );
    // Integer digits have one capture. Decimal digits have two nested
    // captures. A decimal point selects the second whole-number branch.
    let width = if integer { 1 } else { 2 };
    let base = if point { 20 } else { 4 };
    set(base, sign, whole);
    if !grouped {
        set(base + 1, sign, whole);
    }
    for j in 0..width {
        set(6 + j, first - 1, first);
        set(base + 2 + j, first - 1, first);
    }
    if grouped {
        let group = base + 2 + width;
        set(group, sign, whole);
        for i in 1..first - sign {
            for j in 0..width {
                set(group + 1 + (i - 1) * width + j, sign + i, sign + i + 1);
            }
        }
        let triplet = group + 1 + 2 * width;
        set(triplet, whole - 4, whole);
        for i in 0..3 {
            for j in 0..width {
                let index = triplet + 1 + i * width + j;
                set(index, whole - 3 + i, whole - 2 + i);
                if point {
                    set(index - 16, whole - 3 + i, whole - 2 + i);
                }
            }
        }
    }
    Ok(())
}
