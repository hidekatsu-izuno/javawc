//! RFC 4647 matching for Locale.filter, filterTags, lookup and lookupTag.
use super::*;
use std::collections::HashSet;

// FilteringMode ordinals, followed by the distinct lookup operation.
const AUTO: i32 = 0;
const EXTENDED: i32 = 1;
const MAP: i32 = 3;
const REJECT: i32 = 4;
const LOOKUP: i32 = 5;

struct Range {
    name: String,
    zero: bool,
}

fn matches_filter(range: &str, tag: &str, extended: bool) -> bool {
    if range == "*" {
        return true;
    }
    if !extended {
        return tag
            .strip_prefix(range)
            .is_some_and(|tail| tail.is_empty() || tail.starts_with('-'));
    }
    let mut parts = range.split('-');
    let mut tags = tag.trim_end_matches('-').split('-').peekable();
    let first = parts.next().unwrap();
    if tags.next() != Some(first) && first != "*" {
        return false;
    }
    for part in parts {
        if tags.peek().is_none() {
            return false;
        }
        if part == "*" {
            continue;
        }
        loop {
            let Some(next) = tags.next() else {
                return false;
            };
            if next == part {
                break;
            }
            // A singleton introduces an extension that may not be skipped.
            if next.len() == 1 && next != "*" {
                return false;
            }
        }
    }
    true
}

fn fallbacks(range: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(range), |name| {
        let (prefix, _) = name.rsplit_once('-')?;
        if let Some((base, key)) = prefix.rsplit_once('-') {
            if key.len() == 1 && key != "*" {
                return Some(base);
            }
        }
        Some(prefix)
    })
}

fn exact(pattern: &str, tag: &str) -> bool {
    let mut parts = tag.split('-');
    for part in pattern.split('-') {
        let Some(value) = parts.next() else {
            return false;
        };
        if part == "*" {
            if !value.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return false;
            }
        } else if part != value {
            return false;
        }
    }
    parts.next().is_none()
}

fn select(
    mut ranges: Vec<Range>,
    tags: &[String],
    mode: i32,
    release: i32,
) -> std::result::Result<(Vec<usize>, bool), String> {
    if tags.is_empty() || ranges.is_empty() {
        return Ok((Vec::new(), false));
    }
    let is_extended = |r: &Range| r.name.starts_with("*-") || r.name.contains("-*");
    let extended = mode == EXTENDED || mode == AUTO && ranges.iter().any(is_extended);
    if mode != LOOKUP && !extended {
        if mode == REJECT
            && let Some(bad) = ranges.iter().find(|r| is_extended(r))
        {
            return Err(format!(
                "An extended range \"{}\" found in REJECT_EXTENDED_RANGES mode.",
                bad.name
            ));
        }
        if mode == MAP {
            for range in ranges.iter_mut().filter(|r| is_extended(r)) {
                range.name = if range.name.starts_with('*') {
                    "*".into()
                } else {
                    range.name.replace("-*", "")
                };
            }
        } else {
            ranges.retain(|r| !is_extended(r));
        }
    }
    let split = ranges
        .iter()
        .position(|r| release > 8 && r.zero)
        .unwrap_or(ranges.len());
    let (positive, excluded) = ranges.split_at(split);
    if mode == LOOKUP {
        for range in positive.iter().filter(|r| r.name != "*") {
            for pattern in fallbacks(&range.name) {
                if let Some(index) = tags.iter().position(|tag| {
                    exact(pattern, tag)
                        && !excluded
                            .iter()
                            .any(|r| r.name != "*" && fallbacks(&r.name).any(|p| exact(p, tag)))
                }) {
                    return Ok((vec![index], release == 8));
                }
            }
        }
        return Ok((Vec::new(), false));
    }
    // Prior to JDK 21, '*' restarted selection in the input collection's order.
    let wildcard = release <= 17 && positive.iter().any(|r| r.name == "*");
    if wildcard && release == 8 {
        return Ok(((0..tags.len()).collect(), false));
    }
    let mut selected = Vec::new();
    let mut seen = HashSet::new();
    for range in positive {
        if wildcard && range.name != "*" {
            continue;
        }
        for (index, tag) in tags.iter().enumerate() {
            if matches_filter(&range.name, tag, extended)
                && seen.insert(tag)
                && !excluded
                    .iter()
                    .any(|r| matches_filter(&r.name, tag, extended))
            {
                selected.push(index);
            }
        }
        if range.name == "*" {
            break;
        }
    }
    Ok((selected, release == 8))
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::LocaleMatch.name(),
        move |mut caller: Caller<'_, T>,
              priorities: Array,
              candidates: Array,
              mode: i32,
              release: i32,
              locale: Option<Object>,
              string: Object,
              chars: Array,
              output: Array|
              -> Result<(Array, Option<Array>)> {
            let mut ranges = Vec::new();
            for i in 0..priorities.len(&caller)? {
                let entry = priorities
                    .get(&mut caller, i)?
                    .unwrap_anyref()
                    .context("missing range")?
                    .rooted_struct(&mut caller)?
                    .context("invalid range")?;
                let field = entry.payload_field(&mut caller, 0)?;
                let name = String::from_utf16_lossy(&read_string(&mut caller, field)?);
                let Val::F64(bits) = entry.payload_field(&mut caller, 1)? else {
                    wasmtime::bail!("invalid language range weight")
                };
                ranges.push(Range {
                    name,
                    zero: f64::from_bits(bits) == 0.0,
                });
            }
            let mut originals = Vec::new();
            for i in 0..candidates.len(&caller)? {
                let value = candidates.get(&mut caller, i)?;
                originals.push(if locale.is_some() {
                    let entry = value
                        .unwrap_anyref()
                        .context("missing locale")?
                        .rooted_struct(&mut caller)?
                        .context("invalid locale")?;
                    language_tag::render(read_locale(&mut caller, &entry)?)
                } else {
                    String::from_utf16_lossy(&read_string(&mut caller, value)?)
                });
            }
            let tags: Vec<_> = originals.iter().map(|tag| tag.to_lowercase()).collect();
            let (indices, lower) = match select(ranges, &tags, mode, release) {
                Ok(found) => found,
                Err(message) => {
                    return Ok((
                        output,
                        Some(char_array(&mut caller, &chars, message.encode_utf16())?),
                    ));
                }
            };
            let selected = if lower { &tags } else { &originals };
            let result = if let Some(layout) = locale {
                let old = old_language_codes(runtime(caller.data_mut()), release);
                allocate_locales(
                    caller,
                    layout,
                    string,
                    chars,
                    output,
                    indices
                        .into_iter()
                        .map(|i| Ok(Locale::from_tag(&selected[i], old))),
                )?
            } else if lower {
                super::super::command_line::strings(
                    &mut caller,
                    chars,
                    output,
                    string,
                    indices
                        .into_iter()
                        .map(|i| selected[i].encode_utf16().collect())
                        .collect(),
                )?
            } else {
                let mut values = indices
                    .into_iter()
                    .map(|i| candidates.get(&caller, i as u32))
                    .collect::<Result<Vec<_>>>()?;
                Val::ensure_all_rooted(&mut caller, &mut values)?;
                let ty = output.ty(&caller)?;
                let allocator = ArrayRefPre::new(&mut caller, ty);
                ArrayRef::new_fixed(&mut caller, &allocator, &values)?
            };
            Ok((result, None))
        },
    )?;
    Ok(())
}
